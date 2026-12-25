//! Which model an agent really ran on. Only Claude Code's own transcripts on this computer say so. Their format isn't
//! documented and can change, so whatever goes wrong here means "not known", and never an error.

use serde_json::{Map, Value, json};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// How much of a transcript's end is read first. Some have several MB, and the app asks every 3 seconds.
const TAIL: u64 = 1024 * 1024;

/// The model of an agent that a session started.
pub fn model(session: &str, id: &str) -> Option<String> {
    find(&claude_home()?, session, id)
}

/// The entries of `agents.json`, or nothing if it is broken.
pub fn entries(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(text) {
        Ok(Value::Object(all)) => Some(all),
        _ => None,
    }
}

/// Looks up the model of each entry that has none, and of the entry `again`. An old value stays if nothing is found.
pub fn fill(all: &mut Map<String, Value>, again: Option<&str>) {
    for (key, entry) in all.iter_mut() {
        let Some(entry) = entry.as_object_mut() else { continue };
        if entry.get("model").is_some_and(Value::is_string) && again != Some(key) {
            continue;
        }
        let part = |name: &str| entry.get(name).and_then(Value::as_str).unwrap_or("");
        if let Some(found) = model(part("session"), part("id")) {
            entry.insert("model".into(), json!(found));
        }
    }
}

fn claude_home() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    set("CLAUDE_CONFIG_DIR").or_else(|| Some(set("HOME")?.join(".claude")))
}

/// How Claude Code names a project's folder is its own business, so look for the session in each of them.
fn find(home: &Path, session: &str, id: &str) -> Option<String> {
    if !safe(session) || !safe(id) {
        return None;
    }
    let file = format!("{session}/subagents/agent-{id}.jsonl");
    fs::read_dir(home.join("projects")).ok()?.flatten().find_map(|dir| read(&dir.path().join(&file)))
}

/// Whether a session or an id can be a part of a path.
fn safe(name: &str) -> bool {
    !name.is_empty() && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b))
}

fn read(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let start = file.metadata().ok()?.len().saturating_sub(TAIL);
    let mut from = |start: u64| -> Option<String> {
        let mut bytes = Vec::new();
        file.seek(SeekFrom::Start(start)).ok()?;
        file.read_to_end(&mut bytes).ok()?;
        last_model(&bytes)
    };
    from(start).or_else(|| if start > 0 { from(0) } else { None })
}

/// The model of the last reply. A line that is cut off, at either end, isn't valid JSON and doesn't count.
fn last_model(transcript: &[u8]) -> Option<String> {
    transcript.rsplit(|b| *b == b'\n').find_map(|line| {
        let line: Value = serde_json::from_slice(line).ok()?;
        of_reply(&line).map(str::to_string)
    })
}

/// The model that a line of a transcript names, if the line is a reply.
pub(crate) fn of_reply(line: &Value) -> Option<&str> {
    line["message"]["model"].as_str().filter(|model| line["type"] == "assistant" && is_model(model))
}

/// The effort that a line of a transcript names. Models without effort levels have none.
pub(crate) fn effort_of(line: &Value) -> Option<&str> {
    line["effort"].as_str().filter(|e| (1..=20).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_lowercase()))
}

/// Claude Code writes `<synthetic>` for replies that no model gave.
fn is_model(name: &str) -> bool {
    (1..=200).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.:/@[]".contains(&b))
}

/// How people say a model's name: `claude-opus-5-6` is "Opus 5.6". Any other kind of id stays as it is.
pub fn short(id: &str) -> String {
    known(id).unwrap_or_else(|| id.to_string())
}

/// A model and its effort, if that is known: "Opus 5.6 · high effort".
pub fn label(id: &str, effort: Option<&str>) -> String {
    let name = short(id);
    effort.map_or(name.clone(), |e| format!("{name} · {e} effort"))
}

fn known(id: &str) -> Option<String> {
    let digits = |part: &str, sizes: std::ops::RangeInclusive<usize>| sizes.contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    let mut parts: Vec<&str> = id.strip_suffix("[1m]").unwrap_or(id).strip_prefix("claude-")?.split('-').collect();
    if parts.last().is_some_and(|date| digits(date, 8..=8)) {
        parts.pop();
    }
    let (family, version) = parts.split_first()?;
    if family.is_empty() || !family.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    if !(1..=2).contains(&version.len()) || !version.iter().all(|n| digits(n, 1..=2)) {
        return None;
    }
    Some(format!("{}{} {}", family[..1].to_uppercase(), &family[1..], version.join(".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Claude home with one transcript, in the second of two project folders.
    fn home(name: &str, transcript: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("factory-models-{}-{name}", std::process::id()));
        fs::create_dir_all(home.join("projects/-a")).unwrap();
        fs::create_dir_all(home.join("projects/-b/s1/subagents")).unwrap();
        fs::write(home.join("projects/-b/s1/subagents/agent-a1.jsonl"), transcript).unwrap();
        home
    }

    fn reply(model: &str) -> String {
        json!({ "type": "assistant", "message": { "model": model } }).to_string()
    }

    #[test]
    fn the_last_valid_model_wins() {
        let lines = [
            reply("claude-old-1"),
            "broken".into(),
            reply("claude-new-2[1m]"),
            reply("<synthetic>"),
            reply(""),
            reply(&"x".repeat(201)),
            json!({ "type": "assistant", "message": { "model": 5 } }).to_string(),
            json!({ "type": "user", "message": { "model": "claude-user-3" } }).to_string(),
            "7".into(),
            reply("claude-half-4")[..50].to_string(),
        ];
        let home = home("last", &lines.join("\n"));
        assert_eq!(find(&home, "s1", "a1").as_deref(), Some("claude-new-2[1m]"));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn short_names_are_as_people_say_them() {
        for (id, name) in [
            ("claude-opus-5-6", "Opus 5.6"),
            ("claude-sonnet-5", "Sonnet 5"),
            ("claude-sonnet-5-20260101", "Sonnet 5"),
            ("claude-opus-4-1-20250805", "Opus 4.1"),
            ("claude-opus-5-6[1m]", "Opus 5.6"),
            ("claude-sonnet-4-5-20250929[1m]", "Sonnet 4.5"),
            ("claude-fable-10-12", "Fable 10.12"),
        ] {
            assert_eq!(short(id), name, "{id}");
        }
        for id in [
            "claude-3-5-sonnet-20241022",
            "other/model",
            "claude-opus",
            "claude-opus-20260101",
            "claude-opus-5-6-7",
            "claude-opus-5-6-preview",
            "claude-opus-5-202601",
            "claude-opus-5-",
            "claude--5",
            "claude-",
            "us.anthropic.claude-opus-5-6",
            "opus[1m]",
            "",
        ] {
            assert_eq!(short(id), id);
        }
    }

    #[test]
    fn a_label_has_the_effort_only_if_it_is_known() {
        let of = |effort: Value| label("claude-opus-5-6", effort_of(&json!({ "effort": effort })));
        assert_eq!(of(json!("high")), "Opus 5.6 · high effort");
        for odd in [Value::Null, json!(3), json!(""), json!("very high"), json!("<b>"), json!("x".repeat(21))] {
            assert_eq!(of(odd.clone()), "Opus 5.6", "{odd}");
        }
    }

    #[test]
    fn a_model_far_from_the_end_is_found() {
        let long = json!({ "type": "user", "message": "é".repeat(TAIL as usize) }).to_string();
        let home = home("far", &format!("{}\n{long}\n", reply("claude-far-1")));
        assert_eq!(find(&home, "s1", "a1").as_deref(), Some("claude-far-1"));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn what_is_missing_or_unsafe_gives_nothing() {
        let home = home("none", &reply("claude-x-1"));
        // These paths would lead to the transcript if they were used.
        for (session, id) in
            [("s2", "a1"), ("s1", "a2"), ("../-b/s1", "a1"), ("./s1", "a1"), ("..", "a1"), ("", "a1"), ("s1", ""), ("s1", "x/../agent-a1"), ("s1", "a 1")]
        {
            assert_eq!(find(&home, session, id), None, "{session} {id}");
        }
        assert_eq!(find(&home.join("nowhere"), "s1", "a1"), None);
        fs::remove_dir_all(home).unwrap();
    }
}
