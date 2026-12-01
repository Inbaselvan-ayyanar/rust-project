use anyhow::{anyhow, Context, Result};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use reqwest::{
    header::{HeaderMap, HeaderValue, AUTHORIZATION, USER_AGENT},
    Client,
};
use serde::Deserialize;

// ── API response types ────────────────────────────────────────────────────────

/// A single entry in the repository file tree.
#[derive(Debug, Clone, Deserialize)]
pub struct TreeEntry {
    pub path: String,
    #[serde(rename = "type")]
    pub entry_type: String,  // "blob" = file, "tree" = directory
    pub sha:  String,
    pub size: Option<u64>,
}

/// GitHub's git/trees API response.
#[derive(Debug, Deserialize)]
struct TreeResponse {
    tree:     Vec<TreeEntry>,
    truncated: bool,
}

/// GitHub's contents API response for a single file.
#[derive(Debug, Deserialize)]
struct ContentsResponse {
    pub name:     String,
    pub path:     String,
    pub encoding: Option<String>,
    pub content:  Option<String>,
    pub size:     u64,
}

/// A fetched file — path + decoded text content.
#[derive(Debug, Clone)]
pub struct RepoFile {
    pub path:    String,
    pub content: String,
    pub size:    u64,
}

// ── Client ────────────────────────────────────────────────────────────────────

/// GitHub REST API client.
/// Wraps reqwest and handles auth, rate limit headers and base64 decoding.
#[derive(Clone)]
pub struct GitHubClient {
    client:  Client,
    token:   Option<String>,
    base_url: String,
}

impl GitHubClient {
    /// Create a new client.
    /// `token` is a GitHub personal access token (optional for public repos,
    /// but strongly recommended to avoid the 60 req/hr unauthenticated limit).
    pub fn new(token: Option<String>) -> Result<Self> {
        let mut headers = HeaderMap::new();

        // GitHub requires a User-Agent header.
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("proj1-github-client/0.1"),
        );

        // Request JSON responses.
        headers.insert(
            "Accept",
            HeaderValue::from_static("application/vnd.github+json"),
        );

        // GitHub API version header.
        headers.insert(
            "X-GitHub-Api-Version",
            HeaderValue::from_static("2022-11-28"),
        );

        if let Some(ref t) = token {
            let value = HeaderValue::from_str(&format!("Bearer {}", t))
                .context("invalid GitHub token")?;
            headers.insert(AUTHORIZATION, value);
        }

        let client = Client::builder()
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .context("failed to build HTTP client")?;

        Ok(Self {
            client,
            token,
            base_url: "https://api.github.com".to_string(),
        })
    }

    /// Fetch the full recursive file tree for a repository.
    ///
    /// Returns only blob (file) entries — directories are filtered out.
    /// If the tree is truncated (> 100k files), logs a warning.
    pub async fn fetch_file_tree(
        &self,
        owner: &str,
        repo: &str,
        branch: &str,
    ) -> Result<Vec<TreeEntry>> {
        let url = format!(
            "{}/repos/{}/{}/git/trees/{}?recursive=1",
            self.base_url, owner, repo, branch
        );

        tracing::debug!("fetching file tree: {}", url);

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("failed to fetch file tree")?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(anyhow!(
                "GitHub API error {}: {}",
                status.as_u16(),
                body
            ));
        }

        let tree_response: TreeResponse = response
            .json()
            .await
            .context("failed to parse file tree response")?;

        if tree_response.truncated {
            tracing::warn!(
                "file tree for {}/{} was truncated — repository has more than 100k files",
                owner, repo
            );
        }

        // Keep only file entries (type == "blob").
        let files: Vec<TreeEntry> = tree_response
            .tree
            .into_iter()
            .filter(|e| e.entry_type == "blob")
            .collect();

        tracing::info!(
            "fetched {} files from {}/{}@{}",
            files.len(), owner, repo, branch
        );

        Ok(files)
    }

    /// Fetch the content of a single file by its path.
    ///
    /// Returns None if the file is too large (> 1MB GitHub limit)
    /// or if content is not available.
    pub async fn fetch_file_content(
        &self,
        owner: &str,
        repo: &str,
        path: &str,
        branch: &str,
    ) -> Result<Option<RepoFile>> {
        let url = format!(
            "{}/repos/{}/{}/contents/{}?ref={}",
            self.base_url, owner, repo, path, branch
        );

        tracing::debug!("fetching file: {}", path);

        let response = self
            .client
            .get(&url)
            .send()
            .await
            .context("failed to fetch file content")?;

        let status = response.status();

        // 404 means the file was deleted between tree fetch and content fetch — skip it.
        if status.as_u16() == 404 {
            tracing::warn!("file not found (may have been deleted): {}", path);
            return Ok(None);
        }

        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(anyhow!(
                "GitHub API error {} for {}: {}",
                status.as_u16(), path, body
            ));
        }

        let contents: ContentsResponse = response
            .json()
            .await
            .context("failed to parse file content response")?;

        // GitHub returns content as base64-encoded with newlines — decode it.
        let raw_content = match (contents.encoding.as_deref(), &contents.content) {
            (Some("base64"), Some(encoded)) => {
                let clean = encoded.replace('\n', "").replace('\r', "");
                match BASE64.decode(clean.as_bytes()) {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        tracing::warn!("base64 decode failed for {}: {}", path, e);
                        return Ok(None);
                    }
                }
            }
            _ => {
                tracing::warn!("unexpected encoding for {}: {:?}", path, contents.encoding);
                return Ok(None);
            }
        };

        // Skip binary files — only return valid UTF-8 text.
        match String::from_utf8(raw_content) {
            Ok(text) => Ok(Some(RepoFile {
                path:    contents.path,
                content: text,
                size:    contents.size,
            })),
            Err(_) => {
                tracing::debug!("skipping binary file: {}", path);
                Ok(None)
            }
        }
    }

    /// Check the remaining API rate limit.
    /// Returns (remaining, limit, reset_timestamp).
    pub async fn check_rate_limit(&self) -> Result<(u32, u32, u64)> {
        #[derive(Deserialize)]
        struct RateLimitResponse {
            rate: RateLimit,
        }
        #[derive(Deserialize)]
        struct RateLimit {
            remaining: u32,
            limit:     u32,
            reset:     u64,
        }

        let url = format!("{}/rate_limit", self.base_url);
        let response = self.client.get(&url).send().await?;
        let data: RateLimitResponse = response.json().await?;

        Ok((data.rate.remaining, data.rate.limit, data.rate.reset))
    }
}
