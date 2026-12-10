//! `.bcrate` archive engine: tar + zstd + optional chunked encryption.
//!
//! Archive layout:
//!
//! ```text
//! manifest.json
//! assets/...       wallpapers, dotfiles
//! packages/...     installers, AppImages, scripts downloaded for offline use
//! ```

use crate::core::crypto::EncryptWriter;
use crate::core::download::{fetch_all, FetchJob, FetchSource};
use crate::core::events::Bus;
use crate::core::util::{ensure_parent, expand_home, filename_from_url, format_bytes, unique_name};
use crate::model::{
    ArtifactSource, BundledFile, ExportMode, Manifest, Profile, ARCHIVE_EXTENSION, MANIFEST_FILE,
    MANIFEST_SCHEMA,
};
use anyhow::{bail, Context, Result};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub profile: Profile,
    pub output_path: PathBuf,
    pub offline: bool,
    pub password: Option<String>,
    pub compression_level: i32,
}

impl ExportRequest {
    pub fn new(profile: Profile, output_path: PathBuf) -> Self {
        Self {
            profile,
            output_path,
            offline: false,
            password: None,
            compression_level: 10,
        }
    }
}

#[derive(Debug)]
pub struct ExportOutcome {
    pub path: PathBuf,
    pub size: u64,
    #[allow(dead_code)]
    pub manifest: Manifest,
}

#[derive(Debug)]
pub struct InspectOutcome {
    pub manifest: Manifest,
    pub temp_dir: TempDir,
    pub archive_path: PathBuf,
}

/// Output writer that keeps an atomic count of the bytes actually flushed.
struct CountingWriter<W> {
    inner: W,
    count: Arc<AtomicU64>,
}

impl<W> CountingWriter<W> {
    fn new(inner: W, count: Arc<AtomicU64>) -> Self {
        Self { inner, count }
    }

    fn into_inner(self) -> W {
        self.inner
    }
}

impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.count.fetch_add(written as u64, Ordering::Relaxed);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Reader wrapper that reports real byte progress while tar reads a file.
struct ProgressReader<'a> {
    inner: &'a mut std::fs::File,
    read: u64,
    size: u64,
    base_bytes: u64,
    total_bytes: u64,
    file: String,
    done_files: u64,
    total_files: u64,
    output_bytes: Arc<AtomicU64>,
    bus: Bus,
    last_report: Instant,
}

impl Read for ProgressReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        let now = Instant::now();
        let finished = n == 0 || self.read >= self.size;
        if finished || now.duration_since(self.last_report) >= Duration::from_millis(120) {
            self.last_report = now;
            self.bus.progress_bytes(
                "export",
                "Création de l'archive",
                self.done_files,
                self.total_files,
                self.base_bytes + self.read.min(self.size),
                self.total_bytes,
                self.output_bytes.load(Ordering::Relaxed),
                Some(self.file.clone()),
            );
        }
        Ok(n)
    }
}

pub fn export(req: &ExportRequest, bus: &Bus) -> Result<ExportOutcome> {
    let mode = if req.offline {
        ExportMode::Offline
    } else {
        ExportMode::Online
    };
    let mut profile = req.profile.clone();
    profile.touch();

    let output = normalize_archive_path(&req.output_path);
    ensure_parent(&output)?;
    let work_root = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(work_root).ok();
    let staging = tempfile::Builder::new()
        .prefix(".bootcrate-stage-")
        .tempdir_in(work_root)
        .context("création du dossier de préparation")?;

    bus.info(
        "export",
        format!(
            "Export du profil « {} » en mode {}",
            profile.name,
            mode.label()
        ),
    );

    let mut manifest = Manifest::new(profile.clone(), mode);

    if req.offline {
        let (packages, assets) = prepare_offline(&mut profile, staging.path(), bus)?;
        manifest.packages = packages;
        manifest.assets = assets;
    } else {
        // Online mode keeps URLs and local paths; no binary is bundled.
        bus.info(
            "export",
            "Mode en ligne: aucune ressource n'est téléchargée.",
        );
    }
    manifest.profile = profile;

    // Write manifest first so it is the first tar entry and can be read quickly.
    let manifest_path = staging.path().join(MANIFEST_FILE);
    let json = serde_json::to_vec_pretty(&manifest).context("sérialisation du manifeste")?;
    std::fs::write(&manifest_path, &json).context("écriture du manifeste")?;

    let files = walk_files(staging.path())?;
    let total = files.len() as u64 + 1;
    let manifest_size = std::fs::metadata(&manifest_path)
        .map(|meta| meta.len())
        .unwrap_or(0);
    let total_bytes = files.iter().fold(manifest_size, |acc, rel| {
        if rel == Path::new(MANIFEST_FILE) {
            acc
        } else {
            acc + std::fs::metadata(staging.path().join(rel))
                .map(|meta| meta.len())
                .unwrap_or(0)
        }
    });
    bus.progress_bytes(
        "export",
        "Création de l'archive",
        0,
        total,
        0,
        total_bytes,
        0,
        Some(MANIFEST_FILE.to_string()),
    );

    let partial = output.with_file_name(format!(
        ".{}.part",
        output
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archive")
    ));
    if partial.exists() {
        let _ = std::fs::remove_file(&partial);
    }
    let file = std::fs::File::create(&partial)
        .with_context(|| format!("création de {}", partial.display()))?;
    // Count the raw bytes written to the `.part` file: this is the real
    // compressed (and optionally encrypted) size shown in the progress card.
    let output_bytes = Arc::new(AtomicU64::new(0));
    let buffered = std::io::BufWriter::new(CountingWriter::new(file, output_bytes.clone()));
    let encrypt = EncryptWriter::new(buffered, req.password.as_deref().filter(|p| !p.is_empty()))
        .context("initialisation du conteneur chiffré")?;
    let level = req.compression_level.clamp(1, 19);
    let zstd = zstd::stream::write::Encoder::new(encrypt, level)
        .context("initialisation du compresseur zstd")?;
    let mut tar = tar::Builder::new(zstd);
    tar.mode(tar::HeaderMode::Deterministic);

    tar.append_path_with_name(&manifest_path, MANIFEST_FILE)
        .context("ajout du manifeste à l'archive")?;
    let mut bytes_done = manifest_size;
    bus.progress_bytes(
        "export",
        "Création de l'archive",
        1,
        total,
        bytes_done,
        total_bytes,
        output_bytes.load(Ordering::Relaxed),
        Some(MANIFEST_FILE.to_string()),
    );

    for (i, rel) in files.iter().enumerate() {
        if rel == Path::new(MANIFEST_FILE) {
            continue;
        }
        let abs = staging.path().join(rel);
        let mut input =
            std::fs::File::open(&abs).with_context(|| format!("ouverture de {}", abs.display()))?;
        let meta = input
            .metadata()
            .with_context(|| format!("lecture des métadonnées de {}", abs.display()))?;
        let size = meta.len();
        let mut header = tar::Header::new_gnu();
        header.set_metadata(&meta);
        // Deterministic archives do not leak the local user/group ids.
        header.set_uid(0);
        header.set_gid(0);

        let mut reader = ProgressReader {
            inner: &mut input,
            read: 0,
            size,
            base_bytes: bytes_done,
            total_bytes,
            file: rel.display().to_string(),
            done_files: (i + 2) as u64,
            total_files: total,
            output_bytes: output_bytes.clone(),
            bus: bus.clone(),
            last_report: Instant::now(),
        };
        tar.append_data(&mut header, rel, &mut reader)
            .with_context(|| format!("ajout de {} à l'archive", rel.display()))?;
        bytes_done += size;
        bus.progress_bytes(
            "export",
            "Création de l'archive",
            (i + 2) as u64,
            total,
            bytes_done,
            total_bytes,
            output_bytes.load(Ordering::Relaxed),
            Some(rel.display().to_string()),
        );
    }

    bus.progress_bytes(
        "export",
        "Finalisation de l'archive",
        total,
        total,
        bytes_done,
        total_bytes,
        output_bytes.load(Ordering::Relaxed),
        Some("flush et synchronisation du fichier".to_string()),
    );
    tar.finish().context("finalisation du tar")?;
    let zstd = tar.into_inner().context("récupération du compresseur")?;
    let encrypt = zstd.finish().context("finalisation de zstd")?;
    let buffered = encrypt.finish().context("finalisation du chiffrement")?;
    let file = buffered
        .into_inner()
        .map_err(|error| anyhow::anyhow!("flush du fichier de sortie: {error}"))?;
    let file = file.into_inner();
    file.sync_all().ok();
    drop(file);

    if output.exists() {
        std::fs::remove_file(&output).ok();
    }
    std::fs::rename(&partial, &output)
        .with_context(|| format!("déplacement de l'archive vers {}", output.display()))?;
    bus.progress_bytes(
        "export",
        "Archive finalisée",
        total,
        total,
        bytes_done,
        total_bytes,
        output_bytes.load(Ordering::Relaxed),
        Some(output.display().to_string()),
    );

    let size = std::fs::metadata(&output)
        .map(|m| m.len())
        .unwrap_or_default();
    bus.success(
        "export",
        format!(
            "Archive créée: {} ({})",
            output.display(),
            format_bytes(size)
        ),
    );
    bus.send(crate::core::events::BusEvent::Exported {
        path: output.clone(),
        size,
    });
    Ok(ExportOutcome {
        path: output,
        size,
        manifest,
    })
}

/// Force the `.bcrate` extension unless the user already picked a recognized
/// extension.
pub fn normalize_archive_path(path: &Path) -> PathBuf {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext)
            if ext.eq_ignore_ascii_case(ARCHIVE_EXTENSION)
                || ext.eq_ignore_ascii_case("zst")
                || ext.eq_ignore_ascii_case("tar") => {}
        _ => {
            let mut name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("bootcrate")
                .to_string();
            name.push('.');
            name.push_str(ARCHIVE_EXTENSION);
            return path.with_file_name(name);
        }
    }
    path.to_path_buf()
}

// ---------------------------------------------------------------------------
// Offline preparation
// ---------------------------------------------------------------------------

fn bundle_target(action: &crate::model::Action) -> Option<(&'static str, &'static str)> {
    use crate::model::Action;
    match action {
        Action::Installer(_) | Action::AppImage(_) | Action::Script(_) => {
            Some(("packages", "package"))
        }
        Action::FileCopy(_) | Action::Wallpaper(_) => Some(("assets", "asset")),
        _ => None,
    }
}

fn prepare_offline(
    profile: &mut Profile,
    staging: &Path,
    bus: &Bus,
) -> Result<(Vec<BundledFile>, Vec<BundledFile>)> {
    bus.info(
        "export",
        "Préparation hors ligne: téléchargement et copie des ressources…",
    );
    let packages_dir = staging.join("packages");
    let assets_dir = staging.join("assets");
    std::fs::create_dir_all(&packages_dir).ok();
    std::fs::create_dir_all(&assets_dir).ok();

    let mut used_packages = HashSet::new();
    let mut used_assets = HashSet::new();
    let mut jobs = Vec::new();
    let mut skipped_empty = 0usize;

    for (index, action) in profile.actions.iter().enumerate() {
        if !action.options().enabled {
            continue;
        }
        let Some((subdir, kind)) = bundle_target(action) else {
            continue;
        };
        let Some(source) = action.source() else {
            continue;
        };
        match source {
            ArtifactSource::Url { url } if !url.trim().is_empty() => {
                let used = if subdir == "assets" {
                    &mut used_assets
                } else {
                    &mut used_packages
                };
                let name = unique_name(used, &filename_from_url(url));
                let rel = format!("{subdir}/{name}");
                jobs.push(FetchJob {
                    action_index: index,
                    source: FetchSource::Url(url.trim().to_string()),
                    dest: staging.join(&rel),
                    rel_path: rel,
                    kind: kind.to_string(),
                    label: format!("{} · {name}", action.kind_label()),
                    auth_token: None,
                });
            }
            ArtifactSource::Github { repo, asset } if !repo.trim().is_empty() => {
                let resolved = crate::github::release::resolve_latest_asset(
                    repo.trim(),
                    asset,
                    action.asset_hint(),
                )
                .with_context(|| {
                    format!(
                        "action #{}: résolution de la dernière release de {}",
                        index + 1,
                        repo.trim()
                    )
                })?;
                bus.info(
                    "export",
                    format!(
                        "Action #{}: asset GitHub {} ({})",
                        index + 1,
                        resolved.name,
                        format_bytes(resolved.size)
                    ),
                );
                let used = if subdir == "assets" {
                    &mut used_assets
                } else {
                    &mut used_packages
                };
                let name = unique_name(used, &crate::core::util::sanitize_filename(&resolved.name));
                let rel = format!("{subdir}/{name}");
                jobs.push(FetchJob {
                    action_index: index,
                    source: FetchSource::Url(resolved.download_url),
                    dest: staging.join(&rel),
                    rel_path: rel,
                    kind: kind.to_string(),
                    label: format!("{} · {name}", action.kind_label()),
                    auth_token: crate::github::release::github_token(),
                });
            }
            ArtifactSource::Local { path } if !path.trim().is_empty() => {
                let local = expand_home(path);
                let desired = local
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("fichier")
                    .to_string();
                let used = if subdir == "assets" {
                    &mut used_assets
                } else {
                    &mut used_packages
                };
                let name = unique_name(used, &crate::core::util::sanitize_filename(&desired));
                let rel = format!("{subdir}/{name}");
                jobs.push(FetchJob {
                    action_index: index,
                    source: FetchSource::Local(local),
                    dest: staging.join(&rel),
                    rel_path: rel,
                    kind: kind.to_string(),
                    label: format!("{} · {name}", action.kind_label()),
                    auth_token: None,
                });
            }
            ArtifactSource::Url { .. }
            | ArtifactSource::Local { .. }
            | ArtifactSource::Github { .. } => {
                skipped_empty += 1;
            }
            ArtifactSource::Bundled { path } => {
                bus.warn(
                    "export",
                    format!(
                        "Action #{} référence déjà « {path} »: fichier non re-emballé.",
                        index + 1
                    ),
                );
            }
            ArtifactSource::None => {}
        }
    }

    if skipped_empty > 0 {
        bus.warn(
            "export",
            format!(
                "{skipped_empty} action(s) ont une source vide et ne seront pas disponibles hors ligne."
            ),
        );
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .context("création du runtime de téléchargement")?;
    let outcomes = runtime.block_on(fetch_all(jobs, bus.clone()))?;

    let mut packages = Vec::new();
    let mut assets = Vec::new();
    for outcome in outcomes {
        if let Some(action) = profile.actions.get_mut(outcome.action_index) {
            if let Some(source) = action.source_mut() {
                *source = ArtifactSource::Bundled {
                    path: outcome.rel_path.clone(),
                };
            }
        }
        let bundled = BundledFile {
            path: outcome.rel_path.clone(),
            kind: outcome.kind.clone(),
            size: outcome.size,
            sha256: outcome.sha256,
            source_url: outcome.source_url,
            original_name: outcome.original_name,
        };
        if outcome.kind == "asset" {
            assets.push(bundled);
        } else {
            packages.push(bundled);
        }
    }
    packages.sort_by(|a, b| a.path.cmp(&b.path));
    assets.sort_by(|a, b| a.path.cmp(&b.path));
    let bytes = packages
        .iter()
        .chain(assets.iter())
        .map(|f| f.size)
        .sum::<u64>();
    bus.info(
        "export",
        format!(
            "{} fichier(s) empaqueté(s) pour le mode hors ligne ({})",
            packages.len() + assets.len(),
            format_bytes(bytes)
        ),
    );
    Ok((packages, assets))
}

fn walk_files(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in
            std::fs::read_dir(dir).with_context(|| format!("lecture de {}", dir.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            let meta = entry.metadata()?;
            if meta.is_dir() {
                walk(root, &path, out)?;
            } else if meta.is_file() {
                let rel = path
                    .strip_prefix(root)
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|_| path.clone());
                out.push(rel);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

// ---------------------------------------------------------------------------
// Reading / extraction
// ---------------------------------------------------------------------------

pub fn inspect(archive: &Path, password: Option<&str>, bus: &Bus) -> Result<InspectOutcome> {
    let archive = archive.to_path_buf();
    if !archive.is_file() {
        bail!("archive introuvable: {}", archive.display());
    }
    let cache_base = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("BootCrate")
        .join("extracted");
    std::fs::create_dir_all(&cache_base).ok();
    let temp_dir = tempfile::Builder::new()
        .prefix("archive-")
        .tempdir_in(&cache_base)
        .context("création du dossier d'extraction")?;
    let manifest = extract_to(&archive, password, temp_dir.path(), bus)?;
    Ok(InspectOutcome {
        manifest,
        temp_dir,
        archive_path: archive,
    })
}

fn open_payload(path: &Path, password: Option<&str>) -> Result<Box<dyn Read>> {
    let mut file =
        std::fs::File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;
    let mut magic = [0u8; 8];
    let n = file.read(&mut magic).context("lecture de l'en-tête")?;
    if n < 4 {
        bail!("fichier trop court pour être une archive BootCrate");
    }
    file.seek(SeekFrom::Start(0))?;
    if n == 8 && &magic == crate::core::crypto::MAGIC {
        let reader = crate::core::crypto::DecryptReader::new(file, password)?;
        Ok(Box::new(std::io::BufReader::new(reader)))
    } else if magic[..4] == [0x28, 0xB5, 0x2F, 0xFD] {
        // Legacy plain `.tar.zst` without the BootCrate container header.
        Ok(Box::new(std::io::BufReader::new(file)))
    } else {
        bail!("format non reconnu: ce fichier n'est pas une archive BootCrate")
    }
}

pub fn extract_to(
    archive: &Path,
    password: Option<&str>,
    dest: &Path,
    bus: &Bus,
) -> Result<Manifest> {
    std::fs::create_dir_all(dest).with_context(|| format!("création de {}", dest.display()))?;
    let reader = open_payload(archive, password)?;
    let decoder = zstd::stream::read::Decoder::new(reader)
        .context("initialisation du décompresseur zstd (mot de passe invalide ?)")?;
    let mut tar = tar::Archive::new(decoder);
    let entries = tar.entries().context("lecture des entrées tar")?;
    let mut count = 0u64;
    let mut skipped = 0u64;
    for entry in entries {
        let mut entry = entry.context("entrée tar invalide")?;
        let path = entry.path().context("chemin tar invalide")?.to_path_buf();
        if path
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            bus.warn(
                "extract",
                format!("Entrée ignorée (chemin non sécurisé): {}", path.display()),
            );
            skipped += 1;
            continue;
        }
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            bus.warn(
                "extract",
                format!("Lien ignoré (sécurité): {}", path.display()),
            );
            skipped += 1;
            continue;
        }
        if !entry_type.is_file() && !entry_type.is_dir() {
            skipped += 1;
            continue;
        }
        match entry.unpack_in(dest) {
            Ok(true) => {
                count += 1;
                if count % 25 == 0 {
                    bus.progress("extract", "Extraction de l'archive", count, 0);
                }
            }
            Ok(false) => {
                bus.warn(
                    "extract",
                    format!("Entrée refusée (hors du dossier cible): {}", path.display()),
                );
                skipped += 1;
            }
            Err(err) => {
                return Err(err).with_context(|| format!("extraction de {}", path.display()));
            }
        }
    }
    bus.info(
        "extract",
        format!("{count} entrée(s) extraite(s), {skipped} ignorée(s)."),
    );

    let manifest_path = dest.join(MANIFEST_FILE);
    if !manifest_path.is_file() {
        bail!("manifest.json absent de l'archive");
    }
    let json = std::fs::read(&manifest_path).context("lecture du manifeste")?;
    let manifest: Manifest = serde_json::from_slice(&json).context("manifeste JSON invalide")?;
    if manifest.schema > MANIFEST_SCHEMA {
        bus.warn(
            "extract",
            format!(
                "Le manifeste utilise le schéma {} (BootCrate lit le schéma {}). \
                 Certaines options peuvent être ignorées.",
                manifest.schema, MANIFEST_SCHEMA
            ),
        );
    }
    // Cheap integrity check: every bundled path must exist.
    let mut missing = 0;
    for file in manifest.packages.iter().chain(manifest.assets.iter()) {
        let candidate = dest.join(&file.path);
        if !candidate.is_file() {
            missing += 1;
            bus.warn(
                "extract",
                format!("Fichier manquant dans l'archive: {}", file.path),
            );
        }
    }
    if missing == 0 && manifest.mode == ExportMode::Offline {
        bus.success(
            "extract",
            format!(
                "Profil « {} » prêt hors ligne ({} fichier(s), {}).",
                manifest.profile.name,
                manifest.packages.len() + manifest.assets.len(),
                format_bytes(manifest.total_bundled_bytes())
            ),
        );
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::{Bus, BusEvent};
    use crate::model::{Action, ActionKind, ActionOptions, FileCopyAction};

    fn test_profile(asset: &Path) -> Profile {
        let mut profile = Profile::new("Archive test");
        profile.actions.push(Action::FileCopy(FileCopyAction {
            options: ActionOptions::default(),
            source: ArtifactSource::Local {
                path: asset.to_string_lossy().to_string(),
            },
            destination: "~/.config/demo.txt".into(),
            overwrite: true,
            make_executable: false,
        }));
        profile
    }

    #[test]
    fn offline_export_and_inspect_encrypted() {
        let dir = tempfile::tempdir().unwrap();
        let asset = dir.path().join("wallpaper.txt");
        std::fs::write(&asset, b"hello asset").unwrap();
        let profile = test_profile(&asset);
        let output = dir.path().join("out.bcrate");
        let (bus, _rx) = Bus::channel();
        let req = ExportRequest {
            profile,
            output_path: output.clone(),
            offline: true,
            password: Some("test-password".into()),
            compression_level: 3,
        };
        let outcome = export(&req, &bus).unwrap();
        assert!(outcome.path.is_file());
        assert_eq!(outcome.manifest.assets.len(), 1);
        assert_eq!(outcome.manifest.packages.len(), 0);
        let inspected = inspect(&outcome.path, Some("test-password"), &bus).unwrap();
        assert_eq!(inspected.manifest.profile.name, "Archive test");
        assert!(matches!(
            inspected.manifest.profile.actions[0].source(),
            Some(ArtifactSource::Bundled { .. })
        ));
        let bundled = &inspected.manifest.assets[0];
        assert!(inspected.temp_dir.path().join(&bundled.path).is_file());
        assert!(inspect(&outcome.path, Some("bad"), &bus).is_err());
    }

    #[test]
    fn export_reports_real_byte_progress() {
        let dir = tempfile::tempdir().unwrap();
        let asset = dir.path().join("payload.bin");
        let size = 2 * 1024 * 1024;
        std::fs::write(&asset, vec![b'A'; size]).unwrap();
        let output = dir.path().join("progress.bcrate");
        let (bus, rx) = Bus::channel();
        let req = ExportRequest {
            profile: test_profile(&asset),
            output_path: output,
            offline: true,
            password: None,
            compression_level: 5,
        };
        export(&req, &bus).unwrap();

        let mut last = None;
        for event in rx.try_iter() {
            if let BusEvent::Progress {
                source,
                bytes_done,
                bytes_total,
                output_bytes,
                file,
                ..
            } = event
            {
                if source == "export" {
                    last = Some((bytes_done, bytes_total, output_bytes, file));
                }
            }
        }
        let (done, total, output_bytes, file) = last.expect("aucun événement de progression");
        assert!(total as usize >= size, "total={total}");
        assert_eq!(done, total, "la progression doit atteindre 100 %");
        assert!(output_bytes > 0, "aucune taille compressée rapportée");
        assert!(
            (output_bytes as usize) < size,
            "un contenu répétitif doit être compressé: {output_bytes} >= {size}"
        );
        assert!(file.is_some());
    }

    #[test]
    fn online_export_keeps_urls() {
        let dir = tempfile::tempdir().unwrap();
        let mut profile = Profile::new("Online");
        let mut action = Action::default_for(ActionKind::Installer);
        if let Some(source) = action.source_mut() {
            *source = ArtifactSource::Url {
                url: "https://example.invalid/tool.exe".into(),
            };
        }
        profile.actions.push(action);
        let output = dir.path().join("online.bcrate");
        let (bus, _rx) = Bus::channel();
        let req = ExportRequest {
            profile,
            output_path: output,
            offline: false,
            password: None,
            compression_level: 3,
        };
        let outcome = export(&req, &bus).unwrap();
        assert!(outcome.manifest.packages.is_empty());
        assert!(matches!(
            outcome.manifest.profile.actions[0].source(),
            Some(ArtifactSource::Url { .. })
        ));
        let inspected = inspect(&outcome.path, None, &bus).unwrap();
        assert_eq!(inspected.manifest.mode, ExportMode::Online);
    }
}
