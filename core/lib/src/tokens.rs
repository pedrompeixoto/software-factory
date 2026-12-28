//! What the agents of a job spent their tokens on, read from the transcripts that Claude Code writes on this computer.
//! The format isn't documented, so whatever is missing or odd counts as 0, without an error. Only names and numbers
//! are kept, never other text of a transcript, and nothing is saved.
//!
//! "Tokens" are input, output and cache writes. Cache reads are a number of their own.

use crate::activity::seconds;
use crate::board;
use crate::engine::round_of;
use crate::models;
use crate::project::Project;
use crate::text::clean;
use crate::time;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const HEAD: usize = 10; // lines in which an agent's first prompt must be
const NAME: usize = 80; // characters
const ODD: u64 = 1 << 40; // no reply has so many tokens, and sums below it can't overflow
const TEXT: &str = "Text and thinking";

#[derive(Clone, Copy, Default)]
struct Count {
    tokens: u64,
    reads: u64,
}

impl Count {
    fn add(&mut self, tokens: u64, reads: u64) {
        self.tokens += tokens;
        self.reads += reads;
    }
}

/// The transcripts that were read so far, so that a second look reads only what is new.
pub struct Readers {
    home: PathBuf,
    heads: HashMap<PathBuf, Head>,
    runs: HashMap<PathBuf, Run>,
}

impl Readers {
    /// `home` is Claude Code's own folder.
    pub fn new(home: PathBuf) -> Readers {
        Readers { home, heads: HashMap::new(), runs: HashMap::new() }
    }

    /// The tokens of a job by step, agent, tool and skill. Nothing if no agent is known to have worked on it. `tokens`
    /// is null if no transcript has numbers, and `incomplete` says that some are gone.
    pub fn summary(&mut self, p: &Project, id: &str) -> Option<Value> {
        let entries = p.read(id, "agents.json").and_then(|t| models::entries(&t)).unwrap_or_default();
        let all = self.all();
        let files = self.of_job(&all, &p.job(id).display().to_string());
        let mut found = HashSet::new();
        for file in files {
            if self.run(&file).is_some() {
                found.insert(file);
            }
        }
        let mut runs: Vec<_> = self.runs.iter().filter(|(path, _)| found.contains(*path)).collect();
        runs.sort_by_key(|(path, _)| *path);

        let rounds = rounds(p, id);
        let mut sum = Sum::default();
        for (_, run) in &runs {
            sum.add(run, &rounds);
        }
        let ids: HashSet<&str> = runs.iter().filter_map(|(path, _)| agent_id(path)).collect();
        let mut incomplete = false;
        let mut any = !runs.is_empty();
        for (key, entry) in entries.iter().filter(|(_, e)| e.is_object()) {
            any = true;
            if !entry["id"].as_str().is_some_and(|id| ids.contains(id)) {
                incomplete = true;
                sum.steps.entry(Step::of(entry["agent"].as_str(), round_of(key))).or_insert(None);
            }
        }
        // Replies that cost nothing at all mean that the format has changed.
        let known = runs.iter().any(|(_, run)| run.replies.is_empty()) || sum.total.tokens + sum.total.reads > 0;
        any.then(|| sum.json(known, incomplete))
    }

    /// The tokens of each of these jobs up to now, as in the total of its summary. A job without a known one is left out.
    pub fn totals<'a>(&mut self, p: &Project, ids: &[&'a str]) -> Vec<(&'a str, u64)> {
        let all = self.all();
        let mut total = |id: &str| -> u64 {
            let files = self.of_job(&all, &p.job(id).display().to_string());
            files.iter().map(|file| self.run(file).map_or(0, Run::tokens)).sum()
        };
        ids.iter().filter(|id| board::valid_id(id)).map(|id| (*id, total(id))).filter(|(_, tokens)| *tokens > 0).collect()
    }

    /// What was read of a transcript, up to now.
    fn run(&mut self, file: &Path) -> Option<&Run> {
        let run = self.runs.entry(file.to_path_buf()).or_default();
        run.read(file)?;
        Some(run)
    }

    /// The transcripts of all agents. What is gone is forgotten.
    fn all(&mut self) -> HashSet<PathBuf> {
        let dirs = |path: &Path| fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path());
        let sessions = dirs(&self.home.join("projects")).flat_map(|project| dirs(&project));
        let all: HashSet<PathBuf> = sessions.flat_map(|session| dirs(&session.join("subagents"))).filter(|path| agent_id(path).is_some()).collect();
        self.heads.retain(|path, _| all.contains(path));
        self.runs.retain(|path, _| all.contains(path));
        all
    }

    /// Those of them that belong to a job.
    fn of_job(&mut self, all: &HashSet<PathBuf>, job: &str) -> Vec<PathBuf> {
        all.iter().filter(|path| self.heads.entry(path.to_path_buf()).or_default().names(path, job)).cloned().collect()
    }
}

/// The agent's id in the name of its transcript.
fn agent_id(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()?.strip_prefix("agent-")?.strip_suffix(".jsonl")
}

/// The jobs that the start of a transcript names. `agents.json` isn't enough to find a job's transcripts, since it
/// forgets repeated runs.
#[derive(Default)]
struct Head {
    jobs: Vec<String>,
    done: bool,
}

impl Head {
    fn names(&mut self, path: &Path, job: &str) -> bool {
        if !self.done {
            *self = Head::read(path).unwrap_or_default();
        }
        self.jobs.iter().any(|j| j == job)
    }

    fn read(path: &Path) -> Option<Head> {
        let mut file = BufReader::new(File::open(path).ok()?);
        let mut head = Head::default();
        let mut line = Vec::new();
        for _ in 0..HEAD {
            line.clear();
            file.read_until(b'\n', &mut line).ok()?;
            if line.last() != Some(&b'\n') {
                return Some(head); // more can follow
            }
            if let Some(text) = serde_json::from_slice(&line).ok().as_ref().and_then(prompt) {
                head.jobs.extend(text.lines().filter_map(|l| l.strip_prefix("JOB: ")).map(str::to_string));
            }
        }
        head.done = true;
        Some(head)
    }
}

/// The text of an entry in which the factory tells an agent what to do.
fn prompt(entry: &Value) -> Option<&str> {
    let text = entry["message"]["content"].as_str().filter(|_| entry["type"] == "user")?;
    text.lines().any(|l| l.starts_with("CONFIG: ")).then_some(text)
}

/// A name that is safe to show, or nothing if it is blank.
fn name(value: &Value) -> Option<String> {
    let name: String = clean(value.as_str()?).trim().chars().take(NAME).collect();
    Some(name).filter(|n| !n.is_empty())
}

/// What was read of one transcript.
#[derive(Default)]
struct Run {
    offset: u64,
    /// When it got its first prompt. The entries before that can have the time at which the session started.
    start: Option<i64>,
    agent: Option<String>,
    /// If a prompt came after the last reply.
    prompted: bool,
    replies: Vec<Reply>,
}

#[derive(Default)]
struct Reply {
    id: String,
    prompted: bool,
    /// Input and cache writes.
    input: u64,
    output: u64,
    reads: u64,
    /// One for each call.
    tools: Vec<String>,
    skill: Option<String>,
}

impl Reply {
    fn tokens(&self) -> u64 {
        self.input + self.output
    }
}

impl Run {
    fn tokens(&self) -> u64 {
        self.replies.iter().map(Reply::tokens).sum()
    }

    fn read(&mut self, path: &Path) -> Option<()> {
        let mut file = File::open(path).ok()?;
        if file.metadata().ok()?.len() < self.offset {
            *self = Run::default();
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
        if prompt(entry).is_some() {
            self.start = self.start.or_else(|| seconds(entry["timestamp"].as_str()?));
            self.prompted = true;
        }
        let message = &entry["message"];
        if entry["type"] != "assistant" || message["model"] == "<synthetic>" {
            return; // Claude Code writes the synthetic ones itself
        }
        if self.agent.is_none() {
            self.agent = name(&entry["attributionAgent"]).map(|a| a.strip_prefix("factory:").unwrap_or(&a).to_string());
        }
        // A reply can be on several lines, each with a part of its content.
        let id = message["id"].as_str().unwrap_or("");
        let at = self.replies.iter().rposition(|r| r.id == id && !id.is_empty()).unwrap_or(self.replies.len());
        if at == self.replies.len() {
            self.replies.push(Reply { id: id.into(), prompted: std::mem::take(&mut self.prompted), ..Reply::default() });
        }
        let reply = &mut self.replies[at];
        if let Some(usage) = message.get("usage").filter(|u| u.is_object()) {
            let number = |key: &str| usage[key].as_u64().filter(|n| *n < ODD).unwrap_or(0);
            reply.input = number("input_tokens") + number("cache_creation_input_tokens");
            reply.output = number("output_tokens");
            reply.reads = number("cache_read_input_tokens");
        }
        let blocks = message["content"].as_array().into_iter().flatten();
        reply.tools.extend(blocks.filter(|b| b["type"] == "tool_use").filter_map(|b| name(&b["name"])));
        reply.skill = reply.skill.take().or_else(|| name(&entry["attributionSkill"]));
    }
}

/// When each review round of a job started, in the order of its log.
fn rounds(p: &Project, id: &str) -> Vec<(i64, usize)> {
    let log = p.read(id, "log.jsonl").unwrap_or_default();
    let round = |line: &str| {
        let entry: Value = serde_json::from_str(line).ok()?;
        Some((time::parse(entry["time"].as_str()?)?, entry["round"].as_u64()?.try_into().ok()?))
    };
    log.lines().filter_map(round).collect()
}

/// A row of the steps, in the order in which they show.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Intake,
    Plan,
    Build,
    /// The round, if it is known, and the place in `board::REVIEWERS`.
    Review(Option<usize>, usize),
    Approve,
    Other,
}

impl Step {
    fn of(agent: Option<&str>, round: Option<usize>) -> Step {
        match agent.unwrap_or("") {
            "intake" => Step::Intake,
            "planner" => Step::Plan,
            "builder" => Step::Build,
            "approver" => Step::Approve,
            other => {
                let reviewer = other.strip_prefix("review-").and_then(|r| board::REVIEWERS.iter().position(|known| *known == r));
                reviewer.map_or(Step::Other, |r| Step::Review(round, r))
            }
        }
    }

    fn json(&self) -> Value {
        match self {
            Step::Intake => json!({ "name": "Intake" }),
            Step::Plan => json!({ "name": "Plan" }),
            Step::Build => json!({ "name": "Build" }),
            Step::Review(round, reviewer) => {
                let names = ["UI / UX", "Security", "Code"]; // as in REVIEWERS
                json!({ "name": names[*reviewer], "round": round })
            }
            Step::Approve => json!({ "name": "Approve" }),
            Step::Other => json!({ "name": "Other" }),
        }
    }
}

#[derive(Default)]
struct Sum {
    total: Count,
    /// A step without a count has only runs whose transcripts are gone.
    steps: BTreeMap<Step, Option<Count>>,
    agents: BTreeMap<String, Count>,
    tools: BTreeMap<String, Count>,
    skills: BTreeMap<String, Count>,
    any_skill: bool,
}

impl Sum {
    fn add(&mut self, run: &Run, rounds: &[(i64, usize)]) {
        if run.replies.is_empty() {
            return; // it has just started, and its agent isn't known yet
        }
        let mut count = Count::default();
        let mut before: Option<&Reply> = None;
        for reply in &run.replies {
            let tokens = reply.tokens();
            count.add(tokens, reply.reads);
            self.skills.entry(reply.skill.clone().unwrap_or_else(|| "No skill".into())).or_default().add(tokens, reply.reads);
            self.any_skill |= reply.skill.is_some();
            // A reply writes the calls of its own tools, and reads the results of the ones before.
            self.share(&reply.tools, TEXT, reply.output, 0);
            match before.filter(|_| !reply.prompted) {
                Some(before) => self.share(&before.tools, TEXT, reply.input, reply.reads),
                None => self.share(&[], "Prompt", reply.input, reply.reads),
            }
            before = Some(reply);
        }
        let round = run.start.and_then(|start| rounds.iter().rfind(|(time, _)| *time <= start)).map(|(_, round)| *round);
        self.steps.entry(Step::of(run.agent.as_deref(), round)).or_default().get_or_insert_default().add(count.tokens, count.reads);
        self.agents.entry(run.agent.clone().unwrap_or_else(|| "Not known".into())).or_default().add(count.tokens, count.reads);
        self.total.add(count.tokens, count.reads);
    }

    /// Splits numbers equally among the calls of tools. The first ones get what is left over, so that nothing is lost.
    fn share(&mut self, tools: &[String], without: &str, tokens: u64, reads: u64) {
        if tools.is_empty() {
            return self.tools.entry(without.into()).or_default().add(tokens, reads);
        }
        let calls = tools.len() as u64;
        for (i, tool) in (0..).zip(tools) {
            let part = |n: u64| n / calls + u64::from(i < n % calls);
            self.tools.entry(tool.clone()).or_default().add(part(tokens), part(reads));
        }
    }

    fn json(self, known: bool, incomplete: bool) -> Value {
        let steps = self.steps.iter().map(|(step, count)| {
            let mut row = step.json();
            row["tokens"] = json!(count.map(|c| c.tokens));
            row["reads"] = json!(count.map(|c| c.reads));
            row
        });
        json!({
            "tokens": known.then_some(self.total.tokens),
            "reads": known.then_some(self.total.reads),
            "incomplete": incomplete,
            "steps": steps.collect::<Vec<_>>(),
            "agents": sorted(self.agents),
            "tools": sorted(self.tools),
            "skills": if self.any_skill { sorted(self.skills) } else { Vec::new() },
        })
    }
}

/// The most tokens first, then by name. Rows without any number, such as text that no reply wrote, are left out.
fn sorted(counts: BTreeMap<String, Count>) -> Vec<Value> {
    let mut rows: Vec<_> = counts.into_iter().filter(|(_, c)| c.tokens + c.reads > 0).collect();
    rows.sort_by_key(|(_, count)| std::cmp::Reverse(count.tokens)); // stable, so names stay in order
    rows.into_iter().map(|(name, count)| json!({ "name": name, "tokens": count.tokens, "reads": count.reads })).collect()
}

/// A total in a few characters, such as `84k tokens`. Nothing for 0, which means that it isn't known. The interface
/// rounds the numbers of the summary in the same way.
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
    use std::io::Write;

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
            let dir = std::env::temp_dir().join(format!("factory-tokens-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("claude/projects/-shop/s1/subagents")).unwrap();
            fs::create_dir_all(dir.join("claude/projects/-other/s2/subagents")).unwrap();
            fs::write(dir.join("claude/projects/a-file"), "").unwrap();
            Sample { project: Project { root: dir.join("shop") }, readers: Readers::new(dir.join("claude")), dir }
        }

        fn file(&self, id: &str) -> PathBuf {
            self.dir.join(format!("claude/projects/-shop/s1/subagents/agent-{id}.jsonl"))
        }

        fn add(&self, id: &str, lines: &[Value]) {
            let mut file = fs::OpenOptions::new().create(true).append(true).open(self.file(id)).unwrap();
            for line in lines {
                writeln!(file, "{line}").unwrap();
            }
        }

        fn prompt(&self, time: &str) -> Value {
            let text = format!("CONFIG: /x\nJOB: {}\nBASE: main", self.project.job("a").display());
            json!({ "type": "user", "timestamp": format!("2026-01-01T{time}.123Z"), "message": { "content": text } })
        }

        /// An agent with one reply of so many output tokens.
        fn run(&self, id: &str, agent: &str, time: &str, output: u64) {
            self.add(id, &[self.prompt(time), by(agent, reply("m1", [0, 0, 0, output], &[]))]);
        }

        fn agents(&self, agents: Value) {
            self.project.save("a", "agents.json", &agents.to_string()).unwrap();
        }

        fn summary(&mut self) -> Value {
            let all = self.readers.summary(&self.project, "a").unwrap();
            for list in ["steps", "agents", "tools", "skills"] {
                for number in ["tokens", "reads"] {
                    let rows = all[list].as_array().unwrap();
                    if !rows.is_empty() && !all[number].is_null() {
                        assert_eq!(rows.iter().filter_map(|r| r[number].as_u64()).sum::<u64>(), all[number], "{list} {number}");
                    }
                }
            }
            all
        }

        fn rows(&mut self, list: &str) -> Vec<String> {
            let all = self.summary();
            let row = |r: &Value| {
                let round = r["round"].as_u64().map_or(String::new(), |n| format!("{n} "));
                format!("{round}{} {} {}", r["name"].as_str().unwrap(), r["tokens"], r["reads"])
            };
            all[list].as_array().unwrap().iter().map(row).collect()
        }
    }

    /// `usage` is input, cache writes, cache reads and output.
    fn reply(id: &str, usage: [u64; 4], tools: &[&str]) -> Value {
        let content: Vec<Value> = tools.iter().map(|t| json!({ "type": "tool_use", "name": t, "input": { "command": "SECRET" } })).collect();
        let [input, writes, reads, output] = usage;
        let usage = json!({ "input_tokens": input, "cache_creation_input_tokens": writes, "cache_read_input_tokens": reads, "output_tokens": output });
        json!({ "type": "assistant", "message": { "id": id, "model": "claude-x-1", "usage": usage, "content": content } })
    }

    fn by(agent: &str, mut reply: Value) -> Value {
        reply["attributionAgent"] = json!(format!("factory:{agent}"));
        reply
    }

    fn with_skill(skill: &str, mut reply: Value) -> Value {
        reply["attributionSkill"] = json!(skill);
        reply
    }

    #[test]
    fn every_list_adds_up() {
        let mut s = Sample::new("sums");
        s.run("p", "planner", "09:00:00", 7);
        s.add("b", &[s.prompt("10:00:00")]);
        s.add("b", &[by("builder", with_skill("factory:next", reply("m1", [3, 1000, 0, 101], &["Read", "Bash", "Read"])))]);
        s.add("b", &[by("builder", reply("m2", [2, 500, 1001, 50], &[]))]);
        s.add("x", &[s.prompt("10:00:00"), reply("m1", [1, 0, 0, 1], &[])]);
        let all = s.summary();
        assert_eq!((&all["tokens"], &all["reads"], &all["incomplete"]), (&json!(1665), &json!(1001), &json!(false)));
        assert_eq!(s.rows("steps"), ["Plan 7 0", "Build 1656 1001", "Other 2 0"]);
        assert_eq!(s.rows("agents"), ["builder 1656 1001", "planner 7 0", "Not known 2 0"]);
        assert_eq!(s.rows("skills"), ["factory:next 1104 0", "No skill 561 1001"]);
        s.summary();
        s.add("b", &[by("builder", reply("m3", [0, 0, 0, 5], &[]))]);
        assert_eq!(s.summary()["tokens"], 1670, "it reads on");
    }

    #[test]
    fn tools_share_what_they_cost() {
        let mut s = Sample::new("tools");
        s.add("b", &[s.prompt("10:00:00"), by("builder", reply("m1", [3, 1000, 5, 101], &["Read", "Bash"]))]);
        assert_eq!(s.rows("tools"), ["Prompt 1003 5", "Read 51 0", "Bash 50 0"], "the first call gets what is left over");
        s.add("b", &[by("builder", reply("m2", [0, 11, 21, 40], &[]))]);
        assert_eq!(s.rows("tools"), ["Prompt 1003 5", "Read 57 11", "Bash 55 10", "Text and thinking 40 0"], "it reads their results");
        s.add("b", &[by("builder", reply("m3", [0, 7, 3, 2], &["Edit"]))]);
        assert_eq!(s.rows("tools"), ["Prompt 1003 5", "Read 57 11", "Bash 55 10", "Text and thinking 47 3", "Edit 2 0"]);
        s.add("b", &[s.prompt("11:00:00"), by("builder", reply("m4", [100, 0, 9, 0], &[]))]);
        assert_eq!(s.rows("tools"), ["Prompt 1103 14", "Read 57 11", "Bash 55 10", "Text and thinking 47 3", "Edit 2 0"], "not Edit");
        assert_eq!(s.rows("skills"), Vec::<String>::new());
    }

    #[test]
    fn a_reply_on_several_lines_counts_once() {
        let mut s = Sample::new("lines");
        let result = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "SECRET" }] } });
        let mut text = reply("m1", [1, 1, 1, 9], &[]);
        text["message"]["content"] = json!([{ "type": "text", "text": "SECRET" }]);
        s.add("b", &[s.prompt("10:00:00"), text, reply("m1", [0, 0, 1, 10], &["Read"]), result, reply("m1", [0, 0, 1, 10], &["Bash"])]);
        assert_eq!(s.rows("tools"), ["Bash 5 0", "Read 5 0", "Prompt 0 1"]);
        s.add("b", &[reply("", [0, 0, 0, 1], &[]), reply("", [0, 0, 0, 1], &[])]);
        assert_eq!(s.summary()["tokens"], 12, "without an id, each is one");
    }

    #[test]
    fn repeated_and_resumed_runs_share_a_row() {
        let mut s = Sample::new("repeated");
        s.run("p1", "planner", "09:00:00", 5);
        s.run("p2", "planner", "09:30:00", 6);
        s.agents(json!({ "plan": { "agent": "planner", "id": "p2" }, "build": { "agent": "builder", "id": "b" } }));
        s.run("b", "builder", "10:00:00", 1);
        s.add("b", &[s.prompt("11:00:00"), by("builder", reply("m2", [0, 0, 0, 2], &[]))]);
        assert_eq!(s.rows("steps"), ["Plan 11 0", "Build 3 0"]);
        assert_eq!(s.summary()["incomplete"], false);
    }

    #[test]
    fn reviews_go_to_their_round() {
        let mut s = Sample::new("rounds");
        let log = |lines: &[(&str, u64)]| lines.iter().map(|(t, n)| json!({ "round": n, "time": format!("2026-01-01T{t}Z") }).to_string() + "\n").collect::<String>();
        s.run("a", "approver", "10:20:00", 1);
        s.run("r1", "review-code", "10:00:05", 10);
        // The first entries can have the time at which the session started.
        s.add("r2", &[json!({ "type": "attachment", "timestamp": "2026-01-01T08:00:00.000Z" })]);
        s.run("r2", "review-ui-ux", "10:10:00", 20);
        s.run("r3", "review-security", "10:10:09", 30);
        s.run("r4", "review-code", "12:00:01", 40);
        s.project.save("a", "log.jsonl", &format!("{{\n{}", log(&[("10:00:00", 1), ("10:10:00", 2), ("12:00:00", 1)]))).unwrap();
        assert_eq!(s.rows("steps"), ["1 Code 50 0", "2 UI / UX 20 0", "2 Security 30 0", "Approve 1 0"], "a rework shares its round");
        s.project.save("a", "log.jsonl", &log(&[("10:05:00", 2)])).unwrap();
        assert_eq!(s.rows("steps"), ["Code 10 0", "2 UI / UX 20 0", "2 Security 30 0", "2 Code 40 0", "Approve 1 0"]);
        for broken in ["", "{", "[]\n{\"round\":\"1\",\"time\":\"2026-01-01T09:00:00Z\"}\n{\"round\":1,\"time\":7}\n{\"round\":1}"] {
            s.project.save("a", "log.jsonl", broken).unwrap();
            assert_eq!(s.rows("steps"), ["UI / UX 20 0", "Security 30 0", "Code 50 0", "Approve 1 0"], "{broken}");
        }
        s.project.drop_file("a", "log.jsonl");
        assert_eq!(s.rows("steps").len(), 4);
    }

    #[test]
    fn a_deleted_transcript_is_never_a_zero() {
        let mut s = Sample::new("deleted");
        s.run("p", "planner", "09:00:00", 5);
        s.run("b", "builder", "10:00:00", 6);
        let entry = |agent: &str, id: &str| json!({ "agent": agent, "id": id, "session": "s1" });
        s.agents(json!({ "plan": entry("planner", "p"), "build": entry("builder", "b"), "round-2/review-code": entry("review-code", "r"), "odd": 1 }));
        assert_eq!(s.rows("steps"), ["Plan 5 0", "Build 6 0", "2 Code null null"]);
        assert_eq!(s.summary()["incomplete"], true);
        fs::remove_file(s.file("b")).unwrap();
        assert_eq!(s.rows("steps"), ["Plan 5 0", "Build null null", "2 Code null null"]);
        s.run("b2", "builder", "11:00:00", 7);
        assert_eq!(s.rows("steps"), ["Plan 5 0", "Build 7 0", "2 Code null null"], "another run of it is still there");
        assert_eq!(s.summary()["incomplete"], true);
        for id in ["p", "b2"] {
            fs::remove_file(s.file(id)).unwrap();
        }
        let all = s.summary();
        assert_eq!((&all["tokens"], &all["reads"], &all["agents"]), (&Value::Null, &Value::Null, &json!([])));
        s.agents(json!({ "odd": 1 }));
        assert!(s.readers.summary(&s.project, "a").is_none(), "no agent worked on it");
    }

    #[test]
    fn finds_only_the_transcripts_of_the_job() {
        let mut s = Sample::new("finds");
        let job = s.project.job("a").display().to_string();
        let prompt = |text: String| json!({ "type": "user", "message": { "content": text } });
        let late = [vec![json!({}); HEAD], vec![s.prompt("10:00:00")]].concat();
        s.add("late", &late);
        for (id, text) in [("other", format!("CONFIG: /x\nJOB: {job}-2")), ("plain", format!("JOB: {job}")), ("quote", format!("CONFIG: /x\nThe JOB: {job}"))] {
            s.add(id, &[prompt(text), reply("m", [1, 1, 1, 1], &[])]);
        }
        s.add("list", &[json!({ "type": "user", "message": { "content": [{ "type": "text", "text": format!("CONFIG: /x\nJOB: {job}") }] } })]);
        fs::write(s.dir.join("claude/projects/-shop/s1/subagents/notes.jsonl"), format!("{}\n", s.prompt("10:00:00"))).unwrap();
        assert!(s.readers.summary(&s.project, "a").is_none());

        let half = s.prompt("10:00:00").to_string();
        fs::write(s.file("new"), &half[..20]).unwrap();
        assert!(s.readers.summary(&s.project, "a").is_none(), "its prompt is only half written");
        fs::write(s.file("new"), format!("{half}\n")).unwrap();
        let all = s.summary();
        assert_eq!((&all["tokens"], &all["steps"]), (&json!(0), &json!([])), "it hasn't replied yet");
        s.add("new", &[by("intake", reply("m", [0, 0, 0, 3], &[]))]);
        fs::rename(s.file("new"), s.dir.join("claude/projects/-other/s2/subagents/agent-new.jsonl")).unwrap();
        assert_eq!(s.rows("steps"), ["Intake 3 0"], "in any folder and session");
        assert!(Readers::new(s.dir.join("nowhere")).summary(&s.project, "a").is_none());
    }

    #[test]
    fn totals_are_those_of_the_summary() {
        let mut s = Sample::new("totals");
        let totals = |s: &mut Sample| s.readers.totals(&s.project, &["a", "a-2", "none", "../x"]);
        assert_eq!(totals(&mut s), []);
        s.run("p", "planner", "09:00:00", 5);
        s.add("b", &[s.prompt("10:00:00"), by("builder", reply("m1", [1, 100, 9_000, 1], &[])), by("builder", reply("m1", [1, 100, 9_000, 10], &["Read"]))]);
        fs::rename(s.file("b"), s.dir.join("claude/projects/-other/s2/subagents/agent-b.jsonl")).unwrap();
        assert_eq!(totals(&mut s), [("a", 116)], "agents.json lists neither of them");
        let other = json!({ "type": "user", "message": { "content": format!("CONFIG: /x\nJOB: {}", s.project.job("a-2").display()) } });
        s.add("c", &[other, reply("m1", [0, 0, 0, 1000], &[])]);
        let blog = json!({ "type": "user", "message": { "content": "CONFIG: /x\nJOB: /blog/.factory/jobs/a" } });
        s.add("d", &[blog, reply("m1", [0, 0, 0, 1000], &[])]);
        assert_eq!(totals(&mut s), [("a", 116), ("a-2", 1000)]);

        let line = reply("m2", [0, 0, 0, 4], &[]).to_string() + "\n";
        let file = s.file("p");
        let add = |text: &str| fs::OpenOptions::new().append(true).open(&file).unwrap().write_all(text.as_bytes()).unwrap();
        add(&line[..30]);
        assert_eq!(s.readers.totals(&s.project, &["a"]), [("a", 116)], "the line is only half written");
        add(&line[30..]);
        assert_eq!(s.readers.totals(&s.project, &["a"]), [("a", 120)]);
        assert_eq!(s.summary()["tokens"], 120);
        fs::write(s.file("p"), format!("{}\n{}\n", s.prompt("09:00:00"), reply("m", [0, 0, 0, 2], &[]))).unwrap();
        assert_eq!(totals(&mut s), [("a", 113), ("a-2", 1000)], "the file starts over");
        s.run("new", "approver", "11:00:00", 7);
        assert_eq!(totals(&mut s)[0], ("a", 120), "a new transcript");
        fs::remove_file(s.file("p")).unwrap();
        assert_eq!(totals(&mut s)[0], ("a", 118));
        assert_eq!(Readers::new(s.dir.join("nowhere")).totals(&s.project, &["a"]), []);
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

    #[test]
    fn odd_fields_count_as_nothing() {
        let mut s = Sample::new("odd");
        s.add("b", &[s.prompt("10:00:00"), json!([]), json!(7), json!({ "type": "assistant" }), json!({ "type": "assistant", "message": "x" })]);
        assert_eq!(s.summary()["tokens"], Value::Null, "replies without any usage mean that nothing is known");
        let usage = json!({ "input_tokens": -5, "output_tokens": "9", "cache_read_input_tokens": u64::MAX, "cache_creation_input_tokens": 4 });
        s.add("b", &[json!({ "type": "assistant", "message": { "id": 5, "usage": usage, "content": [{ "type": "tool_use" }, 3] } })]);
        fs::OpenOptions::new().append(true).open(s.file("b")).unwrap().write_all(b"{ broken\n\xff\n").unwrap();
        let mut synthetic = reply("m9", [9, 9, 9, 9], &[]);
        synthetic["message"]["model"] = json!("<synthetic>");
        s.add("b", &[synthetic]);
        let all = s.summary();
        assert_eq!((&all["tokens"], &all["reads"]), (&json!(4), &json!(0)));
    }

    #[test]
    fn keeps_only_safe_names() {
        let mut s = Sample::new("names");
        let long = "é".repeat(100);
        s.add("b", &[s.prompt("10:00:00"), by("a\u{202e}b", with_skill("x\ny", reply("m1", [1, 1, 1, 8], &["\u{1b}[31m", &long])))]);
        let all = s.summary();
        assert!(!all.to_string().contains("SECRET") && !all.to_string().contains("CONFIG"));
        assert_eq!(all["agents"][0]["name"], "a b");
        assert_eq!(all["skills"][0]["name"], "x y");
        assert_eq!(s.rows("tools"), ["[31m 4 0".to_string(), format!("{} 4 0", "é".repeat(80)), "Prompt 2 1".into()]);
    }
}
