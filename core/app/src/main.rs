//! The desktop app. Its interface can only ask for the board, the job files, the steps of a job's builder and the
//! settings of a listed project, and leave requests for the Claude Code session that runs the factory there. The steps
//! come from the builder's transcript in Claude Code's own folder. It runs no command of its own on a project.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use factory_core::activity::{self, Readers};
use factory_core::board::{self, text};
use factory_core::config::{self, Config};
use factory_core::project::{self, Project};
use factory_core::{Result, fail, github, rules, state, time};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

const FILES: [&str; 13] = [
    "comment.md",
    "pr.md",
    "spec.md",
    "intake.md",
    "request.md",
    "ticket.md",
    "build.md",
    "pull-request.md",
    "decision.md",
    "watch.md",
    "feedback.md",
    "setup.md",
    "log.jsonl",
];

/// What was read of the builders' transcripts. It stays in memory, so that a poll reads only new lines.
static READERS: LazyLock<Mutex<Readers>> = LazyLock::new(|| Mutex::new(Readers::new(activity::claude_home())));

fn readers() -> MutexGuard<'static, Readers> {
    READERS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn list() -> Result<Value> {
    project::read_json(&project::home()?.join("projects.json"), json!({}))
}

/// Only a project on the list. The interface can't name any other folder.
fn open(root: &str) -> Result<Project> {
    let known = list()?["projects"].as_array().is_some_and(|l| l.iter().any(|p| p == root));
    let project = Project { root: PathBuf::from(root) };
    if !known {
        return fail("That project isn't on the list.");
    }
    if !project.path("board.json").exists() {
        return fail("Its folder is gone, or it has no factory any more.");
    }
    Ok(project)
}

#[tauri::command(async)]
fn projects() -> Result<Value> {
    let all = list()?;
    let projects: Vec<Value> = all["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|root| {
            let p = Project { root: root.into() };
            let waiting = p.board().map_or(0, |b| board::jobs(&b).iter().filter(|j| j["stage"] == "needs-human").count());
            json!({ "root": root, "name": p.name(), "there": p.path("board.json").exists(), "waiting": waiting })
        })
        .collect();
    Ok(json!({ "projects": projects, "selected": all["selected"], "at": all["at"] }))
}

/// Takes a project off the list. Its files stay.
#[tauri::command(async)]
fn forget(root: &str) -> Result<()> {
    let mut all = list()?;
    if let Some(projects) = all["projects"].as_array_mut() {
        projects.retain(|p| p != root);
    }
    project::write_json(&project::home()?.join("projects.json"), &all)
}

/// What each builder that is at work does now, by job.
fn builders(p: &Project, all: &Value) -> Value {
    let mut readers = readers();
    let mut out = json!({});
    for id in board::jobs(all).iter().map(|j| text(j, "id")) {
        let Some(agent) = activity::at_work(p, id) else { continue };
        let Some(reader) = readers.read(p, id, &agent) else { continue };
        let Some(start) = reader.start() else { continue };
        let step = reader.last().filter(|s| s.time >= start).map(|s| s.json());
        out[id] = json!({ "start": time::format(start), "last": reader.last().map(|s| time::format(s.time)), "step": step });
    }
    out
}

/// `builders` isn't part of the jobs, since the interface draws the board again when those change.
#[tauri::command(async)]
fn load(root: &str) -> Result<Value> {
    let p = open(root)?;
    let mut all = p.board()?;
    let builders = builders(&p, &all);
    for job in all["jobs"].as_array_mut().into_iter().flatten() {
        let can = rules::commands(text(job, "stage"), text(job, "reason"), job["external"] == true, !job["watch"].is_null(), job["auto"] == true);
        job["commands"] = json!(can);
    }
    Ok(json!({ "jobs": all["jobs"], "builders": builders, "connected": state::listening(&p), "requests": project::requests(&p)?, "ready": p.config_path().exists() }))
}

/// The files of one job, by name, and the steps of its builder.
#[tauri::command(async)]
fn files(root: &str, id: &str) -> Result<Value> {
    let p = open(root)?;
    let all = p.board()?;
    let job = board::job(&all, id).filter(|_| board::valid_id(id)).ok_or("That job isn't on the board.")?;
    let rounds = job["rounds"].as_array().map_or(0, Vec::len);
    let mut names: Vec<String> = FILES.iter().map(|f| f.to_string()).collect();
    names.extend((1..=rounds).flat_map(|n| board::REVIEWERS.map(|r| format!("round-{n}/review-{r}.md"))));
    let mut out = json!({});
    for name in names {
        if let Some(words) = p.read(id, &name) {
            out[name] = json!(words);
        }
    }
    if let Some(agent) = activity::builder(&p, id) {
        let mut readers = readers();
        let steps: Vec<String> = readers.read(&p, id, &agent).into_iter().flat_map(|r| r.steps()).map(|s| s.json().to_string()).collect();
        if !steps.is_empty() {
            out["steps"] = json!(steps.join("\n")); // not a file: it is never written to disk
        }
    }
    Ok(out)
}

/// A click of the user, which is as good as typing the command.
#[tauri::command(async)]
fn act(root: &str, command: &str, target: &str, words: &str) -> Result<()> {
    let p = open(root)?;
    if !p.config_path().exists() {
        return fail("This project has no settings yet. Run /factory:init in Claude Code first.");
    }
    let mut target = target.trim().to_string();
    match command {
        "next" => {}
        "run" if target.is_empty() || words.trim().is_empty() => return fail("A job needs a title and a description."),
        "run" => {}
        "review-pr" | "watch-pr" => {
            let number = github::pr_number(&target, &factory_core::git::origin(&p.root)?)?;
            return ask(&p, command.trim_end_matches("-pr"), &number.to_string(), "");
        }
        _ => {
            let all = p.board()?;
            let job = board::job(&all, &target).ok_or("That job isn't on the board any more.")?;
            let can = rules::commands(text(job, "stage"), text(job, "reason"), job["external"] == true, !job["watch"].is_null(), job["auto"] == true);
            if !can.contains(&command) {
                return fail("The job has moved on, so that isn't possible any more.");
            }
            if ["rework", "answer"].contains(&command) && words.trim().is_empty() {
                return fail("Write something first.");
            }
            if job["external"] == true && command != "stop-watch" {
                target = github::number(text(job, "pr")).ok_or("The job has no PR.")?.to_string();
            }
        }
    }
    ask(&p, command, &target, words)
}

fn ask(p: &Project, command: &str, target: &str, words: &str) -> Result<()> {
    if project::requests(p)?.iter().any(|r| r["command"] == command && r["target"] == target && r["text"] == words) {
        return Ok(());
    }
    if ["approve", "review", "watch"].contains(&command) {
        project::person_did(p, command, target)?;
    }
    project::request(p, command, target, words)
}

#[tauri::command(async)]
fn settings(root: &str) -> Result<Value> {
    let p = open(root)?;
    let words = std::fs::read_to_string(p.config_path()).map_err(|_| "This project has no settings yet. Run /factory:init in Claude Code first.".to_string())?;
    let fields: Vec<Value> =
        Config::parse(&words).settings.iter().map(|s| json!({ "section": s.section, "key": s.key, "value": s.value, "ignored": s.ignored })).collect();
    Ok(json!({ "text": words, "fields": fields }))
}

/// Saves the settings, unless the file has changed since the user opened them.
#[tauri::command(async)]
fn save_settings(root: &str, before: &str, words: &str, changes: Vec<(String, String, String)>) -> Result<()> {
    let p = open(root)?;
    let _lock = p.lock()?;
    let now = std::fs::read_to_string(p.config_path()).map_err(|e| e.to_string())?;
    if now != before {
        return fail("The file was changed meanwhile. Close the settings and open them again.");
    }
    let mut new = words.to_string();
    if new.trim().is_empty() {
        return fail("The file can't be empty.");
    }
    for (section, key, value) in &changes {
        new = config::set(&new, section, key, value)?;
    }
    if new == now { Ok(()) } else { project::write(&p.config_path(), &new) }
}

fn start(program: &str, arg: &str) -> Result<()> {
    let done = factory_core::run::run(program, &[arg], Path::new("/"), 15, None)?;
    if done.ok() { Ok(()) } else { fail(format!("That didn't open: {}", done.reason())) }
}

const OPENER: &str = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };

/// Opens a link in the user's browser.
#[tauri::command(async)]
fn open_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return fail("Only https links open.");
    }
    start(OPENER, url)
}

/// Opens a terminal with a Claude Code session that runs this project's factory.
#[tauri::command(async)]
fn open_session(root: &str) -> Result<()> {
    let p = open(root)?;
    let by_hand = "Open Claude Code in this project and type /factory:connect.";
    let quoted = root.replace('\'', r"'\''");
    let script = format!("#!/bin/sh\ncd '{quoted}' || exit 1\nexec \"${{SHELL:-/bin/sh}}\" -lic 'claude \"/factory:connect\"'\n");
    let file = project::home()?.join("session.command");
    project::write(&file, &script)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    if cfg!(target_os = "macos") {
        return start("open", &file.display().to_string()).map_err(|e| format!("{e} {by_hand}"));
    }
    std::process::Command::new("x-terminal-emulator").arg("-e").arg(&file).current_dir(&p.root).spawn().map(drop).map_err(|_| format!("No terminal was found. {by_hand}"))
}

fn main() {
    // One window is enough: a second start only selects its project, which the first one notices.
    let home = project::home().unwrap_or_default();
    let _ = std::fs::create_dir_all(&home);
    let lock = std::fs::File::create(home.join("app.lock"));
    if lock.as_ref().is_ok_and(|l| l.try_lock().is_err()) {
        return;
    }
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![projects, forget, load, files, act, settings, save_settings, open_url, open_session])
        .run(tauri::generate_context!());
    if let Err(e) = app {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, since all of it depends on the same FACTORY_HOME.
    #[test]
    fn the_interface_can_do_only_what_it_should() {
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!("factory-app-{}", std::process::id()));
        let root = dir.join("shop");
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        // The test has no other threads that read the environment.
        unsafe {
            std::env::set_var("FACTORY_HOME", dir.join("home"));
            std::env::set_var("CLAUDE_CONFIG_DIR", dir.join("claude"));
        }
        let p = Project { root: root.clone() };
        for args in [&["init", "-q"][..], &["remote", "add", "origin", "https://github.com/acme/shop.git"]] {
            factory_core::git::out(&root, args).unwrap();
        }
        p.prepare().unwrap();
        let text = "# X\n\n## Settings\n\n- merge: ask\n\nProse.\n";
        std::fs::write(p.config_path(), text).unwrap();
        let name = root.to_str().unwrap();
        assert!(load(name).is_err(), "it isn't on the list yet");
        project::register(&p, true).unwrap();
        assert_eq!(projects().unwrap()["projects"][0]["name"], "shop");

        p.change("add", "a", "", &[("title", "A"), ("pr", "https://github.com/acme/shop/pull/3")]).unwrap();
        assert!(act(name, "approve", "a", "").is_err(), "it is only queued");
        p.change("stop", "a", "needs-human", &[("reason", "pr")]).unwrap();
        assert_eq!(load(name).unwrap()["jobs"][0]["commands"], json!(["approve", "rework", "watch"]));
        act(name, "approve", "a", "").unwrap();
        act(name, "approve", "a", "").unwrap();
        assert_eq!(project::requests(&p).unwrap().len(), 1, "a second click does nothing");
        assert!(project::take_proof(&p, "approve", "a").unwrap());
        assert!(!project::take_proof(&p, "approve", "a").unwrap());
        assert!(act(name, "rework", "a", " ").is_err());
        assert!(act(name, "rm", "a", "").is_err());
        assert!(act(name, "review-pr", "https://github.com/other/x/pull/1", "").is_err());
        act(name, "watch-pr", "#9", "").unwrap();
        assert!(project::take_proof(&p, "watch", "9").unwrap());

        p.save("a", "spec.md", "Hi").unwrap();
        assert_eq!(files(name, "a").unwrap(), json!({ "spec.md": "Hi", "log.jsonl": p.read("a", "log.jsonl") }));
        assert!(files(name, "../../.claude").is_err());

        let builder = json!({ "agent": "a1", "session": "s1" });
        p.save_run("a", &json!({ "step": "build", "agents": { "build": builder, "builder": builder } })).unwrap();
        assert_eq!(load(name).unwrap()["builders"], json!({}), "it has no transcript");
        assert!(files(name, "a").unwrap()["steps"].is_null());
        let folder = dir.join("claude/projects/-shop/s1/subagents");
        std::fs::create_dir_all(&folder).unwrap();
        let line = |kind: &str, time: &str, content: Value| json!({ "type": kind, "timestamp": time, "message": { "content": content } }).to_string() + "\n";
        let prompt = line("user", "2026-01-01T10:00:00.5Z", json!("CONFIG: x"));
        std::fs::write(folder.join("agent-a1.jsonl"), &prompt).unwrap();
        assert_eq!(load(name).unwrap()["builders"], json!({ "a": { "start": "2026-01-01T10:00:00Z", "last": null, "step": null } }));
        assert!(files(name, "a").unwrap()["steps"].is_null());
        let steps =
            line("assistant", "2026-01-01T10:01:00.5Z", json!([{ "type": "text", "text": "Hi" }, { "type": "tool_use", "name": "Bash", "input": { "command": "ls" } }]));
        std::fs::write(folder.join("agent-a1.jsonl"), prompt + &steps).unwrap();
        let now = load(name).unwrap();
        let step = json!({ "time": "2026-01-01T10:01:00Z", "doing": "Running", "done": "Ran", "code": "ls" });
        assert_eq!(now["builders"], json!({ "a": { "start": "2026-01-01T10:00:00Z", "last": "2026-01-01T10:01:00Z", "step": step } }));
        assert!(!now["jobs"].to_string().contains("10:01"), "the board isn't drawn again for a step");
        let list = files(name, "a").unwrap()["steps"].as_str().unwrap().to_string();
        assert_eq!(list, format!("{}\n{step}", json!({ "time": "2026-01-01T10:01:00Z", "text": "Hi" })));
        p.save_run("a", &json!({ "step": "review", "agents": { "builder": builder } })).unwrap();
        assert_eq!(load(name).unwrap()["builders"], json!({}));
        assert_eq!(files(name, "a").unwrap()["steps"], json!(list), "the list stays after the build");
        assert!(!p.job("a").join("steps").exists());

        let change = |value: &str| vec![("Settings".to_string(), "merge".to_string(), value.to_string())];
        assert!(save_settings(name, "older", text, change("auto")).is_err());
        assert!(save_settings(name, text, text, change("always")).is_err());
        save_settings(name, text, text, change("auto")).unwrap();
        assert_eq!(settings(name).unwrap()["text"], text.replace("ask", "auto"));
        for url in ["http://x.y", "file:///etc/passwd", "https://x y", "--version"] {
            assert!(open_url(url).is_err());
        }
        std::fs::remove_dir_all(&root).unwrap();
        assert!(load(name).unwrap_err().contains("gone"));
        forget(name).unwrap();
        assert_eq!(projects().unwrap()["projects"], json!([]));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
