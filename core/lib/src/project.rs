//! The factory's files in one project, under `.factory/` of its main checkout.

use crate::board::{self, Change};
use crate::config::Config;
use crate::{Result, fail, rules, time};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BACKLOG: &str = "# Backlog\n\nOne job per line, such as `- [ ] Snooze reminders`. The first unchecked line goes first.\n";

#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
}

/// Held while something changes. It belongs to the process, so it is gone if that dies.
pub struct Lock(#[allow(dead_code)] File);

impl Project {
    /// The main checkout that a folder belongs to, also from one of its worktrees. Reads files only, so it is fast.
    pub fn find(from: &Path) -> Result<Project> {
        for dir in from.ancestors() {
            let git = dir.join(".git");
            if git.is_dir() {
                return Ok(Project { root: dir.to_path_buf() });
            }
            if let Ok(text) = fs::read_to_string(&git) {
                // "gitdir: /main/.git/worktrees/name", and a submodule has "../.git/modules/name"
                let target = dir.join(text.trim().strip_prefix("gitdir: ").unwrap_or(""));
                let main = target.parent().filter(|p| p.ends_with(".git/worktrees")).and_then(|p| p.parent()?.parent());
                return Ok(Project { root: main.unwrap_or(dir).to_path_buf() });
            }
        }
        fail("Not a git repository.")
    }

    pub fn here() -> Result<Project> {
        Project::find(&std::env::current_dir().map_err(|e| e.to_string())?)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(".factory").join(name)
    }

    pub fn job(&self, id: &str) -> PathBuf {
        self.path("jobs").join(id)
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join(".claude/factory.md")
    }

    pub fn config(&self) -> Result<Config> {
        match fs::read_to_string(self.config_path()) {
            Ok(text) => Ok(Config::parse(&text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => fail(".claude/factory.md is missing. The user has to run /factory:init first."),
            Err(e) => fail(format!("Could not read .claude/factory.md: {e}")),
        }
    }

    pub fn name(&self) -> String {
        self.root.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    /// Creates what is missing. It never overwrites the board, the backlog or a job.
    pub fn prepare(&self) -> Result<()> {
        make_dir(&self.path("jobs"))?;
        make_dir(&self.path("inbox"))?;
        for (name, text) in [("board.json", "{ \"jobs\": [] }\n"), ("backlog.md", BACKLOG)] {
            if !self.path(name).exists() {
                write(&self.path(name), text)?;
            }
        }
        let exclude = crate::git::line(&self.root, &["rev-parse", "--git-path", "info/exclude"])?;
        let exclude = self.root.join(exclude);
        for path in [".factory/", ".claude/worktrees/"] {
            if !crate::git::run(&self.root, &["check-ignore", "-q", path])?.ok() {
                exclude.parent().map_or(Ok(()), make_dir)?;
                let mut file = OpenOptions::new().create(true).append(true).open(&exclude).map_err(|e| e.to_string())?;
                write!(file, "\n{path}\n").map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn lock(&self) -> Result<Lock> {
        make_dir(&self.path(""))?;
        let file = OpenOptions::new().create(true).truncate(false).write(true).open(self.path("lock")).map_err(|e| e.to_string())?;
        let start = Instant::now();
        while file.try_lock().is_err() {
            if start.elapsed() > Duration::from_secs(90) {
                return fail("Another factory command is still running in this project. Try again when it is done.");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(Lock(file))
    }

    pub fn board(&self) -> Result<Value> {
        match fs::read_to_string(self.path("board.json")) {
            Ok(text) => board::parse(&text),
            Err(e) => fail(format!("Could not read .factory/board.json: {e}")),
        }
    }

    /// Changes the board, and logs a new stage. The caller holds the lock.
    pub fn change(&self, command: &str, id: &str, stage: &str, pairs: &[(&str, &str)]) -> Result<Option<i64>> {
        let mut all = self.board()?;
        let before = board::job(&all, id).map_or(Value::Null, |j| j["stage"].clone());
        let pairs = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let slot = board::apply(&mut all, &Change { command, id, stage, pairs })?;
        write_json(&self.path("board.json"), &all)?;
        let job = board::job(&all, id).cloned().unwrap_or(Value::Null);
        if job["stage"] != before {
            self.log(id, json!({ "from": before, "to": job["stage"], "reason": job["reason"], "note": job["note"] }))?;
        }
        Ok(slot)
    }

    /// Adds a line to the job's log, which answers questions such as "why did this merge?".
    pub fn log(&self, id: &str, mut entry: Value) -> Result<()> {
        make_dir(&self.job(id))?;
        entry["time"] = json!(time::now_text());
        let mut file = OpenOptions::new().create(true).append(true).open(self.job(id).join("log.jsonl")).map_err(|e| e.to_string())?;
        writeln!(file, "{entry}").map_err(|e| e.to_string())
    }

    pub fn read(&self, id: &str, name: &str) -> Option<String> {
        fs::read_to_string(self.job(id).join(name)).ok()
    }

    pub fn save(&self, id: &str, name: &str, text: &str) -> Result<()> {
        write(&self.job(id).join(name), text)
    }

    pub fn drop_file(&self, id: &str, name: &str) {
        let _ = fs::remove_file(self.job(id).join(name));
    }

    /// How far a job is, in `run.json`. It is empty for a job that an older version made.
    pub fn run(&self, id: &str) -> Result<Value> {
        read_json(&self.job(id).join("run.json"), json!({}))
    }

    pub fn save_run(&self, id: &str, run: &Value) -> Result<()> {
        write_json(&self.job(id).join("run.json"), run)
    }

    /// The commands that a job takes now. The app shows a button for each.
    pub fn commands(&self, board: &Value, job: &Value) -> Vec<&'static str> {
        rules::commands(&rules::Asked { merging: self.is_merging(job), ..board::asked(board, job) })
    }

    /// If a job that waited for the user is approved, and is being checked and merged. A broken `run.json` counts as no.
    pub fn is_merging(&self, job: &Value) -> bool {
        job["stage"] == "needs-human" && self.run(board::text(job, "id")).is_ok_and(|run| rules::is_merge_step(board::text(&run, "step")))
    }

    pub fn backlog(&self) -> String {
        fs::read_to_string(self.path("backlog.md")).unwrap_or_default()
    }

    /// Text that a person wrote, which a skill or the app left in a file. It is taken only once.
    pub fn take_inbox(&self, name: &str) -> Option<String> {
        let path = self.path("inbox").join(name);
        let text = fs::read_to_string(&path).ok().filter(|t| !t.trim().is_empty())?;
        let _ = fs::remove_file(path);
        Some(text)
    }
}

pub fn make_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|e| format!("Could not create {}: {e}", path.display()))
}

/// Writes next to the file and renames, so that nobody ever reads half of it.
pub fn write(path: &Path, text: &str) -> Result<()> {
    path.parent().map_or(Ok(()), make_dir)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}", std::process::id()));
    let new = path.with_file_name(name);
    fs::write(&new, text).and_then(|()| fs::rename(&new, path)).map_err(|e| {
        let _ = fs::remove_file(&new);
        format!("Could not write {}: {e}", path.display())
    })
}

pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    write(path, &format!("{}\n", serde_json::to_string_pretty(value).map_err(|e| e.to_string())?))
}

pub fn read_json(path: &Path, missing: Value) -> Result<Value> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|_| format!("{} isn't valid JSON.", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(missing),
        Err(e) => fail(format!("Could not read {}: {e}", path.display())),
    }
}

// ---- What the person did -------------------------------------------------------------------------

/// A command that the person typed or clicked. The hook and the app write these, never a skill.
pub fn person_did(project: &Project, command: &str, target: &str) -> Result<()> {
    let _lock = project.lock()?;
    let path = project.path("person.json");
    let mut all = read_json(&path, json!([])).unwrap_or(json!([]));
    let list = all.as_array_mut().ok_or("person.json is broken.")?;
    let now = time::now();
    list.retain(|e| now - e["at"].as_i64().unwrap_or(0) < PERSON_LIMIT);
    list.push(json!({ "command": command, "target": target, "at": now }));
    write_json(&path, &all)
}

const PERSON_LIMIT: i64 = 24 * 3600;

/// Uses up the proof that the person gave a command. The caller holds the lock.
pub fn take_proof(project: &Project, command: &str, target: &str) -> Result<bool> {
    let path = project.path("person.json");
    let mut all = read_json(&path, json!([]))?;
    let Some(list) = all.as_array_mut() else { return Ok(false) };
    let fresh = |e: &Value| e["command"] == command && e["target"] == target && time::now() - e["at"].as_i64().unwrap_or(0) < PERSON_LIMIT;
    let Some(at) = list.iter().position(fresh) else { return Ok(false) };
    list.remove(at);
    write_json(&path, &all)?;
    Ok(true)
}

// ---- Requests from the app -----------------------------------------------------------------------

/// Leaves a request from the app for the Claude session that runs this project's factory.
pub fn request(project: &Project, command: &str, target: &str, text: &str) -> Result<()> {
    project.prepare()?;
    let _lock = project.lock()?;
    let path = project.path("requests.json");
    let mut all = read_json(&path, json!([]))?;
    let list = all.as_array_mut().ok_or("requests.json is broken.")?;
    if list.iter().any(|r| r["command"] == command && r["target"] == target && r["text"] == text) {
        return Ok(()); // a second click
    }
    list.push(json!({ "command": command, "target": target, "text": text, "at": time::now_text() }));
    write_json(&path, &all)
}

pub fn requests(project: &Project) -> Result<Vec<Value>> {
    Ok(read_json(&project.path("requests.json"), json!([]))?.as_array().cloned().unwrap_or_default())
}

// ---- The list of projects ------------------------------------------------------------------------

/// The user's own folder for the factory, outside any repo.
pub fn home() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("FACTORY_HOME") {
        return Ok(dir.into());
    }
    let home = std::env::var_os("HOME").ok_or("HOME isn't set.")?;
    Ok(Path::new(&home).join(".software-factory"))
}

/// Remembers a project for the app, and optionally shows it first.
pub fn register(project: &Project, select: bool) -> Result<()> {
    let path = home()?.join("projects.json");
    let mut all = read_json(&path, json!({})).unwrap_or(json!({}));
    let root = json!(project.root.to_string_lossy());
    let mut list = all["projects"].as_array().cloned().unwrap_or_default();
    let known = list.contains(&root);
    if known && !select {
        return Ok(());
    }
    if !known {
        list.push(root.clone());
    }
    all["projects"] = Value::Array(list);
    if select {
        all["selected"] = root;
        all["at"] = json!(time::now());
    }
    write_json(&path, &all)
}
