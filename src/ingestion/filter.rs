/// File filtering for the ingestion pipeline.
///
/// Decides which files from the GitHub file tree are worth
/// fetching, chunking and embedding. The goal is to keep
/// source code and documentation while dropping everything
/// that would add noise or waste API quota.

/// Extensions we actively want to process.
const ALLOWED_EXTENSIONS: &[&str] = &[
    // Systems / backend
    "rs", "go", "c", "cpp", "h", "hpp", "cs", "java", "kt", "swift",
    // Scripting
    "py", "rb", "php", "lua", "sh", "bash",
    // Web
    "ts", "tsx", "js", "jsx", "vue", "svelte",
    // Data / config
    "toml", "yaml", "yml", "json", "xml", "env",
    // Docs
    "md", "mdx", "rst", "txt",
    // SQL
    "sql",
    // Other
    "proto", "graphql", "gql",
];

/// Path prefixes that are always skipped regardless of extension.
const BLOCKED_PREFIXES: &[&str] = &[
    ".git/",
    "node_modules/",
    "vendor/",
    "dist/",
    "build/",
    "target/",
    ".next/",
    ".nuxt/",
    "__pycache__/",
    ".pytest_cache/",
    ".mypy_cache/",
    "coverage/",
    ".nyc_output/",
];

/// Exact filenames that are always skipped.
const BLOCKED_FILENAMES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "poetry.lock",
    "Gemfile.lock",
    "composer.lock",
    "go.sum",
    ".DS_Store",
    "Thumbs.db",
];

/// Suffixes that indicate generated or minified files.
const BLOCKED_SUFFIXES: &[&str] = &[
    ".min.js",
    ".min.css",
    ".bundle.js",
    ".chunk.js",
    ".generated.ts",
    ".pb.go",
    "_pb2.py",
];

/// Returns true if the file at `path` with optional `size` should
/// be fetched and processed by the ingestion pipeline.
pub fn should_process(path: &str, size: Option<u64>, max_file_size_bytes: u64) -> bool {
    // Skip oversized files.
    if let Some(s) = size {
        if s > max_file_size_bytes {
            tracing::debug!("skipping oversized file ({} bytes): {}", s, path);
            return false;
        }
    }

    // Skip blocked path prefixes.
    for prefix in BLOCKED_PREFIXES {
        if path.starts_with(prefix) {
            return false;
        }
    }

    // Skip blocked exact filenames.
    let filename = path.rsplit('/').next().unwrap_or(path);
    if BLOCKED_FILENAMES.contains(&filename) {
        return false;
    }

    // Skip blocked suffixes (generated / minified).
    for suffix in BLOCKED_SUFFIXES {
        if path.ends_with(suffix) {
            return false;
        }
    }

    // Keep only allowed extensions.
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
        return false;
    }

    true
}

/// Detect the language label for a file based on its extension.
/// Used as metadata in the Qdrant payload.
pub fn detect_language(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs"                    => "rust",
        "go"                    => "go",
        "py"                    => "python",
        "ts" | "tsx"            => "typescript",
        "js" | "jsx"            => "javascript",
        "java"                  => "java",
        "kt"                    => "kotlin",
        "swift"                 => "swift",
        "c" | "h"               => "c",
        "cpp" | "hpp"           => "cpp",
        "cs"                    => "csharp",
        "rb"                    => "ruby",
        "php"                   => "php",
        "sh" | "bash"           => "shell",
        "sql"                   => "sql",
        "md" | "mdx"            => "markdown",
        "rst"                   => "rst",
        "toml"                  => "toml",
        "yaml" | "yml"          => "yaml",
        "json"                  => "json",
        "xml"                   => "xml",
        "proto"                 => "protobuf",
        "graphql" | "gql"       => "graphql",
        _                       => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_rust_source() {
        assert!(should_process("src/main.rs", Some(1000), 512_000));
    }

    #[test]
    fn blocks_cargo_lock() {
        assert!(!should_process("Cargo.lock", Some(5000), 512_000));
    }

    #[test]
    fn blocks_node_modules() {
        assert!(!should_process("node_modules/lodash/index.js", Some(100), 512_000));
    }

    #[test]
    fn blocks_oversized_file() {
        assert!(!should_process("src/huge.rs", Some(1_000_000), 512_000));
    }

    #[test]
    fn blocks_minified_js() {
        assert!(!should_process("static/app.min.js", Some(100), 512_000));
    }

    #[test]
    fn allows_markdown() {
        assert!(should_process("README.md", Some(2000), 512_000));
    }

    #[test]
    fn detects_rust_language() {
        assert_eq!(detect_language("src/main.rs"), "rust");
    }
}
