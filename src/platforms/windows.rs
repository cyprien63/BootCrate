//! Windows desktop integration: wallpaper via Win32 and dark-mode registry.

use crate::core::util::run_checked;
use crate::model::ThemeAction;
use anyhow::{Context, Result};
use std::path::Path;

pub fn set_wallpaper(path: &Path) -> Result<()> {
    let path = path
        .canonicalize()
        .with_context(|| format!("fond d'écran introuvable: {}", path.display()))?;
    let escaped = path.to_string_lossy().replace('\'', "''");
    let script = format!(
        r#"Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
public class BootCrateWallpaper {{
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern int SystemParametersInfo(int uAction, int uParam, string lpvParam, int fuWinIni);
}}
'@
[BootCrateWallpaper]::SystemParametersInfo(20, 0, '{escaped}', 3) | Out-Null
"#
    );
    run_checked(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ],
    )
}

pub fn apply_theme(theme: &ThemeAction) -> Result<()> {
    if let Some(dark) = theme.dark_mode {
        let value = if dark { "0" } else { "1" };
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        run_checked(
            "reg",
            &[
                "add",
                key,
                "/v",
                "AppsUseLightTheme",
                "/t",
                "REG_DWORD",
                "/d",
                value,
                "/f",
            ],
        )?;
        run_checked(
            "reg",
            &[
                "add",
                key,
                "/v",
                "SystemUsesLightTheme",
                "/t",
                "REG_DWORD",
                "/d",
                value,
                "/f",
            ],
        )?;
        let _ = run_checked("rundll32", &["user32.dll,UpdatePerUserSystemParameters"]);
    }
    // GTK theme names, icon themes and cursor schemes are not portable across
    // Windows versions; they are intentionally ignored on this platform.
    Ok(())
}
