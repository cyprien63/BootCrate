//! Linux desktop integration: wallpapers, GTK/KDE themes and `.desktop` files.

use crate::core::util::{ensure_parent, expand_home, run_capture, run_checked, which};
use crate::model::ThemeAction;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub fn set_wallpaper(path: &Path) -> Result<()> {
    let path = path
        .canonicalize()
        .with_context(|| format!("fond d'écran introuvable: {}", path.display()))?;
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let uri = reqwest::Url::from_file_path(&path)
        .map(|u| u.to_string())
        .unwrap_or_else(|_| format!("file://{}", path.display()));
    let path_str = path.to_string_lossy().to_string();

    let has_gsettings = which("gsettings").is_some();
    let gnome_like = desktop.contains("gnome")
        || desktop.contains("unity")
        || desktop.contains("cinnamon")
        || desktop.contains("budgie")
        || desktop.contains("mate")
        || desktop.contains("pantheon");

    if gnome_like || (desktop.is_empty() && has_gsettings) {
        if !has_gsettings {
            bail!("gsettings introuvable pour définir le fond d'écran GNOME");
        }
        run_checked(
            "gsettings",
            &["set", "org.gnome.desktop.background", "picture-uri", &uri],
        )?;
        // Newer GNOME versions use this key in dark mode. Ignore failure on old
        // versions where the schema has no such key.
        let _ = run_capture(
            "gsettings",
            &[
                "set",
                "org.gnome.desktop.background",
                "picture-uri-dark",
                &uri,
            ],
        );
        let _ = run_capture(
            "gsettings",
            &[
                "set",
                "org.gnome.desktop.background",
                "picture-options",
                "zoom",
            ],
        );
        return Ok(());
    }

    if desktop.contains("kde") || desktop.contains("plasma") {
        if which("plasma-apply-wallpaperimage").is_some() {
            return run_checked("plasma-apply-wallpaperimage", &[&path_str]);
        }
        bail!("plasma-apply-wallpaperimage introuvable (KDE Plasma >= 5.24 requis)");
    }

    if desktop.contains("xfce") {
        let output = run_capture("xfconf-query", &["-c", "xfce4-desktop", "-l"])
            .context("xfconf-query introuvable")?;
        let list = String::from_utf8_lossy(&output.stdout);
        let mut changed = 0;
        for prop in list
            .lines()
            .map(str::trim)
            .filter(|p| p.ends_with("last-image"))
        {
            if run_capture(
                "xfconf-query",
                &["-c", "xfce4-desktop", "-p", prop, "-s", &path_str],
            )
            .map(|o| o.status.success())
            .unwrap_or(false)
            {
                changed += 1;
            }
        }
        if changed == 0 {
            bail!("aucune propriété last-image XFCE n'a pu être définie");
        }
        return Ok(());
    }

    if which("swaymsg").is_some() {
        return run_checked("swaymsg", &["output", "*", "bg", &path_str, "fill"]);
    }
    if which("hyprctl").is_some() {
        let monitor_arg = format!(",{path_str}");
        let _ = run_checked("hyprctl", &["hyprpaper", "wallpaper", &monitor_arg]);
        let _ = run_checked("hyprctl", &["hyprpaper", "reload"]);
        return Ok(());
    }
    if which("feh").is_some() {
        return run_checked("feh", &["--bg-fill", &path_str]);
    }
    if which("gsettings").is_some() {
        run_checked(
            "gsettings",
            &["set", "org.gnome.desktop.background", "picture-uri", &uri],
        )?;
        return Ok(());
    }
    bail!(
        "environnement de bureau non reconnu (XDG_CURRENT_DESKTOP='{}'). \
         Définissez le fond d'écran manuellement ou utilisez un DE supporté.",
        desktop
    )
}

pub fn apply_theme(theme: &ThemeAction) -> Result<()> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let has_gsettings = which("gsettings").is_some();
    let gnome_like = desktop.contains("gnome")
        || desktop.contains("unity")
        || desktop.contains("cinnamon")
        || desktop.contains("budgie")
        || desktop.contains("mate")
        || desktop.contains("pantheon")
        || desktop.is_empty();

    if gnome_like && has_gsettings {
        let gtk_theme = if !theme.gtk_theme.trim().is_empty() {
            theme.gtk_theme.trim()
        } else {
            theme.name.trim()
        };
        if !gtk_theme.is_empty() {
            run_checked(
                "gsettings",
                &["set", "org.gnome.desktop.interface", "gtk-theme", gtk_theme],
            )?;
        }
        if !theme.icon_theme.trim().is_empty() {
            run_checked(
                "gsettings",
                &[
                    "set",
                    "org.gnome.desktop.interface",
                    "icon-theme",
                    theme.icon_theme.trim(),
                ],
            )?;
        }
        if !theme.cursor_theme.trim().is_empty() {
            run_checked(
                "gsettings",
                &[
                    "set",
                    "org.gnome.desktop.interface",
                    "cursor-theme",
                    theme.cursor_theme.trim(),
                ],
            )?;
        }
        if let Some(dark) = theme.dark_mode {
            let scheme = if dark { "prefer-dark" } else { "prefer-light" };
            let _ = run_capture(
                "gsettings",
                &["set", "org.gnome.desktop.interface", "color-scheme", scheme],
            );
        }
        return Ok(());
    }

    if (desktop.contains("kde") || desktop.contains("plasma"))
        && !theme.name.trim().is_empty()
        && which("plasma-apply-colorscheme").is_some()
    {
        return run_checked("plasma-apply-colorscheme", &[theme.name.trim()]);
    }

    bail!(
        "application de thème non supportée sur cet environnement (XDG_CURRENT_DESKTOP='{desktop}')"
    )
}

/// Write `~/.local/share/applications/<slug>.desktop` for an AppImage.
pub fn create_desktop_entry(binary: &Path, name: &str, icon: &str) -> Result<PathBuf> {
    let name = if name.trim().is_empty() {
        binary
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Application")
            .to_string()
    } else {
        name.trim().to_string()
    };
    let dir = expand_home("~/.local/share/applications");
    std::fs::create_dir_all(&dir).with_context(|| format!("création de {}", dir.display()))?;
    let file_name = format!("{}.desktop", crate::model::slugify(&name));
    let path = dir.join(file_name);
    ensure_parent(&path)?;
    let exec = desktop_quote(&binary.to_string_lossy());
    let icon = if icon.trim().is_empty() {
        "application-x-executable"
    } else {
        icon.trim()
    };
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Comment=Installé par BootCrate\n\
         Exec={}\n\
         TryExec={}\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Utility;\n\
         StartupNotify=true\n",
        name, exec, exec, icon
    );
    std::fs::write(&path, content).with_context(|| format!("écriture de {}", path.display()))?;
    Ok(path)
}

fn desktop_quote(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$");
    format!("\"{escaped}\"")
}
