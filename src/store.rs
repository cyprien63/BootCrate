//! Local persistence: each profile is saved as its own JSON file inside
//! `BootCrate/profiles/` (`%APPDATA%\BootCrate\profiles\` on Windows,
//! `~/.config/BootCrate/profiles/` on Linux), alongside `settings.toml`.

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
        // A fresh install starts with no profile at all: the first-run
        // tutorial guides the user through creating their own profile.
        Self {
            schema: STORE_SCHEMA,
            profiles: Vec::new(),
            settings: AppSettings::default(),
        }
    }
}

#[allow(dead_code)]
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

pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

/// Stable, filesystem-safe filename for a profile inside `profiles/`.
pub fn profile_filename(profile: &Profile) -> String {
    let slug = crate::model::slugify(&profile.name);
    let base = if slug.is_empty() {
        crate::model::slugify(&profile.id)
    } else {
        slug
    };
    let base = if base.is_empty() {
        "profile".to_string()
    } else {
        base
    };
    format!("{base}.json")
}

pub fn profile_file_path(profile: &Profile) -> PathBuf {
    profiles_dir().join(profile_filename(profile))
}

pub fn load() -> Result<StoreFile> {
    load_from(&config_dir())
}

pub fn save(store: &StoreFile) -> Result<()> {
    save_to(store, &config_dir())
}

fn load_from(base_dir: &Path) -> Result<StoreFile> {
    let dir = base_dir.join("profiles");
    let legacy_path = base_dir.join("profiles.json");
    let settings_file = base_dir.join("settings.toml");

    let mut profiles = load_profile_dir(&dir)?;
    let mut store = if !profiles.is_empty() {
        StoreFile {
            schema: STORE_SCHEMA,
            profiles,
            settings: AppSettings::default(),
        }
    } else if legacy_path.is_file() {
        let bytes = std::fs::read(&legacy_path)
            .with_context(|| format!("lecture de {}", legacy_path.display()))?;
        let parsed: StoreFile = serde_json::from_slice(&bytes)
            .with_context(|| format!("profiles.json invalide ({})", legacy_path.display()))?;
        profiles = parsed.profiles.clone();
        if !profiles.is_empty() {
            let _ = save_profiles_to_dir(&profiles, &dir);
        }
        parsed
    } else {
        StoreFile::default()
    };

    if let Ok(settings_bytes) = std::fs::read(&settings_file) {
        if let Ok(settings) =
            toml::from_str::<AppSettings>(&String::from_utf8_lossy(&settings_bytes))
        {
            store.settings = settings;
        }
    }

    if store.schema == 0 {
        store.schema = STORE_SCHEMA;
    }
    Ok(store)
}

fn load_profile_dir(dir: &Path) -> Result<Vec<Profile>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("lecture de {}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    entries.sort();

    let mut profiles = Vec::new();
    for path in entries {
        let bytes =
            std::fs::read(&path).with_context(|| format!("lecture de {}", path.display()))?;
        if let Ok(profile) = serde_json::from_slice::<Profile>(&bytes) {
            profiles.push(profile);
        }
    }
    Ok(profiles)
}

fn save_to(store: &StoreFile, base_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(base_dir)
        .with_context(|| format!("création de {}", base_dir.display()))?;
    save_profiles_to_dir(&store.profiles, &base_dir.join("profiles"))?;
    let toml_text =
        toml::to_string_pretty(&store.settings).context("sérialisation des réglages")?;
    write_atomic(&base_dir.join("settings.toml"), toml_text.as_bytes())?;
    Ok(())
}

fn save_profiles_to_dir(profiles: &[Profile], dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("création de {}", dir.display()))?;

    let mut used = std::collections::HashSet::new();
    for profile in profiles {
        let mut name = profile_filename(profile);
        if !used.insert(name.clone()) {
            let stem = name.trim_end_matches(".json");
            let suffix = crate::model::slugify(&profile.id);
            name = format!("{stem}-{suffix}.json");
            used.insert(name.clone());
        }
        let json = serde_json::to_vec_pretty(profile)
            .with_context(|| format!("sérialisation du profil {}", profile.name))?;
        write_atomic(&dir.join(name), &json)?;
    }

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                    if !used.contains(fname) {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }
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
    fn default_store_starts_without_profile() {
        let store = StoreFile::default();
        assert!(store.profiles.is_empty());
        assert!(!default_profile().actions.is_empty());
    }

    #[test]
    fn empty_store_stays_empty_after_reload() {
        let tmp = tempfile::tempdir().unwrap();
        save_to(&StoreFile::default(), tmp.path()).unwrap();
        let loaded = load_from(tmp.path()).unwrap();
        assert!(loaded.profiles.is_empty());
    }

    #[test]
    fn settings_toml_roundtrip() {
        let settings = AppSettings::default();
        let text = toml::to_string(&settings).unwrap();
        let back: AppSettings = toml::from_str(&text).unwrap();
        assert_eq!(back.github_branch, "main");
        assert_eq!(back.compression_level, 12);
    }

    #[test]
    fn saves_and_loads_each_profile_separately() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = StoreFile {
            profiles: vec![default_profile()],
            ..StoreFile::default()
        };
        store.profiles.push(Profile::new("Serveur Linux"));

        save_to(&store, tmp.path()).unwrap();
        assert!(tmp
            .path()
            .join("profiles/mon-setup-dev-windows.json")
            .is_file());
        assert!(tmp.path().join("profiles/serveur-linux.json").is_file());
        assert!(tmp.path().join("settings.toml").is_file());

        // Removing a profile removes its individual JSON file on save.
        store.profiles.pop();
        save_to(&store, tmp.path()).unwrap();
        assert!(!tmp.path().join("profiles/serveur-linux.json").exists());

        let loaded = load_from(tmp.path()).unwrap();
        assert_eq!(loaded.profiles.len(), 1);
        assert_eq!(loaded.profiles[0].name, "Mon Setup Dev Windows");
    }

    #[test]
    fn migrates_legacy_profiles_json() {
        let tmp = tempfile::tempdir().unwrap();
        let legacy = StoreFile {
            profiles: vec![default_profile()],
            ..StoreFile::default()
        };
        std::fs::write(
            tmp.path().join("profiles.json"),
            serde_json::to_vec_pretty(&legacy).unwrap(),
        )
        .unwrap();

        let loaded = load_from(tmp.path()).unwrap();
        assert_eq!(loaded.profiles.len(), 1);
        assert!(tmp
            .path()
            .join("profiles/mon-setup-dev-windows.json")
            .is_file());
    }
}
