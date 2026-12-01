/// Quick test binary to verify the GitHub client can:
///   1. Connect to the GitHub API
///   2. Fetch the file tree of any repository
///   3. Fetch the content of a specific file
///   4. Report rate limit status
///
/// Usage:
///   cargo run --bin test_github -- <github_url> [branch]
///
/// Examples:
///   cargo run --bin test_github -- https://github.com/tokio-rs/axum
///   cargo run --bin test_github -- https://github.com/rust-lang/rust main
///   cargo run --bin test_github -- https://github.com/owner/private-repo main

use dotenvy::dotenv;
use proj1::ingestion::github::GitHubClient;
use std::env;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Parse a GitHub URL into (owner, repo).
/// Accepts:
///   https://github.com/owner/repo
///   https://github.com/owner/repo.git
///   https://github.com/owner/repo/
fn parse_github_url(url: &str) -> Result<(String, String), String> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");

    let prefix = "https://github.com/";
    if !url.starts_with(prefix) {
        return Err(format!(
            "Invalid GitHub URL '{}'. Must start with https://github.com/",
            url
        ));
    }

    let path = &url[prefix.len()..];
    let parts: Vec<&str> = path.splitn(2, '/').collect();

    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(format!(
            "Invalid GitHub URL '{}'. Expected format: https://github.com/owner/repo",
            url
        ));
    }

    Ok((parts[0].to_string(), parts[1].to_string()))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env file if present.
    let _ = dotenv();

    // Initialise tracing.
    tracing_subscriber::registry()
        .with(EnvFilter::new(
            env::var("RUST_LOG").unwrap_or_else(|_| "warn".to_string()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // ── Parse arguments ───────────────────────────────────────────────────────
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("\nUsage:");
        eprintln!("  cargo run --bin test_github -- <github_url> [branch]\n");
        eprintln!("Examples:");
        eprintln!("  cargo run --bin test_github -- https://github.com/tokio-rs/axum");
        eprintln!("  cargo run --bin test_github -- https://github.com/rust-lang/rust main\n");
        std::process::exit(1);
    }

    let github_url = &args[1];
    let branch     = args.get(2).cloned().unwrap_or_else(|| "main".to_string());
    let token      = env::var("GITHUB_TOKEN").ok();

    // Parse owner and repo from the URL.
    let (owner, repo) = match parse_github_url(github_url) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("\n✗ {}\n", e);
            std::process::exit(1);
        }
    };

    println!("\n╔══════════════════════════════════════════════════╗");
    println!("║         GitHub Repository Test                   ║");
    println!("╚══════════════════════════════════════════════════╝\n");
    println!("  Repository : https://github.com/{}/{}", owner, repo);
    println!("  Branch     : {}", branch);
    println!(
        "  Auth       : {}\n",
        if token.is_some() {
            "token provided ✓ (5000 req/hr)"
        } else {
            "unauthenticated (60 req/hr limit)"
        }
    );

    // Build the client.
    let client = GitHubClient::new(token)?;

    // ── Step 1: Rate limit ────────────────────────────────────────────────────
    println!("── Step 1: Rate limit ───────────────────────────────");
    match client.check_rate_limit().await {
        Ok((remaining, limit, _reset)) => {
            println!("  {}/{} requests remaining\n", remaining, limit);
            if remaining < 10 {
                eprintln!("  ⚠ Warning: very few API requests remaining.");
            }
        }
        Err(e) => println!("  Warning: could not check rate limit: {}\n", e),
    }

    // ── Step 2: Fetch file tree ───────────────────────────────────────────────
    println!("── Step 2: Fetch file tree ──────────────────────────");

    let files = match client.fetch_file_tree(&owner, &repo, &branch).await {
        Ok(f) => f,
        Err(e) => {
            eprintln!("\n✗ Failed to fetch file tree: {}", e);
            eprintln!("  Check that the repo URL and branch are correct.");
            eprintln!("  Private repos require GITHUB_TOKEN in .env\n");
            std::process::exit(1);
        }
    };

    println!("  Total files : {}", files.len());

    // File type breakdown.
    let mut ext_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for entry in &files {
        let ext = entry
            .path
            .rsplit('.')
            .next()
            .unwrap_or("no_ext")
            .to_string();
        *ext_counts.entry(ext).or_insert(0) += 1;
    }

    let mut sorted_exts: Vec<(String, usize)> = ext_counts.into_iter().collect();
    sorted_exts.sort_by(|a, b| b.1.cmp(&a.1));

    println!("\n  File type breakdown (top 10):");
    for (ext, count) in sorted_exts.iter().take(10) {
        println!("    .{:<15} {} files", ext, count);
    }

    println!("\n  First 20 files in the tree:");
    for entry in files.iter().take(20) {
        println!(
            "    [{:>8} bytes]  {}",
            entry.size.unwrap_or(0),
            entry.path
        );
    }

    // ── Step 3: Fetch a file content ──────────────────────────────────────────
    println!("\n── Step 3: Fetch file content ───────────────────────");

    // Pick a file to show — prefer README, then Cargo.toml, then first .rs, then first file.
    let target = files
        .iter()
        .find(|e| e.path.to_lowercase() == "readme.md")
        .or_else(|| files.iter().find(|e| e.path == "Cargo.toml"))
        .or_else(|| files.iter().find(|e| e.path.ends_with(".rs")))
        .or_else(|| files.first())
        .map(|e| e.path.clone());

    if let Some(path) = target {
        println!("  Fetching: {}", path);

        match client.fetch_file_content(&owner, &repo, &path, &branch).await? {
            Some(file) => {
                let lines: Vec<&str> = file.content.lines().collect();
                println!("  Size    : {} bytes", file.size);
                println!("  Lines   : {}", lines.len());
                println!("\n  First 25 lines:");
                println!("  ┌─────────────────────────────────────────────────");
                for (i, line) in lines.iter().take(25).enumerate() {
                    println!("  │ {:>4}  {}", i + 1, line);
                }
                if lines.len() > 25 {
                    println!("  │  ... ({} more lines)", lines.len() - 25);
                }
                println!("  └─────────────────────────────────────────────────");
            }
            None => println!("  File is binary or content unavailable."),
        }
    }

    // ── Step 4: Fetch a source file if repo has code ──────────────────────────
    let source_exts = ["rs", "py", "ts", "js", "go", "java", "cpp", "c"];
    if let Some(src_file) = files
        .iter()
        .find(|e| source_exts.iter().any(|ext| e.path.ends_with(ext)))
    {
        println!("\n── Step 4: Fetch a source file ──────────────────────");
        println!("  Fetching: {}", src_file.path);

        match client
            .fetch_file_content(&owner, &repo, &src_file.path, &branch)
            .await?
        {
            Some(file) => {
                let lines: Vec<&str> = file.content.lines().collect();
                println!("  Size  : {} bytes", file.size);
                println!("  Lines : {}", lines.len());
                println!("\n  First 25 lines:");
                println!("  ┌─────────────────────────────────────────────────");
                for (i, line) in lines.iter().take(25).enumerate() {
                    println!("  │ {:>4}  {}", i + 1, line);
                }
                if lines.len() > 25 {
                    println!("  │  ... ({} more lines)", lines.len() - 25);
                }
                println!("  └─────────────────────────────────────────────────");
            }
            None => println!("  File is binary or content unavailable."),
        }
    }

    println!("\n✓ Test completed — repository is accessible and readable\n");
    Ok(())
}
