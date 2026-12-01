/// Content chunking for the ingestion pipeline.
///
/// Splits file content into overlapping chunks, tracking the
/// exact start_line and end_line of every chunk so citations
/// can link back to the original file on GitHub.
///
/// Strategy:
///   - Code files  → split at top-level function/class/impl boundaries
///                   with fixed-size fallback
///   - Markdown    → split at heading boundaries
///   - Everything  → fixed-size with overlap as final fallback

/// A single chunk of content ready for embedding.
#[derive(Debug, Clone)]
pub struct Chunk {
    /// Zero-indexed position of this chunk within the file.
    pub chunk_index: usize,
    /// 1-indexed first line of this chunk in the original file.
    pub start_line: usize,
    /// 1-indexed last line of this chunk in the original file.
    pub end_line: usize,
    /// The raw text of this chunk.
    pub content: String,
}

/// Configuration for the chunker.
#[derive(Debug, Clone)]
pub struct ChunkConfig {
    /// Maximum number of lines per chunk.
    pub max_lines: usize,
    /// Number of lines of overlap between consecutive chunks.
    pub overlap_lines: usize,
}

impl Default for ChunkConfig {
    fn default() -> Self {
        Self {
            max_lines:     60,
            overlap_lines: 10,
        }
    }
}

/// Entry point. Routes to the appropriate strategy based on language.
pub fn chunk_file(content: &str, language: &str, config: &ChunkConfig) -> Vec<Chunk> {
    if content.trim().is_empty() {
        return vec![];
    }

    let chunks = match language {
        "rust" | "go" | "python" | "typescript" | "javascript"
        | "java" | "kotlin" | "cpp" | "c" | "csharp" => {
            chunk_code(content, language, config)
        }
        "markdown" | "rst" => chunk_markdown(content, config),
        _ => chunk_fixed(content, config),
    };

    // Filter out chunks that are purely whitespace.
    chunks
        .into_iter()
        .filter(|c| !c.content.trim().is_empty())
        .collect()
}

// ── Code chunking ──────────────────────────────────────────────────────────────

/// Top-level declaration patterns that mark a good split boundary.
/// These are line prefixes or patterns that indicate a new top-level item.
fn is_top_level_boundary(line: &str, language: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }

    match language {
        "rust" => {
            trimmed.starts_with("pub fn ")
                || trimmed.starts_with("fn ")
                || trimmed.starts_with("pub async fn ")
                || trimmed.starts_with("async fn ")
                || trimmed.starts_with("pub struct ")
                || trimmed.starts_with("struct ")
                || trimmed.starts_with("pub enum ")
                || trimmed.starts_with("enum ")
                || trimmed.starts_with("pub trait ")
                || trimmed.starts_with("trait ")
                || trimmed.starts_with("impl ")
                || trimmed.starts_with("pub impl ")
                || trimmed.starts_with("mod ")
                || trimmed.starts_with("pub mod ")
                || trimmed.starts_with("#[tokio::main]")
        }
        "go" => {
            trimmed.starts_with("func ")
                || trimmed.starts_with("type ")
                || trimmed.starts_with("var ")
                || trimmed.starts_with("const ")
        }
        "python" => {
            trimmed.starts_with("def ")
                || trimmed.starts_with("async def ")
                || trimmed.starts_with("class ")
        }
        "typescript" | "javascript" => {
            trimmed.starts_with("function ")
                || trimmed.starts_with("async function ")
                || trimmed.starts_with("export function ")
                || trimmed.starts_with("export async function ")
                || trimmed.starts_with("export default function")
                || trimmed.starts_with("export class ")
                || trimmed.starts_with("class ")
                || trimmed.starts_with("const ")
                || trimmed.starts_with("export const ")
        }
        "java" | "kotlin" | "csharp" => {
            (trimmed.contains("class ")
                || trimmed.contains("interface ")
                || trimmed.contains("enum ")
                || trimmed.contains(" void ")
                || trimmed.contains(" int ")
                || trimmed.contains(" String ")
                || trimmed.contains("fun ")
                || trimmed.contains("public ")
                || trimmed.contains("private ")
                || trimmed.contains("protected "))
                && trimmed.ends_with('{')
        }
        "cpp" | "c" => {
            !trimmed.starts_with("//")
                && !trimmed.starts_with("*")
                && !trimmed.starts_with("#")
                && trimmed.ends_with('{')
                && !trimmed.starts_with("if ")
                && !trimmed.starts_with("for ")
                && !trimmed.starts_with("while ")
                && !trimmed.starts_with("else")
        }
        _ => false,
    }
}

/// Split code at top-level declaration boundaries with fixed-size fallback.
fn chunk_code(content: &str, language: &str, config: &ChunkConfig) -> Vec<Chunk> {
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();

    if total == 0 {
        return vec![];
    }

    // Find boundary line indices.
    let mut boundaries: Vec<usize> = vec![0];
    for (i, line) in lines.iter().enumerate().skip(1) {
        if is_top_level_boundary(line, language) {
            // Only split if the previous boundary was far enough back
            // to produce a meaningful chunk.
            if i - boundaries.last().copied().unwrap_or(0) >= 5 {
                boundaries.push(i);
            }
        }
    }
    boundaries.push(total);

    let mut chunks = Vec::new();
    let mut chunk_index = 0;

    for window in boundaries.windows(2) {
        let start = window[0];
        let end   = window[1];

        // If the section is within max_lines, emit it as one chunk.
        if end - start <= config.max_lines {
            let content = lines[start..end].join("\n");
            chunks.push(Chunk {
                chunk_index,
                start_line: start + 1,
                end_line:   end,
                content,
            });
            chunk_index += 1;
        } else {
            // Section is too large — fall through to fixed-size splitting.
            let sub = chunk_fixed_range(&lines, start, end, config, &mut chunk_index);
            chunks.extend(sub);
        }
    }

    chunks
}

/// Split markdown at heading boundaries.
fn chunk_markdown(content: &str, config: &ChunkConfig) -> Vec<Chunk> {
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();

    if total == 0 {
        return vec![];
    }

    let mut boundaries: Vec<usize> = vec![0];
    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.starts_with('#') {
            if i - boundaries.last().copied().unwrap_or(0) >= 3 {
                boundaries.push(i);
            }
        }
    }
    boundaries.push(total);

    let mut chunks = Vec::new();
    let mut chunk_index = 0;

    for window in boundaries.windows(2) {
        let start = window[0];
        let end   = window[1];

        if end - start <= config.max_lines {
            chunks.push(Chunk {
                chunk_index,
                start_line: start + 1,
                end_line:   end,
                content: lines[start..end].join("\n"),
            });
            chunk_index += 1;
        } else {
            let sub = chunk_fixed_range(&lines, start, end, config, &mut chunk_index);
            chunks.extend(sub);
        }
    }

    chunks
}

/// Fixed-size chunking with overlap. Used as a fallback.
fn chunk_fixed(content: &str, config: &ChunkConfig) -> Vec<Chunk> {
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    let mut chunk_index = 0;
    chunk_fixed_range(&lines, 0, total, config, &mut chunk_index)
}

/// Fixed-size chunking over a specific line range.
fn chunk_fixed_range(
    lines:       &[&str],
    range_start: usize,
    range_end:   usize,
    config:      &ChunkConfig,
    chunk_index: &mut usize,
) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    let step = config.max_lines.saturating_sub(config.overlap_lines).max(1);

    let mut pos = range_start;
    while pos < range_end {
        let end = (pos + config.max_lines).min(range_end);

        chunks.push(Chunk {
            chunk_index: *chunk_index,
            start_line:  pos + 1,
            end_line:    end,
            content:     lines[pos..end].join("\n"),
        });

        *chunk_index += 1;
        pos += step;
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_rust_at_fn_boundaries() {
        let code = r#"
fn foo() {
    println!("foo");
}

fn bar() {
    println!("bar");
}
"#;
        let chunks = chunk_file(code, "rust", &ChunkConfig::default());
        assert!(!chunks.is_empty());
        // Every chunk should have valid line numbers.
        for chunk in &chunks {
            assert!(chunk.start_line <= chunk.end_line);
            assert!(!chunk.content.trim().is_empty());
        }
    }

    #[test]
    fn chunks_markdown_at_headings() {
        let md = "# Section 1\nContent one.\n\n# Section 2\nContent two.\n";
        let chunks = chunk_file(md, "markdown", &ChunkConfig::default());
        assert!(!chunks.is_empty());
    }

    #[test]
    fn fixed_fallback_covers_all_lines() {
        let content = (0..200).map(|i| format!("line {}", i)).collect::<Vec<_>>().join("\n");
        let config  = ChunkConfig { max_lines: 60, overlap_lines: 10 };
        let chunks  = chunk_file(&content, "text", &config);

        // All lines should be covered.
        assert!(!chunks.is_empty());
        assert_eq!(chunks[0].start_line, 1);
        assert!(chunks.last().unwrap().end_line >= 200);
    }

    #[test]
    fn empty_file_produces_no_chunks() {
        let chunks = chunk_file("", "rust", &ChunkConfig::default());
        assert!(chunks.is_empty());
    }
}
