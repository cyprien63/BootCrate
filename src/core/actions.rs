//! Executes manifest actions on the current machine.
//!
//! Every action is defensive: if it belongs to the other OS it is reported as
//! "ignored" instead of failing the whole restore.

use crate::core::download::download_blocking_auth;
use crate::core::events::Bus;
use crate::core::exec::{run_checked, CommandSpec};
use crate::core::util::{
    ensure_parent, expand_home, filename_from_url, format_bytes, parse_hex_color, safe_join, which,
};
use crate::model::{
    Action, AppImageAction, AptAction, ArtifactSource, CommandAction, FileCopyAction,
    InstallerAction, InstallerFormat, NpmAction, ScriptAction, Shell, ThemeAction, WallpaperAction,
    WallpaperMode, WingetAction,
};
use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SRC: &str = "install";

pub fn run_all(actions: &[Action], base: Option<&Path>, bus: &Bus) -> bool {
    let mut all_ok = true;
    let total = actions.len();
    bus.info(
        SRC,
        format!("Début de l'installation de {total} action(s)."),
    );
    for (index, action) in actions.iter().enumerate() {
        if !action.options().enabled {
            bus.action(index, crate::model::ActionRunState::Skipped, "désactivée");
            continue;
        }
        bus.action(
            index,
            crate::model::ActionRunState::Running,
            "en cours d'exécution",
        );
        bus.info(
            SRC,
            format!("[{}/{}] ▶ {}", index + 1, total, action.title()),
        );
        match execute(action, base, bus) {
            Ok(state) => {
                let message = match state {
                    crate::model::ActionRunState::Skipped => "ignorée".to_string(),
                    _ => "terminée".to_string(),
                };
                bus.action(index, state, message);
            }
            Err(err) => {
                all_ok = false;
                let message = format!("{err:#}");
                bus.error(
                    SRC,
                    format!("[{}/{}] ✖ {} — {message}", index + 1, total, action.title()),
                );
                bus.action(index, crate::model::ActionRunState::Failed, message);
            }
        }
    }
    bus.done(
        SRC,
        all_ok,
        if all_ok {
            "Toutes les actions ont été exécutées.".to_string()
        } else {
            "Certaines actions ont échoué — consultez les logs.".to_string()
        },
    );
    all_ok
}

pub fn run_one(index: usize, action: &Action, base: Option<&Path>, bus: &Bus) -> bool {
    bus.action(
        index,
        crate::model::ActionRunState::Running,
        "en cours d'exécution",
    );
    bus.info(SRC, format!("▶ {}", action.title()));
    let result = execute(action, base, bus);
    match result {
        Ok(state) => {
            bus.action(index, state, state.label());
            bus.done(SRC, true, format!("Action #{} terminée.", index + 1));
            true
        }
        Err(err) => {
            let message = format!("{err:#}");
            bus.error(SRC, format!("✖ {} — {message}", action.title()));
            bus.action(index, crate::model::ActionRunState::Failed, message.clone());
            bus.done(SRC, false, format!("Action #{} en échec.", index + 1));
            false
        }
    }
}

fn execute(
    action: &Action,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    match action {
        Action::Winget(a) => winget(a, bus),
        Action::Apt(a) => apt(a, bus),
        Action::Npm(a) => npm(a, bus),
        Action::Script(a) => script(a, base, bus),
        Action::Installer(a) => installer(a, base, bus),
        Action::AppImage(a) => appimage(a, base, bus),
        Action::FileCopy(a) => file_copy(a, base, bus),
        Action::Wallpaper(a) => wallpaper(a, base, bus),
        Action::Theme(a) => theme(a, bus),
        Action::Command(a) => command(a, bus),
    }
}

fn winget(a: &WingetAction, bus: &Bus) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    if !cfg!(windows) {
        bus.warn(SRC, "winget ignoré: action Windows exécutée sous Linux.");
        return Ok(S::Skipped);
    }
    if a.package.trim().is_empty() {
        bail!("aucun identifiant winget");
    }
    let mut cmd = CommandSpec::new("winget")
        .args([
            "install",
            "--id",
            a.package.trim(),
            "-e",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ])
        .elevated(a.options.elevated);
    if !a.source.trim().is_empty() && !a.source.eq_ignore_ascii_case("winget") {
        cmd = cmd.args(["--source", a.source.trim()]);
    }
    cmd = cmd.args(a.extra_args.clone());
    run_checked(&cmd, bus, SRC)?;
    Ok(S::Ok)
}

fn apt(a: &AptAction, bus: &Bus) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    if !cfg!(target_os = "linux") {
        bus.warn(SRC, "apt ignoré: action Linux exécutée sous Windows.");
        return Ok(S::Skipped);
    }
    let packages: Vec<String> = a
        .packages
        .iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if packages.is_empty() {
        bail!("aucun paquet apt");
    }
    if a.update_index {
        let mut update = CommandSpec::new("apt-get")
            .args(["update"])
            .elevated(true)
            .args(Vec::<String>::new());
        update
            .env
            .push(("DEBIAN_FRONTEND".into(), "noninteractive".into()));
        run_checked(&update, bus, SRC)?;
    }
    let mut install = CommandSpec::new("apt-get")
        .args(["install", "-y", "--no-install-recommends"])
        .args(&packages)
        .args(a.extra_args.clone())
        .elevated(true);
    install
        .env
        .push(("DEBIAN_FRONTEND".into(), "noninteractive".into()));
    run_checked(&install, bus, SRC)?;
    Ok(S::Ok)
}

fn npm(a: &NpmAction, bus: &Bus) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    let packages: Vec<String> = a
        .packages
        .iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if packages.is_empty() {
        bail!("aucun paquet npm");
    }
    let mut cmd = if cfg!(windows) {
        // npm is a .cmd shim; CreateProcess cannot launch it directly.
        let mut c = CommandSpec::new("cmd").args(["/C", "npm", "install"]);
        if a.global {
            c = c.arg("-g");
        }
        c
    } else {
        let mut c = CommandSpec::new("npm").arg("install");
        if a.global {
            c = c.arg("-g");
        }
        c
    };
    cmd = cmd
        .args(&packages)
        .args(a.extra_args.clone())
        .elevated(a.options.elevated);
    run_checked(&cmd, bus, SRC)?;
    Ok(S::Ok)
}

fn script(
    a: &ScriptAction,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    let (script_path, temp) = if !a.inline.trim().is_empty() {
        let temp = tempfile::Builder::new()
            .prefix("bootcrate-script-")
            .suffix(&format!(".{}", a.shell.extension()))
            .tempfile()
            .context("création du script temporaire")?;
        std::fs::write(temp.path(), &a.inline).context("écriture du script temporaire")?;
        let (_file, path) = temp.keep().context("conservation du script temporaire")?;
        (path, true)
    } else if !a.source.is_none() {
        (
            resolve_source(&a.source, base, bus, "script", &[a.shell.extension()])?,
            false,
        )
    } else {
        bail!("script vide: renseignez un contenu inline ou une source");
    };

    let result = run_script_file(a, &script_path, bus);
    if temp {
        let _ = std::fs::remove_file(&script_path);
    }
    result?;
    Ok(S::Ok)
}

fn run_script_file(a: &ScriptAction, path: &Path, bus: &Bus) -> Result<()> {
    let path_str = path.to_string_lossy().to_string();
    let mut cmd = if cfg!(windows) {
        match a.shell {
            Shell::PowerShell => CommandSpec::new("powershell").args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &path_str,
            ]),
            Shell::Batch => CommandSpec::new("cmd").args(["/C", &path_str]),
            Shell::Python => CommandSpec::new("python").arg(&path_str),
            Shell::Bash | Shell::Sh | Shell::Zsh => {
                if which("bash").is_none() {
                    bail!("bash introuvable (installez Git for Windows ou utilisez PowerShell)");
                }
                CommandSpec::new("bash").arg(&path_str)
            }
        }
    } else {
        match a.shell {
            Shell::Bash => CommandSpec::new("bash").arg(&path_str),
            Shell::Sh => CommandSpec::new("sh").arg(&path_str),
            Shell::Zsh => {
                if which("zsh").is_none() {
                    bail!("zsh introuvable");
                }
                CommandSpec::new("zsh").arg(&path_str)
            }
            Shell::Python => {
                if which("python3").is_some() {
                    CommandSpec::new("python3").arg(&path_str)
                } else if which("python").is_some() {
                    CommandSpec::new("python").arg(&path_str)
                } else {
                    bail!("python introuvable");
                }
            }
            Shell::PowerShell => {
                if which("pwsh").is_none() {
                    bail!("pwsh introuvable");
                }
                CommandSpec::new("pwsh").args(["-NoProfile", "-File", &path_str])
            }
            Shell::Batch => bail!("script batch non supporté sous Linux"),
        }
    };
    cmd = cmd.args(a.args.clone()).elevated(a.options.elevated);
    run_checked(&cmd, bus, SRC).map(|_| ())
}

fn installer(
    a: &InstallerAction,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    if a.source.is_none() {
        bail!("installateur sans source");
    }
    // Skip a foreign-OS installer before downloading or querying GitHub.
    let supported = match a.format {
        InstallerFormat::Exe | InstallerFormat::Msi | InstallerFormat::Other => cfg!(windows),
        InstallerFormat::Deb | InstallerFormat::Rpm => cfg!(target_os = "linux"),
    };
    if !supported {
        bus.warn(
            SRC,
            format!(
                "installateur {} ignoré: action destinée à l'autre système.",
                a.format.label()
            ),
        );
        return Ok(S::Skipped);
    }
    let file = resolve_source(&a.source, base, bus, "installateur", a.format.extensions())?;
    let file_str = file.to_string_lossy().to_string();
    match a.format {
        InstallerFormat::Exe => {
            if !cfg!(windows) {
                bus.warn(SRC, "installateur .exe ignoré sous Linux.");
                return Ok(S::Skipped);
            }
            let cmd = CommandSpec::new(&file_str)
                .args(a.silent_args.clone())
                .elevated(a.options.elevated);
            run_checked(&cmd, bus, SRC)?;
        }
        InstallerFormat::Msi => {
            if !cfg!(windows) {
                bus.warn(SRC, "installateur .msi ignoré sous Linux.");
                return Ok(S::Skipped);
            }
            let mut cmd = CommandSpec::new("msiexec")
                .args(["/i", &file_str, "/qn", "/norestart"])
                .args(a.silent_args.clone())
                .elevated(true);
            cmd = cmd.elevated(a.options.elevated || true);
            run_checked(&cmd, bus, SRC)?;
        }
        InstallerFormat::Deb => {
            if !cfg!(target_os = "linux") {
                bus.warn(SRC, "paquet .deb ignoré sous Windows.");
                return Ok(S::Skipped);
            }
            let mut cmd = CommandSpec::new("apt-get")
                .args(["install", "-y", &file_str])
                .elevated(true);
            cmd.env
                .push(("DEBIAN_FRONTEND".into(), "noninteractive".into()));
            run_checked(&cmd, bus, SRC)?;
        }
        InstallerFormat::Rpm => {
            if !cfg!(target_os = "linux") {
                bus.warn(SRC, "paquet .rpm ignoré sous Windows.");
                return Ok(S::Skipped);
            }
            let cmd = if which("dnf").is_some() {
                CommandSpec::new("dnf").args(["install", "-y", &file_str])
            } else {
                CommandSpec::new("rpm").args(["-Uvh", &file_str])
            };
            run_checked(&cmd.elevated(true), bus, SRC)?;
        }
        InstallerFormat::Other => {
            bus.warn(SRC, "format d'installateur « autre »: exécution directe.");
            if !cfg!(windows) {
                return Ok(S::Skipped);
            }
            let cmd = CommandSpec::new(&file_str)
                .args(a.silent_args.clone())
                .elevated(a.options.elevated);
            run_checked(&cmd, bus, SRC)?;
        }
    }
    Ok(S::Ok)
}

fn appimage(
    a: &AppImageAction,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    if !cfg!(target_os = "linux") {
        bus.warn(SRC, "AppImage ignoré sous Windows.");
        return Ok(S::Skipped);
    }
    let file = resolve_source(&a.source, base, bus, "AppImage", &["appimage"])?;
    let file_name = file
        .file_name()
        .and_then(|n| n.to_str())
        .context("nom de fichier AppImage invalide")?
        .to_string();
    let dir = expand_home(if a.install_dir.trim().is_empty() {
        "~/.local/bin"
    } else {
        &a.install_dir
    });
    std::fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;
    let target = dir.join(&file_name);
    if target.exists() {
        std::fs::remove_file(&target).ok();
    }
    std::fs::copy(&file, &target).with_context(|| {
        format!(
            "installation de {} vers {}",
            file.display(),
            target.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&target)?.permissions();
        perms.set_mode(perms.mode() | 0o755);
        std::fs::set_permissions(&target, perms)?;
    }
    bus.success(
        SRC,
        format!(
            "AppImage installé: {} ({})",
            target.display(),
            format_bytes(std::fs::metadata(&target)?.len())
        ),
    );
    if a.create_desktop_entry {
        let name = if a.desktop_name.trim().is_empty() {
            file_name.trim_end_matches(".AppImage").to_string()
        } else {
            a.desktop_name.clone()
        };
        let icon = if a.icon_path.trim().is_empty() {
            String::new()
        } else {
            expand_home(&a.icon_path).to_string_lossy().to_string()
        };
        match crate::platforms::create_desktop_entry(&target, &name, &icon) {
            Ok(path) => bus.success(SRC, format!("Raccourci créé: {}", path.display())),
            Err(err) => bus.warn(SRC, format!("Raccourci non créé: {err:#}")),
        }
    }
    Ok(S::Ok)
}

fn file_copy(
    a: &FileCopyAction,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    let file = resolve_source(&a.source, base, bus, "dotfile", &[])?;
    if a.destination.trim().is_empty() {
        bail!("destination vide pour la copie de fichier");
    }
    let mut dest = expand_home(&a.destination);
    if a.destination.ends_with('/') || a.destination.ends_with('\\') || dest.is_dir() {
        let name = file.file_name().context("nom de fichier source invalide")?;
        dest = dest.join(name);
    }
    if dest.exists() && !a.overwrite {
        bus.warn(
            SRC,
            format!("Copie ignorée (existe déjà): {}", dest.display()),
        );
        return Ok(S::Skipped);
    }
    ensure_parent(&dest)?;
    std::fs::copy(&file, &dest)
        .with_context(|| format!("copie de {} vers {}", file.display(), dest.display()))?;
    #[cfg(unix)]
    if a.make_executable {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&dest)?.permissions();
        perms.set_mode(perms.mode() | 0o755);
        std::fs::set_permissions(&dest, perms)?;
    }
    bus.success(SRC, format!("Fichier copié: {}", dest.display()));
    Ok(S::Ok)
}

fn wallpaper(
    a: &WallpaperAction,
    base: Option<&Path>,
    bus: &Bus,
) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    let file = match a.mode {
        WallpaperMode::Image => resolve_source(
            &a.source,
            base,
            bus,
            "fond d'écran",
            &["png", "jpg", "jpeg", "webp"],
        )?,
        WallpaperMode::Solid => {
            bus.info(SRC, format!("fond d'écran: couleur unie {}", a.color));
            render_wallpaper(a, bus)?
        }
        WallpaperMode::Gradient => {
            bus.info(
                SRC,
                format!(
                    "fond d'écran: dégradé {} → {} ({}°)",
                    a.gradient_start, a.gradient_end, a.gradient_angle
                ),
            );
            render_wallpaper(a, bus)?
        }
    };
    crate::platforms::set_wallpaper(&file)?;
    bus.success(SRC, "Fond d'écran appliqué.");
    Ok(S::Ok)
}

/// Render a solid colour or a two-colour gradient to a PNG in the cache and
/// return its path. Desktop environments only accept image files, so BootCrate
/// generates one locally (no asset needs to be bundled in the archive).
fn render_wallpaper(a: &WallpaperAction, bus: &Bus) -> Result<PathBuf> {
    const WIDTH: u32 = 1920;
    const HEIGHT: u32 = 1080;

    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("BootCrate")
        .join("wallpapers");
    std::fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;

    let key = match a.mode {
        WallpaperMode::Solid => format!("solid:{}", a.color),
        WallpaperMode::Gradient => format!(
            "gradient:{}:{}:{:.1}",
            a.gradient_start, a.gradient_end, a.gradient_angle
        ),
        WallpaperMode::Image => unreachable!("image wallpapers are not rendered"),
    };
    let digest = Sha256::digest(key.as_bytes());
    let path = dir.join(format!("{}.png", hex::encode(&digest[..12])));

    if path.is_file() && std::fs::metadata(&path)?.len() > 0 {
        bus.info(
            SRC,
            format!("fond d'écran: réutilisation de {}", path.display()),
        );
        return Ok(path);
    }

    let start = parse_hex_color(if a.mode == WallpaperMode::Gradient {
        &a.gradient_start
    } else {
        &a.color
    })
    .unwrap_or([0x1B, 0x23, 0x2F]);
    let end = parse_hex_color(&a.gradient_end).unwrap_or(start);

    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 3) as usize];
    if a.mode == WallpaperMode::Solid {
        for pixel in pixels.chunks_exact_mut(3) {
            pixel.copy_from_slice(&start);
        }
    } else {
        let angle = a.gradient_angle.to_radians();
        let (dx, dy) = (angle.cos(), angle.sin());
        let corners = [0.0_f32, 1.0];
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for &v in &corners {
            for &u in &corners {
                let projection = u * dx + v * dy;
                min = min.min(projection);
                max = max.max(projection);
            }
        }
        let span = (max - min).max(f32::EPSILON);
        for y in 0..HEIGHT {
            let v = y as f32 / (HEIGHT - 1) as f32;
            for x in 0..WIDTH {
                let u = x as f32 / (WIDTH - 1) as f32;
                let t = ((u * dx + v * dy) - min) / span;
                let offset = ((y * WIDTH + x) * 3) as usize;
                pixels[offset] = mix(start[0], end[0], t);
                pixels[offset + 1] = mix(start[1], end[1], t);
                pixels[offset + 2] = mix(start[2], end[2], t);
            }
        }
    }

    let file = std::fs::File::create(&path)
        .with_context(|| format!("création du fond d'écran {}", path.display()))?;
    let writer = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder
        .write_header()
        .context("écriture de l'en-tête PNG")?;
    png_writer
        .write_image_data(&pixels)
        .context("écriture des pixels du fond d'écran")?;
    png_writer.finish().context("finalisation du PNG")?;

    bus.info(
        SRC,
        format!("fond d'écran: image générée {}", path.display()),
    );
    Ok(path)
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

fn theme(a: &ThemeAction, bus: &Bus) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    crate::platforms::apply_theme(a)?;
    bus.success(SRC, format!("Thème appliqué: {}", a.name));
    Ok(S::Ok)
}

fn command(a: &CommandAction, bus: &Bus) -> Result<crate::model::ActionRunState> {
    use crate::model::ActionRunState as S;
    if a.program.trim().is_empty() {
        bail!("commande vide");
    }
    let mut cmd = CommandSpec::new(a.program.trim())
        .args(a.args.clone())
        .elevated(a.options.elevated);
    if !a.cwd.trim().is_empty() {
        cmd = cmd.cwd(expand_home(&a.cwd));
    }
    run_checked(&cmd, bus, SRC)?;
    Ok(S::Ok)
}

fn resolve_source(
    source: &ArtifactSource,
    base: Option<&Path>,
    bus: &Bus,
    label: &str,
    extensions: &[&str],
) -> Result<PathBuf> {
    match source {
        ArtifactSource::Bundled { path } => {
            let root = base.context(
                "cette action référence un fichier archivé, mais aucune archive n'est chargée",
            )?;
            let file = safe_join(root, path)?;
            if !file.is_file() {
                bail!("fichier absent de l'archive: {path}");
            }
            bus.info(SRC, format!("{label}: {}", file.display()));
            Ok(file)
        }
        ArtifactSource::Local { path } => {
            let file = expand_home(path);
            if !file.is_file() {
                bail!("fichier local introuvable: {}", file.display());
            }
            bus.info(SRC, format!("{label}: {}", file.display()));
            Ok(file)
        }
        ArtifactSource::Url { url } => {
            if url.trim().is_empty() {
                bail!("URL vide pour {label}");
            }
            cached_download(url.trim(), None, bus, label, None)
        }
        ArtifactSource::Github { repo, asset } => {
            if repo.trim().is_empty() {
                bail!("dépôt GitHub vide pour {label}");
            }
            bus.info(
                SRC,
                format!(
                    "{label}: recherche de la dernière release GitHub de {}…",
                    repo.trim()
                ),
            );
            let resolved =
                crate::github::release::resolve_latest_asset(repo.trim(), asset, extensions)?;
            bus.info(
                SRC,
                format!(
                    "{label}: asset GitHub {} ({})",
                    resolved.name,
                    format_bytes(resolved.size)
                ),
            );
            cached_download(
                &resolved.download_url,
                Some(&resolved.name),
                bus,
                label,
                crate::github::release::github_token().as_deref(),
            )
        }
        ArtifactSource::None => bail!("aucune source de fichier pour {label}"),
    }
}

/// Download a remote file into the per-URL cache, reusing it when present.
fn cached_download(
    url: &str,
    file_name: Option<&str>,
    bus: &Bus,
    label: &str,
    bearer: Option<&str>,
) -> Result<PathBuf> {
    let cache = download_cache_dir()?;
    let digest = Sha256::digest(url.as_bytes());
    let prefix = hex::encode(&digest[..6]);
    let name = file_name
        .map(crate::core::util::sanitize_filename)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| filename_from_url(url));
    let dir = cache.join(prefix);
    std::fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;
    let dest = dir.join(name);
    if dest.is_file() && std::fs::metadata(&dest)?.len() > 0 {
        bus.info(
            SRC,
            format!("{label}: réutilisation du cache {}", dest.display()),
        );
        return Ok(dest);
    }
    bus.info(SRC, format!("{label}: téléchargement de {url}"));
    download_blocking_auth(url, &dest, bus, SRC, label, bearer)?;
    Ok(dest)
}

fn download_cache_dir() -> Result<PathBuf> {
    let base = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("BootCrate")
        .join("downloads");
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ActionOptions, FileCopyAction};

    #[test]
    fn renders_solid_and_gradient_wallpapers() {
        let (bus, _rx) = Bus::channel();
        for (mode, expected_start) in [
            (WallpaperMode::Solid, [0x12, 0x34, 0x56]),
            (WallpaperMode::Gradient, [0x12, 0x34, 0x56]),
        ] {
            let action = WallpaperAction {
                options: ActionOptions::default(),
                source: ArtifactSource::None,
                fit: "fill".into(),
                mode,
                color: "#123456".into(),
                gradient_start: "#123456".into(),
                gradient_end: "#ABCDEF".into(),
                gradient_angle: 90.0,
            };
            let path = render_wallpaper(&action, &bus).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            let decoder = png::Decoder::new(&bytes[..]);
            let mut reader = decoder.read_info().unwrap();
            let mut buffer = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut buffer).unwrap();
            assert_eq!((info.width, info.height), (1920, 1080));
            assert_eq!(info.color_type, png::ColorType::Rgb);
            assert_eq!(&buffer[..3], &expected_start);
            assert_eq!(buffer.len(), (1920 * 1080 * 3) as usize);
        }
    }

    #[test]
    fn copies_local_file() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("source.txt");
        std::fs::write(&src, b"payload").unwrap();
        let dest = dir.path().join("nested/dest.txt");
        let action = Action::FileCopy(FileCopyAction {
            options: ActionOptions::default(),
            source: ArtifactSource::Local {
                path: src.to_string_lossy().to_string(),
            },
            destination: dest.to_string_lossy().to_string(),
            overwrite: true,
            make_executable: false,
        });
        let (bus, _rx) = Bus::channel();
        let ok = run_all(&[action], None, &bus);
        assert!(ok);
        assert_eq!(std::fs::read(dest).unwrap(), b"payload");
    }

    #[test]
    fn skips_foreign_os_action() {
        let action = Action::Winget(crate::model::WingetAction {
            options: ActionOptions::default(),
            package: "Git.Git".into(),
            source: "winget".into(),
            extra_args: Vec::new(),
        });
        let (bus, _rx) = Bus::channel();
        let state = execute(&action, None, &bus).unwrap();
        if cfg!(windows) {
            // Do not actually invoke winget in a test environment.
            assert_ne!(state, crate::model::ActionRunState::Failed);
        } else {
            assert_eq!(state, crate::model::ActionRunState::Skipped);
        }
    }
}
