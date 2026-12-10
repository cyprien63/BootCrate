//! Application state and the eframe entry point.

use crate::core::archive::{self, ExportRequest};
use crate::core::events::{Bus, BusEvent, LogLevel};
use crate::core::scan::{ScanReport, ScanSection};
use crate::core::util::format_bytes;
use crate::github::GithubConfig;
use crate::model::{ActionKind, Manifest, OsTarget, Profile};
use crate::store::{self, StoreFile};
use crate::ui;
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Editor,
    System,
    Export,
    Install,
    Github,
}

impl Tab {
    /// Numbered views shown in the sidebar.
    pub const NAV: [Tab; 4] = [Tab::Editor, Tab::System, Tab::Export, Tab::Install];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Editor => "Éditeur de Config",
            Tab::System => "Système & Apparence",
            Tab::Export => "Export & Hors Ligne",
            Tab::Install => "Déploiement & Logs",
            Tab::Github => "Sync GitHub",
        }
    }

    /// Two-digit number used by the sidebar navigation.
    pub fn number(self) -> &'static str {
        match self {
            Tab::Editor => "01",
            Tab::System => "02",
            Tab::Export => "03",
            Tab::Install => "04",
            Tab::Github => "05",
        }
    }
}

/// Filter pills of the configuration editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ActionFilter {
    #[default]
    All,
    Winget,
    Apt,
    Npm,
    Url,
    Deb,
    AppImage,
    Script,
}

impl ActionFilter {
    pub const ALL: [ActionFilter; 8] = [
        ActionFilter::All,
        ActionFilter::Winget,
        ActionFilter::Apt,
        ActionFilter::Npm,
        ActionFilter::Url,
        ActionFilter::Deb,
        ActionFilter::AppImage,
        ActionFilter::Script,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ActionFilter::All => "Tous",
            ActionFilter::Winget => "winget",
            ActionFilter::Apt => "apt",
            ActionFilter::Npm => "npm",
            ActionFilter::Url => "URL / Binaire",
            ActionFilter::Deb => ".deb",
            ActionFilter::AppImage => ".AppImage",
            ActionFilter::Script => "Script",
        }
    }

    pub fn matches(self, action: &crate::model::Action) -> bool {
        use crate::model::{Action, InstallerFormat};
        match self {
            ActionFilter::All => !matches!(
                action,
                Action::Wallpaper(_) | Action::Theme(_) | Action::FileCopy(_) | Action::Command(_)
            ),
            ActionFilter::Winget => matches!(action, Action::Winget(_)),
            ActionFilter::Apt => matches!(action, Action::Apt(_)),
            ActionFilter::Npm => matches!(action, Action::Npm(_)),
            ActionFilter::Url => matches!(
                action,
                Action::Installer(a) if a.format != InstallerFormat::Deb
            ),
            ActionFilter::Deb => matches!(
                action,
                Action::Installer(a) if a.format == InstallerFormat::Deb
            ),
            ActionFilter::AppImage => matches!(action, Action::AppImage(_)),
            ActionFilter::Script => matches!(action, Action::Script(_)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub time: String,
    #[allow(dead_code)]
    pub source: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct JobState {
    pub label: String,
    pub started: Instant,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct ProgressUi {
    pub source: String,
    pub label: String,
    pub done: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub output_bytes: u64,
    pub file: Option<String>,
    pub updated: Option<Instant>,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub level: LogLevel,
    pub at: Instant,
}

pub struct ExportUi {
    pub output_dir: String,
    pub file_name: String,
    pub offline: bool,
    pub encrypt: bool,
    pub password: String,
    pub confirm: String,
    pub show_password: bool,
    pub compression_level: i32,
    pub last_output: Option<PathBuf>,
    pub last_size: u64,
}

pub struct InstallUi {
    pub archive_path: String,
    pub password: String,
    pub manifest: Option<Manifest>,
    pub temp_dir: Option<TempDir>,
    pub loaded_archive: Option<PathBuf>,
    pub statuses: Vec<crate::model::ActionRunState>,
    pub messages: Vec<String>,
    pub reveal_base: Option<PathBuf>,
}

impl InstallUi {
    fn new() -> Self {
        Self {
            archive_path: String::new(),
            password: String::new(),
            manifest: None,
            temp_dir: None,
            loaded_archive: None,
            statuses: Vec::new(),
            messages: Vec::new(),
            reveal_base: None,
        }
    }

    pub fn reset_statuses(&mut self) {
        let len = self
            .manifest
            .as_ref()
            .map(|m| m.profile.actions.len())
            .unwrap_or(0);
        self.statuses = vec![Default::default(); len];
        self.messages = vec![String::new(); len];
    }

    pub fn base_dir(&self) -> Option<PathBuf> {
        self.temp_dir.as_ref().map(|t| t.path().to_path_buf())
    }
}

pub struct GithubUi {
    pub owner: String,
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub token: String,
    pub show_token: bool,
    pub archive_path: String,
}

pub struct EditorUi {
    pub new_kind: ActionKind,
    pub search: String,
    pub filter: ActionFilter,
    pub expanded: Option<usize>,
    pub add_open: bool,
}

/// State of the "Scanner ce PC" window.
pub struct ScanUi {
    pub open: bool,
    pub section: ScanSection,
    pub search: String,
    pub report: Option<ScanReport>,
}

impl Default for ScanUi {
    fn default() -> Self {
        Self {
            open: false,
            section: ScanSection::Software,
            search: String::new(),
            report: None,
        }
    }
}

/// First-run tutorial state. It is only shown while no profile exists, which
/// also makes it reappear after a full reset (`./clean.sh`).
pub struct OnboardingUi {
    pub step: usize,
    pub name: String,
    pub os: OsTarget,
}

impl Default for OnboardingUi {
    fn default() -> Self {
        Self {
            step: 0,
            name: "Mon premier profil".to_string(),
            os: if cfg!(windows) {
                OsTarget::Windows
            } else {
                OsTarget::Linux
            },
        }
    }
}

pub struct App {
    pub store: StoreFile,
    pub selected: usize,
    pub tab: Tab,
    pub logs: Vec<LogLine>,
    pub bus: Bus,
    pub rx: Receiver<BusEvent>,
    pub job: Option<JobState>,
    pub progress: Option<ProgressUi>,
    pub toast: Option<Toast>,
    pub dirty: bool,
    pub export: ExportUi,
    pub install: InstallUi,
    pub github: GithubUi,
    pub editor: EditorUi,
    pub scan: ScanUi,
    pub onboarding: OnboardingUi,
    /// Used only so `current_profile` can never panic while the profile list is
    /// empty (first run). Pages are replaced by the onboarding screen in that
    /// case, so this value is never displayed.
    placeholder_profile: Profile,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::theme::apply(&cc.egui_ctx);
        let (bus, rx) = Bus::channel();
        let mut logs = Vec::new();
        let store = match store::load() {
            Ok(store) => store,
            Err(err) => {
                logs.push(LogLine {
                    time: now_time(),
                    source: "store".into(),
                    level: LogLevel::Warn,
                    message: format!(
                        "Chargement des profils impossible: {err:#}. Valeurs par défaut."
                    ),
                });
                StoreFile::default()
            }
        };
        let selected = 0usize;
        let export_name = store
            .profiles
            .first()
            .map(default_export_name)
            .unwrap_or_else(|| "bootcrate.bcrate.tar.zst".to_string());
        let settings = &store.settings;
        let export = ExportUi {
            output_dir: settings.last_export_dir.clone(),
            file_name: export_name,
            offline: true,
            encrypt: false,
            password: String::new(),
            confirm: String::new(),
            show_password: false,
            compression_level: settings.compression_level.clamp(1, 19),
            last_output: None,
            last_size: 0,
        };
        let mut install = InstallUi::new();
        install.archive_path = settings.last_archive.clone();
        let github = GithubUi {
            owner: settings.github_owner.clone(),
            repo: settings.github_repo.clone(),
            branch: settings.github_branch.clone(),
            path: settings.github_path.clone(),
            token: String::new(),
            show_token: false,
            archive_path: String::new(),
        };
        logs.push(LogLine {
            time: now_time(),
            source: "app".into(),
            level: LogLevel::Info,
            message: format!(
                "BootCrate {} prêt — profils: {}",
                env!("CARGO_PKG_VERSION"),
                store::profiles_dir().display()
            ),
        });
        Self {
            store,
            selected,
            tab: Tab::Editor,
            logs,
            bus,
            rx,
            job: None,
            progress: None,
            toast: None,
            dirty: false,
            export,
            install,
            github,
            editor: EditorUi {
                new_kind: if cfg!(windows) {
                    ActionKind::Winget
                } else {
                    ActionKind::Apt
                },
                search: String::new(),
                filter: ActionFilter::All,
                expanded: None,
                add_open: false,
            },
            scan: ScanUi::default(),
            onboarding: OnboardingUi::default(),
            placeholder_profile: Profile::new("Aucun profil"),
        }
    }

    pub fn has_profiles(&self) -> bool {
        !self.store.profiles.is_empty()
    }

    pub fn current_profile(&self) -> &Profile {
        self.store
            .profiles
            .get(self.selected)
            .unwrap_or(&self.placeholder_profile)
    }

    /// Create a profile, select it and persist immediately. Used by the
    /// first-run tutorial and by the sidebar "Nouveau profil" action.
    pub fn create_profile(&mut self, name: impl Into<String>, os: OsTarget) {
        let name = name.into();
        let name = name.trim();
        let name = if name.is_empty() { "Mon profil" } else { name };
        let mut profile = Profile::new(name);
        profile.os = os;
        self.store.profiles.push(profile);
        self.selected = self.store.profiles.len() - 1;
        self.export.file_name = self
            .store
            .profiles
            .last()
            .map(default_export_name)
            .unwrap_or_else(|| "bootcrate.bcrate.tar.zst".to_string());
        self.editor.expanded = None;
        self.tab = Tab::Editor;
        self.dirty = true;
        self.save_store();
    }

    pub fn select_profile(&mut self, index: usize) {
        if index < self.store.profiles.len() {
            self.selected = index;
            if let Some(profile) = self.store.profiles.get(index) {
                self.export.file_name = default_export_name(profile);
            }
        }
    }

    pub fn save_store(&mut self) -> bool {
        match store::save(&self.store) {
            Ok(()) => {
                self.dirty = false;
                self.log(
                    "store",
                    LogLevel::Success,
                    format!("Profils enregistrés dans {}", store::config_dir().display()),
                );
                true
            }
            Err(err) => {
                self.log(
                    "store",
                    LogLevel::Error,
                    format!("Enregistrement impossible: {err:#}"),
                );
                false
            }
        }
    }

    pub fn log(&self, source: &str, level: LogLevel, message: impl Into<String>) {
        self.bus.log(source, level, message);
    }

    pub fn start_job(&mut self, label: impl Into<String>) -> bool {
        if self.job.is_some() {
            self.log(
                "app",
                LogLevel::Warn,
                "Une tâche est déjà en cours, attendez sa fin.",
            );
            return false;
        }
        let label = label.into();
        self.job = Some(JobState {
            label: label.clone(),
            started: Instant::now(),
        });
        self.progress = None;
        self.log("app", LogLevel::Info, format!("▶ {label}"));
        true
    }

    pub fn is_busy(&self) -> bool {
        self.job.is_some()
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        let mut pulled_profile = None;
        while let Ok(event) = self.rx.try_recv() {
            match event {
                BusEvent::Log {
                    source,
                    level,
                    message,
                } => {
                    self.logs.push(LogLine {
                        time: now_time(),
                        source,
                        level,
                        message,
                    });
                }
                BusEvent::Progress {
                    source,
                    label,
                    done,
                    total,
                    bytes_done,
                    bytes_total,
                    output_bytes,
                    file,
                } => {
                    self.progress = Some(ProgressUi {
                        source,
                        label,
                        done,
                        total,
                        bytes_done,
                        bytes_total,
                        output_bytes,
                        file,
                        updated: Some(Instant::now()),
                    });
                }
                BusEvent::ActionState {
                    index,
                    state,
                    message,
                } => {
                    if index < self.install.statuses.len() {
                        self.install.statuses[index] = state;
                        self.install.messages[index] = message;
                    }
                }
                BusEvent::Exported { path, size } => {
                    self.export.last_output = Some(path.clone());
                    self.export.last_size = size;
                    if let Some(parent) = path.parent() {
                        self.store.settings.last_export_dir = parent.to_string_lossy().to_string();
                    }
                    self.store.settings.compression_level = self.export.compression_level;
                    let _ = store::save(&self.store);
                }
                BusEvent::Inspected {
                    manifest,
                    temp_dir,
                    archive_path,
                } => {
                    self.install.statuses =
                        vec![Default::default(); manifest.profile.actions.len()];
                    self.install.messages = vec![String::new(); manifest.profile.actions.len()];
                    self.install.manifest = Some(*manifest);
                    self.install.temp_dir = Some(temp_dir);
                    self.install.loaded_archive = Some(archive_path.clone());
                    self.install.reveal_base = Some(archive_path.clone());
                    self.install.archive_path = archive_path.to_string_lossy().to_string();
                    self.store.settings.last_archive = self.install.archive_path.clone();
                    let _ = store::save(&self.store);
                    self.tab = Tab::Install;
                }
                BusEvent::PulledProfile { profile } => {
                    pulled_profile = Some(*profile);
                }
                BusEvent::Scanned { report } => {
                    let report = *report;
                    self.scan.section = report.first_section().unwrap_or(ScanSection::Software);
                    self.scan.report = Some(report);
                    self.scan.open = true;
                }
                BusEvent::Done {
                    source,
                    ok,
                    message,
                } => {
                    self.job = None;
                    self.progress = None;
                    self.toast = Some(Toast {
                        message: message.clone(),
                        level: if ok {
                            LogLevel::Success
                        } else {
                            LogLevel::Error
                        },
                        at: Instant::now(),
                    });
                    if ok {
                        self.log(&source, LogLevel::Success, message);
                    } else {
                        self.log(&source, LogLevel::Error, message);
                    }
                    if source == "export" || source == "github" {
                        self.store.settings.compression_level = self.export.compression_level;
                        let _ = store::save(&self.store);
                    }
                }
            }
        }
        if let Some(mut profile) = pulled_profile {
            if profile.id.trim().is_empty()
                || self.store.profiles.iter().any(|p| p.id == profile.id)
            {
                profile.id = format!("profile-{}", crate::model::now_millis());
            }
            profile.touch();
            let name = profile.name.clone();
            self.store.profiles.push(profile);
            self.selected = self.store.profiles.len() - 1;
            let _ = store::save(&self.store);
            self.log(
                "github",
                LogLevel::Success,
                format!("Profil « {name} » importé depuis GitHub."),
            );
            self.tab = Tab::Editor;
        }
        if self.logs.len() > 4000 {
            let excess = self.logs.len() - 4000;
            self.logs.drain(..excess);
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (save, tab1, tab2, tab3, tab4) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::Num1),
                i.key_pressed(egui::Key::Num2),
                i.key_pressed(egui::Key::Num3),
                i.key_pressed(egui::Key::Num4),
            )
        });
        if save {
            self.save_store();
        }
        if tab1 {
            self.tab = Tab::Editor;
        }
        if tab2 {
            self.tab = Tab::System;
        }
        if tab3 {
            self.tab = Tab::Export;
        }
        if tab4 {
            self.tab = Tab::Install;
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        for file in dropped {
            let Some(path) = file.path else { continue };
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if name.ends_with(".bcrate") || name.ends_with(".zst") || name.ends_with(".tar") {
                self.install.archive_path = path.to_string_lossy().to_string();
                self.tab = Tab::Install;
                self.log(
                    "app",
                    LogLevel::Info,
                    format!("Archive déposée: {}", path.display()),
                );
            } else if name.ends_with(".json") {
                self.log(
                    "app",
                    LogLevel::Warn,
                    format!(
                        "Fichier JSON déposé ({}) — utilisez l'onglet GitHub ou l'éditeur pour l'importer.",
                        path.display()
                    ),
                );
            }
        }
    }

    pub fn github_config(&self) -> GithubConfig {
        GithubConfig {
            token: self.github.token.clone(),
            owner: self.github.owner.clone(),
            repo: self.github.repo.clone(),
            branch: self.github.branch.clone(),
        }
    }

    pub fn sync_settings_to_store(&mut self) {
        self.store.settings.github_owner = self.github.owner.clone();
        self.store.settings.github_repo = self.github.repo.clone();
        self.store.settings.github_branch = self.github.branch.clone();
        self.store.settings.github_path = self.github.path.clone();
        self.store.settings.last_archive = self.install.archive_path.clone();
        self.store.settings.compression_level = self.export.compression_level;
    }

    pub fn export_request(&self) -> Option<ExportRequest> {
        if self.export.file_name.trim().is_empty() {
            return None;
        }
        let dir = crate::core::util::expand_home(&self.export.output_dir);
        let mut name = self.export.file_name.trim().to_string();
        if !name.ends_with(".bcrate") && !name.ends_with(".zst") {
            name.push_str(".bcrate");
        }
        let output = dir.join(name);
        let mut req = ExportRequest::new(self.current_profile().clone(), output);
        req.offline = self.export.offline;
        req.compression_level = self.export.compression_level;
        req.password = if self.export.encrypt {
            Some(self.export.password.clone())
        } else {
            None
        };
        Some(req)
    }

    pub fn reveal_install_dir(&self) {
        if let Some(dir) = &self.install.reveal_base {
            let _ = crate::core::util::open_in_file_manager(dir, false);
        }
    }

    pub fn start_scan(&mut self) {
        if !self.has_profiles() {
            return;
        }
        if self.is_busy() {
            self.log(
                "scan",
                LogLevel::Warn,
                "Une tâche est déjà en cours, attendez sa fin avant de scanner.",
            );
            return;
        }
        self.scan.open = true;
        self.scan.report = None;
        let bus = self.bus.clone();
        if !self.start_job("Scan de cette machine") {
            return;
        }
        std::thread::spawn(move || {
            let report = crate::core::scan::scan_system(&bus);
            bus.send(BusEvent::Scanned {
                report: Box::new(report),
            });
            bus.done("scan", true, "Scan terminé.");
        });
    }

    pub fn apply_scan_selection(&mut self) {
        if !self.has_profiles() {
            return;
        }
        let Some(report) = self.scan.report.as_ref() else {
            return;
        };
        let apply = {
            let profile = &self.store.profiles[self.selected];
            crate::core::scan::build_actions(report, profile)
        };
        if apply.actions.is_empty() {
            let message = if apply.skipped > 0 {
                "Tous les éléments sélectionnés sont déjà présents dans ce profil."
            } else {
                "Aucun élément sélectionné."
            };
            self.toast = Some(Toast {
                message: message.to_string(),
                level: LogLevel::Warn,
                at: Instant::now(),
            });
            return;
        }
        let added = apply.actions.len();
        let skipped = apply.skipped;
        {
            let profile = &mut self.store.profiles[self.selected];
            profile.actions.extend(apply.actions);
            profile.touch();
        }
        self.dirty = true;
        self.editor.expanded = None;
        self.scan.open = false;
        self.scan.report = None;
        self.scan.search.clear();
        self.save_store();
        let message = if skipped > 0 {
            format!("{added} élément(s) ajouté(s) ({skipped} déjà présent(s)).")
        } else {
            format!("{added} élément(s) ajouté(s) au profil.")
        };
        self.log(
            "scan",
            LogLevel::Success,
            format!("{message} Exportez hors ligne pour copier les fichiers locaux."),
        );
        self.toast = Some(Toast {
            message,
            level: LogLevel::Success,
            at: Instant::now(),
        });
    }

    pub fn start_export(&mut self) {
        let Some(req) = self.export_request() else {
            self.log("export", LogLevel::Error, "Nom de fichier vide.");
            return;
        };
        if self.export.encrypt {
            if self.export.password.is_empty() {
                self.log("export", LogLevel::Error, "Mot de passe vide.");
                return;
            }
            if self.export.password != self.export.confirm {
                self.log(
                    "export",
                    LogLevel::Error,
                    "Les mots de passe ne correspondent pas.",
                );
                return;
            }
        }
        self.sync_settings_to_store();
        let _ = store::save(&self.store);
        let bus = self.bus.clone();
        if !self.start_job("Création de l'archive") {
            return;
        }
        std::thread::spawn(move || match archive::export(&req, &bus) {
            Ok(outcome) => {
                bus.done(
                    "export",
                    true,
                    format!(
                        "Archive prête: {} ({})",
                        outcome.path.display(),
                        format_bytes(outcome.size)
                    ),
                );
            }
            Err(err) => {
                bus.error("export", format!("{err:#}"));
                bus.done("export", false, format!("Export échoué: {err:#}"));
            }
        });
    }

    pub fn start_inspect(&mut self) {
        let path = crate::core::util::expand_home(&self.install.archive_path);
        if !path.is_file() {
            self.log(
                "install",
                LogLevel::Error,
                format!("Archive introuvable: {}", path.display()),
            );
            return;
        }
        let password = if self.install.password.is_empty() {
            None
        } else {
            Some(self.install.password.clone())
        };
        let bus = self.bus.clone();
        self.install.manifest = None;
        self.install.temp_dir = None;
        if !self.start_job("Chargement de l'archive") {
            return;
        }
        std::thread::spawn(
            move || match archive::inspect(&path, password.as_deref(), &bus) {
                Ok(outcome) => {
                    bus.send(BusEvent::Inspected {
                        manifest: Box::new(outcome.manifest),
                        temp_dir: outcome.temp_dir,
                        archive_path: outcome.archive_path.clone(),
                    });
                    bus.done(
                        "install",
                        true,
                        format!("Profil chargé: {}", outcome.archive_path.display()),
                    );
                }
                Err(err) => {
                    bus.error("install", format!("{err:#}"));
                    bus.done("install", false, format!("Chargement échoué: {err:#}"));
                }
            },
        );
    }

    pub fn start_install_all(&mut self) {
        let Some(manifest) = self.install.manifest.clone() else {
            self.log("install", LogLevel::Error, "Aucune archive chargée.");
            return;
        };
        if !manifest.profile.os.matches_current() {
            self.log(
                "install",
                LogLevel::Warn,
                format!(
                    "Ce profil cible {} alors que cette machine est sous {}.",
                    manifest.profile.os.label(),
                    crate::platforms::current_os_label()
                ),
            );
        }
        self.install.reset_statuses();
        let base = self.install.base_dir();
        let actions = manifest.profile.actions.clone();
        let bus = self.bus.clone();
        if !self.start_job("Installation du profil") {
            return;
        }
        std::thread::spawn(move || {
            crate::core::actions::run_all(&actions, base.as_deref(), &bus);
        });
    }

    pub fn start_install_one(&mut self, index: usize) {
        let Some(manifest) = self.install.manifest.clone() else {
            return;
        };
        let Some(action) = manifest.profile.actions.get(index).cloned() else {
            return;
        };
        let base = self.install.base_dir();
        let bus = self.bus.clone();
        if !self.start_job(format!("Action #{}", index + 1)) {
            return;
        }
        std::thread::spawn(move || {
            crate::core::actions::run_one(index, &action, base.as_deref(), &bus);
        });
    }

    pub fn start_github_push_profile(&mut self) {
        let profile = self.current_profile().clone();
        let bytes = match serde_json::to_vec_pretty(&profile) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.log("github", LogLevel::Error, format!("Sérialisation: {err}"));
                return;
            }
        };
        let cfg = self.github_config();
        let base = self.github.path.trim().trim_end_matches('/');
        let file_name = format!("{}.json", crate::model::slugify(&profile.name));
        let repo_path = if base.is_empty() {
            file_name
        } else {
            format!("{base}/{file_name}")
        };
        self.sync_settings_to_store();
        let _ = store::save(&self.store);
        let bus = self.bus.clone();
        if !self.start_job("Envoi du profil vers GitHub") {
            return;
        }
        std::thread::spawn(move || {
            match crate::github::push_file(
                &cfg,
                &repo_path,
                &bytes,
                &format!("BootCrate: mise à jour du profil {}", profile.name),
            ) {
                Ok(commit) => bus.done(
                    "github",
                    true,
                    format!("Profil envoyé ({repo_path}, commit {commit})."),
                ),
                Err(err) => {
                    bus.error("github", format!("{err:#}"));
                    bus.done("github", false, format!("Envoi échoué: {err:#}"));
                }
            }
        });
    }

    pub fn start_github_pull_profile(&mut self) {
        let cfg = self.github_config();
        let base = self.github.path.trim().trim_end_matches('/');
        let file_name = format!(
            "{}.json",
            crate::model::slugify(&self.current_profile().name)
        );
        let repo_path = if base.is_empty() {
            file_name
        } else {
            format!("{base}/{file_name}")
        };
        let bus = self.bus.clone();
        if !self.start_job("Récupération du profil depuis GitHub") {
            return;
        }
        std::thread::spawn(move || match crate::github::pull_file(&cfg, &repo_path) {
            Ok(bytes) => match serde_json::from_slice::<Profile>(&bytes) {
                Ok(profile) => {
                    bus.send(BusEvent::PulledProfile {
                        profile: Box::new(profile),
                    });
                    bus.done("github", true, "Profil récupéré depuis GitHub.".to_string());
                }
                Err(err) => {
                    bus.error("github", format!("JSON invalide: {err}"));
                    bus.done(
                        "github",
                        false,
                        "Le fichier distant n'est pas un profil BootCrate.",
                    );
                }
            },
            Err(err) => {
                bus.error("github", format!("{err:#}"));
                bus.done("github", false, format!("Récupération échouée: {err:#}"));
            }
        });
    }

    pub fn start_github_push_archive(&mut self) {
        let path = crate::core::util::expand_home(&self.github.archive_path);
        if !path.is_file() {
            self.log(
                "github",
                LogLevel::Error,
                format!("Archive introuvable: {}", path.display()),
            );
            return;
        }
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.log("github", LogLevel::Error, format!("Lecture: {err}"));
                return;
            }
        };
        let cfg = self.github_config();
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive.bcrate")
            .to_string();
        let base = self.github.path.trim().trim_end_matches('/');
        let repo_path = if base.is_empty() {
            file_name.clone()
        } else {
            format!("{base}/{file_name}")
        };
        let bus = self.bus.clone();
        if !self.start_job("Envoi de l'archive vers GitHub") {
            return;
        }
        std::thread::spawn(move || {
            match crate::github::push_file(
                &cfg,
                &repo_path,
                &bytes,
                &format!("BootCrate: archive {file_name}"),
            ) {
                Ok(commit) => bus.done(
                    "github",
                    true,
                    format!("Archive envoyée ({repo_path}, commit {commit})."),
                ),
                Err(err) => {
                    bus.error("github", format!("{err:#}"));
                    bus.done("github", false, format!("Envoi échoué: {err:#}"));
                }
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);
        self.poll_events(ctx);
        ui::show(self, ctx);
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.dirty {
            let _ = store::save(&self.store);
        }
    }
}

pub fn default_export_name(profile: &Profile) -> String {
    // Compact, portable name derived from the meaningful part of the profile
    // label: "Mon Setup Dev Windows" → "dev-windows.bootcrate.tar.zst".
    const NOISE: [&str; 7] = ["mon", "ma", "mes", "le", "la", "les", "setup"];
    let words: Vec<String> = profile
        .name
        .split_whitespace()
        .map(crate::model::slugify)
        .filter(|word| !word.is_empty() && !NOISE.contains(&word.as_str()))
        .collect();
    let base = if words.len() >= 2 {
        words[words.len() - 2..].join("-")
    } else if let Some(word) = words.first() {
        word.clone()
    } else {
        "bootcrate".to_string()
    };
    format!("{base}.bootcrate.tar.zst")
}

fn now_time() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

pub fn human_duration(d: Duration) -> String {
    let secs = d.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    }
}
