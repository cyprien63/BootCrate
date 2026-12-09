//! Data model shared by the editor, the archive engine and the installers.
//!
//! The structures in this file are the on-disk contract: they are serialized to
//! `manifest.json` inside every archive and to `profiles.json` in the user's
//! configuration directory. Keep field names stable and always add
//! `#[serde(default)]` on new optional fields.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MANIFEST_SCHEMA: u32 = 1;
pub const ARCHIVE_EXTENSION: &str = "bcrate";
pub const MANIFEST_FILE: &str = "manifest.json";

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_dash = false;
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "profile".to_string()
    } else {
        out
    }
}

fn default_true() -> bool {
    true
}

fn default_appimage_dir() -> String {
    if cfg!(windows) {
        "~/Applications".to_string()
    } else {
        "~/.local/bin".to_string()
    }
}

// ---------------------------------------------------------------------------
// Targets & sources
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum OsTarget {
    Windows,
    Linux,
    #[default]
    Both,
}

impl OsTarget {
    pub const ALL: [OsTarget; 3] = [OsTarget::Both, OsTarget::Windows, OsTarget::Linux];

    pub fn label(self) -> &'static str {
        match self {
            OsTarget::Windows => "Windows",
            OsTarget::Linux => "Linux",
            OsTarget::Both => "Windows + Linux",
        }
    }

    pub fn matches_current(self) -> bool {
        match self {
            OsTarget::Both => true,
            OsTarget::Windows => cfg!(windows),
            OsTarget::Linux => cfg!(target_os = "linux"),
        }
    }
}

/// Where an action gets its file from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ArtifactSource {
    /// No file (inline scripts, commands).
    #[default]
    None,
    /// Remote URL. Downloaded on install, or bundled during an offline export.
    Url { url: String },
    /// Absolute or `~`-relative path on the machine running BootCrate.
    Local { path: String },
    /// Asset from the latest GitHub release of `repo`.
    ///
    /// `repo` accepts `owner/repo` or any GitHub URL pointing at the repository
    /// (for example `https://github.com/owner/repo/releases`). `asset` is an
    /// optional asset name, glob (`*linux*`) or substring; when empty, the
    /// newest asset matching the action format is picked automatically.
    Github {
        #[serde(default)]
        repo: String,
        #[serde(default)]
        asset: String,
    },
    /// Path relative to the archive root (`assets/...` or `packages/...`).
    Bundled { path: String },
}

impl ArtifactSource {
    pub fn is_none(&self) -> bool {
        matches!(self, ArtifactSource::None)
    }

    pub fn url(&self) -> Option<&str> {
        match self {
            ArtifactSource::Url { url } => Some(url),
            _ => None,
        }
    }

    pub fn local_path(&self) -> Option<&str> {
        match self {
            ArtifactSource::Local { path } => Some(path),
            _ => None,
        }
    }

    pub fn bundled_path(&self) -> Option<&str> {
        match self {
            ArtifactSource::Bundled { path } => Some(path),
            _ => None,
        }
    }

    /// `(repo, asset)` when this source points at a GitHub release.
    pub fn github(&self) -> Option<(&str, &str)> {
        match self {
            ArtifactSource::Github { repo, asset } => Some((repo, asset)),
            _ => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            ArtifactSource::None => "aucun fichier".to_string(),
            ArtifactSource::Url { url } => url.clone(),
            ArtifactSource::Local { path } => format!("local: {path}"),
            ArtifactSource::Github { repo, asset } => {
                if asset.trim().is_empty() {
                    format!("github: {repo} (dernière release)")
                } else {
                    format!("github: {repo} · {asset}")
                }
            }
            ArtifactSource::Bundled { path } => format!("archivé: {path}"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExportMode {
    #[default]
    Online,
    Offline,
}

impl ExportMode {
    pub fn label(self) -> &'static str {
        match self {
            ExportMode::Online => "En ligne (URLs uniquement)",
            ExportMode::Offline => "Hors ligne (fichiers empaquetés)",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum InstallerFormat {
    #[default]
    Exe,
    Msi,
    Deb,
    Rpm,
    Other,
}

impl InstallerFormat {
    pub const ALL: [InstallerFormat; 5] = [
        InstallerFormat::Exe,
        InstallerFormat::Msi,
        InstallerFormat::Deb,
        InstallerFormat::Rpm,
        InstallerFormat::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            InstallerFormat::Exe => "Windows .exe",
            InstallerFormat::Msi => "Windows .msi",
            InstallerFormat::Deb => "Debian .deb",
            InstallerFormat::Rpm => "RedHat .rpm",
            InstallerFormat::Other => "Autre",
        }
    }

    /// Extensions used to auto-select an asset in a GitHub release.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            InstallerFormat::Exe => &["exe"],
            InstallerFormat::Msi => &["msi"],
            InstallerFormat::Deb => &["deb"],
            InstallerFormat::Rpm => &["rpm"],
            InstallerFormat::Other => &[],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
#[allow(clippy::enum_variant_names)]
pub enum Shell {
    #[default]
    Bash,
    Sh,
    Zsh,
    PowerShell,
    Batch,
    Python,
}

impl Shell {
    pub const ALL: [Shell; 6] = [
        Shell::Bash,
        Shell::Sh,
        Shell::Zsh,
        Shell::PowerShell,
        Shell::Batch,
        Shell::Python,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Sh => "sh",
            Shell::Zsh => "zsh",
            Shell::PowerShell => "PowerShell",
            Shell::Batch => "Batch (cmd)",
            Shell::Python => "Python",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Shell::Bash => "sh",
            Shell::Sh => "sh",
            Shell::Zsh => "zsh",
            Shell::PowerShell => "ps1",
            Shell::Batch => "bat",
            Shell::Python => "py",
        }
    }
}

// ---------------------------------------------------------------------------
// Actions
// ---------------------------------------------------------------------------

/// Options common to every action, flattened in the JSON object.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ActionOptions {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub elevated: bool,
    #[serde(default)]
    pub note: String,
}

impl Default for ActionOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            elevated: false,
            note: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WingetAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AptAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default = "default_true")]
    pub update_index: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NpmAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default = "default_true")]
    pub global: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScriptAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub shell: Shell,
    /// Script body. Used when `source` is `none`.
    #[serde(default)]
    pub inline: String,
    #[serde(default)]
    pub source: ArtifactSource,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct InstallerAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub format: InstallerFormat,
    #[serde(default)]
    pub source: ArtifactSource,
    #[serde(default)]
    pub silent_args: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AppImageAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub source: ArtifactSource,
    #[serde(default = "default_appimage_dir")]
    pub install_dir: String,
    #[serde(default = "default_true")]
    pub create_desktop_entry: bool,
    #[serde(default)]
    pub desktop_name: String,
    #[serde(default)]
    pub icon_path: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FileCopyAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub source: ArtifactSource,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub make_executable: bool,
}

/// How the wallpaper is generated.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMode {
    /// Use an image file (local, URL, GitHub release or bundled).
    #[default]
    Image,
    /// Fill the screen with a single colour.
    Solid,
    /// Linear gradient between two colours.
    Gradient,
}

impl WallpaperMode {
    pub const ALL: [WallpaperMode; 3] = [
        WallpaperMode::Image,
        WallpaperMode::Solid,
        WallpaperMode::Gradient,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WallpaperMode::Image => "Image",
            WallpaperMode::Solid => "Couleur unie",
            WallpaperMode::Gradient => "Dégradé",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WallpaperAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub source: ArtifactSource,
    /// How the wallpaper is scaled: `fill`, `fit`, `stretch` or `center`.
    #[serde(default = "default_wallpaper_fit")]
    pub fit: String,
    #[serde(default)]
    pub mode: WallpaperMode,
    /// Solid colour, `#RRGGBB`.
    #[serde(default = "default_wallpaper_color")]
    pub color: String,
    /// Gradient start colour, `#RRGGBB`.
    #[serde(default = "default_wallpaper_color")]
    pub gradient_start: String,
    /// Gradient end colour, `#RRGGBB`.
    #[serde(default = "default_wallpaper_gradient_end")]
    pub gradient_end: String,
    /// Gradient direction in degrees (0 = left→right, 90 = top→bottom).
    #[serde(default = "default_wallpaper_angle")]
    pub gradient_angle: f32,
}

pub fn default_wallpaper_fit() -> String {
    "fill".into()
}

pub fn default_wallpaper_color() -> String {
    "#1B232F".into()
}

pub fn default_wallpaper_gradient_end() -> String {
    "#F74C00".into()
}

pub fn default_wallpaper_angle() -> f32 {
    135.0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ThemeAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub gtk_theme: String,
    #[serde(default)]
    pub icon_theme: String,
    #[serde(default)]
    pub cursor_theme: String,
    /// `None` leaves the system setting untouched.
    #[serde(default)]
    pub dark_mode: Option<bool>,
    /// Show file extensions in the file explorer.
    #[serde(default = "default_true")]
    pub show_extensions: bool,
    /// Show hidden files.
    #[serde(default)]
    pub show_hidden: bool,
    /// Hide the taskbar automatically.
    #[serde(default)]
    pub auto_hide_taskbar: bool,
    /// Enable developer mode.
    #[serde(default)]
    pub developer_mode: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CommandAction {
    #[serde(flatten)]
    pub options: ActionOptions,
    #[serde(default)]
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Winget(WingetAction),
    Apt(AptAction),
    Npm(NpmAction),
    Script(ScriptAction),
    Installer(InstallerAction),
    AppImage(AppImageAction),
    FileCopy(FileCopyAction),
    Wallpaper(WallpaperAction),
    Theme(ThemeAction),
    Command(CommandAction),
}

/// UI-only helper to list the action types the editor can create.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Winget,
    Apt,
    Npm,
    Script,
    Installer,
    AppImage,
    FileCopy,
    Wallpaper,
    Theme,
    Command,
}

impl ActionKind {
    #[allow(dead_code)]
    pub const ALL: [ActionKind; 10] = [
        ActionKind::Winget,
        ActionKind::Apt,
        ActionKind::Npm,
        ActionKind::Script,
        ActionKind::Installer,
        ActionKind::AppImage,
        ActionKind::FileCopy,
        ActionKind::Wallpaper,
        ActionKind::Theme,
        ActionKind::Command,
    ];

    /// Kinds that belong to the installation plan (the editor list). Resources
    /// such as the wallpaper, dotfiles or post-install commands are managed from
    /// the "Système & Apparence" view instead.
    pub const PLAN: [ActionKind; 6] = [
        ActionKind::Winget,
        ActionKind::Apt,
        ActionKind::Npm,
        ActionKind::Script,
        ActionKind::Installer,
        ActionKind::AppImage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ActionKind::Winget => "winget — paquet Windows",
            ActionKind::Apt => "apt — paquets Linux",
            ActionKind::Npm => "npm — paquets globaux",
            ActionKind::Script => "Script (inline / URL / local)",
            ActionKind::Installer => "Installateur .exe / .msi / .deb",
            ActionKind::AppImage => "AppImage Linux",
            ActionKind::FileCopy => "Dotfile / copie de fichier",
            ActionKind::Wallpaper => "Fond d'écran",
            ActionKind::Theme => "Thème / apparence",
            ActionKind::Command => "Commande personnalisée",
        }
    }
}

impl Action {
    pub fn default_for(kind: ActionKind) -> Self {
        match kind {
            ActionKind::Winget => Action::Winget(WingetAction {
                options: ActionOptions::default(),
                package: "Git.Git".into(),
                source: "winget".into(),
                extra_args: Vec::new(),
            }),
            ActionKind::Apt => Action::Apt(AptAction {
                options: ActionOptions {
                    elevated: true,
                    ..ActionOptions::default()
                },
                packages: vec!["git".into(), "curl".into()],
                update_index: true,
                extra_args: Vec::new(),
            }),
            ActionKind::Npm => Action::Npm(NpmAction {
                options: ActionOptions::default(),
                packages: vec!["pnpm".into()],
                global: true,
                extra_args: Vec::new(),
            }),
            ActionKind::Script => Action::Script(ScriptAction {
                options: ActionOptions::default(),
                shell: Shell::Bash,
                inline: "echo \"Hello from BootCrate\"".into(),
                source: ArtifactSource::None,
                args: Vec::new(),
            }),
            ActionKind::Installer => Action::Installer(InstallerAction {
                options: ActionOptions {
                    elevated: true,
                    ..ActionOptions::default()
                },
                format: if cfg!(windows) {
                    InstallerFormat::Exe
                } else {
                    InstallerFormat::Deb
                },
                source: ArtifactSource::Local {
                    path: String::new(),
                },
                silent_args: Vec::new(),
            }),
            ActionKind::AppImage => Action::AppImage(AppImageAction {
                options: ActionOptions::default(),
                source: ArtifactSource::Local {
                    path: String::new(),
                },
                install_dir: default_appimage_dir(),
                create_desktop_entry: true,
                desktop_name: String::new(),
                icon_path: String::new(),
            }),
            ActionKind::FileCopy => Action::FileCopy(FileCopyAction {
                options: ActionOptions::default(),
                source: ArtifactSource::Local {
                    path: String::new(),
                },
                destination: "~/.config/".into(),
                overwrite: true,
                make_executable: false,
            }),
            ActionKind::Wallpaper => Action::Wallpaper(WallpaperAction {
                options: ActionOptions::default(),
                source: ArtifactSource::Local {
                    path: String::new(),
                },
                fit: default_wallpaper_fit(),
                mode: WallpaperMode::Image,
                color: default_wallpaper_color(),
                gradient_start: default_wallpaper_color(),
                gradient_end: default_wallpaper_gradient_end(),
                gradient_angle: default_wallpaper_angle(),
            }),
            ActionKind::Theme => Action::Theme(ThemeAction {
                options: ActionOptions::default(),
                name: "Mon thème".into(),
                gtk_theme: String::new(),
                icon_theme: String::new(),
                cursor_theme: String::new(),
                dark_mode: Some(true),
                show_extensions: true,
                show_hidden: false,
                auto_hide_taskbar: false,
                developer_mode: false,
            }),
            ActionKind::Command => Action::Command(CommandAction {
                options: ActionOptions::default(),
                program: if cfg!(windows) {
                    "powershell".into()
                } else {
                    "bash".into()
                },
                args: if cfg!(windows) {
                    vec![
                        "-NoProfile".into(),
                        "-Command".into(),
                        "Write-Host ok".into(),
                    ]
                } else {
                    vec!["-lc".into(), "echo ok".into()]
                },
                cwd: String::new(),
            }),
        }
    }

    pub fn options(&self) -> &ActionOptions {
        match self {
            Action::Winget(a) => &a.options,
            Action::Apt(a) => &a.options,
            Action::Npm(a) => &a.options,
            Action::Script(a) => &a.options,
            Action::Installer(a) => &a.options,
            Action::AppImage(a) => &a.options,
            Action::FileCopy(a) => &a.options,
            Action::Wallpaper(a) => &a.options,
            Action::Theme(a) => &a.options,
            Action::Command(a) => &a.options,
        }
    }

    pub fn options_mut(&mut self) -> &mut ActionOptions {
        match self {
            Action::Winget(a) => &mut a.options,
            Action::Apt(a) => &mut a.options,
            Action::Npm(a) => &mut a.options,
            Action::Script(a) => &mut a.options,
            Action::Installer(a) => &mut a.options,
            Action::AppImage(a) => &mut a.options,
            Action::FileCopy(a) => &mut a.options,
            Action::Wallpaper(a) => &mut a.options,
            Action::Theme(a) => &mut a.options,
            Action::Command(a) => &mut a.options,
        }
    }

    pub fn source(&self) -> Option<&ArtifactSource> {
        match self {
            Action::Script(a) => Some(&a.source),
            Action::Installer(a) => Some(&a.source),
            Action::AppImage(a) => Some(&a.source),
            Action::FileCopy(a) => Some(&a.source),
            Action::Wallpaper(a) if a.mode == WallpaperMode::Image => Some(&a.source),
            _ => None,
        }
    }

    pub fn source_mut(&mut self) -> Option<&mut ArtifactSource> {
        match self {
            Action::Script(a) => Some(&mut a.source),
            Action::Installer(a) => Some(&mut a.source),
            Action::AppImage(a) => Some(&mut a.source),
            Action::FileCopy(a) => Some(&mut a.source),
            Action::Wallpaper(a) => Some(&mut a.source),
            _ => None,
        }
    }

    /// File extensions used to auto-pick an asset from a GitHub release.
    /// Empty means "no preference, use the first asset".
    pub fn asset_hint(&self) -> &'static [&'static str] {
        match self {
            Action::Installer(a) => a.format.extensions(),
            Action::AppImage(_) => &["appimage"],
            Action::Script(a) => match a.shell {
                Shell::Bash | Shell::Sh => &["sh"],
                Shell::Zsh => &["zsh"],
                Shell::PowerShell => &["ps1"],
                Shell::Batch => &["bat"],
                Shell::Python => &["py"],
            },
            Action::Wallpaper(_) => &["png", "jpg", "jpeg", "webp"],
            _ => &[],
        }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Action::Winget(_) => "winget",
            Action::Apt(_) => "apt",
            Action::Npm(_) => "npm",
            Action::Script(_) => "script",
            Action::Installer(_) => "installateur",
            Action::AppImage(_) => "appimage",
            Action::FileCopy(_) => "dotfile",
            Action::Wallpaper(_) => "fond d'écran",
            Action::Theme(_) => "thème",
            Action::Command(_) => "commande",
        }
    }

    pub fn title(&self) -> String {
        let custom = match self {
            Action::Winget(a) => a.package.clone(),
            Action::Apt(a) => a.packages.join(", "),
            Action::Npm(a) => a.packages.join(", "),
            Action::Script(a) => {
                if !a.inline.trim().is_empty() {
                    first_line(&a.inline)
                } else {
                    a.source.describe()
                }
            }
            Action::Installer(a) => a.source.describe(),
            Action::AppImage(a) => a.source.describe(),
            Action::FileCopy(a) => {
                if a.destination.is_empty() {
                    a.source.describe()
                } else {
                    a.destination.clone()
                }
            }
            Action::Wallpaper(a) => match a.mode {
                WallpaperMode::Solid => format!("couleur unie {}", a.color),
                WallpaperMode::Gradient => {
                    format!("dégradé {} → {}", a.gradient_start, a.gradient_end)
                }
                WallpaperMode::Image => a.source.describe(),
            },
            Action::Theme(a) => a.name.clone(),
            Action::Command(a) => {
                if a.program.is_empty() {
                    "commande".into()
                } else {
                    format!("{} {}", a.program, a.args.join(" "))
                }
            }
        };
        let custom = custom.trim();
        if self.options().note.trim().is_empty() {
            if custom.is_empty() {
                self.kind_label().to_string()
            } else {
                format!("{} · {}", self.kind_label(), truncate(custom, 52))
            }
        } else {
            format!(
                "{} · {} — {}",
                self.kind_label(),
                truncate(custom, 40),
                truncate(&self.options().note, 40)
            )
        }
    }
}

fn first_line(s: &str) -> String {
    s.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

// ---------------------------------------------------------------------------
// Profile & manifest
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Profile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub os: OsTarget,
    #[serde(default = "now_secs")]
    pub created_at: u64,
    #[serde(default = "now_secs")]
    pub updated_at: u64,
    #[serde(default)]
    pub actions: Vec<Action>,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        let now = now_secs();
        Self {
            id: format!("profile-{}", now_millis()),
            name: name.into(),
            description: String::new(),
            os: if cfg!(windows) {
                OsTarget::Windows
            } else {
                OsTarget::Linux
            },
            created_at: now,
            updated_at: now,
            actions: Vec::new(),
        }
    }

    /// Convenience constructor with a small starter set of actions.
    #[allow(dead_code)]
    pub fn with_starter_actions(name: impl Into<String>) -> Self {
        let mut profile = Self::new(name);
        if cfg!(windows) {
            profile
                .actions
                .push(Action::default_for(ActionKind::Winget));
            profile.actions.push(Action::default_for(ActionKind::Npm));
            profile
                .actions
                .push(Action::default_for(ActionKind::Installer));
        } else {
            profile.actions.push(Action::default_for(ActionKind::Apt));
            profile.actions.push(Action::default_for(ActionKind::Npm));
            profile
                .actions
                .push(Action::default_for(ActionKind::AppImage));
        }
        profile
    }

    pub fn enabled_actions(&self) -> usize {
        self.actions.iter().filter(|a| a.options().enabled).count()
    }

    pub fn remote_sources(&self) -> usize {
        self.actions
            .iter()
            .filter(|a| a.options().enabled)
            .filter(|a| match a.source() {
                Some(ArtifactSource::Url { url }) => !url.trim().is_empty(),
                Some(ArtifactSource::Github { repo, .. }) => !repo.trim().is_empty(),
                _ => false,
            })
            .count()
    }

    /// Bump the modification date; call after every edit.
    pub fn touch(&mut self) {
        self.updated_at = now_secs();
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GeneratorInfo {
    #[serde(default = "default_app_name")]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub url: String,
}

fn default_app_name() -> String {
    "BootCrate".into()
}

impl Default for GeneratorInfo {
    fn default() -> Self {
        Self {
            name: default_app_name(),
            version: env!("CARGO_PKG_VERSION").into(),
            url: "https://github.com/cyprien63/BootCrate".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MachineInfo {
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub os_version: String,
    #[serde(default)]
    pub arch: String,
}

impl MachineInfo {
    pub fn current() -> Self {
        let os = std::env::consts::OS.to_string();
        let os_version = if cfg!(target_os = "linux") {
            std::fs::read_to_string("/etc/os-release")
                .ok()
                .and_then(|s| {
                    s.lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| {
                        l.trim_start_matches("PRETTY_NAME=")
                            .trim_matches('"')
                            .to_string()
                    })
                })
                .unwrap_or_default()
        } else {
            std::env::var("OS").unwrap_or_default()
        };
        let hostname = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "unknown".into());
        Self {
            hostname,
            os,
            os_version,
            arch: std::env::consts::ARCH.to_string(),
        }
    }
}

/// A file copied inside the archive.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BundledFile {
    /// Relative path inside the archive, e.g. `packages/01-firefox.msi`.
    pub path: String,
    /// `package`, `asset` or `script`.
    #[serde(default = "default_bundle_kind")]
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub source_url: String,
    #[serde(default)]
    pub original_name: String,
}

fn default_bundle_kind() -> String {
    "package".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    /// Schema version of this document.
    #[serde(default = "default_manifest_schema")]
    pub schema: u32,
    #[serde(default)]
    pub generator: GeneratorInfo,
    #[serde(default = "now_secs")]
    pub created_at: u64,
    #[serde(default)]
    pub mode: ExportMode,
    /// The profile to restore. Sources are rewritten to `bundled` in offline mode.
    pub profile: Profile,
    #[serde(default)]
    pub machine: MachineInfo,
    /// Files stored under `packages/`.
    #[serde(default)]
    pub packages: Vec<BundledFile>,
    /// Files stored under `assets/`.
    #[serde(default)]
    pub assets: Vec<BundledFile>,
}

fn default_manifest_schema() -> u32 {
    MANIFEST_SCHEMA
}

impl Manifest {
    pub fn new(profile: Profile, mode: ExportMode) -> Self {
        Self {
            schema: MANIFEST_SCHEMA,
            generator: GeneratorInfo::default(),
            created_at: now_secs(),
            mode,
            profile,
            machine: MachineInfo::current(),
            packages: Vec::new(),
            assets: Vec::new(),
        }
    }

    pub fn total_bundled_bytes(&self) -> u64 {
        self.packages
            .iter()
            .chain(self.assets.iter())
            .map(|f| f.size)
            .sum()
    }
}

// ---------------------------------------------------------------------------
// Run-time status (not serialized)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActionRunState {
    #[default]
    Pending,
    Running,
    Ok,
    Failed,
    Skipped,
}

impl ActionRunState {
    pub fn label(self) -> &'static str {
        match self {
            ActionRunState::Pending => "en attente",
            ActionRunState::Running => "en cours…",
            ActionRunState::Ok => "terminé",
            ActionRunState::Failed => "échec",
            ActionRunState::Skipped => "ignoré",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_json_roundtrip() {
        let profile = Profile::with_starter_actions("Test profile");
        let manifest = Manifest::new(profile, ExportMode::Offline);
        let json = serde_json::to_string_pretty(&manifest).unwrap();
        let back: Manifest = serde_json::from_str(&json).unwrap();
        assert_eq!(back.profile.name, "Test profile");
        assert_eq!(back.schema, MANIFEST_SCHEMA);
        assert!(!back.profile.actions.is_empty());
    }

    #[test]
    fn documented_manifest_example_is_valid() {
        let example = include_str!("../docs/manifest.example.json");
        let manifest: Manifest = serde_json::from_str(example).unwrap();
        assert_eq!(manifest.schema, MANIFEST_SCHEMA);
        assert_eq!(manifest.mode, ExportMode::Offline);
        assert_eq!(manifest.profile.actions.len(), 6);
        assert_eq!(manifest.packages.len(), 1);
        assert_eq!(manifest.assets.len(), 2);
        assert!(manifest
            .profile
            .actions
            .iter()
            .any(|action| matches!(action.source(), Some(ArtifactSource::Bundled { .. }))));
    }

    #[test]
    fn github_source_roundtrip() {
        let json = r#"{
            "kind": "installer",
            "format": "msi",
            "silent_args": [],
            "source": {"type": "github", "repo": "owner/repo", "asset": "tool-*.msi"}
        }"#;
        let action: Action = serde_json::from_str(json).unwrap();
        assert_eq!(
            action.source().and_then(|source| source.github()),
            Some(("owner/repo", "tool-*.msi"))
        );
        assert_eq!(action.asset_hint(), &["msi"]);
        let back = serde_json::to_string(&action).unwrap();
        assert!(back.contains("\"type\":\"github\""));
    }

    #[test]
    fn github_source_accepts_missing_asset() {
        let json = r#"{
            "kind": "app_image",
            "source": {"type": "github", "repo": "owner/repo"}
        }"#;
        let action: Action = serde_json::from_str(json).unwrap();
        assert_eq!(
            action.source().and_then(|source| source.github()),
            Some(("owner/repo", ""))
        );
        assert_eq!(action.asset_hint(), &["appimage"]);
    }

    #[test]
    fn legacy_wallpaper_defaults_to_image() {
        let json = r#"{
            "kind": "wallpaper",
            "fit": "fill",
            "source": {"type": "local", "path": "~/wall.png"}
        }"#;
        let action: Action = serde_json::from_str(json).unwrap();
        let Action::Wallpaper(wallpaper) = &action else {
            panic!("not a wallpaper action");
        };
        assert_eq!(wallpaper.mode, WallpaperMode::Image);
        assert_eq!(wallpaper.color, default_wallpaper_color());
        assert_eq!(wallpaper.gradient_angle, default_wallpaper_angle());
        assert!(action.source().is_some());
    }

    #[test]
    fn solid_wallpaper_needs_no_source() {
        let action = Action::Wallpaper(WallpaperAction {
            options: ActionOptions::default(),
            source: ArtifactSource::Local {
                path: "~/ignored.png".into(),
            },
            fit: default_wallpaper_fit(),
            mode: WallpaperMode::Solid,
            color: "#112233".into(),
            gradient_start: default_wallpaper_color(),
            gradient_end: default_wallpaper_gradient_end(),
            gradient_angle: default_wallpaper_angle(),
        });
        assert!(action.source().is_none());
        assert!(action.title().contains("couleur unie"));
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json = r#"{
            "schema": 1,
            "profile": {"id": "x", "name": "n", "actions": [
                {"kind":"apt","packages":["git"],"future_field":true}
            ]}
        }"#;
        let manifest: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(manifest.profile.name, "n");
    }
}
