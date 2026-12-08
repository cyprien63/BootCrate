//! Fallback for unsupported operating systems (builds, not runtime targets).

use crate::model::ThemeAction;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

pub fn set_wallpaper(_path: &Path) -> Result<()> {
    bail!("définition du fond d'écran non supportée sur cette plateforme")
}

pub fn apply_theme(_theme: &ThemeAction) -> Result<()> {
    bail!("application de thème non supportée sur cette plateforme")
}

pub fn create_desktop_entry(_binary: &Path, _name: &str, _icon: &str) -> Result<PathBuf> {
    bail!("création de raccourci non supportée sur cette plateforme")
}
