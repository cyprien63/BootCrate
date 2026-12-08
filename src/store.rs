//! Local persistence: profiles as JSON, UI settings as TOML, stored in the
//! platform configuration directory (`~/.config/BootCrate` on Linux,
//! `%APPDATA%\BootCrate` on Windows).

use crate::model::{Action, ActionKind, OsTarget, Profile};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const STORE_SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppSettings {
    #[serde(default)]
    pub last_export_dir: String,
    #[serde(default)]
    pub last_archive: String,
    #[serde(default)]
    pub github_owner: String,
    #[serde(default)]
    pub github_repo: String,
    #[serde(default = "default_branch")]
    pub github_branch: String,
    #[serde(default = "default_github_path")]
    pub github_path: String,
    #[serde(default = "default_compression")]
    pub compression_level: i32,
}

fn default_branch() -> String {
    "main".into()
}

fn default_github_path() -> String {
    "bootcrate/profiles".into()
}

fn default_compression() -> i32 {
    12
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        let desktop = home.join("Desktop");
        let last_export_dir = if desktop.is_dir() {
            desktop.to_string_lossy().to_string()
        } else {
            home.to_string_lossy().to_string()
        };
        Self {
            last_export_dir,
            last_archive: String::new(),
            github_owner: String::new(),
            github_repo: String::new(),
            github_branch: default_branch(),
            github_path: default_github_path(),
            compression_level: default_compression(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StoreFile {
    #[serde(default = "default_store_schema")]
    pub schema: u32,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub settings: AppSettings,
}

fn default_store_schema() -> u32 {
    STORE_SCHEMA
}

impl Default for StoreFile {
    fn default() -> Self {
        Self {
            schema: STORE_SCHEMA,
            profiles: vec![default_profile()],
            settings: AppSettings::default(),
        }
    }
}

pub fn default_profile() -> Profile {
    let mut profile = Profile::new("Mon Setup Dev Windows");
    profile.description =
        "Profil de départ — adaptez les paquets et ajoutez vos ressources.".to_string();
    profile.os = if cfg!(windows) {
        OsTarget::Windows
    } else {
        OsTarget::Linux
    };
    if cfg!(windows) {
        profile
            .actions
            .push(Action::default_for(ActionKind::Winget));
        profile.actions.push(Action::default_for(ActionKind::Npm));
    } else {
        profile.actions.push(Action::default_for(ActionKind::Apt));
        profile.actions.push(Action::default_for(ActionKind::Npm));
        profile.actions.push(Action::default_for(ActionKind::Theme));
    }
    profile
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BootCrate")
}

pub fn profiles_path() -> PathBuf {
    config_dir().join("profiles.json")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.toml")
}

pub fn load() -> Result<StoreFile> {
    let mut store = if profiles_path().is_file() {
        let bytes = std::fs::read(profiles_path())
            .with_context(|| format!("lecture de {}", profiles_path().display()))?;
        let mut parsed: StoreFile = serde_json::from_slice(&bytes)
            .with_context(|| format!("profiles.json invalide ({})", profiles_path().display()))?;
        if let Ok(settings_bytes) = std::fs::read(settings_path()) {
            match toml::from_str::<AppSettings>(&String::from_utf8_lossy(&settings_bytes)) {
                Ok(settings) => parsed.settings = settings,
                Err(_) => { /* keep defaults if settings.toml is corrupt */ }
            }
        }
        parsed
    } else {
        StoreFile::default()
    };
    if store.profiles.is_empty() {
        store.profiles.push(default_profile());
    }
    if store.schema == 0 {
        store.schema = STORE_SCHEMA;
    }
    Ok(store)
}

pub fn save(store: &StoreFile) -> Result<()> {
    std::fs::create_dir_all(config_dir())
        .with_context(|| format!("création de {}", config_dir().display()))?;
    let json = serde_json::to_vec_pretty(store).context("sérialisation des profils")?;
    write_atomic(&profiles_path(), &json)?;
    let toml_text =
        toml::to_string_pretty(&store.settings).context("sérialisation des réglages")?;
    write_atomic(&settings_path(), toml_text.as_bytes())?;
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).with_context(|| format!("écriture de {}", tmp.display()))?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path).with_context(|| format!("remplacement de {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_store_has_profile() {
        let store = StoreFile::default();
        assert_eq!(store.profiles.len(), 1);
        assert!(!store.profiles[0].actions.is_empty());
    }

    #[test]
    fn settings_toml_roundtrip() {
        let settings = AppSettings::default();
        let text = toml::to_string(&settings).unwrap();
        let back: AppSettings = toml::from_str(&text).unwrap();
        assert_eq!(back.github_branch, "main");
        assert_eq!(back.compression_level, 12);
    }
}
