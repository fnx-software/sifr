//! Small deterministic lexical highlighter for common programming languages.
//! Not a parser: multiline strings/comments and language-specific grammar are
//! intentionally outside this first implementation.

use super::RichSpan;

const KEYWORD: [u8; 3] = [113, 56, 151];
const STRING: [u8; 3] = [21, 112, 75];
const COMMENT: [u8; 3] = [90, 101, 111];
const NUMBER: [u8; 3] = [152, 68, 24];

pub(crate) fn highlight_line(lang: &str, line: &str) -> Vec<RichSpan> {
    let lang = lang.to_ascii_lowercase();
    let supported = ["rust", "rs", "php", "js", "javascript", "ts", "typescript",
        "python", "py", "json", "toml", "sql"].contains(&lang.as_str());
    let plain = |text: &str, foreground| RichSpan { code: true, foreground, ..RichSpan::plain(text) };
    if !supported || line.is_empty() {
        return vec![plain(line, None)];
    }
    let mut result = Vec::new();
    let mut offset = 0;
    while offset < line.len() {
        let rest = &line[offset..];
        let ch = rest.chars().next().unwrap();
        let (len, color) = if (rest.starts_with("//") && !["python", "py", "json", "toml", "sql"].contains(&lang.as_str()))
            || (rest.starts_with('#') && ["php", "python", "py", "toml"].contains(&lang.as_str()))
            || (rest.starts_with("--") && lang == "sql")
        {
            (rest.len(), Some(COMMENT))
        } else if ch == '"' || ch == '\'' {
            let mut length = ch.len_utf8();
            let mut escaped = false;
            for c in rest[length..].chars() {
                length += c.len_utf8();
                if !escaped && c == ch { break; }
                escaped = !escaped && c == '\\';
            }
            (length, Some(STRING))
        } else if ch.is_ascii_digit() {
            let length = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'_').count();
            (length, Some(NUMBER))
        } else if ch.is_alphabetic() || ch == '_' {
            let length: usize = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').map(char::len_utf8).sum();
            let word = &rest[..length];
            let keyword = ["fn", "let", "mut", "pub", "use", "impl", "struct", "enum", "trait",
                "match", "return", "if", "else", "while", "for", "in", "loop", "break", "continue",
                "const", "static", "async", "await", "move", "unsafe", "true", "false", "null",
                "function", "class", "public", "private", "protected", "new", "extends", "import",
                "export", "def", "from", "as", "try", "catch", "except", "None", "True", "False",
                "SELECT", "FROM", "WHERE", "JOIN", "INSERT", "UPDATE", "DELETE", "CREATE", "TABLE"]
                .contains(&word);
            (length, keyword.then_some(KEYWORD))
        } else { (ch.len_utf8(), None) };
        let value = &rest[..len];
        if let Some(last) = result.last_mut() {
            let last: &mut RichSpan = last;
            if last.foreground == color {
                last.text.push_str(value);
            } else {
                result.push(plain(value, color));
            }
        } else { result.push(plain(value, color)); }
        offset += len;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_tokens_without_changing_source() {
        let line = "    let s = \"مرحبا\"; // comment";
        let spans = highlight_line("rust", line);
        assert_eq!(crate::parser::plain_text(&spans), line);
        assert!(spans.iter().any(|s| s.text == "let" && s.foreground == Some(KEYWORD)));
        assert!(spans.iter().any(|s| s.text == "\"مرحبا\"" && s.foreground == Some(STRING)));
        assert!(spans.iter().any(|s| s.text == "// comment" && s.foreground == Some(COMMENT)));
        assert!(highlight_line("text", line).iter().all(|s| s.foreground.is_none()));
    }
}
