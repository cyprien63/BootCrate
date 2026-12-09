//! HTTP downloads with progress reporting, used both by install actions and
//! by the offline export (where files are fetched in parallel).

use crate::core::events::Bus;
use crate::core::util::{ensure_parent, sha256_file};
use anyhow::{bail, Context, Result};
use futures::stream::{self, StreamExt};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

pub fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(format!(
            "BootCrate/{} (+https://github.com/cyprien63/BootCrate)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(25))
        .timeout(Duration::from_secs(60 * 30))
        .build()
        .context("création du client HTTP")
}

/// Download `url` with an optional bearer token. The token is only used for
/// resolved GitHub asset URLs, never for arbitrary user URLs.
pub async fn download_one_auth(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    bus: &Bus,
    source: &str,
    label: &str,
    bearer: Option<&str>,
) -> Result<(u64, String)> {
    ensure_parent(dest)?;
    let mut request = client.get(url);
    if let Some(token) = bearer {
        request = request.header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = request
        .send()
        .await
        .with_context(|| format!("téléchargement de {url}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let snippet = body.chars().take(300).collect::<String>();
        bail!("HTTP {status} pour {url} — {snippet}");
    }
    let total = response.content_length().unwrap_or(0);
    bus.log(
        source,
        crate::core::events::LogLevel::Info,
        format!(
            "Téléchargement: {label} ({})",
            if total > 0 {
                crate::core::util::format_bytes(total)
            } else {
                "taille inconnue".into()
            }
        ),
    );

    let mut response = response;
    let partial = dest.with_file_name(format!(
        ".{}.part",
        dest.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download")
    ));
    let mut file = tokio::fs::File::create(&partial)
        .await
        .with_context(|| format!("création de {}", partial.display()))?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    let result: Result<()> = async {
        while let Some(chunk) = response.chunk().await.context("lecture du flux HTTP")? {
            file.write_all(&chunk).await?;
            hasher.update(&chunk);
            done += chunk.len() as u64;
            if last_emit.elapsed() >= Duration::from_millis(150) {
                bus.progress(source, label.to_string(), done, total);
                last_emit = Instant::now();
            }
        }
        file.flush().await?;
        Ok(())
    }
    .await;

    if let Err(err) = result {
        drop(file);
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(err);
    }
    drop(file);
    bus.progress(source, label.to_string(), done, total.max(done));
    tokio::fs::rename(&partial, dest)
        .await
        .with_context(|| format!("finalisation de {}", dest.display()))?;
    Ok((done, hex::encode(hasher.finalize())))
}

/// Blocking download with an optional bearer token (GitHub release assets).
pub fn download_blocking_auth(
    url: &str,
    dest: &Path,
    bus: &Bus,
    source: &str,
    label: &str,
    bearer: Option<&str>,
) -> Result<(u64, String)> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("création du runtime tokio")?;
    runtime.block_on(async {
        let client = http_client()?;
        download_one_auth(&client, url, dest, bus, source, label, bearer).await
    })
}

#[derive(Clone, Debug)]
pub enum FetchSource {
    Url(String),
    Local(PathBuf),
}

#[derive(Clone, Debug)]
pub struct FetchJob {
    /// Index of the action this file belongs to.
    pub action_index: usize,
    pub source: FetchSource,
    /// Absolute destination on disk.
    pub dest: PathBuf,
    /// Relative path recorded in the manifest (`packages/...`).
    pub rel_path: String,
    /// `package`, `asset` or `script`.
    pub kind: String,
    pub label: String,
    /// Optional bearer token, only for resolved GitHub release assets.
    pub auth_token: Option<String>,
}

#[derive(Clone, Debug)]
pub struct FetchOutcome {
    pub action_index: usize,
    pub rel_path: String,
    pub kind: String,
    pub size: u64,
    pub sha256: String,
    pub source_url: String,
    pub original_name: String,
}

/// Download/copy every job with a bounded concurrency, then return the
/// outcomes in completion order. Any failure aborts the offline export.
pub async fn fetch_all(jobs: Vec<FetchJob>, bus: Bus) -> Result<Vec<FetchOutcome>> {
    if jobs.is_empty() {
        return Ok(Vec::new());
    }
    let total = jobs.len() as u64;
    let client = http_client()?;
    let stream = stream::iter(jobs.into_iter().map(|job| {
        let client = client.clone();
        let bus = bus.clone();
        async move {
            let source_url = match &job.source {
                FetchSource::Url(url) => url.clone(),
                FetchSource::Local(_) => String::new(),
            };
            let original_name = job
                .dest
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();
            bus.progress(
                "export",
                format!("Préparation hors ligne: {}", job.label),
                0,
                total,
            );
            let result = match &job.source {
                FetchSource::Url(url) => {
                    download_one_auth(
                        &client,
                        url,
                        &job.dest,
                        &bus,
                        "export",
                        &job.label,
                        job.auth_token.as_deref(),
                    )
                    .await
                }
                FetchSource::Local(path) => {
                    let path = path.clone();
                    let dest = job.dest.clone();
                    let label = job.label.clone();
                    tokio::task::spawn_blocking(move || -> Result<(u64, String)> {
                        if !path.is_file() {
                            bail!("fichier local introuvable: {}", path.display());
                        }
                        ensure_parent(&dest)?;
                        std::fs::copy(&path, &dest).with_context(|| {
                            format!(
                                "copie de {} vers {} ({label})",
                                path.display(),
                                dest.display()
                            )
                        })?;
                        let (size, sha) = sha256_file(&dest)?;
                        bus.log(
                            "export",
                            crate::core::events::LogLevel::Info,
                            format!("Copié hors ligne: {} ({label})", path.display()),
                        );
                        Ok((size, sha))
                    })
                    .await
                    .context("tâche de copie interrompue")?
                }
            };
            result.map(|(size, sha256)| FetchOutcome {
                action_index: job.action_index,
                rel_path: job.rel_path,
                kind: job.kind,
                size,
                sha256,
                source_url,
                original_name,
            })
        }
    }))
    .buffer_unordered(4);

    let results: Vec<Result<FetchOutcome, (String, anyhow::Error)>> = stream
        .map(|r| r.map_err(|e| (String::new(), e)))
        .collect()
        .await;

    let mut outcomes = Vec::new();
    let mut failures = Vec::new();
    for result in results {
        match result {
            Ok(outcome) => {
                outcomes.push(outcome);
                bus.progress(
                    "export",
                    format!("{}/{} fichiers prêts", outcomes.len(), total),
                    outcomes.len() as u64,
                    total,
                );
            }
            Err((_, err)) => failures.push(err),
        }
    }
    if let Some(err) = failures.into_iter().next() {
        return Err(err.context("échec de la préparation hors ligne"));
    }
    Ok(outcomes)
}

/// Download a file without progress events (used for tiny GitHub payloads).
#[allow(dead_code)]
pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("GET {url}"))?;
    if !response.status().is_success() {
        bail!("HTTP {} pour {}", response.status(), url);
    }
    Ok(response.bytes().await?.to_vec())
}
