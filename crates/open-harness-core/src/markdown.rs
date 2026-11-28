use crate::session::ContentBlock;

/// Parses Markdown text into structured `ContentBlock`s for native GPUI rendering.
/// Supports headings (`#`), fenced code blocks (```), GFM tables (`| ... |`),
/// bullet lists (`- ` / `* `), numbered lists (`1. `), and paragraphs.
pub fn parse_markdown_blocks(input: &str) -> Vec<ContentBlock> {
    let lines: Vec<&str> = input.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // Fenced code block
        if let Some(lang) = trimmed.strip_prefix("```") {
            let language = lang.trim().to_string();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1; // consume closing ```
            }
            blocks.push(ContentBlock::CodeBlock {
                language: if language.is_empty() {
                    "text".into()
                } else {
                    language
                },
                code: code_lines.join("\n"),
            });
            continue;
        }

        // Heading
        if trimmed.starts_with('#') {
            let level = trimmed.chars().take_while(|&c| c == '#').count().min(6) as u8;
            let text = trimmed[level as usize..].trim().to_string();
            if !text.is_empty() {
                blocks.push(ContentBlock::Heading { level, text });
                i += 1;
                continue;
            }
        }

        // GFM Table (header | ... | followed by separator | --- |)
        if trimmed.starts_with('|')
            && i + 1 < lines.len()
            && is_table_separator(lines[i + 1].trim())
        {
            let headers = parse_table_row(trimmed);
            i += 2; // skip header & separator
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(parse_table_row(lines[i].trim()));
                i += 1;
            }
            blocks.push(ContentBlock::Table { headers, rows });
            continue;
        }

        // Bullet list
        if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
            let mut items = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
                    items.push(rest.trim().to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(ContentBlock::BulletList(items));
            continue;
        }

        // Numbered list
        if parse_numbered_prefix(trimmed).is_some() {
            let mut items = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if let Some(rest) = parse_numbered_prefix(t) {
                    items.push(rest.to_string());
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(ContentBlock::NumberedList(items));
            continue;
        }

        // Paragraph
        let mut para = Vec::new();
        while i < lines.len() {
            let t = lines[i].trim();
            if t.is_empty()
                || t.starts_with("```")
                || t.starts_with('#')
                || t.starts_with("- ")
                || t.starts_with("* ")
                || t.starts_with('|')
                || parse_numbered_prefix(t).is_some()
            {
                break;
            }
            para.push(lines[i].trim_end());
            i += 1;
        }
        blocks.push(ContentBlock::Paragraph(para.join("\n")));
    }

    if blocks.is_empty() && !input.trim().is_empty() {
        blocks.push(ContentBlock::Paragraph(input.to_string()));
    }

    blocks
}

fn is_table_separator(line: &str) -> bool {
    line.starts_with('|')
        && line.contains('-')
        && line
            .chars()
            .all(|c| c == '|' || c == '-' || c == ':' || c.is_whitespace())
}

fn parse_table_row(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_numbered_prefix(line: &str) -> Option<&str> {
    let dot_idx = line.find(". ")?;
    if dot_idx > 0 && line[..dot_idx].chars().all(|c| c.is_ascii_digit()) {
        Some(line[dot_idx + 2..].trim())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_tables_code_and_lists() {
        let md = "\
### Summary
Hello world.

| Col A | Col B |
|---|---|
| 1 | 2 |

- item one
- item two

```rust
fn main() {}
```
";
        let blocks = parse_markdown_blocks(md);
        assert!(matches!(&blocks[0], ContentBlock::Heading { level: 3, text } if text == "Summary"));
        assert!(matches!(&blocks[1], ContentBlock::Paragraph(p) if p == "Hello world."));
        assert!(matches!(&blocks[2], ContentBlock::Table { headers, rows } if headers.len() == 2 && rows.len() == 1));
        assert!(matches!(&blocks[3], ContentBlock::BulletList(items) if items.len() == 2));
        assert!(matches!(&blocks[4], ContentBlock::CodeBlock { language, .. } if language == "rust"));
    }
}
