//! Small cross-platform helpers used by the core and the packaging code.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output};

/// Expand a leading `~` (and `~\` on Windows) to the user's home directory.
pub fn expand_home(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = trimmed
        .strip_prefix("~/")
        .or_else(|| trimmed.strip_prefix("~\\"))
    {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

/// Parse a `#RRGGBB` or `#RGB` colour used by the wallpaper presets.
pub fn parse_hex_color(input: &str) -> Option<[u8; 3]> {
    let value = input.trim().trim_start_matches('#');
    let expanded;
    let value = if value.len() == 3 {
        expanded = value.chars().flat_map(|c| [c, c]).collect::<String>();
        expanded.as_str()
    } else {
        value
    };
    if value.len() != 6 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&value[range], 16).ok();
    Some([parse(0..2)?, parse(2..4)?, parse(4..6)?])
}

/// Join a path coming from an archive with a trusted root, refusing absolute
/// paths and `..` traversal.
pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf> {
    let rel = Path::new(relative);
    if rel.is_absolute() {
        bail!("chemin absolu interdit dans l'archive: {relative}");
    }
    for component in rel.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => bail!("chemin non sécurisé dans l'archive: {relative}"),
        }
    }
    Ok(root.join(rel))
}

/// Locate an executable on `PATH`.
pub fn which(program: &str) -> Option<PathBuf> {
    if program.trim().is_empty() {
        return None;
    }
    let direct = Path::new(program);
    if direct.is_absolute() || program.contains('/') || program.contains('\\') {
        return direct.is_file().then(|| direct.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    let extensions: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
        if cfg!(windows) && Path::new(program).extension().is_none() {
            for ext in &extensions {
                let with_ext = dir.join(format!("{program}{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext);
                }
            }
        }
    }
    None
}

/// Run a short-lived helper command and capture its output.
pub fn run_capture(program: &str, args: &[&str]) -> Result<Output> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("impossible de lancer {program}"))?;
    Ok(output)
}

pub fn run_checked(program: &str, args: &[&str]) -> Result<()> {
    let output = run_capture(program, args)?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        bail!(
            "{program} a échoué ({}): {}{}",
            output.status,
            stderr.trim(),
            if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                String::new()
            }
        )
    }
}

pub fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("création du dossier {}", parent.display()))?;
        }
    }
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<(u64, String)> {
    use std::io::Read;
    let mut file =
        std::fs::File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut size = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hasher.update(&buf[..n]);
    }
    Ok((size, hex::encode(hasher.finalize())))
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn sanitize_filename(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+') {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    let out = out.trim_matches(['.', '_']).to_string();
    let out = if out.is_empty() {
        "fichier".to_string()
    } else {
        out
    };
    if out.len() > 140 {
        let ext = Path::new(&out)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        let keep = 140usize.saturating_sub(ext.len());
        format!("{}{}", &out[..keep], ext)
    } else {
        out
    }
}

/// Best-effort file name from an URL.
pub fn filename_from_url(url: &str) -> String {
    let parsed = reqwest::Url::parse(url).ok();
    let candidate = parsed
        .as_ref()
        .and_then(|u| u.path_segments())
        .and_then(|mut s| s.next_back())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            parsed
                .as_ref()
                .and_then(|u| u.host_str())
                .map(|h| format!("{h}.bin"))
        })
        .unwrap_or_else(|| "download.bin".to_string());
    sanitize_filename(&candidate)
}

/// Make a file name unique inside a set, keeping its extension.
pub fn unique_name(used: &mut std::collections::HashSet<String>, desired: &str) -> String {
    let mut candidate = desired.to_string();
    if !used.contains(&candidate) {
        used.insert(candidate.clone());
        return candidate;
    }
    let path = Path::new(desired);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("fichier");
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let mut n = 2u32;
    loop {
        candidate = format!("{stem}-{n}{ext}");
        if !used.contains(&candidate) {
            used.insert(candidate.clone());
            return candidate;
        }
        n += 1;
    }
}

pub fn is_root() -> bool {
    if cfg!(windows) {
        return false;
    }
    // Avoid an extra dependency: `id -u` is present on every Unix we support.
    run_capture("id", &["-u"])
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim() == "0")
        .unwrap_or(false)
}

pub fn open_in_file_manager(target: &Path, select: bool) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        if select && target.exists() {
            std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.display()))
                .spawn()
                .context("explorer")?;
        } else {
            std::process::Command::new("explorer")
                .arg(target)
                .spawn()
                .context("explorer")?;
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        if select {
            cmd.arg("-R");
        }
        cmd.arg(target).spawn().context("open")?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = select;
        let dir = if target.is_dir() {
            target.to_path_buf()
        } else {
            target
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        };
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .context("xdg-open")?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    {
        let _ = (target, select);
        bail!("ouverture du gestionnaire de fichiers non supportée")
    }
}

#[cfg(test)]
mod tests {
    use super::parse_hex_color;

    #[test]
    fn parses_hex_colours() {
        assert_eq!(parse_hex_color("#F74C00"), Some([0xF7, 0x4C, 0x00]));
        assert_eq!(parse_hex_color("1b232f"), Some([0x1B, 0x23, 0x2F]));
        assert_eq!(parse_hex_color("#abc"), Some([0xAA, 0xBB, 0xCC]));
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("nope"), None);
    }
}
