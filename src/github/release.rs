//! Resolve an asset from the latest GitHub release of a public repository.
//!
//! The repository can be written as `owner/repo` or as any GitHub URL that
//! contains `github.com/owner/repo` (releases page included). The latest
//! release is queried through the REST API and the best matching asset is
//! selected from its file name, so the same profile keeps working when the
//! project publishes a new version.

use crate::core::download::http_client;
use anyhow::{bail, Context, Result};
use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use std::time::Duration;

const API: &str = "https://api.github.com";

#[derive(Clone, Debug)]
pub struct ReleaseAsset {
    /// File name as published on the release.
    pub name: String,
    /// Direct download URL (`browser_download_url`).
    pub download_url: String,
    /// Size in bytes, when GitHub reports it.
    pub size: u64,
}

/// Parse `owner/repo`, `https://github.com/owner/repo`, a releases URL, or a
/// `git@github.com:owner/repo.git` remote.
pub fn parse_repo(input: &str) -> Result<(String, String)> {
    let raw = input.trim();
    if raw.is_empty() {
        bail!("dépôt GitHub manquant");
    }
    let mut rest = raw;
    if let Some(after) = rest.strip_prefix("git@github.com:") {
        rest = after;
    } else if let Some(pos) = rest.find("github.com/") {
        rest = &rest[pos + "github.com/".len()..];
    } else if rest.starts_with("http://") || rest.starts_with("https://") {
        bail!("URL GitHub attendue (github.com/owner/repo)");
    }
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let rest = rest.trim_start_matches('/').trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let owner = parts.next().unwrap_or("").trim();
    // `owner/repo/...` keeps the first two segments and ignores the rest.
    let repo = parts.next().unwrap_or("").trim();
    if owner.is_empty() || repo.is_empty() {
        bail!("format attendu: owner/repo (ou https://github.com/owner/repo)");
    }
    if !owner
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        || !repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        bail!("nom de dépôt GitHub invalide: {owner}/{repo}");
    }
    Ok((owner.to_string(), repo.to_string()))
}

/// Query the latest release and pick an asset.
///
/// * `wanted` — exact asset name, glob (`*linux*`) or substring; empty means
///   automatic selection.
/// * `extensions` — accepted extensions when `wanted` is empty (for example
///   `["exe"]` for a Windows installer). Empty means any asset.
pub fn resolve_latest_asset(repo: &str, wanted: &str, extensions: &[&str]) -> Result<ReleaseAsset> {
    let (owner, name) = parse_repo(repo)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("création du runtime GitHub")?;
    runtime.block_on(fetch_latest(&owner, &name, wanted, extensions))
}

async fn fetch_latest(
    owner: &str,
    repo: &str,
    wanted: &str,
    extensions: &[&str],
) -> Result<ReleaseAsset> {
    let client = http_client()?;
    let url = format!("{API}/repos/{owner}/{repo}/releases/latest");
    let mut request = client
        .get(url)
        .header(ACCEPT, "application/vnd.github+json")
        .header(
            USER_AGENT,
            format!("BootCrate/{}", env!("CARGO_PKG_VERSION")),
        )
        .header("X-GitHub-Api-Version", "2022-11-28")
        .timeout(Duration::from_secs(60));
    if let Some(token) = github_token() {
        request = request.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = request
        .send()
        .await
        .with_context(|| format!("requête GitHub pour {owner}/{repo}"))?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        bail!("dépôt GitHub {owner}/{repo} introuvable, privé ou sans release publiée");
    }
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("GitHub HTTP {status}: {}", github_error(&text));
    }
    let value: serde_json::Value =
        serde_json::from_str(&text).context("réponse GitHub invalide")?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("latest");
    let assets = value
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|list| parse_assets(list))
        .unwrap_or_default();
    if assets.is_empty() {
        bail!("la dernière release de {owner}/{repo} ({tag}) ne contient aucun asset");
    }
    let index = select_asset(&assets, wanted, extensions)?;
    let asset = assets[index].clone();
    if asset.download_url.trim().is_empty() {
        bail!("asset GitHub « {} » sans URL de téléchargement", asset.name);
    }
    Ok(asset)
}

fn parse_assets(list: &[serde_json::Value]) -> Vec<ReleaseAsset> {
    list.iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(|v| v.as_str())?.to_string();
            let download_url = item
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            Some(ReleaseAsset {
                name,
                download_url,
                size,
            })
        })
        .collect()
}

/// Select the best asset. Public for the unit tests.
pub fn select_asset(assets: &[ReleaseAsset], wanted: &str, extensions: &[&str]) -> Result<usize> {
    if assets.is_empty() {
        bail!("aucun asset à sélectionner");
    }
    let wanted = wanted.trim();
    if !wanted.is_empty() {
        let lower = wanted.to_ascii_lowercase();
        if let Some(index) = assets
            .iter()
            .position(|asset| asset.name.eq_ignore_ascii_case(wanted))
        {
            return Ok(index);
        }
        if let Some(index) = assets
            .iter()
            .position(|asset| wildcard_match(&lower, &asset.name.to_ascii_lowercase()))
        {
            return Ok(index);
        }
        if let Some(index) = assets
            .iter()
            .position(|asset| asset.name.to_ascii_lowercase().contains(&lower))
        {
            return Ok(index);
        }
        bail!(
            "aucun asset ne correspond à « {wanted} ». Disponibles: {}",
            asset_names(assets)
        );
    }

    let mut candidates: Vec<usize> = assets
        .iter()
        .enumerate()
        .filter(|(_, asset)| matches_extensions(&asset.name, extensions))
        .map(|(index, _)| index)
        .collect();
    if candidates.is_empty() {
        if extensions.is_empty() {
            candidates = (0..assets.len()).collect();
        } else {
            let suffix = extensions
                .iter()
                .map(|ext| format!(".{ext}"))
                .collect::<Vec<_>>()
                .join(" / ");
            bail!(
                "aucun asset {suffix} dans la dernière release. Disponibles: {}",
                asset_names(assets)
            );
        }
    }
    candidates.sort_by_key(|&index| {
        (
            std::cmp::Reverse(score_asset(&assets[index])),
            assets[index].name.to_ascii_lowercase(),
        )
    });
    Ok(candidates[0])
}

fn asset_names(assets: &[ReleaseAsset]) -> String {
    assets
        .iter()
        .map(|asset| asset.name.as_str())
        .take(12)
        .collect::<Vec<_>>()
        .join(", ")
}

fn matches_extensions(name: &str, extensions: &[&str]) -> bool {
    if extensions.is_empty() {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    extensions.iter().any(|ext| {
        let ext = ext.to_ascii_lowercase();
        lower.ends_with(&format!(".{ext}"))
    })
}

fn score_asset(asset: &ReleaseAsset) -> i64 {
    let name = asset.name.to_ascii_lowercase();
    let mut score = 0i64;

    // Prefer the running architecture, penalise other architectures.
    let preferred: &[&str] = if cfg!(target_arch = "aarch64") {
        &["aarch64", "arm64"]
    } else {
        &["x64", "amd64", "x86_64"]
    };
    let foreign: &[&str] = if cfg!(target_arch = "aarch64") {
        &["x64", "amd64", "x86_64", "i386", "i686", "386"]
    } else {
        &["aarch64", "arm64", "armhf", "armv7", "i386", "i686"]
    };
    if preferred.iter().any(|token| name.contains(token)) {
        score += 60;
    }
    if foreign.iter().any(|token| name.contains(token)) {
        score -= 80;
    }

    if name.contains("setup") || name.contains("installer") || name.contains("install") {
        score += 25;
    }
    if name.contains("debug") || name.contains("symbols") || name.contains("pdb") {
        score -= 60;
    }
    if name.ends_with(".sha256")
        || name.ends_with(".sha512")
        || name.ends_with(".asc")
        || name.ends_with(".sig")
        || name.ends_with(".blockmap")
        || name.ends_with(".json")
        || name.ends_with(".txt")
    {
        score -= 200;
    }

    // Prefer the largest file when everything else is equal: installers are
    // bigger than helper/checksum payloads.
    score += (asset.size / (1024 * 1024)).min(30) as i64;
    score
}

/// Minimal glob matcher supporting `*` and `?`, case-insensitive input.
fn wildcard_match(pattern: &str, text: &str) -> bool {
    fn go(pattern: &[u8], text: &[u8]) -> bool {
        match pattern.first() {
            None => text.is_empty(),
            Some(b'*') => go(&pattern[1..], text) || (!text.is_empty() && go(pattern, &text[1..])),
            Some(b'?') => !text.is_empty() && go(&pattern[1..], &text[1..]),
            Some(&c) => text.first() == Some(&c) && go(&pattern[1..], &text[1..]),
        }
    }
    go(pattern.as_bytes(), text.as_bytes())
}

/// Token from `GITHUB_TOKEN` / `GH_TOKEN`, when configured.
pub fn github_token() -> Option<String> {
    std::env::var("GITHUB_TOKEN")
        .or_else(|_| std::env::var("GH_TOKEN"))
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

fn github_error(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(message) = value.get("message").and_then(|m| m.as_str()) {
            return message.to_string();
        }
    }
    body.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            name: name.into(),
            download_url: format!("https://example.invalid/{name}"),
            size: 1_000_000,
        }
    }

    #[test]
    fn parses_repo_forms() {
        assert_eq!(
            parse_repo("cyprien63/BootCrate").unwrap(),
            ("cyprien63".into(), "BootCrate".into())
        );
        assert_eq!(
            parse_repo("https://github.com/cyprien63/BootCrate/releases/latest").unwrap(),
            ("cyprien63".into(), "BootCrate".into())
        );
        assert_eq!(
            parse_repo("git@github.com:cyprien63/BootCrate.git").unwrap(),
            ("cyprien63".into(), "BootCrate".into())
        );
        assert!(parse_repo("owner").is_err());
        assert!(parse_repo("https://gitlab.com/owner/repo").is_err());
    }

    #[test]
    fn selects_explicit_asset() {
        let assets = vec![asset("tool_1.0_amd64.deb"), asset("tool_1.0_arm64.deb")];
        assert_eq!(
            select_asset(&assets, "tool_1.0_arm64.deb", &["deb"]).unwrap(),
            1
        );
        assert_eq!(select_asset(&assets, "*arm64*", &["deb"]).unwrap(), 1);
    }

    #[test]
    fn selects_by_extension_and_architecture() {
        let assets = vec![
            asset("tool-1.0-arm64.msi"),
            asset("tool-1.0-x64.msi"),
            asset("checksums.txt"),
        ];
        let index = select_asset(&assets, "", &["msi"]).unwrap();
        assert_eq!(assets[index].name, "tool-1.0-x64.msi");
    }

    #[test]
    fn reports_available_assets() {
        let assets = vec![asset("tool.AppImage"), asset("tool.deb")];
        let err = select_asset(&assets, "", &["rpm"]).unwrap_err().to_string();
        assert!(err.contains("tool.AppImage"));
        assert!(err.contains(".rpm"));
    }
}
