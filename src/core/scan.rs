//! Machine inspection for the "Scanner ce PC" flow.
//!
//! The scanner reads what is already installed on the running machine and
//! returns a checklist-friendly [`ScanReport`]. The UI lets the user keep only
//! the items they want, then [`build_actions`] converts the selection into real
//! profile actions. Local files (wallpapers, AppImages, installers, dotfiles)
//! use `ArtifactSource::Local`, so the existing offline export already copies
//! them into the `.bcrate` archive.

use crate::core::events::Bus;
use crate::core::util::{expand_home, run_capture, which};
use crate::model::{
    default_wallpaper_angle, default_wallpaper_color, default_wallpaper_fit,
    default_wallpaper_gradient_end, Action, ActionOptions, AppImageAction, AptAction,
    ArtifactSource, CommandAction, FileCopyAction, InstallerAction, InstallerFormat, NpmAction,
    Profile, ScriptAction, Shell, ThemeAction, WallpaperAction, WallpaperMode, WingetAction,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Report types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftwareSource {
    Cargo,
    Pip,
    Apt,
    Winget,
    Npm,
    Flatpak,
    Snap,
    AppImage,
    Deb,
    Rpm,
    Exe,
    Msi,
}

impl SoftwareSource {
    pub fn label(self) -> &'static str {
        match self {
            SoftwareSource::Cargo => "cargo",
            SoftwareSource::Pip => "pip",
            SoftwareSource::Apt => "apt",
            SoftwareSource::Winget => "winget",
            SoftwareSource::Npm => "npm",
            SoftwareSource::Flatpak => "flatpak",
            SoftwareSource::Snap => "snap",
            SoftwareSource::AppImage => "AppImage",
            SoftwareSource::Deb => ".deb",
            SoftwareSource::Rpm => ".rpm",
            SoftwareSource::Exe => ".exe",
            SoftwareSource::Msi => ".msi",
        }
    }

    fn is_local_file(self) -> bool {
        matches!(
            self,
            SoftwareSource::AppImage
                | SoftwareSource::Deb
                | SoftwareSource::Rpm
                | SoftwareSource::Exe
                | SoftwareSource::Msi
        )
    }

    /// Stable display order used by the scan checklist.
    pub fn order(self) -> u8 {
        match self {
            SoftwareSource::Cargo => 0,
            SoftwareSource::Pip => 1,
            SoftwareSource::Npm => 2,
            SoftwareSource::Apt => 3,
            SoftwareSource::Winget => 4,
            SoftwareSource::Flatpak => 5,
            SoftwareSource::Snap => 6,
            SoftwareSource::AppImage => 7,
            SoftwareSource::Deb => 8,
            SoftwareSource::Rpm => 9,
            SoftwareSource::Exe => 10,
            SoftwareSource::Msi => 11,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SoftwareItem {
    pub source: SoftwareSource,
    pub id: String,
    pub name: String,
    pub version: String,
    pub path: Option<PathBuf>,
    /// Snap only: the package needs `snap install --classic`.
    pub classic: bool,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct WallpaperItem {
    pub path: PathBuf,
    pub name: String,
    pub current: bool,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct ConfigItem {
    pub path: PathBuf,
    pub destination: String,
    pub label: String,
    pub selected: bool,
}

#[derive(Clone, Debug)]
pub struct ThemeItem {
    pub name: String,
    pub gtk_theme: String,
    pub icon_theme: String,
    pub cursor_theme: String,
    pub dark_mode: Option<bool>,
    pub selected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub software: Vec<SoftwareItem>,
    pub wallpapers: Vec<WallpaperItem>,
    pub configs: Vec<ConfigItem>,
    pub theme: Option<ThemeItem>,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanSection {
    Software,
    Wallpapers,
    Theme,
    Config,
}

impl ScanSection {
    pub const ALL: [ScanSection; 4] = [
        ScanSection::Software,
        ScanSection::Wallpapers,
        ScanSection::Theme,
        ScanSection::Config,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ScanSection::Software => "Logiciels",
            ScanSection::Wallpapers => "Fonds d'écran",
            ScanSection::Theme => "Thème",
            ScanSection::Config => "Config",
        }
    }
}

impl ScanReport {
    pub fn total_count(&self) -> usize {
        self.software.len()
            + self.wallpapers.len()
            + self.configs.len()
            + usize::from(self.theme.is_some())
    }

    pub fn selected_count(&self) -> usize {
        self.software.iter().filter(|item| item.selected).count()
            + self.wallpapers.iter().filter(|item| item.selected).count()
            + self.configs.iter().filter(|item| item.selected).count()
            + usize::from(self.theme.as_ref().is_some_and(|theme| theme.selected))
    }

    pub fn section_total(&self, section: ScanSection) -> usize {
        match section {
            ScanSection::Software => self.software.len(),
            ScanSection::Wallpapers => self.wallpapers.len(),
            ScanSection::Theme => usize::from(self.theme.is_some()),
            ScanSection::Config => self.configs.len(),
        }
    }

    pub fn section_selected(&self, section: ScanSection) -> usize {
        match section {
            ScanSection::Software => self.software.iter().filter(|item| item.selected).count(),
            ScanSection::Wallpapers => self.wallpapers.iter().filter(|item| item.selected).count(),
            ScanSection::Theme => usize::from(self.theme.as_ref().is_some_and(|t| t.selected)),
            ScanSection::Config => self.configs.iter().filter(|item| item.selected).count(),
        }
    }

    pub fn select_section(&mut self, section: ScanSection, selected: bool) {
        match section {
            ScanSection::Software => {
                for item in &mut self.software {
                    item.selected = selected;
                }
            }
            ScanSection::Wallpapers => {
                for item in &mut self.wallpapers {
                    item.selected = selected;
                }
            }
            ScanSection::Theme => {
                if let Some(theme) = &mut self.theme {
                    theme.selected = selected;
                }
            }
            ScanSection::Config => {
                for item in &mut self.configs {
                    item.selected = selected;
                }
            }
        }
    }

    /// First section that contains something, used to open the scan window on
    /// a useful tab instead of an empty one.
    pub fn first_section(&self) -> Option<ScanSection> {
        if !self.software.is_empty() {
            Some(ScanSection::Software)
        } else if !self.wallpapers.is_empty() {
            Some(ScanSection::Wallpapers)
        } else if self.theme.is_some() {
            Some(ScanSection::Theme)
        } else if !self.configs.is_empty() {
            Some(ScanSection::Config)
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Scan entry point
// ---------------------------------------------------------------------------

pub fn scan_system(bus: &Bus) -> ScanReport {
    let mut report = ScanReport::default();

    bus.progress("scan", "Lecture des logiciels installés…", 0, 4);
    scan_apt(&mut report);
    scan_winget(&mut report);
    scan_npm(&mut report);
    scan_cargo(&mut report);
    scan_pip(&mut report);
    scan_flatpak(&mut report);
    scan_snap(&mut report);
    scan_local_files(&mut report);
    reconcile_origins(&mut report);

    bus.progress("scan", "Lecture du fond d'écran…", 1, 4);
    scan_wallpapers(&mut report);

    bus.progress("scan", "Lecture du thème du bureau…", 2, 4);
    scan_theme(&mut report);

    bus.progress("scan", "Lecture des fichiers de configuration…", 3, 4);
    scan_configs(&mut report);

    report.software.sort_by(|a, b| {
        a.source
            .order()
            .cmp(&b.source.order())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    report.software.dedup_by(|a, b| {
        a.source == b.source && a.id.eq_ignore_ascii_case(&b.id) && a.version == b.version
    });
    report.wallpapers.sort_by(|a, b| {
        b.current
            .cmp(&a.current)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    report.configs.sort_by_key(|item| item.label.to_lowercase());

    if report.total_count() == 0 {
        report
            .notes
            .push("Aucun élément reconnu. Les outils système (apt, npm, flatpak, snap, winget) sont peut-être absents.".to_string());
    }
    bus.progress("scan", "Analyse terminée", 4, 4);
    report
}

fn scan_cargo(report: &mut ScanReport) {
    let Some(output) = capture("cargo", &["install", "--list"]) else {
        return;
    };
    let mut seen = HashSet::new();
    for line in output.lines() {
        // Crate entries start at column 0 and end with ':'; installed binaries
        // are indented below and are not separate packages.
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        let Some(entry) = line.trim_end().strip_suffix(':') else {
            continue;
        };
        let mut parts = entry.splitn(2, ' ');
        let name = parts.next().unwrap_or("").trim();
        if name.is_empty() || !seen.insert(name.to_ascii_lowercase()) {
            continue;
        }
        let rest = parts.next().unwrap_or("").trim();
        // `v1.2.3` or `v1.2.3 (https://github.com/owner/repo#hash)`.
        let (version, source) = match rest.find(" (") {
            Some(index) => (
                rest[..index].trim(),
                rest[index + 2..].trim_end_matches(')').trim(),
            ),
            None => (rest, ""),
        };
        let version = version.trim_start_matches('v').to_string();
        let id = if source.is_empty() {
            name.to_string()
        } else {
            format!("{name}|{source}")
        };
        report.software.push(SoftwareItem {
            source: SoftwareSource::Cargo,
            id,
            name: name.to_string(),
            version,
            path: None,
            classic: false,
            selected: true,
        });
    }
}

fn scan_pip(report: &mut ScanReport) {
    // `--user` keeps the result focused on packages installed by the user with
    // pip. Without it, every Python module shipped by apt would be listed and
    // restored through the wrong manager.
    let Some(output) = run_pip(&[
        "list",
        "--user",
        "--format=json",
        "--disable-pip-version-check",
    ]) else {
        return;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&output) else {
        return;
    };
    let Some(packages) = json.as_array() else {
        return;
    };
    let mut seen = HashSet::new();
    for package in packages {
        let name = package
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        if name.is_empty() || !seen.insert(name.to_ascii_lowercase()) {
            continue;
        }
        let version = package
            .get("version")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        report.software.push(SoftwareItem {
            source: SoftwareSource::Pip,
            id: name.to_string(),
            name: name.to_string(),
            version: version.to_string(),
            path: None,
            classic: false,
            selected: true,
        });
    }
}

/// Reconcile duplicate tools: an npm/cargo/pip install always wins over an apt
/// package that only carries an older copy of the same binary. This is what
/// keeps `npm install -g opencode` from being restored with `sudo apt`.
fn reconcile_origins(report: &mut ScanReport) {
    let mut owned: Vec<(String, SoftwareSource)> = Vec::new();

    let root = npm_global_root();
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Npm)
    {
        let package_json = item
            .path
            .clone()
            .map(|path| path.join("package.json"))
            .or_else(|| {
                root.as_ref()
                    .map(|root| root.join(item.id.trim()).join("package.json"))
            });
        if let Some(package_json) = package_json {
            if let Ok(text) = std::fs::read_to_string(&package_json) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                    match json.get("bin") {
                        Some(serde_json::Value::String(_)) => {
                            if let Some(last) = item.id.rsplit('/').next() {
                                owned.push((last.to_string(), SoftwareSource::Npm));
                            }
                        }
                        Some(serde_json::Value::Object(bins)) => {
                            for bin in bins.keys() {
                                owned.push((bin.clone(), SoftwareSource::Npm));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(last) = item.id.rsplit('/').next() {
            owned.push((last.to_string(), SoftwareSource::Npm));
        }
    }

    if let Some(output) = capture("cargo", &["install", "--list"]) {
        for line in output.lines() {
            if line.starts_with(' ') || line.starts_with('\t') {
                let bin = line.split_whitespace().next().unwrap_or("");
                if !bin.is_empty() {
                    owned.push((bin.to_string(), SoftwareSource::Cargo));
                }
            } else if let Some(entry) = line.trim_end().strip_suffix(':') {
                let name = entry.split_whitespace().next().unwrap_or("");
                if !name.is_empty() {
                    owned.push((name.to_string(), SoftwareSource::Cargo));
                }
            }
        }
    }

    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Pip)
    {
        owned.push((item.id.to_ascii_lowercase(), SoftwareSource::Pip));
    }

    if owned.is_empty() {
        return;
    }

    let apt_packages: HashSet<String> = report
        .software
        .iter()
        .filter(|item| item.source == SoftwareSource::Apt)
        .map(|item| item.id.to_ascii_lowercase())
        .collect();

    let mut shadowed: std::collections::HashMap<String, SoftwareSource> =
        std::collections::HashMap::new();
    for (binary, source) in &owned {
        let key = binary.to_ascii_lowercase();
        if apt_packages.contains(&key) {
            shadowed.entry(key).or_insert(*source);
        }
        // Ask dpkg which package owns the binary that is actually resolved in
        // PATH; if it is an apt package, the language manager still wins.
        if let Some(path) = which(binary) {
            if let Some(package) = dpkg_owner(&path) {
                let package = package.to_ascii_lowercase();
                if apt_packages.contains(&package) {
                    shadowed.entry(package).or_insert(*source);
                }
            }
        }
    }

    let mut notes = Vec::new();
    for item in &mut report.software {
        if item.source != SoftwareSource::Apt || !item.selected {
            continue;
        }
        if let Some(origin) = shadowed.get(&item.id.to_ascii_lowercase()) {
            item.selected = false;
            if notes.len() < 12 {
                notes.push(format!(
                    "apt: « {} » désélectionné, installé via {} (méthode d'origine prioritaire).",
                    item.id,
                    origin.label()
                ));
            }
        }
    }
    if shadowed.len() > notes.len() {
        notes.push(format!(
            "{} autre(s) paquet(s) apt ignoré(s) au profit de npm/cargo/pip.",
            shadowed.len() - notes.len()
        ));
    }
    report.notes.extend(notes);
}

// ---------------------------------------------------------------------------
// Software
// ---------------------------------------------------------------------------

fn scan_apt(report: &mut ScanReport) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let Some(manual) = capture("apt-mark", &["showmanual"]) else {
        return;
    };

    // One cheap dpkg-query call gives us versions for every installed package.
    let mut versions = std::collections::HashMap::new();
    if let Some(output) = capture(
        "dpkg-query",
        &["-W", "-f=${Package}\t${Version}\t${db:Status-Abbrev}\n"],
    ) {
        for line in output.lines() {
            let mut parts = line.split('\t');
            let name = parts.next().unwrap_or("").trim();
            let version = parts.next().unwrap_or("").trim();
            let status = parts.next().unwrap_or("").trim();
            if !name.is_empty() && status.starts_with("ii") {
                versions.insert(name.to_string(), version.to_string());
            }
        }
    }

    let mut seen = HashSet::new();
    for line in manual.lines() {
        let name = line.trim();
        if name.is_empty() || !seen.insert(name.to_ascii_lowercase()) {
            continue;
        }
        report.software.push(SoftwareItem {
            source: SoftwareSource::Apt,
            id: name.to_string(),
            name: name.to_string(),
            version: versions.get(name).cloned().unwrap_or_default(),
            path: None,
            classic: false,
            selected: !is_system_package(name),
        });
    }
}

fn scan_winget(report: &mut ScanReport) {
    if which("winget").is_none() {
        return;
    }
    let temp = std::env::temp_dir().join(format!(
        "bootcrate-winget-{}.json",
        crate::model::now_millis()
    ));
    let temp_arg = temp.to_string_lossy().to_string();
    let output = std::process::Command::new("winget")
        .args([
            "export",
            "-o",
            &temp_arg,
            "--accept-source-agreements",
            "--disable-interactivity",
        ])
        .output();
    let ok = output.map(|out| out.status.success()).unwrap_or(false);
    let text = if ok {
        std::fs::read_to_string(&temp).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(&temp);

    let Some(text) = text else {
        report
            .notes
            .push("winget: l'export automatique des paquets n'a pas abouti.".to_string());
        return;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    let Some(packages) = json.get("Packages").and_then(|value| value.as_array()) else {
        return;
    };
    let mut seen = HashSet::new();
    for package in packages {
        let id = package
            .get("PackageIdentifier")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        if id.is_empty() || !seen.insert(id.to_ascii_lowercase()) {
            continue;
        }
        let version = package
            .get("Version")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        report.software.push(SoftwareItem {
            source: SoftwareSource::Winget,
            id: id.to_string(),
            name: id.to_string(),
            version: version.to_string(),
            path: None,
            classic: false,
            selected: true,
        });
    }
}

fn scan_npm(report: &mut ScanReport) {
    let mut seen = HashSet::new();
    let current_root = npm_global_root();

    if let Some(npm) = which("npm") {
        let mut command = if cfg!(windows) {
            // npm is a .cmd shim on Windows and CreateProcess cannot launch it directly.
            let mut command = std::process::Command::new("cmd");
            command.args(["/C", "npm"]);
            command
        } else {
            std::process::Command::new(npm)
        };
        command.args(["ls", "-g", "--depth=0", "--json"]);
        if let Ok(output) = command.output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(dependencies) =
                    json.get("dependencies").and_then(|value| value.as_object())
                {
                    for (name, value) in dependencies {
                        let version = value
                            .get("version")
                            .and_then(|version| version.as_str())
                            .unwrap_or("");
                        seen.insert(name.to_ascii_lowercase());
                        report.software.push(SoftwareItem {
                            source: SoftwareSource::Npm,
                            id: name.clone(),
                            name: name.clone(),
                            version: version.to_string(),
                            path: current_root.as_ref().map(|root| root.join(name)),
                            classic: false,
                            selected: true,
                        });
                    }
                }
            }
        }
    }

    // The current Node prefix misses packages installed under another nvm
    // version, `~/.npm-global` or a system-wide node_modules. Inspect the usual
    // roots directly so those tools keep their original install method.
    let mut roots: Vec<PathBuf> = current_root.into_iter().collect();
    for root in npm_extra_roots() {
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    for root in roots {
        for package_dir in npm_package_dirs(&root) {
            let package_json = package_dir.join("package.json");
            let Ok(text) = std::fs::read_to_string(&package_json) else {
                continue;
            };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let name = json
                .get("name")
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    package_dir
                        .file_name()
                        .and_then(|name| name.to_str())
                        .map(str::to_string)
                });
            let Some(name) = name else {
                continue;
            };
            if !seen.insert(name.to_ascii_lowercase()) {
                continue;
            }
            let version = json
                .get("version")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string();
            report.software.push(SoftwareItem {
                source: SoftwareSource::Npm,
                id: name.clone(),
                name,
                version,
                path: Some(package_dir),
                classic: false,
                selected: true,
            });
        }
    }
}

fn scan_flatpak(report: &mut ScanReport) {
    let Some(output) = capture(
        "flatpak",
        &["list", "--app", "--columns=application,name,version"],
    ) else {
        return;
    };
    let mut seen = HashSet::new();
    for line in output.lines() {
        let mut parts = line.split('\t');
        let id = parts.next().unwrap_or("").trim();
        let label = parts.next().unwrap_or("").trim();
        let version = parts.next().unwrap_or("").trim();
        if id.is_empty() || !seen.insert(id.to_ascii_lowercase()) {
            continue;
        }
        report.software.push(SoftwareItem {
            source: SoftwareSource::Flatpak,
            id: id.to_string(),
            name: if label.is_empty() {
                id.to_string()
            } else {
                label.to_string()
            },
            version: version.to_string(),
            path: None,
            classic: false,
            selected: true,
        });
    }
}

fn scan_snap(report: &mut ScanReport) {
    let Some(output) = capture("snap", &["list"]) else {
        return;
    };
    let mut seen = HashSet::new();
    for line in output.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let name = parts.first().copied().unwrap_or("").trim();
        let version = parts.get(1).copied().unwrap_or("").trim();
        // Columns: Name Version Rev Tracking Publisher Notes.
        let notes = parts.get(5..).unwrap_or(&[]).join(" ").to_ascii_lowercase();
        if name.is_empty()
            || notes.contains("disabled")
            || is_base_snap(name)
            || !seen.insert(name.to_ascii_lowercase())
        {
            continue;
        }
        report.software.push(SoftwareItem {
            source: SoftwareSource::Snap,
            id: name.to_string(),
            name: name.to_string(),
            version: version.to_string(),
            path: None,
            classic: notes.contains("classic"),
            selected: true,
        });
    }
}

fn scan_local_files(report: &mut ScanReport) {
    let mut files = Vec::new();
    for raw in [
        "~/Applications",
        "~/.local/bin",
        "~/Downloads",
        "~/Téléchargements",
        "~/Desktop",
        "~/Bureau",
    ] {
        let dir = expand_home(raw);
        if dir.is_dir() {
            walk_files(&dir, 2, 140, &mut files);
        }
    }
    files.sort();
    files.dedup();

    let mut seen = HashSet::new();
    for path in files {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let source = match extension.as_str() {
            "appimage" if cfg!(target_os = "linux") => SoftwareSource::AppImage,
            "deb" if cfg!(target_os = "linux") => SoftwareSource::Deb,
            "rpm" if cfg!(target_os = "linux") => SoftwareSource::Rpm,
            "exe" if cfg!(windows) => SoftwareSource::Exe,
            "msi" if cfg!(windows) => SoftwareSource::Msi,
            _ => continue,
        };
        if !seen.insert(path_key(&path.to_string_lossy())) {
            continue;
        }
        report.software.push(SoftwareItem {
            source,
            id: path.to_string_lossy().to_string(),
            name: name.to_string(),
            version: String::new(),
            path: Some(path),
            classic: false,
            // AppImages are ready-to-run applications; installers found in a
            // download folder are opt-in to avoid bundling unrelated files.
            selected: source == SoftwareSource::AppImage,
        });
    }
}

fn is_system_package(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("lib")
        || name.starts_with("linux-")
        || name.starts_with("nvidia-")
        || name.starts_with("xserver-")
        || name.starts_with("x11-")
        || name.starts_with("mesa-")
        || name.starts_with("firmware")
        || name.ends_with("-firmware")
        || name.ends_with("-dkms")
        || matches!(
            name.as_str(),
            "ubuntu-desktop"
                | "ubuntu-desktop-minimal"
                | "ubuntu-minimal"
                | "ubuntu-standard"
                | "snapd"
                | "apt"
                | "apt-utils"
                | "dpkg"
                | "systemd"
                | "dash"
                | "diffutils"
                | "findutils"
                | "grep"
                | "gzip"
                | "hostname"
                | "init"
                | "isolinux"
                | "ncurses-base"
                | "ncurses-bin"
                | "shim-signed"
                | "uidmap"
                | "wpasupplicant"
                | "xauth"
                | "xorriso"
                | "python3"
                | "grub-pc"
                | "grub-efi-amd64"
                | "grub-efi-amd64-signed"
        )
        || name.starts_with("syslinux")
        || name.starts_with("language-pack-")
}

fn is_base_snap(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "snapd"
        || name == "bare"
        || name == "gtk-common-themes"
        || name == "prompting-client"
        || name == "snapd-desktop-integration"
        || name.starts_with("core")
        || name.starts_with("gnome-")
        || name.starts_with("kde-frameworks")
        || name.starts_with("mesa-")
        || name.starts_with("wine-platform-")
        || name.starts_with("firmware-updater")
        || name.starts_with("desktop-security-center")
        || name.ends_with("-core24")
        || name.ends_with("-core22")
        || name.ends_with("-core20")
        || name.ends_with("-core18")
}

// ---------------------------------------------------------------------------
// Wallpapers
// ---------------------------------------------------------------------------

fn scan_wallpapers(report: &mut ScanReport) {
    let mut seen = HashSet::new();
    if let Some(current) = current_wallpaper() {
        if current.is_file() {
            let key = path_key(&current.to_string_lossy());
            seen.insert(key);
            report.wallpapers.push(WallpaperItem {
                name: file_label(&current),
                path: current,
                current: true,
                selected: true,
            });
        }
    }

    let mut files = Vec::new();
    // Dedicated wallpaper folders are scanned recursively.
    for raw in [
        "~/Images/Wallpapers",
        "~/Pictures/Wallpapers",
        "~/Wallpapers",
        "~/Fonds d'écran",
        "~/.local/share/backgrounds",
        "/usr/share/backgrounds",
        "/usr/share/wallpapers",
    ] {
        let dir = expand_home(raw);
        if dir.is_dir() {
            walk_files(&dir, 2, 160, &mut files);
        }
    }
    // Common image folders only at their root: screenshots and albums live in
    // sub-folders and are not wallpapers.
    for raw in ["~/Images", "~/Pictures"] {
        let dir = expand_home(raw);
        if dir.is_dir() {
            walk_files(&dir, 1, 80, &mut files);
        }
    }
    files.sort();
    files.dedup();
    for path in files {
        if !is_image(&path) {
            continue;
        }
        let key = path_key(&path.to_string_lossy());
        if !seen.insert(key) {
            continue;
        }
        report.wallpapers.push(WallpaperItem {
            name: file_label(&path),
            path,
            current: false,
            selected: false,
        });
        if report.wallpapers.len() >= 90 {
            break;
        }
    }
}

fn current_wallpaper() -> Option<PathBuf> {
    for key in ["picture-uri", "picture-uri-dark"] {
        if let Some(value) = capture("gsettings", &["get", "org.gnome.desktop.background", key]) {
            if let Some(path) = uri_to_path(&value) {
                return Some(path);
            }
        }
    }

    // KDE stores the wallpaper in the plasma applets configuration.
    if let Ok(text) = std::fs::read_to_string(expand_home(
        "~/.config/plasma-org.kde.plasma.desktop-appletsrc",
    )) {
        for line in text.lines() {
            if let Some(value) = line.trim().strip_prefix("Image=") {
                if let Some(path) = uri_to_path(value) {
                    return Some(path);
                }
            }
        }
    }

    // XFCE exposes the current image through its channel XML.
    if let Ok(text) = std::fs::read_to_string(expand_home(
        "~/.config/xfce4/xfconf/xfce-perchannel-xml/xfce4-desktop.xml",
    )) {
        for line in text.lines() {
            if line.contains("name=\"last-image\"") {
                if let Some(value) = xml_attribute(line, "value") {
                    if !value.trim().is_empty() {
                        return Some(PathBuf::from(value));
                    }
                }
            }
        }
    }
    None
}

fn uri_to_path(value: &str) -> Option<PathBuf> {
    let value = value.trim().trim_matches('\'').trim_matches('"').trim();
    if value.is_empty() || value == "none" {
        return None;
    }
    if value.starts_with("file://") {
        if let Ok(url) = reqwest::Url::parse(value) {
            if let Ok(path) = url.to_file_path() {
                return Some(path);
            }
        }
        return Some(PathBuf::from(percent_decode(
            value.trim_start_matches("file://"),
        )));
    }
    if value.starts_with('/') {
        return Some(PathBuf::from(value));
    }
    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
            {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn xml_attribute(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn scan_theme(report: &mut ScanReport) {
    let gtk_theme = gsettings_get("org.gnome.desktop.interface", "gtk-theme").unwrap_or_default();
    let icon_theme = gsettings_get("org.gnome.desktop.interface", "icon-theme").unwrap_or_default();
    let cursor_theme =
        gsettings_get("org.gnome.desktop.interface", "cursor-theme").unwrap_or_default();
    let dark_mode = gsettings_get("org.gnome.desktop.interface", "color-scheme")
        .map(|value| value.contains("dark"));

    let kde_scheme = if gtk_theme.is_empty() {
        kde_color_scheme()
    } else {
        None
    };

    if gtk_theme.is_empty()
        && icon_theme.is_empty()
        && cursor_theme.is_empty()
        && dark_mode.is_none()
        && kde_scheme.is_none()
    {
        return;
    }

    let name = if !gtk_theme.is_empty() {
        gtk_theme.clone()
    } else if let Some(scheme) = &kde_scheme {
        scheme.clone()
    } else {
        "Thème détecté".to_string()
    };

    report.theme = Some(ThemeItem {
        name,
        gtk_theme,
        icon_theme,
        cursor_theme,
        dark_mode,
        selected: true,
    });
}

fn gsettings_get(schema: &str, key: &str) -> Option<String> {
    let output = capture("gsettings", &["get", schema, key])?;
    let value = output.trim().trim_matches('\'').trim().to_string();
    if value.is_empty() || value == "none" || value == "default" || value == "''" {
        None
    } else {
        Some(value)
    }
}

fn kde_color_scheme() -> Option<String> {
    for tool in ["kreadconfig6", "kreadconfig5"] {
        if let Some(output) = capture(
            tool,
            &[
                "--file",
                "kdeglobals",
                "--group",
                "General",
                "--key",
                "ColorScheme",
            ],
        ) {
            let value = output.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Configuration files
// ---------------------------------------------------------------------------

/// Curated list: common developer dotfiles, without secrets such as SSH keys.
fn config_candidates() -> &'static [&'static str] {
    &[
        "~/.bashrc",
        "~/.bash_profile",
        "~/.profile",
        "~/.zshrc",
        "~/.zshenv",
        "~/.gitconfig",
        "~/.vimrc",
        "~/.tmux.conf",
        "~/.config/fish/config.fish",
        "~/.config/starship.toml",
        "~/.config/nvim/init.lua",
        "~/.config/nvim/init.vim",
        "~/.config/kitty/kitty.conf",
        "~/.config/alacritty/alacritty.toml",
        "~/.config/alacritty/alacritty.yml",
        "~/.config/wezterm/wezterm.lua",
        "~/.config/Code/User/settings.json",
        "~/.config/Code/User/keybindings.json",
        "~/.config/gtk-3.0/gtk.css",
        "~/.config/gtk-4.0/gtk.css",
        "~/.config/wofi/config",
        "~/.config/waybar/config",
        "~/.config/waybar/style.css",
        "~/.config/polybar/config.ini",
        "~/.config/i3/config",
        "~/.config/sway/config",
        "~/.config/hypr/hyprland.conf",
    ]
}

fn scan_configs(report: &mut ScanReport) {
    let mut seen = HashSet::new();
    for raw in config_candidates() {
        let path = expand_home(raw);
        if !path.is_file() {
            continue;
        }
        if !seen.insert(path_key(&path.to_string_lossy())) {
            continue;
        }
        report.configs.push(ConfigItem {
            destination: tilde_path(&path),
            label: raw.to_string(),
            path,
            selected: false,
        });
    }
}

// ---------------------------------------------------------------------------
// Selection → profile actions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct ScanApply {
    pub actions: Vec<Action>,
    pub skipped: usize,
}

pub fn build_actions(report: &ScanReport, profile: &Profile) -> ScanApply {
    let mut apply = ScanApply::default();

    let mut apt_existing = HashSet::new();
    let mut npm_existing = HashSet::new();
    let mut winget_existing = HashSet::new();
    let mut path_existing = HashSet::new();
    let mut command_existing = HashSet::new();
    let mut has_theme = false;
    let mut existing_flatpak = HashSet::new();
    let mut existing_snap = HashSet::new();

    for action in &profile.actions {
        match action {
            Action::Apt(action) => {
                for package in &action.packages {
                    apt_existing.insert(package.trim().to_ascii_lowercase());
                }
            }
            Action::Npm(action) => {
                for package in &action.packages {
                    npm_existing.insert(package.trim().to_ascii_lowercase());
                }
            }
            Action::Winget(action) => {
                winget_existing.insert(action.package.trim().to_ascii_lowercase());
            }
            Action::Command(action) => {
                command_existing.insert(command_key(&action.program, &action.args));
            }
            Action::Theme(_) => has_theme = true,
            Action::Script(action) => {
                existing_flatpak.extend(installed_tokens(&action.inline, "flatpak install"));
                existing_snap.extend(installed_tokens(&action.inline, "snap install"));
            }
            _ => {}
        }
        if let Some(ArtifactSource::Local { path }) = action.source() {
            if !path.trim().is_empty() {
                path_existing.insert(path_key(path));
            }
        }
    }

    // APT: one action for the whole selection.
    let mut apt_new = Vec::new();
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Apt)
    {
        let package = item.id.trim().to_string();
        let key = package.to_ascii_lowercase();
        if package.is_empty() {
            continue;
        }
        if apt_existing.contains(&key) || apt_new.iter().any(|value: &String| value == &package) {
            apply.skipped += 1;
        } else {
            apt_new.push(package);
        }
    }
    if !apt_new.is_empty() {
        apply.actions.push(Action::Apt(AptAction {
            options: ActionOptions {
                elevated: true,
                note: "Détecté par le scan".to_string(),
                ..ActionOptions::default()
            },
            packages: apt_new,
            update_index: true,
            extra_args: Vec::new(),
        }));
    }

    // NPM: one action for the whole selection.
    let mut npm_new = Vec::new();
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Npm)
    {
        let package = item.id.trim().to_string();
        let key = package.to_ascii_lowercase();
        if package.is_empty() {
            continue;
        }
        if npm_existing.contains(&key) || npm_new.iter().any(|value: &String| value == &package) {
            apply.skipped += 1;
        } else {
            npm_new.push(package);
        }
    }
    if !npm_new.is_empty() {
        apply.actions.push(Action::Npm(NpmAction {
            options: ActionOptions {
                note: "Détecté par le scan".to_string(),
                ..ActionOptions::default()
            },
            packages: npm_new,
            global: true,
            extra_args: Vec::new(),
        }));
    }

    // Cargo and pip keep their original language-manager install method. They
    // are emitted as Command actions so the exact `cargo install` / `pip
    // install` invocation is visible and replayable.
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Cargo)
    {
        let (name, source) = match item.id.split_once('|') {
            Some((name, source)) => (name.trim(), Some(source.trim())),
            None => (item.id.trim(), None),
        };
        if name.is_empty() {
            continue;
        }
        let mut args = vec!["install".to_string()];
        if let Some(source) = source.filter(|source| {
            source.starts_with("http://")
                || source.starts_with("https://")
                || source.starts_with("git@")
        }) {
            args.push("--git".to_string());
            args.push(source.to_string());
            args.push(name.to_string());
        } else {
            args.push(name.to_string());
            if !item.version.trim().is_empty() {
                args.push("--version".to_string());
                args.push(item.version.trim().to_string());
            }
        }
        let key = command_key("cargo", &args);
        if !command_existing.insert(key) {
            apply.skipped += 1;
            continue;
        }
        apply.actions.push(Action::Command(CommandAction {
            options: ActionOptions {
                note: format!("Installé via cargo: {}", item.name),
                ..ActionOptions::default()
            },
            program: "cargo".to_string(),
            args,
            cwd: String::new(),
        }));
    }

    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Pip)
    {
        let name = item.id.trim();
        if name.is_empty() {
            continue;
        }
        let package = if item.version.trim().is_empty() {
            name.to_string()
        } else {
            format!("{name}=={}", item.version.trim())
        };
        let (program, mut args) = pip_install_command();
        args.push("--user".to_string());
        args.push(package);
        let key = command_key(&program, &args);
        if !command_existing.insert(key) {
            apply.skipped += 1;
            continue;
        }
        apply.actions.push(Action::Command(CommandAction {
            options: ActionOptions {
                note: format!("Installé via pip: {}", item.name),
                ..ActionOptions::default()
            },
            program,
            args,
            cwd: String::new(),
        }));
    }

    // WinGet: one action per package, because the model stores a single id.
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Winget)
    {
        let package = item.id.trim().to_string();
        let key = package.to_ascii_lowercase();
        if package.is_empty() {
            continue;
        }
        if winget_existing.contains(&key) {
            apply.skipped += 1;
            continue;
        }
        winget_existing.insert(key);
        apply.actions.push(Action::Winget(WingetAction {
            options: ActionOptions {
                note: "Détecté par le scan".to_string(),
                ..ActionOptions::default()
            },
            package,
            source: "winget".to_string(),
            extra_args: Vec::new(),
        }));
    }

    // Flatpak and Snap are emitted as small install scripts. Packages already
    // mentioned by an existing script are not duplicated.
    let mut flatpak: Vec<String> = Vec::new();
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Flatpak)
    {
        let id = item.id.trim();
        if id.is_empty() {
            continue;
        }
        let key = id.to_ascii_lowercase();
        if existing_flatpak.contains(&key)
            || flatpak.iter().any(|value| value.eq_ignore_ascii_case(id))
        {
            apply.skipped += 1;
        } else {
            flatpak.push(id.to_string());
        }
    }
    if !flatpak.is_empty() {
        apply.actions.push(Action::Script(ScriptAction {
            options: ActionOptions {
                note: "Applications Flatpak détectées".to_string(),
                ..ActionOptions::default()
            },
            shell: Shell::Bash,
            inline: format!(
                "#!/usr/bin/env bash\nset -euo pipefail\nflatpak install -y --noninteractive {}\n",
                flatpak.join(" ")
            ),
            source: ArtifactSource::None,
            args: Vec::new(),
        }));
    }

    let mut snap: Vec<String> = Vec::new();
    let mut snap_classic: Vec<String> = Vec::new();
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source == SoftwareSource::Snap)
    {
        let id = item.id.trim();
        if id.is_empty() {
            continue;
        }
        let key = id.to_ascii_lowercase();
        if existing_snap.contains(&key)
            || snap.iter().any(|value| value.eq_ignore_ascii_case(id))
            || snap_classic
                .iter()
                .any(|value| value.eq_ignore_ascii_case(id))
        {
            apply.skipped += 1;
        } else if item.classic {
            snap_classic.push(id.to_string());
        } else {
            snap.push(id.to_string());
        }
    }
    if !snap.is_empty() || !snap_classic.is_empty() {
        let mut inline = String::from("#!/usr/bin/env bash\nset -euo pipefail\n");
        if !snap.is_empty() {
            inline.push_str(&format!("snap install {}\n", snap.join(" ")));
        }
        for id in &snap_classic {
            inline.push_str(&format!("snap install --classic {id}\n"));
        }
        apply.actions.push(Action::Script(ScriptAction {
            options: ActionOptions {
                elevated: true,
                note: "Applications Snap détectées".to_string(),
                ..ActionOptions::default()
            },
            shell: Shell::Bash,
            inline,
            source: ArtifactSource::None,
            args: Vec::new(),
        }));
    }

    // Local files: AppImages and installers are copied by the offline export.
    for item in report
        .software
        .iter()
        .filter(|item| item.selected && item.source.is_local_file())
    {
        let Some(path) = &item.path else {
            continue;
        };
        let key = path_key(&path.to_string_lossy());
        if !path_existing.insert(key) {
            apply.skipped += 1;
            continue;
        }
        let local = ArtifactSource::Local {
            path: tilde_path(path),
        };
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("application")
            .to_string();
        let options = ActionOptions {
            note: "Détecté par le scan".to_string(),
            ..ActionOptions::default()
        };
        let action = match item.source {
            SoftwareSource::AppImage => Action::AppImage(AppImageAction {
                options,
                source: local,
                install_dir: if cfg!(windows) {
                    "~/Applications".to_string()
                } else {
                    "~/.local/bin".to_string()
                },
                create_desktop_entry: true,
                desktop_name: stem,
                icon_path: String::new(),
            }),
            SoftwareSource::Deb => installer_action(local, InstallerFormat::Deb, options),
            SoftwareSource::Rpm => installer_action(local, InstallerFormat::Rpm, options),
            SoftwareSource::Exe => installer_action(local, InstallerFormat::Exe, options),
            SoftwareSource::Msi => installer_action(local, InstallerFormat::Msi, options),
            _ => continue,
        };
        apply.actions.push(action);
    }

    // Wallpapers.
    for item in report.wallpapers.iter().filter(|item| item.selected) {
        let key = path_key(&item.path.to_string_lossy());
        if !path_existing.insert(key) {
            apply.skipped += 1;
            continue;
        }
        apply.actions.push(Action::Wallpaper(WallpaperAction {
            options: ActionOptions {
                note: "Fond d'écran détecté".to_string(),
                ..ActionOptions::default()
            },
            source: ArtifactSource::Local {
                path: tilde_path(&item.path),
            },
            fit: default_wallpaper_fit(),
            mode: WallpaperMode::Image,
            color: default_wallpaper_color(),
            gradient_start: default_wallpaper_color(),
            gradient_end: default_wallpaper_gradient_end(),
            gradient_angle: default_wallpaper_angle(),
        }));
    }

    // Desktop theme.
    if let Some(theme) = report.theme.as_ref().filter(|theme| theme.selected) {
        if has_theme {
            apply.skipped += 1;
        } else {
            apply.actions.push(Action::Theme(ThemeAction {
                options: ActionOptions {
                    note: "Thème détecté".to_string(),
                    ..ActionOptions::default()
                },
                name: theme.name.clone(),
                gtk_theme: theme.gtk_theme.clone(),
                icon_theme: theme.icon_theme.clone(),
                cursor_theme: theme.cursor_theme.clone(),
                dark_mode: theme.dark_mode,
                show_extensions: true,
                show_hidden: false,
                auto_hide_taskbar: false,
                developer_mode: false,
            }));
        }
    }

    // Dotfiles.
    for item in report.configs.iter().filter(|item| item.selected) {
        let key = path_key(&item.path.to_string_lossy());
        if !path_existing.insert(key) {
            apply.skipped += 1;
            continue;
        }
        apply.actions.push(Action::FileCopy(FileCopyAction {
            options: ActionOptions {
                note: "Configuration détectée".to_string(),
                ..ActionOptions::default()
            },
            source: ArtifactSource::Local {
                path: tilde_path(&item.path),
            },
            destination: item.destination.clone(),
            overwrite: true,
            make_executable: false,
        }));
    }

    apply
}

fn installer_action(
    source: ArtifactSource,
    format: InstallerFormat,
    options: ActionOptions,
) -> Action {
    Action::Installer(InstallerAction {
        options,
        format,
        source,
        silent_args: Vec::new(),
    })
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn capture(program: &str, args: &[&str]) -> Option<String> {
    which(program)?;
    run_capture(program, args)
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).to_string())
        .filter(|output| !output.trim().is_empty())
}

fn command_key(program: &str, args: &[String]) -> String {
    format!(
        "{}|{}",
        program.trim().to_ascii_lowercase(),
        args.join(" ").to_ascii_lowercase()
    )
}

/// Package tokens already installed by a generated Flatpak/Snap script.
fn installed_tokens(script: &str, prefix: &str) -> HashSet<String> {
    let mut tokens = HashSet::new();
    for line in script.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(prefix) {
            for token in rest.split_whitespace() {
                if !token.starts_with('-') {
                    tokens.insert(token.trim().to_ascii_lowercase());
                }
            }
        }
    }
    tokens
}

fn pip_install_command() -> (String, Vec<String>) {
    let install = || vec!["install".to_string()];
    if which("pip").is_some() {
        ("pip".to_string(), install())
    } else if which("pip3").is_some() {
        ("pip3".to_string(), install())
    } else if which("python3").is_some() {
        (
            "python3".to_string(),
            vec!["-m".to_string(), "pip".to_string(), "install".to_string()],
        )
    } else {
        (
            "python".to_string(),
            vec!["-m".to_string(), "pip".to_string(), "install".to_string()],
        )
    }
}

fn npm_global_root() -> Option<PathBuf> {
    let npm = which("npm")?;
    let output = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/C", "npm", "root", "-g"])
            .output()
            .ok()?
    } else {
        std::process::Command::new(npm)
            .args(["root", "-g"])
            .output()
            .ok()?
    };
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if root.is_empty() {
        None
    } else {
        Some(PathBuf::from(root))
    }
}

fn npm_extra_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let home_root = expand_home("~/.npm-global/lib/node_modules");
    if home_root.is_dir() {
        roots.push(home_root);
    }
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let root = PathBuf::from(appdata).join("npm").join("node_modules");
            if root.is_dir() {
                roots.push(root);
            }
        }
    } else {
        for root in ["/usr/local/lib/node_modules", "/usr/lib/node_modules"] {
            let root = PathBuf::from(root);
            if root.is_dir() {
                roots.push(root);
            }
        }
    }
    roots
}

fn npm_package_dirs(root: &Path) -> Vec<PathBuf> {
    let mut packages = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return packages;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if name.starts_with('@') {
            if let Ok(scoped) = std::fs::read_dir(&path) {
                for sub in scoped.flatten() {
                    if sub.path().is_dir() {
                        packages.push(sub.path());
                    }
                }
            }
        } else {
            packages.push(path);
        }
    }
    packages
}

fn run_pip(args: &[&str]) -> Option<String> {
    let candidates: [(&str, &[&str]); 4] = [
        ("pip", &[]),
        ("pip3", &[]),
        ("python3", &["-m", "pip"]),
        ("python", &["-m", "pip"]),
    ];
    for (program, prefix) in candidates {
        if which(program).is_none() {
            continue;
        }
        let mut all: Vec<&str> = prefix.to_vec();
        all.extend_from_slice(args);
        if let Ok(output) = run_capture(program, &all) {
            if output.status.success() {
                return Some(String::from_utf8_lossy(&output.stdout).to_string());
            }
        }
    }
    None
}

fn dpkg_owner(path: &Path) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let path = path.to_string_lossy();
    let output = capture("dpkg", &["-S", path.as_ref()])?;
    for line in output.lines() {
        if let Some((packages, _)) = line.split_once(": ") {
            if let Some(package) = packages.split(',').next() {
                let package = package.trim();
                if !package.is_empty() {
                    return Some(package.to_string());
                }
            }
        }
    }
    None
}

fn walk_files(root: &Path, depth: usize, limit: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 || out.len() >= limit {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= limit {
            return;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            walk_files(&path, depth - 1, limit, out);
        } else if file_type.is_file() {
            out.push(path);
        }
    }
}

fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp"
    )
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Fond d'écran")
        .to_string()
}

fn tilde_path(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            let rest = rest.to_string_lossy();
            if rest.is_empty() {
                return "~".to_string();
            }
            return format!("~/{}", rest.trim_start_matches('/'));
        }
    }
    path.to_string_lossy().to_string()
}

fn path_key(path: &str) -> String {
    let path = expand_home(path);
    path.canonicalize()
        .unwrap_or(path)
        .to_string_lossy()
        .to_string()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn software(source: SoftwareSource, id: &str, selected: bool) -> SoftwareItem {
        SoftwareItem {
            source,
            id: id.to_string(),
            name: id.to_string(),
            version: String::new(),
            path: None,
            classic: false,
            selected,
        }
    }

    fn report() -> ScanReport {
        ScanReport {
            software: vec![
                software(SoftwareSource::Apt, "git", true),
                software(SoftwareSource::Npm, "pnpm", true),
                software(SoftwareSource::Flatpak, "org.mozilla.firefox", true),
            ],
            wallpapers: vec![WallpaperItem {
                path: PathBuf::from("/tmp/fond.png"),
                name: "fond.png".to_string(),
                current: true,
                selected: true,
            }],
            configs: vec![ConfigItem {
                path: PathBuf::from("/tmp/bashrc"),
                destination: "~/.bashrc".to_string(),
                label: "~/.bashrc".to_string(),
                selected: true,
            }],
            theme: Some(ThemeItem {
                name: "Adwaita-dark".to_string(),
                gtk_theme: "Adwaita-dark".to_string(),
                icon_theme: "Papirus".to_string(),
                cursor_theme: "Bibata".to_string(),
                dark_mode: Some(true),
                selected: true,
            }),
            notes: Vec::new(),
        }
    }

    #[test]
    fn builds_actions_for_each_category() {
        let apply = build_actions(&report(), &Profile::new("Test"));
        assert_eq!(apply.actions.len(), 6);
        assert_eq!(apply.skipped, 0);
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::Apt(_))));
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::Npm(_))));
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::Script(_))));
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::Wallpaper(_))));
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::FileCopy(_))));
        assert!(apply
            .actions
            .iter()
            .any(|action| matches!(action, Action::Theme(_))));
    }

    #[test]
    fn skips_items_already_in_the_profile() {
        let mut profile = Profile::new("Test");
        profile.actions.push(Action::Apt(AptAction {
            options: ActionOptions::default(),
            packages: vec!["git".to_string()],
            update_index: true,
            extra_args: Vec::new(),
        }));
        profile.actions.push(Action::Npm(NpmAction {
            options: ActionOptions::default(),
            packages: vec!["pnpm".to_string()],
            global: true,
            extra_args: Vec::new(),
        }));
        profile.actions.push(Action::Theme(ThemeAction {
            options: ActionOptions::default(),
            name: "Adwaita-dark".to_string(),
            gtk_theme: "Adwaita-dark".to_string(),
            icon_theme: String::new(),
            cursor_theme: String::new(),
            dark_mode: Some(true),
            show_extensions: true,
            show_hidden: false,
            auto_hide_taskbar: false,
            developer_mode: false,
        }));
        profile.actions.push(Action::Script(ScriptAction {
            options: ActionOptions::default(),
            shell: Shell::Bash,
            inline: "flatpak install -y org.mozilla.firefox\n".to_string(),
            source: ArtifactSource::None,
            args: Vec::new(),
        }));

        let apply = build_actions(&report(), &profile);
        assert!(apply
            .actions
            .iter()
            .all(|action| !matches!(action, Action::Apt(_))));
        assert!(apply
            .actions
            .iter()
            .all(|action| !matches!(action, Action::Npm(_))));
        assert!(apply
            .actions
            .iter()
            .all(|action| !matches!(action, Action::Theme(_))));
        assert!(apply
            .actions
            .iter()
            .all(|action| !matches!(action, Action::Script(_))));
        assert_eq!(apply.skipped, 4);
    }

    #[test]
    fn snap_classic_installs_use_the_classic_flag() {
        let mut report = report();
        report.software = vec![
            SoftwareItem {
                source: SoftwareSource::Snap,
                id: "code".to_string(),
                name: "code".to_string(),
                version: "1".to_string(),
                path: None,
                classic: true,
                selected: true,
            },
            SoftwareItem {
                source: SoftwareSource::Snap,
                id: "firefox".to_string(),
                name: "firefox".to_string(),
                version: "2".to_string(),
                path: None,
                classic: false,
                selected: true,
            },
        ];
        let apply = build_actions(&report, &Profile::new("Test"));
        let script = apply
            .actions
            .iter()
            .find_map(|action| match action {
                Action::Script(script) => Some(script),
                _ => None,
            })
            .expect("snap script");
        assert!(script.inline.contains("snap install firefox"));
        assert!(script.inline.contains("snap install --classic code"));
        assert!(!script.inline.contains("firefox --classic"));
    }

    #[test]
    fn cargo_and_pip_keep_their_origin() {
        let mut report = ScanReport::default();
        report.software.push(SoftwareItem {
            source: SoftwareSource::Cargo,
            id: "starship|https://github.com/starship/starship".to_string(),
            name: "starship".to_string(),
            version: "1.20.0".to_string(),
            path: None,
            classic: false,
            selected: true,
        });
        report.software.push(SoftwareItem {
            source: SoftwareSource::Pip,
            id: "httpie".to_string(),
            name: "httpie".to_string(),
            version: "3.2.4".to_string(),
            path: None,
            classic: false,
            selected: true,
        });

        let apply = build_actions(&report, &Profile::new("Origine"));
        let commands: Vec<&CommandAction> = apply
            .actions
            .iter()
            .filter_map(|action| match action {
                Action::Command(command) => Some(command),
                _ => None,
            })
            .collect();
        assert_eq!(commands.len(), 2);

        let cargo = commands
            .iter()
            .find(|command| command.program == "cargo")
            .expect("action cargo");
        assert!(cargo.args.iter().any(|arg| arg == "--git"));
        assert!(cargo
            .args
            .iter()
            .any(|arg| arg.contains("github.com/starship/starship")));

        let pip = commands
            .iter()
            .find(|command| command.program != "cargo")
            .expect("action pip");
        assert!(pip.args.iter().any(|arg| arg == "--user"));
        assert!(pip.args.iter().any(|arg| arg == "httpie==3.2.4"));
    }

    #[test]
    fn detects_base_snaps_and_system_packages() {
        assert!(is_base_snap("core22"));
        assert!(is_base_snap("gnome-42-2204"));
        assert!(is_base_snap("kf6-core24"));
        assert!(is_base_snap("gaming-graphics-core24"));
        assert!(is_base_snap("wine-platform-runtime"));
        assert!(!is_base_snap("firefox"));
        assert!(!is_base_snap("code"));
        assert!(is_system_package("libc6"));
        assert!(is_system_package("linux-image-generic"));
        assert!(is_system_package("language-pack-fr"));
        assert!(is_system_package("syslinux-common"));
        assert!(!is_system_package("git"));
        assert!(!is_system_package("python3-pip"));
    }
}
