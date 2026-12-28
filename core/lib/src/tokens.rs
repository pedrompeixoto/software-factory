//! How many tokens the agents of a job have used, added up from the transcripts that Claude Code writes on this
//! computer. The format isn't documented, so whatever is missing or unknown is skipped without an error. Only numbers,
//! message ids and paths are kept, never the text of a transcript.

use crate::board;
use crate::project::Project;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const HEAD: usize = 10; // lines in which an agent's first prompt must be

/// The transcripts of all agents, so that a second look reads only what is new.
pub struct Tokens {
    home: PathBuf,
    all: HashMap<PathBuf, Transcript>,
}

impl Tokens {
    pub fn new(home: PathBuf) -> Tokens {
        Tokens { home, all: HashMap::new() }
    }

    /// The tokens that the agents of each of these jobs have used up to now. A job without a known total is left out.
    pub fn totals<'a>(&mut self, p: &Project, ids: &[&'a str]) -> HashMap<&'a str, u64> {
        let folders: HashMap<String, &str> = ids.iter().filter(|id| board::valid_id(id)).map(|id| (p.job(id).display().to_string(), *id)).collect();
        let found = find(&self.home);
        self.all.retain(|path, _| found.contains(path));
        let mut out = HashMap::new();
        for path in found {
            let transcript = self.all.entry(path.clone()).or_default();
            if let Some(id) = transcript.look(&path, &folders) {
                let total: &mut u64 = out.entry(id).or_default();
                *total = total.saturating_add(transcript.total());
            }
        }
        out.retain(|_, total| *total > 0);
        out
    }
}

/// The transcripts of all agents. How Claude Code names the folders of projects and sessions isn't documented either.
fn find(home: &Path) -> HashSet<PathBuf> {
    let inside = |dir: PathBuf| fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path());
    let is_agent = |path: &PathBuf| path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("agent-") && n.ends_with(".jsonl"));
    let sessions = inside(home.join("projects")).flat_map(inside);
    sessions.flat_map(|session| inside(session.join("subagents"))).filter(|path| is_agent(path) && path.is_file()).collect()
}

/// The job folder that the first prompt of an agent names.
#[derive(Default)]
enum Names {
    #[default]
    Unknown, // the prompt may not be written yet
    Nothing,
    Job(String),
}

#[derive(Default)]
struct Transcript {
    names: Names,
    offset: u64,
    replies: HashMap<String, u64>, // by message id, since one reply can be on several lines
    others: u64,                   // of replies without an id
}

impl Transcript {
    /// Reads what is new, if the agent worked on one of these jobs, and says on which.
    fn look<'a>(&mut self, path: &Path, folders: &HashMap<String, &'a str>) -> Option<&'a str> {
        if self.offset > 0 && fs::metadata(path).ok()?.len() < self.offset {
            *self = Transcript::default();
        }
        if matches!(self.names, Names::Unknown) {
            self.names = names(path);
        }
        let Names::Job(folder) = &self.names else { return None };
        let id = *folders.get(folder)?;
        self.offset = lines(path, self.offset, |line| {
            self.take(line);
            true
        });
        Some(id)
    }

    fn take(&mut self, line: &[u8]) {
        let Ok(entry) = serde_json::from_slice::<Value>(line) else { return };
        let usage = &entry["message"]["usage"];
        if entry["type"] != "assistant" || !usage.is_object() {
            return;
        }
        let count = |key: &str| usage[key].as_u64().unwrap_or(0);
        let used = count("input_tokens").saturating_add(count("output_tokens")).saturating_add(count("cache_creation_input_tokens"));
        match entry["message"]["id"].as_str() {
            Some(id) => _ = self.replies.insert(id.to_string(), used),
            None => self.others = self.others.saturating_add(used),
        }
    }

    fn total(&self) -> u64 {
        self.replies.values().fold(self.others, |sum, used| sum.saturating_add(*used))
    }
}

/// Gives each complete line from `offset` on to `take`, until that returns false. Returns the offset after the last one.
fn lines(path: &Path, mut offset: u64, mut take: impl FnMut(&[u8]) -> bool) -> u64 {
    let Ok(mut file) = File::open(path) else { return offset };
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return offset;
    }
    let mut file = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        let Ok(size) = file.read_until(b'\n', &mut line) else { return offset };
        if line.last() != Some(&b'\n') {
            return offset; // the end, or a line that is only half written
        }
        offset += size as u64;
        if !take(&line) {
            return offset;
        }
    }
}

fn names(path: &Path) -> Names {
    let (mut seen, mut job) = (0, None);
    lines(path, 0, |line| {
        seen += 1;
        job = serde_json::from_slice(line).ok().and_then(|entry| job_of(&entry));
        job.is_none() && seen < HEAD
    });
    match job {
        Some(job) => Names::Job(job),
        None if seen < HEAD => Names::Unknown,
        None => Names::Nothing,
    }
}

/// The job folder in a prompt of the factory, which `Engine::agent` writes.
fn job_of(entry: &Value) -> Option<String> {
    if entry["type"] != "user" {
        return None;
    }
    let content = &entry["message"]["content"];
    let blocks = content.as_array().into_iter().flatten().filter_map(|block| block["text"].as_str());
    let lines: Vec<&str> = content.as_str().into_iter().chain(blocks).flat_map(str::lines).collect();
    lines.iter().find(|line| line.starts_with("CONFIG: "))?;
    lines.iter().find_map(|line| line.strip_prefix("JOB: ")).map(str::to_string)
}

/// A total in a few characters, such as `84k tokens`. Nothing for 0, which means that it isn't known.
pub fn short(total: u64) -> Option<String> {
    let thousands = total.saturating_add(500) / 1000;
    Some(match total {
        0 => return None,
        1 => "1 token".into(),
        2..1000 => format!("{total} tokens"),
        _ if thousands < 1000 => format!("{thousands}k tokens"),
        _ => {
            let tenths = total.saturating_add(50_000) / 100_000;
            match tenths % 10 {
                0 => format!("{}M tokens", tenths / 10),
                rest => format!("{}.{rest}M tokens", tenths / 10),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    struct Sample {
        dir: PathBuf,
        project: Project,
        tokens: Tokens,
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Sample {
        fn new(name: &str) -> Sample {
            let dir = std::env::temp_dir().join(format!("factory-tokens-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Sample { project: Project { root: dir.join("shop") }, tokens: Tokens::new(dir.join("claude")), dir }
        }

        /// The transcript of an agent, by `<project folder>/<session>/<agent>`.
        fn file(&self, agent: &str) -> PathBuf {
            let (session, agent) = agent.rsplit_once('/').unwrap();
            self.dir.join("claude/projects").join(session).join(format!("subagents/agent-{agent}.jsonl"))
        }

        fn add(&self, agent: &str, text: &str) {
            let path = self.file(agent);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
        }

        fn prompt(&self, id: &str) -> String {
            prompt(&self.project, id)
        }

        fn total(&mut self, id: &str) -> Option<u64> {
            self.tokens.totals(&self.project, &[id]).get(id).copied()
        }
    }

    fn user(content: Value) -> String {
        json!({ "type": "user", "message": { "content": content } }).to_string() + "\n"
    }

    fn prompt(p: &Project, id: &str) -> String {
        user(json!(format!("CONFIG: {}\nROOT: {}\nJOB: {}\nPORT: 5201", p.config_path().display(), p.root.display(), p.job(id).display())))
    }

    fn reply(id: &str, output: u64) -> String {
        let usage = json!({ "input_tokens": 1, "output_tokens": output, "cache_creation_input_tokens": 100, "cache_read_input_tokens": 9_000_000 });
        json!({ "type": "assistant", "message": { "id": id, "usage": usage } }).to_string() + "\n"
    }

    #[test]
    fn adds_up_all_agents_of_a_job_and_no_others() {
        let mut s = Sample::new("agents");
        s.add("-shop/s1/a1", &(s.prompt("a") + &reply("m1", 10)));
        let blocks = user(json!([{ "type": "text", "text": "Hi" }, { "type": "text", "text": format!("CONFIG: x\nJOB: {}", s.project.job("a").display()) }]));
        s.add("-shop-tree/s2/a2", &(user(json!("Some context.")) + &blocks + &reply("m1", 20)));

        s.add("-shop/s1/b1", &(s.prompt("a-2") + &reply("m2", 1000)));
        s.add("-shop/s1/b2", &(prompt(&Project { root: s.dir.join("blog") }, "a") + &reply("m3", 1000)));
        let folder = s.project.job("a").display().to_string();
        for (n, text) in [format!("JOB: {folder}"), "CONFIG: x".into(), format!("CONFIG: x\n- JOB: {folder}"), format!("CONFIG: x\nJOB: {folder}/x")].iter().enumerate() {
            s.add(&format!("-shop/s1/c{n}"), &(user(json!(text)) + &reply("m4", 1000)));
        }
        s.add("-shop/s1/late", &(user(json!("Hi")).repeat(HEAD) + &s.prompt("a") + &reply("m5", 1000)));
        s.add("-shop/s1/quoted", &(s.prompt("a").replace("\"user\"", "\"system\"") + &reply("m6", 1000)));
        assert_eq!(s.total("a"), Some(111 + 121));
        assert_eq!(s.total("a-2"), Some(1101));
        assert_eq!(s.tokens.totals(&s.project, &["a", "a-2", "b", "../x"]), HashMap::from([("a", 232), ("a-2", 1101)]));
    }

    #[test]
    fn a_reply_on_several_lines_counts_once() {
        let mut s = Sample::new("reply");
        s.add("-shop/s1/a1", &(s.prompt("a") + &reply("m1", 1) + &reply("m2", 5) + &reply("m1", 30)));
        assert_eq!(s.total("a"), Some(131 + 106));
        s.add("-shop/s1/a1", &reply("m2", 7));
        assert_eq!(s.total("a"), Some(131 + 108), "its last line came later");
    }

    #[test]
    fn a_second_look_reads_what_is_new() {
        let mut s = Sample::new("new");
        s.add("-shop/s1/a1", &(s.prompt("a") + &reply("m1", 10)));
        assert_eq!(s.total("a"), Some(111));
        let next = reply("m2", 20);
        let (start, end) = next.split_at(30);
        s.add("-shop/s1/a1", start);
        assert_eq!(s.total("a"), Some(111), "the line is only half written");
        s.add("-shop/s1/a1", end);
        assert_eq!(s.total("a"), Some(232));
        s.add("-shop/s2/a2", &(s.prompt("a") + &reply("m1", 30)));
        assert_eq!(s.total("a"), Some(363), "a new transcript");

        fs::write(s.file("-shop/s1/a1"), s.prompt("a") + &reply("m9", 40)).unwrap();
        assert_eq!(s.total("a"), Some(141 + 131), "the file starts over");
        fs::remove_file(s.file("-shop/s2/a2")).unwrap();
        assert_eq!(s.total("a"), Some(141), "a file that is gone");
    }

    #[test]
    fn finds_a_prompt_that_is_written_late() {
        let mut s = Sample::new("late");
        s.add("-shop/s1/a1", "");
        assert_eq!(s.total("a"), None);
        s.add("-shop/s1/a1", &user(json!("Some context.")).repeat(HEAD - 2));
        let prompt = s.prompt("a");
        s.add("-shop/s1/a1", &prompt[..40]);
        assert_eq!(s.total("a"), None);
        s.add("-shop/s1/a1", &prompt[40..]);
        assert_eq!(s.total("a"), None, "no reply yet");
        s.add("-shop/s1/a1", &reply("m1", 10));
        assert_eq!(s.total("a"), Some(111));
    }

    #[test]
    fn odd_lines_are_no_error() {
        let mut s = Sample::new("odd");
        assert_eq!(s.total("a"), None, "Claude Code has no folder");
        s.add("-shop/s1/a1", &("{\n[]\n\n".to_string() + &s.prompt("a")));
        let line = |message: Value| json!({ "type": "assistant", "message": message }).to_string() + "\n";
        for message in [json!(null), json!("x"), json!({}), json!({ "id": "m1", "usage": null }), json!({ "id": "m2", "usage": {} })] {
            s.add("-shop/s1/a1", &line(message));
        }
        s.add("-shop/s1/a1", &line(json!({ "id": 3, "usage": { "input_tokens": "9", "output_tokens": -9, "cache_creation_input_tokens": null } })));
        assert_eq!(s.total("a"), None, "no usage");
        s.add("-shop/s1/a1", "\u{0}broken\n");
        s.add("-shop/s1/a1", &line(json!({ "usage": { "output_tokens": 5 } })).repeat(2));
        assert_eq!(s.total("a"), Some(10), "without an id, each line counts");
        s.add("-shop/s1/a1", &line(json!({ "id": "m4", "usage": { "input_tokens": u64::MAX, "output_tokens": u64::MAX } })));
        s.add("-shop/s1/a2", &(s.prompt("a") + &reply("m1", 1)));
        assert_eq!(s.total("a"), Some(u64::MAX));
    }

    #[test]
    fn a_total_is_short() {
        assert_eq!(short(0), None);
        for (total, text) in [
            (1, "1 token"),
            (950, "950 tokens"),
            (999, "999 tokens"),
            (1_000, "1k tokens"),
            (84_400, "84k tokens"),
            (999_499, "999k tokens"),
            (999_500, "1M tokens"),
            (1_000_000, "1M tokens"),
            (1_240_000, "1.2M tokens"),
        ] {
            assert_eq!(short(total).unwrap(), text, "{total}");
        }
        assert!(short(u64::MAX).is_some());
    }
}
