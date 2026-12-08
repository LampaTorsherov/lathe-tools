// A conservative lexical heuristic, not a parser. Only comment-looking line
// prefixes are accepted. Inline comments are left to todo-tree for now.
pub const TAGS: &[&str] = &[
    "TODO", "FIXME", "BUG", "NOTE", "HACK", "WARN", "WARNING", "PERF", "XXX", "WIP",
    "MAYBE", "INFO", "DOCS", "TEST", "ERROR", "FIX", "DELETE", "SAFETY", "IMPORTANT",
    "REVIEW", "OPTIMIZE", "TBD", "SECURITY",
];

#[derive(Debug, PartialEq, Eq)]
pub struct Marker {
    pub line: u32,
    pub column: u32,
    pub tag: String,
    pub text: String,
}

pub fn scan(text: &str) -> Vec<Marker> {
    text.lines().enumerate().filter_map(|(i, line)| {
        let trimmed = line.trim_start();
        let prefix = ["<!--", "///", "//", "/**", "/*", "--", "#", ";", "*"].into_iter()
            .find(|prefix| trimmed.starts_with(*prefix))?;
        let content = trimmed[prefix.len()..].trim_start();
        let tag_end = content.find(|c: char| !c.is_ascii_uppercase()).unwrap_or(content.len());
        let tag = &content[..tag_end];
        if !TAGS.contains(&tag) { return None; }
        if content[tag_end..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            return None;
        }
        Some(Marker {
            line: u32::try_from(i + 1).ok()?,
            column: u32::try_from(line.len() - content.len() + 1).ok()?,
            tag: tag.into(),
            text: content.chars().take(240).collect(),
        })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_prefix_and_byte_column() {
        let items = scan("\t// TODO(alice): fix\n# FIXME: x\n-- BUG: y\n");
        assert_eq!(items.len(), 3);
        assert_eq!((items[0].line, items[0].column, items[0].tag.as_str()), (1, 5, "TODO"));
    }

    #[test]
    fn skips_words_and_non_comment_lines() {
        assert!(scan("TODO: no comment\n// TODOLIST\n// TODO_123\n// TODO2\n// todo: lower\n").is_empty());
    }
}
