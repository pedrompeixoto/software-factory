//! What a builder is doing, read from the transcript that Claude Code writes on this computer. The format isn't
//! documented, so whatever is missing or unknown is skipped without an error. Steps can hold private values: they are
//! only for the app's window, and are never saved or published.

use crate::board;
use crate::models;
use crate::project::{self, Project};
use crate::text::clean;
use crate::time;
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const KEEP: usize = 1000; // steps of one transcript
const CODE: usize = 80; // characters
const TEXT: usize = 200;

/// The words for a command that has no description, by the whole words that it starts with.
const COMMANDS: [(&[&str], &str, &str); 10] = [
    (&["npm test", "npm run test", "pnpm test", "yarn test", "cargo test", "go test", "pytest"], "Running the tests", "Ran the tests"),
    (&["npm run build", "pnpm build", "yarn build", "cargo build", "go build"], "Building the project", "Built the project"),
    (&["npm run lint", "pnpm lint", "yarn lint", "cargo clippy", "cargo check"], "Checking the code", "Checked the code"),
    (&["cargo fmt"], "Checking the code format", "Checked the code format"), // only with `--check`
    (&["npm install", "npm ci", "pnpm install", "yarn install"], "Installing the dependencies", "Installed the dependencies"),
    (&["git status", "git diff"], "Looking at the changes", "Looked at the changes"),
    (&["git log", "git show"], "Looking at the Git history", "Looked at the Git history"),
    (&["git commit"], "Committing the changes", "Committed the changes"),
    (&["grep", "rg", "git grep"], "Searching the files", "Searched the files"),
    (&["ls"], "Listing files", "Listed files"),
];

/// The builder that works on a job of the board now, as `run.json` names it.
pub fn at_work(p: &Project, job: &Value) -> Option<Value> {
    let id = board::text(job, "id");
    let run = p.run(id).ok()?;
    let step = if run["step"] == "build" {
        // A job that is paused, or queued after that, keeps its step and maybe an agent of another session.
        if job["stage"] != "building" {
            return None;
        }
        "build"
    } else {
        // `agents.fix` can stay behind after a fix, so the watch must be at that step too.
        let watch = project::read_json(&p.job(id).join("watch.json"), json!({})).ok()?;
        if watch["status"] != "watching" || watch["step"] != "fix" {
            return None;
        }
        "fix"
    };
    Some(run["agents"][step].clone()).filter(Value::is_object)
}

/// All agents that work on a job of the board now, as `run.json` names them.
pub fn all_at_work(p: &Project, job: &Value) -> Vec<Value> {
    if let Some(builder) = at_work(p, job) {
        return vec![builder];
    }
    let (step, keys): (&str, &[&str]) = match board::text(job, "stage") {
        "intake" => ("intake", &["intake"]),
        "planning" => ("plan", &["plan"]),
        "reviewing" => ("review", &["review-ui-ux", "review-security", "review-code"]),
        "approving" => ("approve", &["approve"]),
        _ => return Vec::new(),
    };
    let Ok(run) = p.run(board::text(job, "id")) else { return Vec::new() };
    // Without a step, the job is at the first one of its stage. For an outside PR, that isn't the review yet.
    let now = run["step"].as_str().or(Some(step).filter(|s| *s != "review"));
    if now != Some(step) {
        return Vec::new();
    }
    keys.iter().map(|key| run["agents"][key].clone()).filter(Value::is_object).collect()
}

/// The last builder of a job, also after its work.
pub fn builder(p: &Project, id: &str) -> Option<Value> {
    Some(p.run(id).ok()?["agents"]["builder"].clone()).filter(Value::is_object)
}

/// Claude Code's own folder.
pub fn claude_home() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(dir) => dir.into(),
        None => Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".claude"),
    }
}

/// One thing that the builder did: a tool that it used, or a text that it wrote.
#[derive(Debug, PartialEq)]
pub struct Step {
    pub time: i64,
    pub what: What,
}

#[derive(Debug, PartialEq)]
pub enum What {
    /// `code` belongs to the words, as in "Reading `a.rs`". `command` is what ran, if the words don't have it.
    Tool {
        doing: String,
        done: String,
        code: Option<String>,
        command: Option<String>,
    },
    Text(String),
}

impl Step {
    pub fn json(&self) -> Value {
        let time = time::format(self.time);
        match &self.what {
            What::Tool { doing, done, code, command } => {
                let mut step = json!({ "time": time, "doing": doing, "done": done, "code": code });
                if let Some(command) = command {
                    step["command"] = json!(command);
                }
                step
            }
            What::Text(text) => json!({ "time": time, "text": text }),
        }
    }
}

/// The transcripts that were read so far, by session and agent, so that a second look reads only what is new.
pub struct Readers {
    home: PathBuf,
    all: HashMap<(String, String), Reader>,
}

impl Readers {
    pub fn new(home: PathBuf) -> Readers {
        Readers { home, all: HashMap::new() }
    }

    /// The transcript of an agent of this job, up to now, or nothing if it can't be read.
    pub fn read(&mut self, p: &Project, id: &str, agent: &Value) -> Option<&Reader> {
        let (session, agent) = (agent["session"].as_str()?, agent["agent"].as_str()?);
        if !board::valid_id(id) || !is_name(session) || !is_name(agent) {
            return None;
        }
        let key = (session.to_string(), agent.to_string());
        if !self.all.get(&key).is_some_and(|r| r.path.is_file()) {
            self.all.remove(&key);
            let path = find(&self.home, session, agent)?;
            self.all.insert(key.clone(), Reader::new(path, p, id));
        }
        let reader = self.all.get_mut(&key)?;
        reader.read()?;
        Some(reader)
    }
}

/// If a session or agent id is safe in a path.
fn is_name(id: &str) -> bool {
    !id.is_empty() && !id.contains("..") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b))
}

/// Looks in the folder of each project, since how Claude Code names them isn't documented either.
fn find(home: &Path, session: &str, agent: &str) -> Option<PathBuf> {
    let file = Path::new(session).join("subagents").join(format!("agent-{agent}.jsonl"));
    fs::read_dir(home.join("projects")).ok()?.flatten().map(|dir| dir.path().join(&file)).find(|path| path.is_file())
}

pub struct Reader {
    path: PathBuf,
    offset: u64,
    first: Option<i64>,
    prompt: Option<i64>,
    model: Option<String>,
    effort: Option<String>,
    steps: VecDeque<Step>,
    places: Places,
}

impl Reader {
    fn new(path: PathBuf, p: &Project, id: &str) -> Reader {
        Reader { path, offset: 0, first: None, prompt: None, model: None, effort: None, steps: VecDeque::new(), places: Places::new(p, id) }
    }

    /// When the builder got its last prompt. A builder that is resumed for a fix gets a new one.
    pub fn start(&self) -> Option<i64> {
        self.prompt.or(self.first)
    }

    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter()
    }

    pub fn last(&self) -> Option<&Step> {
        self.steps.back()
    }

    /// The model that gave the last reply.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// The effort of the last reply. It is what the agent really runs with, also if no setting chose it.
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }

    fn read(&mut self) -> Option<()> {
        let mut file = File::open(&self.path).ok()?;
        if file.metadata().ok()?.len() < self.offset {
            (self.offset, self.first, self.prompt, self.model, self.effort) = (0, None, None, None, None);
            self.steps.clear();
        }
        file.seek(SeekFrom::Start(self.offset)).ok()?;
        let mut file = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let size = file.read_until(b'\n', &mut line).ok()?;
            if line.last() != Some(&b'\n') {
                return Some(()); // the end, or a line that is only half written
            }
            self.offset += size as u64;
            if let Ok(entry) = serde_json::from_slice(&line) {
                self.take(&entry);
            }
        }
    }

    fn take(&mut self, entry: &Value) {
        if let Some(model) = models::of_reply(entry) {
            self.model = Some(model.to_string());
            self.effort = models::effort_of(entry).map(str::to_string);
        }
        let Some(time) = entry["timestamp"].as_str().and_then(seconds) else { return };
        self.first = self.first.or(Some(time));
        let content = &entry["message"]["content"];
        if entry["type"] == "user" && content.as_str().is_some_and(|t| t.lines().any(|l| l.starts_with("CONFIG: "))) {
            self.prompt = Some(time);
        }
        if entry["type"] != "assistant" {
            return;
        }
        for what in content.as_array().into_iter().flatten().filter_map(|block| self.places.what(block)) {
            if self.steps.len() == KEEP {
                self.steps.pop_front();
            }
            self.steps.push_back(Step { time, what });
        }
    }
}

/// `2026-01-01T12:00:00.123Z`, with or without the fraction.
pub(crate) fn seconds(text: &str) -> Option<i64> {
    match text.split_once('.') {
        Some((start, rest)) if rest.ends_with('Z') => time::parse(&format!("{start}Z")),
        _ => time::parse(text),
    }
}

/// The folders of a job. Paths in them are shown without them.
struct Places {
    worktrees: [String; 2],
    all: [String; 3],
}

impl Places {
    fn new(p: &Project, id: &str) -> Places {
        let trees = p.root.join(".claude/worktrees");
        let worktrees = [id.to_string(), format!("{id}-watch")].map(|name| trees.join(name).display().to_string());
        let all = [worktrees[0].clone(), worktrees[1].clone(), p.job(id).display().to_string()];
        Places { worktrees, all }
    }

    /// A block of the builder's message. Only the fields that are named here and in `bash` are ever read: others hold
    /// whole files.
    fn what(&self, block: &Value) -> Option<What> {
        if block["type"] == "text" {
            return self.short(block["text"].as_str()?, TEXT, false).map(What::Text);
        }
        if block["type"] != "tool_use" {
            return None;
        }
        let (name, input) = (block["name"].as_str()?, &block["input"]);
        let path = || self.short(input["file_path"].as_str().or(input["notebook_path"].as_str())?, CODE, false);
        let (doing, done, code) = match name {
            "Bash" => return self.bash(input),
            "Read" => ("Reading", "Read", Some(path()?)),
            "Edit" | "MultiEdit" | "NotebookEdit" => ("Editing", "Edited", Some(path()?)),
            "Write" => ("Writing", "Wrote", Some(path()?)),
            "Grep" | "Glob" => ("Searching the files", "Searched the files", None),
            "SubagentHandback" => ("Handing back its report", "Handed back its report", None),
            _ => ("Using", "Used", Some(self.short(name, CODE, false)?)),
        };
        Some(What::Tool { doing: doing.into(), done: done.into(), code, command: None })
    }

    /// A command in plain words: its description, or else the words of a known command, or else the command itself.
    fn bash(&self, input: &Value) -> Option<What> {
        let text = input["command"].as_str()?;
        let command = self.command(text)?;
        let description = input["description"].as_str().and_then(|d| self.short(d, CODE, false));
        let words = description.map(|d| (d.clone(), d)).or_else(|| known(self.without_cd(text.trim())).map(|(doing, done)| (doing.into(), done.into())));
        Some(match words {
            Some((doing, done)) => What::Tool { doing, done, code: None, command: Some(command) },
            None => What::Tool { doing: "Running".into(), done: "Ran".into(), code: Some(command), command: None },
        })
    }

    /// The first line of a command, since the next ones can hold a file's content.
    fn command(&self, command: &str) -> Option<String> {
        let command = self.without_cd(command.trim());
        let (line, rest) = command.split_once('\n').unwrap_or((command, ""));
        self.short(line, CODE, !rest.trim().is_empty())
    }

    /// Takes off the `cd <worktree> &&` that most commands start with.
    fn without_cd<'a>(&self, command: &'a str) -> &'a str {
        let after = |worktree: &String| {
            let rest = command.strip_prefix("cd ")?.trim_start();
            let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
            let rest = rest.strip_prefix(|c| Some(c) == quote).unwrap_or(rest).strip_prefix(worktree.as_str())?;
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            let rest = quote.map_or(Some(rest), |q| rest.strip_prefix(q))?.trim_start_matches([' ', '\t', '\r']);
            let rest = ["&&", ";", "\n"].iter().find_map(|end| rest.strip_prefix(end))?.trim_start();
            Some(rest).filter(|r| !r.is_empty())
        };
        self.worktrees.iter().find_map(after).unwrap_or(command)
    }

    /// One line in which nothing is hidden, with `…` at the end if something was cut. Nothing if it is blank.
    fn short(&self, text: &str, max: usize, cut: bool) -> Option<String> {
        let text = clean(&self.all.iter().fold(text.to_string(), |text, place| relative(&text, place)));
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return None;
        }
        if !cut && text.chars().count() <= max {
            return Some(text);
        }
        let start: String = text.chars().take(max - 1).collect();
        Some(format!("{}…", start.trim_end()))
    }
}

/// The words for a command of the table, in both forms. Nothing if it may do a second thing, which the words would hide.
/// This isn't a shell parser: a `;` in quotes is refused too.
fn known(command: &str) -> Option<(&'static str, &'static str)> {
    let command = command.replace("2>&1", " ");
    if command.contains(['\n', '\r', '&', ';', '>', '<', '`']) || command.contains("$(") {
        return None;
    }
    let mut parts = command.split('|').map(|part| part.split_whitespace().collect::<Vec<_>>());
    let words = parts.next()?;
    if !parts.all(|part| part.first().is_some_and(|first| ["head", "tail", "grep", "wc"].contains(first))) {
        return None;
    }
    let starts = |start: &&str| words.starts_with(&start.split(' ').collect::<Vec<_>>());
    let (_, doing, done) = COMMANDS.iter().find(|(all, ..)| all.iter().any(starts))?;
    if words.starts_with(&["cargo", "fmt"]) && !words.contains(&"--check") {
        return Some(("Formatting the code", "Formatted the code"));
    }
    Some((doing, done))
}

/// Takes a folder off the paths in a text. The folder itself becomes `.`.
fn relative(text: &str, folder: &str) -> String {
    let in_name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut parts = text.split(folder);
    let mut out = parts.next().unwrap_or("").to_string();
    for part in parts {
        if part.starts_with(in_name) {
            out.push_str(folder); // another folder, whose name only starts the same
            out.push_str(part);
            continue;
        }
        match part.strip_prefix('/').filter(|rest| rest.starts_with(in_name)) {
            Some(rest) => out.push_str(rest),
            None => out.extend([".", part]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const SESSION: &str = "5e55-10n";
    const AGENT: &str = "a1b2";
    const NONE: [Value; 0] = [];

    struct Sample {
        dir: PathBuf,
        project: Project,
        readers: Readers,
    }

    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Sample {
        fn new(name: &str) -> Sample {
            let dir = std::env::temp_dir().join(format!("factory-activity-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("claude/projects/-shop/other-session")).unwrap();
            fs::create_dir_all(dir.join("claude/projects/-work").join(SESSION).join("subagents")).unwrap();
            Sample { project: Project { root: dir.join("shop") }, readers: Readers::new(dir.join("claude")), dir }
        }

        fn file(&self) -> PathBuf {
            self.dir.join(format!("claude/projects/-work/{SESSION}/subagents/agent-{AGENT}.jsonl"))
        }

        fn add(&self, text: &str) {
            let mut file = fs::OpenOptions::new().create(true).append(true).open(self.file()).unwrap();
            file.write_all(text.as_bytes()).unwrap();
        }

        fn read(&mut self) -> Option<&Reader> {
            self.readers.read(&self.project, "a", &json!({ "session": SESSION, "agent": AGENT }))
        }

        fn worktree(&self) -> String {
            self.dir.join("shop/.claude/worktrees/a").display().to_string()
        }

        /// How a block is shown while it is the last step, with the code part in backticks.
        fn shown(&self, block: Value) -> Option<String> {
            Places::new(&self.project, "a").what(&block).map(|what| match what {
                What::Text(text) => format!("“{text}”"),
                What::Tool { doing, code: Some(code), .. } => format!("{doing} `{code}`"),
                What::Tool { doing, .. } => doing,
            })
        }

        fn command(&self, command: &str) -> String {
            self.shown(tool("Bash", json!({ "command": command }))).unwrap()
        }
    }

    fn tool(name: &str, input: Value) -> Value {
        json!({ "type": "tool_use", "name": name, "input": input })
    }

    fn line(kind: &str, time: &str, content: Value) -> String {
        format!("{}\n", json!({ "type": kind, "timestamp": format!("2026-01-01T{time}.123Z"), "message": { "content": content } }))
    }

    fn bash(time: &str, command: &str) -> String {
        line("assistant", time, json!([tool("Bash", json!({ "command": command }))]))
    }

    fn codes(reader: &Reader) -> Vec<&str> {
        reader
            .steps()
            .filter_map(|s| match &s.what {
                What::Tool { code, .. } => code.as_deref(),
                What::Text(_) => None,
            })
            .collect()
    }

    fn at(time: &str) -> Option<i64> {
        time::parse(&format!("2026-01-01T{time}Z"))
    }

    #[test]
    fn names_each_step() {
        let s = Sample::new("names");
        let secret = "SECRET";
        for (name, input, doing, done, code) in [
            ("Bash", json!({ "command": "make", "timeout": secret }), "Running", "Ran", Some("make")),
            ("Read", json!({ "file_path": "/etc/hosts", "description": secret }), "Reading", "Read", Some("/etc/hosts")),
            ("Edit", json!({ "file_path": "/a.js", "old_string": secret, "new_string": secret }), "Editing", "Edited", Some("/a.js")),
            ("MultiEdit", json!({ "file_path": "/a.js", "edits": [secret] }), "Editing", "Edited", Some("/a.js")),
            ("NotebookEdit", json!({ "notebook_path": "/a.ipynb", "new_source": secret }), "Editing", "Edited", Some("/a.ipynb")),
            ("Write", json!({ "file_path": "/a.js", "content": secret, "description": secret }), "Writing", "Wrote", Some("/a.js")),
            ("SubagentHandback", json!({ "message": secret }), "Handing back its report", "Handed back its report", None),
            ("Grep", json!({ "pattern": secret, "description": secret }), "Searching the files", "Searched the files", None),
            ("Glob", json!({ "pattern": secret }), "Searching the files", "Searched the files", None),
            ("Agent", json!({ "description": secret, "prompt": secret }), "Using", "Used", Some("Agent")),
        ] {
            let what = Places::new(&s.project, "a").what(&tool(name, input)).unwrap();
            assert_eq!(what, What::Tool { doing: doing.into(), done: done.into(), code: code.map(String::from), command: None }, "{name}");
        }
        assert_eq!(s.shown(json!({ "type": "text", "text": "Now\n the tests." })).unwrap(), "“Now the tests.”");
        for block in [
            json!({ "type": "text", "text": " \n" }),
            json!({ "type": "thinking", "thinking": secret }),
            json!({ "type": "tool_result", "content": secret }),
            json!({ "type": "new", "text": secret }),
            tool("Bash", json!({})),
            tool("Bash", json!({ "description": secret })),
            tool("Bash", json!({ "command": " ", "description": secret })),
            tool("Write", json!({ "content": secret })),
            json!("text"),
        ] {
            assert_eq!(s.shown(block.clone()), None, "{block}");
        }
    }

    #[test]
    fn skips_every_other_line() {
        let mut s = Sample::new("skips");
        s.add(&line("user", "10:00:00", json!([{ "type": "tool_result", "content": "CONFIG: x" }])));
        s.add(&line("api-request-blob", "10:00:01", json!([tool("Bash", json!({ "command": "twice" }))])));
        s.add(&line("news", "10:00:02", json!([{ "type": "text", "text": "Hi" }])));
        s.add("{ broken\n\n[]\n7\n{\"type\":\"assistant\"}\n");
        s.add(&bash("10:00:03", "no time").replace("2026-01-01T", "soon "));
        let mut file = fs::OpenOptions::new().append(true).open(s.file()).unwrap();
        file.write_all(&[bash("10:00:04", "bad ").trim_end().as_bytes(), b"\xff\n"].concat()).unwrap();
        s.add(&line("assistant", "10:00:05", json!("plain")));
        assert_eq!(s.read().unwrap().steps().count(), 0);
        s.add(&bash("10:00:06", "make"));
        let reader = s.read().unwrap();
        assert_eq!(codes(reader), ["make"]);
        assert_eq!((reader.start(), reader.last().unwrap().time), (at("10:00:00"), at("10:00:06").unwrap()));
        assert_eq!(reader.last().unwrap().json(), json!({ "time": "2026-01-01T10:00:06Z", "doing": "Running", "done": "Ran", "code": "make" }));
    }

    #[test]
    fn reads_only_what_is_new() {
        let mut s = Sample::new("new");
        let (one, two) = (bash("10:00:00", "one"), bash("10:00:01", "two é"));
        let half = two.find('é').unwrap() + 1; // in the middle of a character
        s.add(&one);
        fs::OpenOptions::new().append(true).open(s.file()).unwrap().write_all(&two.as_bytes()[..half]).unwrap();
        assert_eq!(codes(s.read().unwrap()), ["one"]);
        assert_eq!(codes(s.read().unwrap()), ["one"]);
        fs::OpenOptions::new().append(true).open(s.file()).unwrap().write_all(&two.as_bytes()[half..]).unwrap();
        assert_eq!(codes(s.read().unwrap()), ["one", "two é"]);
        assert_eq!(codes(s.read().unwrap()), ["one", "two é"]);
        // What was read already isn't read again, so a change to it goes unnoticed.
        fs::write(s.file(), [one.replace("one", "ONE"), two, bash("10:00:02", "three")].concat()).unwrap();
        assert_eq!(codes(s.read().unwrap()), ["one", "two é", "three"]);
        fs::write(s.file(), bash("11:00:00", "again")).unwrap();
        let reader = s.read().unwrap();
        assert_eq!((codes(reader), reader.start()), (vec!["again"], at("11:00:00")));

        s.add(&(0..KEEP).map(|n| bash("11:00:01", &format!("n{n}"))).collect::<String>());
        let reader = s.read().unwrap();
        assert_eq!((reader.steps().count(), codes(reader)[0]), (KEEP, "n0"));
        fs::remove_file(s.file()).unwrap();
        assert!(s.read().is_none());
    }

    #[test]
    fn remembers_the_model_of_the_last_reply() {
        let mut s = Sample::new("model");
        let reply = |model: &str| {
            let message = json!({ "model": model, "content": [] });
            format!("{}\n", json!({ "type": "assistant", "timestamp": "2026-01-01T10:00:00Z", "message": message }))
        };
        s.add(&line("user", "10:00:00", json!("CONFIG: /x")));
        assert_eq!(s.read().unwrap().model(), None, "it hasn't replied yet");
        s.add(&[reply("claude-old-1"), reply("claude-new-2"), reply("<synthetic>"), reply("a b"), bash("10:00:01", "ls")].concat());
        s.add(&reply("claude-user-3").replace("assistant", "user"));
        assert_eq!(s.read().unwrap().model(), Some("claude-new-2"));
        assert_eq!(s.read().unwrap().model(), Some("claude-new-2"), "nothing is new");
        s.add(&reply("claude-later-4"));
        assert_eq!(s.read().unwrap().model(), Some("claude-later-4"));
        fs::write(s.file(), bash("11:00:00", "again")).unwrap();
        assert_eq!(s.read().unwrap().model(), None, "the file started over");
    }

    #[test]
    fn remembers_the_effort_of_the_last_reply() {
        let mut s = Sample::new("effort");
        let reply = |model: &str, effort: Value| format!("{}\n", json!({ "type": "assistant", "message": { "model": model }, "effort": effort }));
        s.add(&reply("claude-a-1", json!("low")));
        assert_eq!(s.read().unwrap().effort(), Some("low"));
        s.add(&[reply("claude-a-1", json!("max")), reply("<synthetic>", json!("low"))].concat());
        assert_eq!(s.read().unwrap().effort(), Some("max"), "no model gave the last one");
        s.add(&reply("claude-b-2", Value::Null));
        let reader = s.read().unwrap();
        assert_eq!((reader.model(), reader.effort()), (Some("claude-b-2"), None), "never the effort of another model");
        s.add(&reply("claude-a-1", json!("high")));
        assert_eq!(s.read().unwrap().effort(), Some("high"));
        fs::write(s.file(), bash("11:00:00", "again")).unwrap();
        assert_eq!(s.read().unwrap().effort(), None, "the file started over");
    }

    #[test]
    fn a_new_prompt_moves_the_start() {
        let mut s = Sample::new("prompt");
        s.add(&line("user", "09:59:00", json!("Hello")));
        assert_eq!(s.read().unwrap().start(), at("09:59:00"));
        s.add(&line("user", "10:00:00", json!("CONFIG: /x\nJOB: /y")));
        s.add(&bash("10:01:00", "one"));
        assert_eq!(s.read().unwrap().start(), at("10:00:00"));
        s.add(&line("user", "12:00:00", json!("The coordinator sent a message:\nCONFIG: /x\nFIX: /y")));
        s.add(&line("user", "12:01:00", json!("The file says CONFIG: /x")));
        let reader = s.read().unwrap();
        assert_eq!((reader.start(), codes(reader)), (at("12:00:00"), vec!["one"]));
    }

    #[test]
    fn makes_steps_short_and_safe() {
        let s = Sample::new("short");
        let tree = s.worktree();
        let read = |path: String| s.shown(tool("Read", json!({ "file_path": path }))).unwrap();
        assert_eq!(read(format!("{tree}/src/a.rs")), "Reading `src/a.rs`");
        assert_eq!(read(format!("{tree}-watch/src/a.rs")), "Reading `src/a.rs`");
        let other = format!("{tree}-2/a.rs");
        assert_eq!(relative(&other, &tree), other);
        assert_eq!(read(s.project.job("a").join("spec.md").display().to_string()), "Reading `spec.md`");

        for start in [format!("cd {tree} && "), format!("cd \"{tree}\" &&\n"), format!("cd '{tree}/'; "), format!("cd {tree}\n"), format!("cd {tree}-watch&&")] {
            assert_eq!(s.command(&format!("{start}make")), "Running `make`", "{start}");
            assert_eq!(s.command(&format!("{start}npm test")), "Running the tests", "{start}");
        }
        assert_eq!(s.command(&format!("cd {tree}/core && ls {tree} \"{tree}/b c\"")), "Running `cd core && ls . \"b c\"`");
        assert_eq!(s.command(&format!("cd {tree}")), "Running `cd .`");
        assert_eq!(s.command(&format!("cd {tree} && cat > a.txt <<'EOF'\nSECRET\nEOF")), "Running `cat > a.txt <<'EOF'…`");
        assert_eq!(s.command("du\u{202e}  -h\u{1b}[31m\t.\n"), "Running `du -h [31m .`");

        let long = s.command(&"é日".repeat(60));
        assert_eq!(long, format!("Running `{}é…`", "é日".repeat(39)));
        assert_eq!(s.command(&"é".repeat(80)), format!("Running `{}`", "é".repeat(80)));
        let text = s.shown(json!({ "type": "text", "text": "ü".repeat(201) })).unwrap();
        assert_eq!(text, format!("“{}…”", "ü".repeat(199)));
    }

    #[test]
    fn a_description_says_what_a_command_does() {
        let s = Sample::new("description");
        let tree = s.worktree();
        let what =
            |command: &str, description: Value| Places::new(&s.project, "a").what(&tool("Bash", json!({ "command": command, "description": description }))).unwrap();
        let long = "é".repeat(81);
        for (description, shown) in [
            ("Run the unit tests", "Run the unit tests".to_string()),
            (" Run\u{202e} the\u{1b}\n\ttests ", "Run the tests".into()),
            (&format!("List {tree}/src"), "List src".into()),
            (&long, format!("{}…", "é".repeat(79))),
        ] {
            let command = format!("cd {tree} && npm test {tree}/a.js");
            let expected = What::Tool { doing: shown.clone(), done: shown.clone(), code: None, command: Some("npm test a.js".into()) };
            assert_eq!(what(&command, json!(description)), expected);
            let step = Step { time: at("10:00:00").unwrap(), what: expected };
            let json = json!({ "time": "2026-01-01T10:00:00Z", "doing": shown, "done": shown, "code": null, "command": "npm test a.js" });
            assert_eq!(step.json(), json);
        }
        let What::Tool { command, .. } = what("cat > a.txt <<'EOF'\nSECRET\nEOF", json!("Write a file")) else { panic!() };
        assert_eq!(command.unwrap(), "cat > a.txt <<'EOF'…");
        for none in [json!(""), json!(" \n\u{200b}"), json!(7), json!(["Run"]), Value::Null] {
            let raw = What::Tool { doing: "Running".into(), done: "Ran".into(), code: Some("make".into()), command: None };
            assert_eq!(what("make", none.clone()), raw, "{none}");
            let known = What::Tool { doing: "Listing files".into(), done: "Listed files".into(), code: None, command: Some("ls".into()) };
            assert_eq!(what("ls", none.clone()), known, "{none}");
        }
    }

    #[test]
    fn knows_common_commands() {
        let s = Sample::new("known");
        let tree = s.worktree();
        let both = |command: &str| match Places::new(&s.project, "a").what(&tool("Bash", json!({ "command": command }))) {
            Some(What::Tool { doing, done, code: None, command: Some(_) }) => (doing, done),
            other => panic!("{command}: {other:?}"),
        };
        for (starts, doing, done) in [
            ("npm test, npm run test, pnpm test, yarn test, cargo test, go test, pytest", "Running the tests", "Ran the tests"),
            ("npm run build, pnpm build, yarn build, cargo build, go build", "Building the project", "Built the project"),
            ("npm run lint, pnpm lint, yarn lint, cargo clippy, cargo check", "Checking the code", "Checked the code"),
            ("cargo fmt --check, cargo fmt --all -- --check", "Checking the code format", "Checked the code format"),
            ("cargo fmt, cargo fmt --all, cargo fmt | grep --check", "Formatting the code", "Formatted the code"),
            ("npm install, npm ci, pnpm install, yarn install", "Installing the dependencies", "Installed the dependencies"),
            ("git status, git diff", "Looking at the changes", "Looked at the changes"),
            ("git log, git show", "Looking at the Git history", "Looked at the Git history"),
            ("git commit", "Committing the changes", "Committed the changes"),
            ("grep, rg, git grep", "Searching the files", "Searched the files"),
            ("ls", "Listing files", "Listed files"),
        ] {
            for start in starts.split(", ") {
                for command in [
                    start.to_string(),
                    format!("{start}  -x a"),
                    format!("cd {tree} && {start}"),
                    format!("{start} 2>&1"),
                    format!("{start} | tail -20"),
                    format!("cd {tree} && {start} 2>&1 | grep x | wc -l"),
                ] {
                    assert_eq!(both(&command), (doing.into(), done.into()), "{command}");
                }
            }
        }
    }

    #[test]
    fn never_hides_a_second_command() {
        let s = Sample::new("second");
        for command in [
            "npm test && rm -rf x",
            "npm test & rm x",
            "npm test || rm x",
            "git status; ls",
            "ls > a.txt",
            "ls 2>&1 > a.txt",
            "grep -f - < a.txt",
            "ls `rm x`",
            "ls $(rm x)",
            "grep x | xargs rm",
            "grep x | headless",
            "ls |",
            "cargo testing",
            "npm run test:e2e",
            "cargo",
            "make",
        ] {
            assert_eq!(s.command(command), format!("Running `{command}`"));
        }
        assert_eq!(s.command("ls\nrm x"), "Running `ls…`");
        assert_eq!(s.command(&format!("cd {}/core && ls", s.worktree())), "Running `cd core && ls`");
    }

    #[test]
    fn refuses_ids_that_leave_the_folder() {
        let mut s = Sample::new("ids");
        assert!(s.read().is_none(), "there is no transcript yet");
        s.add(&bash("10:00:00", "ls"));
        assert!(s.read().is_some());
        fs::copy(s.file(), s.dir.join("claude/projects/agent-x.jsonl")).unwrap();
        fs::create_dir_all(s.dir.join("claude/projects/subagents")).unwrap();
        fs::copy(s.file(), s.dir.join("claude/projects/subagents/agent-x.jsonl")).unwrap();
        for (session, agent) in [("..", "x"), ("-work/..", "x"), (SESSION, "../../../x"), (SESSION, "x/a1b2"), ("", "x"), (SESSION, "")] {
            assert!(s.readers.read(&s.project, "a", &json!({ "session": session, "agent": agent })).is_none(), "{session} {agent}");
        }
        assert!(s.readers.read(&s.project, "a", &json!({ "agent": AGENT })).is_none());
        assert!(s.readers.read(&s.project, "../a", &json!({ "session": SESSION, "agent": AGENT })).is_none());
    }

    #[test]
    fn knows_when_a_builder_works() {
        let s = Sample::new("work");
        let p = &s.project;
        let (one, two) = (json!({ "agent": "one", "session": "s" }), json!({ "agent": "two", "session": "s" }));
        let job = |stage: &str| json!({ "id": "a", "stage": stage });
        let run = |run: Value| p.save_run("a", &run).unwrap();
        let watch = |status: &str, step: Value| project::write_json(&p.job("a").join("watch.json"), &json!({ "status": status, "step": step })).unwrap();
        assert_eq!((at_work(p, &job("building")), builder(p, "a")), (None, None), "it has no run.json");

        run(json!({ "step": "build", "agents": {} }));
        assert_eq!(at_work(p, &job("building")), None, "the agent isn't started yet");
        run(json!({ "step": "build", "agents": { "build": one, "builder": one } }));
        assert_eq!(at_work(p, &job("building")), Some(one.clone()));
        for stage in ["paused", "queued", "stopped"] {
            assert_eq!(at_work(p, &job(stage)), None, "{stage}");
        }
        run(json!({ "step": "build", "fix": "round-1", "agents": { "build": two, "builder": two } }));
        assert_eq!(at_work(p, &job("building")), Some(two.clone()), "a fix round");
        for step in [json!("checks"), json!("review"), Value::Null] {
            run(json!({ "step": step, "agents": { "review-code": two, "builder": one } }));
            assert_eq!((at_work(p, &job("building")), builder(p, "a")), (None, Some(one.clone())), "{step}");
        }

        run(json!({ "step": null, "agents": { "fix": two, "builder": two } }));
        watch("watching", json!("fix"));
        assert_eq!(at_work(p, &job("needs-human")), Some(two.clone()));
        for (status, step) in [("watching", json!("fix-checks")), ("watching", json!("judge")), ("watching", Value::Null), ("ended", json!("fix"))] {
            watch(status, step.clone());
            assert_eq!(at_work(p, &job("building")), None, "{status} {step}");
        }
    }

    #[test]
    fn knows_all_agents_at_work() {
        let s = Sample::new("all");
        let p = &s.project;
        let agent = |name: &str| json!({ "agent": name, "session": "s" });
        let job = |stage: &str| json!({ "id": "a", "stage": stage });
        let run = |step: Value, agents: Value| p.save_run("a", &json!({ "step": step, "agents": agents })).unwrap();
        let every = json!({
            "intake": agent("i"), "plan": agent("p"), "approve": agent("a"), "builder": agent("b"),
            "review-code": agent("r3"), "review-ui-ux": agent("r1"), "review-security": agent("r2"),
        });
        let reviewers = ["r1", "r2", "r3"].map(agent).to_vec();
        let table = [
            ("intake", "intake", vec![agent("i")]),
            ("planning", "plan", vec![agent("p")]),
            ("reviewing", "review", reviewers),
            ("approving", "approve", vec![agent("a")]),
        ];
        assert_eq!(all_at_work(p, &job("planning")), NONE, "it has no run.json");
        for (stage, step, agents) in &table {
            run(json!(step), every.clone());
            assert_eq!(all_at_work(p, &job(stage)), *agents, "{stage}");
            for other in ["building", "queued", "paused", "stopped", "needs-human", "merged"] {
                assert_eq!(all_at_work(p, &job(other)), NONE, "{other} at {step}");
            }
            run(Value::Null, every.clone());
            let expected = if *stage == "reviewing" { &vec![] } else { agents };
            assert_eq!(all_at_work(p, &job(stage)), *expected, "{stage} without a step");
            p.save_run("a", &json!({ "agents": every })).unwrap();
            assert_eq!(all_at_work(p, &job(stage)), *expected, "{stage} with a missing step");
            for wrong in ["ticket", "worktree", "setup", "x-setup", "checks", "merge", "build"] {
                run(json!(wrong), every.clone());
                assert_eq!(all_at_work(p, &job(stage)), NONE, "{stage} at {wrong}");
            }
            run(json!(step), json!({ "builder": agent("b") }));
            assert_eq!(all_at_work(p, &job(stage)), NONE, "{stage} with only a builder of before");
        }
        run(json!("review"), json!({ "review-code": agent("r3"), "review-ui-ux": null }));
        assert_eq!(all_at_work(p, &job("reviewing")), [agent("r3")], "the others are done, or not started");
        assert_eq!(all_at_work(p, &job("planning")), NONE, "another stage than its step");

        run(json!("build"), json!({ "build": agent("b"), "builder": agent("b") }));
        assert_eq!(all_at_work(p, &job("building")), [agent("b")]);
        run(Value::Null, json!({ "fix": agent("f"), "builder": agent("f") }));
        assert_eq!(all_at_work(p, &job("needs-human")), NONE);
        project::write_json(&p.job("a").join("watch.json"), &json!({ "status": "watching", "step": "fix" })).unwrap();
        assert_eq!(all_at_work(p, &job("needs-human")), [agent("f")], "a watch's fix");
    }
}
