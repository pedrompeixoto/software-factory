//! Titles, notes, comments and errors may come from outsiders. These make them safe to print.

/// Control characters, and characters that reorder or hide text.
fn is_hidden(c: char) -> bool {
    matches!(c as u32,
        0..=31 | 127..=159 | 0xAD | 0x34F | 0x61C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0
        | 0xFFF0..=0xFFFB | 0xE0000..=0xE0FFF)
}

/// One line of text in which nothing is hidden.
pub fn clean(text: &str) -> String {
    text.chars().map(|c| if is_hidden(c) { ' ' } else { c }).collect()
}

/// The same for a text of several lines.
pub fn clean_lines(text: &str) -> String {
    text.chars().map(|c| if c != '\n' && is_hidden(c) { ' ' } else { c }).collect()
}

/// Something wrong, short enough for an error message.
pub fn shown(text: &str) -> String {
    clean(text).chars().take(60).collect()
}

/// An id for a job from its title: `a-z`, `0-9` and single hyphens.
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    for word in title.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        if !out.is_empty() && out.len() + word.len() > 40 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.extend(word.chars().take(40));
    }
    if out.is_empty() { "job".into() } else { out }
}

/// Takes local paths out of a text that becomes public, and keeps `@name` from notifying anybody.
pub fn public(text: &str, private: &[&str]) -> String {
    let mut text = clean_lines(text);
    for path in private.iter().filter(|p| p.len() > 1) {
        text = text.replace(path, "<local path>");
    }
    let mut code = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("```") {
                code = !code;
                return line.to_string();
            }
            if code { line.to_string() } else { public_line(line) }
        })
        .collect();
    lines.join("\n")
}

fn public_line(line: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    let mut before = ' ';
    let mut chars = line.chars().peekable();
    if line.starts_with('/') {
        out.push('\\'); // some bots read a leading slash as a command
    }
    while let Some(c) = chars.next() {
        if c == '`' {
            code = !code;
        }
        if !code && c == '@' && !before.is_alphanumeric() && chars.peek().is_some_and(|n| n.is_alphanumeric()) {
            let mut name = String::from("@");
            while let Some(n) = chars.next_if(|n| n.is_alphanumeric() || matches!(n, '-' | '_' | '/')) {
                name.push(n);
            }
            out.push_str(&format!("`{name}`"));
            before = '`';
            continue;
        }
        if !code && c == '<' {
            out.push_str("&lt;");
        } else {
            out.push(c);
        }
        before = c;
    }
    out
}

/// The part of a markdown text under a heading, up to the next one of the same or a higher level.
pub fn section(text: &str, heading: &str) -> Option<String> {
    let level = heading.chars().take_while(|c| *c == '#').count();
    let mut lines = text.lines().skip_while(|l| l.trim_end() != heading);
    lines.next()?;
    let mut code = false;
    let part: Vec<&str> = lines
        .take_while(|line| {
            if line.trim_start().starts_with("```") {
                code = !code;
            }
            let hashes = line.chars().take_while(|c| *c == '#').count();
            code || hashes == 0 || hashes > level || !line[hashes..].starts_with(' ')
        })
        .collect();
    Some(part.join("\n").trim().to_string())
}

/// Takes out `<!-- comments -->`.
pub fn without_comments(text: &str) -> String {
    let mut parts = text.split("<!--");
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        if let Some((_, rest)) = part.split_once("-->") {
            out.push_str(rest);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_nothing() {
        assert_eq!(clean("a\nb\u{1b}[31m\u{200b}\u{202e}\u{e0100}c"), "a b [31m   c");
        assert_eq!(clean("Café ✓ 日本"), "Café ✓ 日本");
    }

    #[test]
    fn makes_ids() {
        assert_eq!(slug("Snooze reminders!"), "snooze-reminders");
        assert_eq!(slug("--- ✓ ---"), "job");
        assert!(slug(&"long ".repeat(40)).len() <= 40);
    }

    #[test]
    fn public_text_notifies_nobody() {
        assert_eq!(public("Hi @bob, a@b.c `@code` /Users/me/x", &["/Users/me"]), "Hi `@bob`, a@b.c `@code` <local path>/x".replace("<l", "&lt;l"));
        assert_eq!(public("/merge\n<b>", &[]), "\\/merge\n&lt;b>");
    }

    #[test]
    fn finds_sections() {
        let text = "# T\n## A\none\n### B\ntwo\n```\n## no\n```\n## C\nthree";
        assert_eq!(section(text, "## A").unwrap(), "one\n### B\ntwo\n```\n## no\n```");
        assert_eq!(section(text, "## C").unwrap(), "three");
        assert_eq!(section(text, "## D"), None);
    }
}
