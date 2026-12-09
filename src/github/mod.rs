//! Minimal GitHub Contents API client used by the optional sync tab.
//!
//! The token is only kept in memory. Archives larger than GitHub's 100 MB
//! Contents API limit should be pushed as release assets instead (future work).

pub mod release;

use anyhow::{bail, Context, Result};
use base64::Engine;
use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde_json::json;

const API: &str = "https://api.github.com";

#[derive(Clone, Debug, Default)]
pub struct GithubConfig {
    pub token: String,
    pub owner: String,
    pub repo: String,
    pub branch: String,
}

impl GithubConfig {
    fn validate(&self) -> Result<()> {
        if self.token.trim().is_empty() {
            bail!("token GitHub manquant");
        }
        if self.owner.trim().is_empty() || self.repo.trim().is_empty() {
            bail!("dépôt GitHub manquant (owner/repo)");
        }
        Ok(())
    }

    fn client(&self) -> Result<reqwest::Client> {
        Ok(reqwest::Client::builder()
            .user_agent(format!("BootCrate/{}", env!("CARGO_PKG_VERSION")))
            .build()?)
    }
}

pub fn push_file(
    cfg: &GithubConfig,
    repo_path: &str,
    bytes: &[u8],
    message: &str,
) -> Result<String> {
    cfg.validate()?;
    let repo_path = repo_path.trim().trim_start_matches('/');
    if repo_path.is_empty() {
        bail!("chemin dans le dépôt manquant");
    }
    if bytes.len() > 95 * 1024 * 1024 {
        bail!(
            "fichier trop volumineux pour l'API Contents de GitHub ({}). \
             Utilisez un dépôt Git classique ou les release assets (à venir).",
            crate::core::util::format_bytes(bytes.len() as u64)
        );
    }
    let runtime = runtime()?;
    runtime.block_on(async {
        let client = cfg.client()?;
        let sha = existing_sha(cfg, &client, repo_path).await?;
        let url = format!(
            "{API}/repos/{}/{}/contents/{}",
            enc(&cfg.owner),
            enc(&cfg.repo),
            enc_path(repo_path)
        );
        let content = base64::engine::general_purpose::STANDARD.encode(bytes);
        let mut body = json!({
            "message": message,
            "content": content,
        });
        if !cfg.branch.trim().is_empty() {
            body["branch"] = json!(cfg.branch.trim());
        }
        if let Some(sha) = sha {
            body["sha"] = json!(sha);
        }
        let response = client
            .put(url)
            .header(AUTHORIZATION, format!("Bearer {}", cfg.token.trim()))
            .header(
                USER_AGENT,
                format!("BootCrate/{}", env!("CARGO_PKG_VERSION")),
            )
            .header("X-GitHub-Api-Version", "2022-11-28")
            .json(&body)
            .send()
            .await
            .context("requête PUT GitHub")?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!("GitHub HTTP {status}: {}", github_error(&text));
        }
        let value: serde_json::Value =
            serde_json::from_str(&text).context("réponse GitHub invalide")?;
        Ok(value
            .get("commit")
            .and_then(|c| c.get("sha"))
            .and_then(|s| s.as_str())
            .unwrap_or("ok")
            .to_string())
    })
}

pub fn pull_file(cfg: &GithubConfig, repo_path: &str) -> Result<Vec<u8>> {
    cfg.validate()?;
    let repo_path = repo_path.trim().trim_start_matches('/');
    if repo_path.is_empty() {
        bail!("chemin dans le dépôt manquant");
    }
    let runtime = runtime()?;
    runtime.block_on(async {
        let client = cfg.client()?;
        let url = format!(
            "{API}/repos/{}/{}/contents/{}",
            enc(&cfg.owner),
            enc(&cfg.repo),
            enc_path(repo_path)
        );
        let mut request = client
            .get(url)
            .header(AUTHORIZATION, format!("Bearer {}", cfg.token.trim()))
            .header(
                USER_AGENT,
                format!("BootCrate/{}", env!("CARGO_PKG_VERSION")),
            )
            .header("X-GitHub-Api-Version", "2022-11-28")
            // Raw media type works for files up to 100 MB, unlike the JSON
            // response which omits content above 1 MB.
            .header(ACCEPT, "application/vnd.github.raw+json");
        if !cfg.branch.trim().is_empty() {
            request = request.query(&[("ref", cfg.branch.trim())]);
        }
        let response = request.send().await.context("requête GET GitHub")?;
        let status = response.status();
        let bytes = response.bytes().await.unwrap_or_default();
        if !status.is_success() {
            bail!(
                "GitHub HTTP {status}: {}",
                github_error(&String::from_utf8_lossy(&bytes))
            );
        }
        Ok(bytes.to_vec())
    })
}

async fn existing_sha(
    cfg: &GithubConfig,
    client: &reqwest::Client,
    repo_path: &str,
) -> Result<Option<String>> {
    let url = format!(
        "{API}/repos/{}/{}/contents/{}",
        enc(&cfg.owner),
        enc(&cfg.repo),
        enc_path(repo_path)
    );
    let mut request = client
        .get(url)
        .header(AUTHORIZATION, format!("Bearer {}", cfg.token.trim()))
        .header(
            USER_AGENT,
            format!("BootCrate/{}", env!("CARGO_PKG_VERSION")),
        )
        .header("X-GitHub-Api-Version", "2022-11-28");
    if !cfg.branch.trim().is_empty() {
        request = request.query(&[("ref", cfg.branch.trim())]);
    }
    let response = request.send().await.context("requête GET GitHub")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!("GitHub HTTP {status}: {}", github_error(&text));
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
        if let Some(sha) = value.get("sha").and_then(|s| s.as_str()) {
            return Ok(Some(sha.to_string()));
        }
    }
    Ok(None)
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("création du runtime tokio")
}

fn github_error(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(message) = value.get("message").and_then(|m| m.as_str()) {
            return message.to_string();
        }
    }
    body.chars().take(300).collect()
}

fn enc(input: &str) -> String {
    let mut out = String::new();
    for byte in input.trim().bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn enc_path(path: &str) -> String {
    path.split('/').map(enc).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_repo_paths() {
        assert_eq!(
            enc_path("profiles/my profile.json"),
            "profiles/my%20profile.json"
        );
        assert_eq!(enc_path("a/b.c"), "a/b.c");
    }

    #[test]
    fn refuses_missing_config() {
        let cfg = GithubConfig::default();
        assert!(push_file(&cfg, "a.json", b"x", "m").is_err());
    }
}
