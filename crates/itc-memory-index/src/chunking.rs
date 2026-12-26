//! Structural document chunking for Markdown and Rust sources.

use std::path::Path;

/// Minimum accumulated characters before splitting at a structural boundary.
const MIN_CHUNK_CHARS: usize = 800;
/// Soft maximum chunk size (~1,000 tokens).
const TARGET_CHUNK_CHARS: usize = 4_000;
/// Hard maximum chunk size (~1,200 tokens) before falling back to line/paragraph splits.
const MAX_CHUNK_CHARS: usize = 4_800;

/// One ordered chunk produced from a source document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentChunk {
    /// Zero-based position inside the document revision.
    pub ordinal: i32,
    /// Optional section heading or primary Rust item header.
    pub heading: Option<String>,
    /// Exact slice of document lines joined by `\n`.
    pub content: String,
    /// One-based inclusive start line in the original document.
    pub start_line: i32,
    /// One-based inclusive end line in the original document.
    pub end_line: i32,
}

/// Splits a document into ordered structural chunks preserving every line and line number.
#[must_use]
pub fn chunk_document(path: &Path, text: &str) -> Vec<DocumentChunk> {
    if text.is_empty() {
        return vec![DocumentChunk {
            ordinal: 0,
            heading: None,
            content: String::new(),
            start_line: 1,
            end_line: 1,
        }];
    }
    let lines: Vec<&str> = text.split('\n').collect();
    if text.len() <= TARGET_CHUNK_CHARS {
        let heading = first_heading(path, &lines);
        let end_line = i32::try_from(lines.len()).unwrap_or(i32::MAX);
        return vec![DocumentChunk {
            ordinal: 0,
            heading,
            content: text.to_owned(),
            start_line: 1,
            end_line,
        }];
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("md" | "mdc" | "markdown") => chunk_markdown(&lines),
        Some("rs") => chunk_rust(&lines),
        _ => chunk_plain(&lines),
    }
}

fn first_heading(path: &Path, lines: &[&str]) -> Option<String> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("md" | "mdc" | "markdown") => {
            let mut in_fence = false;
            for line in lines {
                let trimmed = line.trim_start();
                if is_fence_delimiter(trimmed) {
                    in_fence = !in_fence;
                    continue;
                }
                if !in_fence && let Some(heading) = markdown_heading(trimmed) {
                    return Some(heading.to_owned());
                }
            }
            None
        }
        Some("rs") => lines
            .iter()
            .find_map(|line| rust_item_heading(line).map(str::to_owned)),
        _ => None,
    }
}

fn is_fence_delimiter(trimmed: &str) -> bool {
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

fn markdown_heading(trimmed: &str) -> Option<&str> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if !(1..=4).contains(&hashes) {
        return None;
    }
    let rest = trimmed.get(hashes..)?;
    if !rest.starts_with(' ') {
        return None;
    }
    let title = rest.trim();
    (!title.is_empty()).then_some(title)
}

fn rust_item_heading(line: &str) -> Option<&str> {
    const PREFIXES: &[&str] = &[
        "pub fn ",
        "pub async fn ",
        "pub const fn ",
        "pub unsafe fn ",
        "pub(crate) fn ",
        "pub(crate) async fn ",
        "fn ",
        "async fn ",
        "pub struct ",
        "pub(crate) struct ",
        "struct ",
        "pub enum ",
        "pub(crate) enum ",
        "enum ",
        "pub trait ",
        "trait ",
        "impl ",
        "impl<",
        "pub mod ",
        "mod ",
    ];
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim();
    PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
        .then_some(trimmed)
}

fn chunk_markdown(lines: &[&str]) -> Vec<DocumentChunk> {
    let mut chunks = Vec::new();
    let mut start_idx = 0usize;
    let mut current_len = 0usize;
    let mut current_heading: Option<String> = None;
    let mut in_fence = false;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if is_fence_delimiter(trimmed) {
            in_fence = !in_fence;
        } else if !in_fence && let Some(heading) = markdown_heading(trimmed) {
            if idx > start_idx && current_len >= MIN_CHUNK_CHARS {
                push_chunk(&mut chunks, lines, start_idx, idx, current_heading.take());
                start_idx = idx;
                current_len = 0;
            }
            if current_heading.is_none() {
                current_heading = Some(heading.to_owned());
            }
        }
        let line_len = line.len() + usize::from(idx > start_idx);
        if idx > start_idx && current_len + line_len > MAX_CHUNK_CHARS && !in_fence {
            push_chunk(&mut chunks, lines, start_idx, idx, current_heading.clone());
            start_idx = idx;
            current_len = line.len();
        } else {
            current_len += line_len;
        }
    }
    if start_idx < lines.len() {
        push_chunk(&mut chunks, lines, start_idx, lines.len(), current_heading);
    }
    chunks
}

fn chunk_rust(lines: &[&str]) -> Vec<DocumentChunk> {
    let mut chunks = Vec::new();
    let mut start_idx = 0usize;
    let mut current_len = 0usize;
    let mut current_heading: Option<String> = None;

    let mut idx = 0usize;
    while idx < lines.len() {
        let line = lines[idx];
        if let Some(heading) = rust_item_heading(line) {
            // Pull back over immediately preceding doc-comments and attributes so they stay with the item.
            let mut item_start = idx;
            while item_start > start_idx {
                let prev = lines[item_start - 1].trim_start();
                if prev.starts_with("///") || prev.starts_with("#[") {
                    item_start -= 1;
                } else {
                    break;
                }
            }
            let prefix_len: usize = lines[start_idx..item_start]
                .iter()
                .map(|part| part.len() + 1)
                .sum();
            if item_start > start_idx && prefix_len >= MIN_CHUNK_CHARS {
                push_chunk(
                    &mut chunks,
                    lines,
                    start_idx,
                    item_start,
                    current_heading.take(),
                );
                start_idx = item_start;
                current_len = lines[start_idx..idx]
                    .iter()
                    .map(|part| part.len() + 1)
                    .sum();
            }
            if current_heading.is_none() {
                current_heading = Some(heading.to_owned());
            }
        }
        let line_len = line.len() + usize::from(idx > start_idx);
        if idx > start_idx && current_len + line_len > MAX_CHUNK_CHARS {
            let split_at = find_blank_line_split(lines, start_idx, idx).unwrap_or(idx);
            push_chunk(
                &mut chunks,
                lines,
                start_idx,
                split_at,
                current_heading.clone(),
            );
            start_idx = split_at;
            current_len = lines[start_idx..=idx]
                .iter()
                .map(|part| part.len() + 1)
                .sum();
        } else {
            current_len += line_len;
        }
        idx += 1;
    }
    if start_idx < lines.len() {
        push_chunk(&mut chunks, lines, start_idx, lines.len(), current_heading);
    }
    chunks
}

fn chunk_plain(lines: &[&str]) -> Vec<DocumentChunk> {
    let mut chunks = Vec::new();
    let mut start_idx = 0usize;
    let mut current_len = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        let line_len = line.len() + usize::from(idx > start_idx);
        if idx > start_idx && current_len + line_len > TARGET_CHUNK_CHARS {
            let split_at = find_blank_line_split(lines, start_idx, idx).unwrap_or(idx);
            push_chunk(&mut chunks, lines, start_idx, split_at, None);
            start_idx = split_at;
            current_len = lines[start_idx..=idx]
                .iter()
                .map(|part| part.len() + 1)
                .sum();
        } else {
            current_len += line_len;
        }
    }
    if start_idx < lines.len() {
        push_chunk(&mut chunks, lines, start_idx, lines.len(), None);
    }
    chunks
}

fn find_blank_line_split(lines: &[&str], start_idx: usize, idx: usize) -> Option<usize> {
    (start_idx + 1..=idx)
        .rev()
        .find(|&candidate| lines[candidate - 1].trim().is_empty())
}

fn push_chunk(
    chunks: &mut Vec<DocumentChunk>,
    lines: &[&str],
    start_idx: usize,
    end_idx: usize,
    heading: Option<String>,
) {
    if start_idx >= end_idx {
        return;
    }
    let ordinal = i32::try_from(chunks.len()).unwrap_or(i32::MAX);
    let start_line = i32::try_from(start_idx + 1).unwrap_or(i32::MAX);
    let end_line = i32::try_from(end_idx).unwrap_or(i32::MAX);
    let content = lines[start_idx..end_idx].join("\n");
    chunks.push(DocumentChunk {
        ordinal,
        heading,
        content,
        start_line,
        end_line,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_document_remains_single_chunk() {
        let doc = "# Title\n\nShort body.\n";
        let chunks = chunk_document(Path::new("README.md"), doc);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].ordinal, 0);
        assert_eq!(chunks[0].heading.as_deref(), Some("Title"));
        assert_eq!(chunks[0].start_line, 1);
        assert_eq!(chunks[0].end_line, 4);
        assert_eq!(chunks[0].content, doc);
    }

    #[test]
    fn multi_section_markdown_splits_on_headings_and_round_trips() {
        let sec_a = format!("# Alpha\n{}\n", "alpha sentence. ".repeat(80));
        let sec_b = format!("## Beta\n{}\n", "beta sentence. ".repeat(80));
        let sec_c = format!("## Gamma\n{}\n", "gamma sentence. ".repeat(120));
        let doc = format!("{sec_a}{sec_b}{sec_c}");
        let chunks = chunk_document(Path::new("docs/guide.md"), &doc);
        assert!(
            chunks.len() >= 3,
            "expected >=3 chunks, got {}",
            chunks.len()
        );
        assert_eq!(chunks[0].heading.as_deref(), Some("Alpha"));
        assert_eq!(chunks[1].heading.as_deref(), Some("Beta"));
        assert_eq!(chunks[2].heading.as_deref(), Some("Gamma"));
        for (expected_ord, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.ordinal, i32::try_from(expected_ord).unwrap());
            assert!(chunk.start_line >= 1 && chunk.end_line >= chunk.start_line);
        }
        let rejoined = chunks
            .iter()
            .map(|c| c.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(rejoined, doc);
    }

    #[test]
    fn markdown_ignores_headings_inside_fenced_code_blocks() {
        let body = format!(
            "# Real\n```md\n# NotAHeading\n{}\n```\n{}\n",
            "code line\n".repeat(120),
            "prose line ".repeat(150),
        );
        let chunks = chunk_document(Path::new("docs/code.md"), &body);
        assert!(
            chunks
                .iter()
                .all(|chunk| chunk.heading.as_deref() != Some("NotAHeading"))
        );
    }

    #[test]
    fn rust_source_splits_at_top_level_items_and_round_trips() {
        let item_a = format!(
            "/// First item\npub fn first() {{\n    let _ = \"{}\";\n}}\n",
            "a".repeat(1200)
        );
        let item_b = format!(
            "/// Second item\npub fn second() {{\n    let _ = \"{}\";\n}}\n",
            "b".repeat(1200)
        );
        let item_c = format!("pub struct Third {{\n    // {}\n}}\n", "c".repeat(2200));
        let doc = format!("{item_a}{item_b}{item_c}");
        let chunks = chunk_document(Path::new("src/lib.rs"), &doc);
        assert!(
            chunks.len() >= 3,
            "expected >=3 chunks, got {}",
            chunks.len()
        );
        assert_eq!(chunks[0].heading.as_deref(), Some("pub fn first() {"));
        assert!(chunks[1].content.starts_with("/// Second item"));
        assert_eq!(chunks[1].heading.as_deref(), Some("pub fn second() {"));
        let rejoined = chunks
            .iter()
            .map(|c| c.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(rejoined, doc);
    }
}
