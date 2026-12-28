//! The desktop app. Its interface can only ask for the board, the job files, the steps of a job's builder and the
//! settings of a listed project, and leave requests for the Claude Code session that runs the factory there. The steps
//! come from the builder's transcript in Claude Code's own folder. The only command of its own that it runs on a project
//! lists the open PRs, with the user's `gh`, when the user opens the dialog to choose one.
//! It also reads the transcripts of the other agents that are at work, only for their model and effort, and those of all
//! agents of the jobs on the board, only to count their tokens.
//! A thread notifies the user when a job of any listed project needs them, or broke the base branch.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use factory_core::activity::{self, Readers};
use factory_core::board::{self, text};
use factory_core::config::{self, Config};
use factory_core::project::{self, Project};
use factory_core::text::clean;
use factory_core::{Result, fail, github, models, review, state, tickets, time, tokens};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const FILES: [&str; 14] = [
    "comment.md",
    "pr.md",
    "spec.md",
    "intake.md",
    "request.md",
    "ticket.md",
    "build.md",
    "conflict.md",
    "pull-request.md",
    "decision.md",
    "watch.md",
    "feedback.md",
    "setup.md",
    "log.jsonl",
];

/// What was read of the agents' transcripts. It stays in memory, so that a poll reads only new lines.
static READERS: LazyLock<Mutex<Readers>> = LazyLock::new(|| Mutex::new(Readers::new(activity::claude_home())));

fn readers() -> MutexGuard<'static, Readers> {
    READERS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The same for the tokens of the jobs.
static TOKENS: LazyLock<Mutex<tokens::Readers>> = LazyLock::new(|| Mutex::new(tokens::Readers::new(activity::claude_home())));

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
            let waiting = p.board().map_or(0, |b| board::jobs(&b).iter().filter(|j| j["stage"] == "needs-human" || board::needs_choice(&b, j)).count());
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
    for job in board::jobs(all) {
        let id = text(job, "id");
        let Some(agent) = activity::at_work(p, job) else { continue };
        let Some(reader) = readers.read(p, id, &agent) else { continue };
        let Some(start) = reader.start() else { continue };
        let step = reader.last().filter(|s| s.time >= start).map(|s| s.json());
        out[id] = json!({ "start": time::format(start), "last": reader.last().map(|s| time::format(s.time)), "step": step });
    }
    out
}

/// The short names of the models that work on each job now, with their effort, each once. A job without a known one is left out.
fn models_at_work(p: &Project, all: &Value) -> Value {
    let mut readers = readers();
    let mut out = json!({});
    for job in board::jobs(all) {
        let id = text(job, "id");
        let mut names: Vec<String> = Vec::new();
        for agent in activity::all_at_work(p, job) {
            let Some(name) = readers.read(p, id, &agent).and_then(|r| Some(models::label(r.model()?, r.effort()))) else { continue };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if !names.is_empty() {
            out[id] = json!(names);
        }
    }
    out
}

/// How many tokens the agents of each job have used, in words. A job that is merged or without a known number is left out.
fn tokens_used(p: &Project, all: &Value) -> Value {
    let ids: Vec<&str> = board::jobs(all).iter().filter(|job| job["stage"] != "merged").map(|job| text(job, "id")).collect();
    let totals = TOKENS.lock().unwrap_or_else(PoisonError::into_inner).totals(p, &ids);
    let mut out = json!({});
    for (id, total) in totals {
        out[id] = json!(tokens::short(total));
    }
    out
}

/// `builders`, `models` and `tokens` aren't part of the jobs, since the interface draws the board again when those change.
#[tauri::command(async)]
fn load(root: &str) -> Result<Value> {
    let p = open(root)?;
    // Before the board: a request that the session takes in between would otherwise bring its button back.
    let requests = project::requests(&p)?;
    let mut all = p.board()?;
    let builders = builders(&p, &all);
    let models = models_at_work(&p, &all);
    let tokens = tokens_used(&p, &all);
    let can: Vec<Value> = board::jobs(&all).iter().map(|job| json!(p.commands(&all, job))).collect();
    for (job, can) in all["jobs"].as_array_mut().into_iter().flatten().zip(can) {
        job["commands"] = can;
    }
    let config = p.config().unwrap_or_else(|_| Config::parse(""));
    Ok(json!({
        "jobs": all["jobs"], "builders": builders, "models": models, "tokens": tokens, "connected": state::listening(&p), "requests": requests,
        "ready": p.config_path().exists(), "autoStart": config.auto_next(), "autoMerge": config.auto_merge()
    }))
}

/// The files of one job, by name, the steps of its builder, and what its tokens were spent on.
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
    if let Some(summary) = TOKENS.lock().unwrap_or_else(PoisonError::into_inner).summary(&p, id) {
        out["tokens"] = json!(summary.to_string()); // not a file either
    }
    // The model of a running step isn't in the file yet. Only the `factory` command writes it.
    if let Some(mut agents) = p.read(id, "agents.json").and_then(|t| models::entries(&t)) {
        models::fill(&mut agents, None);
        out["agents.json"] = json!(Value::Object(agents).to_string());
    }
    Ok(out)
}

/// The open PRs that the factory didn't open. It asks GitHub, so the interface calls it only when the user wants to choose.
#[tauri::command(async)]
fn pulls(root: &str) -> Result<Vec<Value>> {
    review::choices(&open(root)?)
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
        "next" => return ask(&p, command, "", &tickets::how_many(words)?.to_string()),
        "intake" => {
            if p.config()?.get("source") == "none" {
                return fail("No ticket tool is set yet. Choose a source under Tickets in Settings first.");
            }
            return ask(&p, command, "", "");
        }
        "run" if target.is_empty() || words.trim().is_empty() => return fail("A job needs a title and a description."),
        "run" => {}
        "review-pr" | "watch-pr" => {
            let number = github::pr_number(&target, &factory_core::git::origin(&p.root)?)?;
            return ask(&p, command.trim_end_matches("-pr"), &number.to_string(), "");
        }
        _ => {
            let all = p.board()?;
            let job = board::job(&all, &target).ok_or("That job isn't on the board any more.")?;
            if !p.commands(&all, job).contains(&command) {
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
    if ["approve", "review", "watch", "revert", "fix"].contains(&command) {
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
    let lock = p.lock()?;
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
    if new != now {
        project::write(&p.config_path(), &new)?;
    }
    drop(lock);
    look_again(&p, &now, &new)
}

/// If auto start was just turned on, wakes the session, so that it doesn't begin only with the next command.
fn look_again(p: &Project, before: &str, now: &str) -> Result<()> {
    if Config::parse(now).auto_next() && !Config::parse(before).auto_next() { ask(p, "look", "", "") } else { Ok(()) }
}

/// The switch for `next`. It changes only that line of the settings.
#[tauri::command(async)]
fn auto_start(root: &str, on: bool) -> Result<()> {
    let p = open(root)?;
    let lock = p.lock()?;
    let now = std::fs::read_to_string(p.config_path()).map_err(|_| "This project has no settings yet. Run /factory:init in Claude Code first.".to_string())?;
    let config = Config::parse(&now);
    if on && config.get("source") == "none" {
        return fail("No ticket tool is set yet. Choose a source under Tickets in Settings first.");
    }
    if config.auto_next() == on {
        return Ok(());
    }
    let new = config::set(&now, "Settings", "next", if on { "auto" } else { "ask" })?;
    project::write(&p.config_path(), &new)?;
    drop(lock);
    look_again(&p, &now, &new)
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

// ---- Notifications -------------------------------------------------------------------------------

/// What a notification says about a reason. It must match REASONS in ui/app.js.
fn reason_words(reason: &str) -> &'static str {
    match reason {
        "input" => "Needs your answer",
        "review" => "Stuck after review",
        "pr" => "PR waiting for you",
        "problem" => "Something failed",
        "broken" => "Broke the base branch",
        _ => "Needs you",
    }
}

/// Why a job needs the user's attention, if it does. A merged job has no reason, but may have broken the base branch.
fn reason(job: &Value) -> Option<&str> {
    match text(job, "stage") {
        "needs-human" => Some(text(job, "reason")),
        "merged" if job["broken"] == true => Some("broken"),
        _ => None,
    }
}

const TITLE_LIMIT: usize = 120;

#[derive(Debug, PartialEq)]
struct Notice {
    title: String,
    body: &'static str,
}

impl Notice {
    /// The title may come from a stranger, so it stays out of the body, where some Linux desktops read markup.
    fn new(project: &Project, job: &Value) -> Notice {
        let name = Some(text(job, "title")).filter(|t| !clean(t).trim().is_empty()).unwrap_or(text(job, "id"));
        let mut title = clean(&format!("{}: {name}", project.name()));
        if title.chars().count() > TITLE_LIMIT {
            title = title.chars().take(TITLE_LIMIT - 1).chain(['…']).collect();
        }
        Notice { title, body: reason_words(reason(job).unwrap_or("")) }
    }
}

/// For each project, by its root, the id and reason of every job that waited for the user, or had broken the base branch, at the last look.
#[derive(Default)]
struct Waiting(HashMap<String, HashSet<(String, String)>>);

impl Waiting {
    /// Looks at the boards of all listed projects, and returns what is new since the last look. The first look at a
    /// project only notes what waits. What can't be read stays as it was, so it is neither lost nor repeated.
    fn look(&mut self, list: Result<Value>) -> Vec<Notice> {
        let Ok(list) = list else { return Vec::new() };
        let roots: Vec<&str> = list["projects"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        self.0.retain(|root, _| roots.contains(&root.as_str()));
        let mut notices = Vec::new();
        for root in roots {
            let project = Project { root: root.into() };
            let Ok(all) = project.board() else { continue };
            // A reason is only set when a job starts to wait, so another one means that it left and came back.
            let key = |job: &Value| (text(job, "id").to_string(), reason(job).unwrap_or("").to_string());
            let jobs: Vec<&Value> = board::jobs(&all).iter().filter(|j| reason(j).is_some()).collect();
            let before = self.0.insert(root.to_string(), jobs.iter().map(|j| key(j)).collect());
            if let Some(before) = before {
                notices.extend(jobs.iter().filter(|j| !before.contains(&key(j))).map(|j| Notice::new(&project, j)));
            }
        }
        notices
    }
}

/// Looks as often as the interface does. It has its own thread, since the system slows down the timers of a hidden window.
fn notify(system: system::Notifications) {
    let mut waiting = Waiting::default();
    loop {
        for notice in waiting.look(list()) {
            system.show(&notice);
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Without notifications, the rest of the app still works, so an error here is only printed.
fn setup(app: &mut tauri::App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let system = system::Notifications::prepare(app.handle());
    if let Err(e) = std::thread::Builder::new().name("notify".into()).spawn(move || notify(system)) {
        eprintln!("Could not start the thread for notifications: {e}");
    }
    Ok(())
}

/// The system's notifications. Tauri's plugin uses an older interface of macOS, which shows nothing while the app is in
/// front, and loses the notification for which macOS asks the user's permission. A click brings the app forward.
#[cfg(target_os = "macos")]
mod system {
    use super::Notice;
    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send};
    use objc2_foundation::{NSBundle, NSError, NSString, NSUUID};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions, UNNotificationRequest, UNUserNotificationCenter,
        UNUserNotificationCenterDelegate,
    };

    define_class!(
        // SAFETY: NSObject has no rules for subclasses, and this one has no state and no Drop.
        #[unsafe(super(NSObject))]
        #[name = "FactoryNotificationDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            /// Without it, macOS shows no banner while the app is in front.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(&self, _center: &UNUserNotificationCenter, _notification: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
                done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
            }
        }
    );

    pub struct Notifications {
        in_bundle: bool,
    }

    impl Notifications {
        /// Asks for the user's permission. macOS asks them only once.
        pub fn prepare(_app: &tauri::AppHandle) -> Notifications {
            // Outside a bundle, such as after `cargo run`, asking for the center would end the app.
            let in_bundle = NSBundle::mainBundle().bundlePath().to_string().ends_with(".app");
            if in_bundle {
                let center = UNUserNotificationCenter::currentNotificationCenter();
                let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
                center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
                std::mem::forget(delegate); // the center doesn't keep it alive
                let asked = RcBlock::new(|_allowed: Bool, error: *mut NSError| print(error));
                center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &asked);
            }
            Notifications { in_bundle }
        }

        pub fn show(&self, notice: &Notice) {
            if !self.in_bundle {
                return eprintln!("Could not show a notification: macOS shows them only for the bundled app.");
            }
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&notice.title));
            content.setBody(&NSString::from_str(notice.body));
            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSUUID::new().UUIDString(), &content, None);
            let added = RcBlock::new(print);
            UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, Some(&added));
        }
    }

    fn print(error: *mut NSError) {
        // SAFETY: macOS passes null or an error that lives until the handler returns.
        if let Some(e) = unsafe { error.as_ref() } {
            eprintln!("Could not show a notification: {}", e.localizedDescription());
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod system {
    use super::Notice;
    use tauri::Manager;
    use tauri_plugin_notification::NotificationExt;

    /// Nothing if the plugin didn't start.
    pub struct Notifications(Option<tauri::AppHandle>);

    impl Notifications {
        /// Makes a click on a notification bring the window forward.
        pub fn prepare(app: &tauri::AppHandle) -> Notifications {
            let handle = app.clone();
            let ready = app.plugin(tauri_plugin_notification::init()).map_err(|e| e.to_string()).and_then(|()| {
                let on_click = move |action: &tauri_plugin_notification::ActionPerformed| {
                    if let Some(window) = handle.get_webview_window("main").filter(|_| action.action_id() == "tap") {
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                };
                app.notification().on_action(on_click).map_err(|e| e.to_string())
            });
            if let Err(e) = &ready {
                eprintln!("Could not prepare notifications: {e}");
            }
            Notifications(ready.is_ok().then(|| app.clone()))
        }

        pub fn show(&self, notice: &Notice) {
            let Some(app) = &self.0 else { return };
            if let Err(e) = app.notification().builder().title(&notice.title).body(notice.body).show() {
                eprintln!("Could not show a notification: {e}");
            }
        }
    }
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
        .setup(setup)
        .invoke_handler(tauri::generate_handler![projects, forget, load, files, pulls, act, settings, save_settings, auto_start, open_url, open_session])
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
        // The other tests read the environment only through std, which has a lock for it.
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
        assert!(pulls(name).unwrap_err().contains("isn't on the list"), "it doesn't ask GitHub");
        project::register(&p, true).unwrap();
        assert_eq!(projects().unwrap()["projects"][0]["name"], "shop");

        p.change("add", "a", "", &[("title", "A"), ("pr", "https://github.com/acme/shop/pull/3")]).unwrap();
        assert!(act(name, "approve", "a", "").is_err(), "it is only queued");
        p.change("stop", "a", "needs-human", &[("reason", "pr")]).unwrap();
        assert_eq!(load(name).unwrap()["jobs"][0]["commands"], json!(["approve", "rework", "watch", "pause", "stop"]));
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

        let before = project::requests(&p).unwrap();
        for step in ["merge", "checks"] {
            p.save_run("a", &json!({ "step": step })).unwrap();
            assert_eq!(load(name).unwrap()["jobs"][0]["commands"], json!(["rework", "watch", "pause", "stop"]), "{step}");
            std::fs::write(p.path("requests.json"), "[]").unwrap(); // as if the session took the first click
            assert!(act(name, "approve", "a", "").unwrap_err().contains("moved on"), "{step}");
            assert!(project::requests(&p).unwrap().is_empty());
            assert!(!project::take_proof(&p, "approve", "a").unwrap());
        }
        p.save("a", "run.json", "{").unwrap();
        assert_eq!(load(name).unwrap()["jobs"][0]["commands"][0], "approve", "a broken file hides nothing");
        p.drop_file("a", "run.json");
        project::write_json(&p.path("requests.json"), &json!(before)).unwrap();

        p.change("add", "m", "", &[("title", "M"), ("stage", "merged")]).unwrap();
        assert!(act(name, "revert", "m", "").is_err(), "it broke nothing");
        p.change("set", "m", "", &[("broken", "true")]).unwrap();
        assert_eq!(load(name).unwrap()["jobs"][1]["commands"], json!(["fix", "revert"]));
        act(name, "fix", "m", "Keep it.").unwrap();
        assert!(project::requests(&p).unwrap().iter().any(|r| r["command"] == "fix" && r["target"] == "m" && r["text"] == "Keep it."));
        assert!(project::take_proof(&p, "fix", "m").unwrap());
        act(name, "revert", "m", "").unwrap();
        assert!(project::requests(&p).unwrap().iter().any(|r| r["command"] == "revert" && r["target"] == "m"));
        assert!(!project::take_proof(&p, "approve", "m").unwrap());
        assert!(project::take_proof(&p, "revert", "m").unwrap());
        assert!(!project::take_proof(&p, "revert", "m").unwrap());

        let asked = || project::requests(&p).unwrap().into_iter().filter(|r| r["command"] == "intake").collect::<Vec<_>>();
        assert!(act(name, "intake", "", "").unwrap_err().contains("No ticket tool"));
        assert!(asked().is_empty());
        std::fs::write(p.config_path(), format!("{text}\n## Tickets\n\n- source: github\n- intake: off\n")).unwrap();
        act(name, "intake", "x", "y").unwrap();
        act(name, "intake", "", "").unwrap();
        assert_eq!(asked().len(), 1, "a second click does nothing");
        assert_eq!((&asked()[0]["target"], &asked()[0]["text"]), (&json!(""), &json!("")));
        std::fs::write(p.config_path(), text).unwrap();

        let next = || project::requests(&p).unwrap().into_iter().filter(|r| r["command"] == "next").collect::<Vec<_>>();
        for words in ["", "0", "51", "x"] {
            assert!(act(name, "next", "", words).unwrap_err().contains("from 1 to 50"), "{words}");
        }
        assert!(next().is_empty());
        act(name, "next", "x", " 3 ").unwrap();
        act(name, "next", "", "3").unwrap();
        assert_eq!(next().len(), 1, "a second click does nothing");
        assert_eq!((&next()[0]["target"], &next()[0]["text"]), (&json!(""), &json!("3")));

        p.save("a", "spec.md", "Hi").unwrap();
        assert_eq!(files(name, "a").unwrap(), json!({ "spec.md": "Hi", "log.jsonl": p.read("a", "log.jsonl") }));
        assert!(files(name, "../../.claude").is_err());
        p.save("a", "conflict.md", "Red or blue?").unwrap();
        assert_eq!(files(name, "a").unwrap()["conflict.md"], "Red or blue?");

        p.change("start", "a", "building", &[]).unwrap();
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
        let step = json!({ "time": "2026-01-01T10:01:00Z", "doing": "Listing files", "done": "Listed files", "code": null, "command": "ls" });
        assert_eq!(now["builders"], json!({ "a": { "start": "2026-01-01T10:00:00Z", "last": "2026-01-01T10:01:00Z", "step": step } }));
        assert!(!now["jobs"].to_string().contains("10:01"), "the board isn't drawn again for a step");
        let list = files(name, "a").unwrap()["steps"].as_str().unwrap().to_string();
        assert_eq!(list, format!("{}\n{step}", json!({ "time": "2026-01-01T10:01:00Z", "text": "Hi" })));
        p.change("stop", "a", "paused", &[]).unwrap();
        assert_eq!(load(name).unwrap()["builders"], json!({}), "a paused job keeps its step");
        p.save_run("a", &json!({ "step": "review", "agents": { "builder": builder } })).unwrap();
        assert_eq!(load(name).unwrap()["builders"], json!({}));
        assert_eq!(files(name, "a").unwrap()["steps"], json!(list), "the list stays after the build");
        assert!(!p.job("a").join("steps").exists());

        let reply = |model: &str| json!({ "type": "assistant", "message": { "model": model } }).to_string() + "\n";
        let reviewers = json!({ "review-ui-ux": { "agent": "r1", "session": "s1" }, "review-code": { "agent": "r2", "session": "s1" }, "builder": builder });
        p.save_run("a", &json!({ "step": "review", "agents": reviewers })).unwrap();
        p.change("start", "a", "reviewing", &[]).unwrap();
        std::fs::write(folder.join("agent-r1.jsonl"), line("user", "2026-01-01T11:00:00Z", json!("CONFIG: x"))).unwrap();
        assert_eq!(load(name).unwrap()["models"], json!({}), "no reviewer has replied yet");
        std::fs::write(folder.join("agent-r1.jsonl"), reply("claude-sonnet-5-20260101")).unwrap();
        std::fs::write(folder.join("agent-r2.jsonl"), reply("claude-sonnet-5")).unwrap();
        let now = load(name).unwrap();
        assert_eq!(now["models"], json!({ "a": ["Sonnet 5"] }), "two reviewers on the same model");
        assert!(!now["jobs"].to_string().contains("onnet"), "the board isn't drawn again for a model");
        std::fs::write(folder.join("agent-r2.jsonl"), reply("claude-sonnet-5") + &reply("claude-opus-5-6")).unwrap();
        assert_eq!(load(name).unwrap()["models"], json!({ "a": ["Sonnet 5", "Opus 5.6"] }));
        let with = |effort: &str| json!({ "type": "assistant", "message": { "model": "claude-sonnet-5" }, "effort": effort }).to_string() + "\n";
        std::fs::write(folder.join("agent-r1.jsonl"), with("high").repeat(9)).unwrap();
        std::fs::write(folder.join("agent-r2.jsonl"), with("high").repeat(9)).unwrap();
        assert_eq!(load(name).unwrap()["models"], json!({ "a": ["Sonnet 5 · high effort"] }), "the same model and effort");
        std::fs::write(folder.join("agent-r2.jsonl"), with("high").repeat(9) + &with("low")).unwrap();
        assert_eq!(load(name).unwrap()["models"], json!({ "a": ["Sonnet 5 · high effort", "Sonnet 5 · low effort"] }));
        p.change("stop", "a", "paused", &[]).unwrap();
        assert_eq!(load(name).unwrap()["models"], json!({}), "nobody works on a paused job");

        let usage = |id: &str, output: u64| json!({ "type": "assistant", "message": { "id": id, "usage": { "output_tokens": output } } }).to_string() + "\n";
        let prompt = |id: &str| line("user", "2026-01-01T12:00:00Z", json!(format!("CONFIG: x\nJOB: {}", p.job(id).display())));
        assert_eq!(load(name).unwrap()["tokens"], json!({}), "no transcript names the job");
        for (id, stage) in [("b", "ready"), ("c", "merged")] {
            p.change("add", id, "", &[("title", id)]).unwrap();
            p.change("stop", id, stage, &[]).unwrap();
        }
        p.change("start", "a", "building", &[]).unwrap();
        std::fs::write(folder.join("agent-t1.jsonl"), prompt("a") + &usage("m1", 84_123)).unwrap();
        std::fs::write(folder.join("agent-t2.jsonl"), prompt("c") + &usage("m2", 5000)).unwrap();
        let now = load(name).unwrap();
        assert_eq!(now["tokens"], json!({ "a": "84k tokens" }), "b has no transcript, and c is merged");
        assert!(!now["jobs"].to_string().contains("84k"), "the board isn't drawn again for a number");
        p.change("stop", "a", "paused", &[]).unwrap();
        assert_eq!(load(name).unwrap()["tokens"], json!({ "a": "84k tokens" }), "it stays while the job waits");
        for id in ["t1", "t2"] {
            std::fs::remove_file(folder.join(format!("agent-{id}.jsonl"))).unwrap();
        }

        let kept = r#"{ "build": { "agent": "builder", "id": "a1", "session": "s1", "model": null }, "odd": 1 }"#;
        p.save("a", "agents.json", kept).unwrap();
        let build = || serde_json::from_str::<Value>(files(name, "a").unwrap()["agents.json"].as_str().unwrap()).unwrap()["build"].clone();
        assert_eq!(build()["model"], Value::Null, "the agent hasn't replied yet");
        let transcript = dir.join("claude/projects/-shop/s1/subagents/agent-a1.jsonl");
        project::write(&transcript, "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-x-1\"}}\n").unwrap();
        assert_eq!(build(), json!({ "agent": "builder", "id": "a1", "session": "s1", "model": "claude-x-1" }));
        assert_eq!(p.read("a", "agents.json").unwrap(), kept, "the app doesn't write it");
        for broken in ["{", "[]"] {
            p.save("a", "agents.json", broken).unwrap();
            assert!(files(name, "a").unwrap()["agents.json"].is_null());
        }

        p.drop_file("a", "agents.json");
        assert!(files(name, "a").unwrap()["tokens"].is_null(), "no transcript names the job");
        let prompt = line("user", "2026-01-01T10:00:00Z", json!(format!("CONFIG: x\nJOB: {}", p.job("a").display())));
        let reply = json!({ "type": "assistant", "attributionAgent": "factory:builder", "message": { "id": "m1", "usage": { "output_tokens": 5 } } });
        std::fs::write(folder.join("agent-t1.jsonl"), format!("{prompt}{reply}\n")).unwrap();
        let before = std::fs::read_dir(p.job("a")).unwrap().count();
        let spent: Value = serde_json::from_str(files(name, "a").unwrap()["tokens"].as_str().unwrap()).unwrap();
        assert_eq!((&spent["tokens"], &spent["steps"]), (&json!(5), &json!([{ "name": "Build", "tokens": 5, "reads": 0 }])));
        assert_eq!(std::fs::read_dir(p.job("a")).unwrap().count(), before, "it writes no file");
        std::fs::remove_file(folder.join("agent-t1.jsonl")).unwrap();
        p.save("a", "agents.json", kept).unwrap();
        let spent: Value = serde_json::from_str(files(name, "a").unwrap()["tokens"].as_str().unwrap()).unwrap();
        assert_eq!((&spent["tokens"], &spent["incomplete"]), (&Value::Null, &json!(true)), "only agents.json knows the agent");

        let change = |value: &str| vec![("Settings".to_string(), "merge".to_string(), value.to_string())];
        assert!(save_settings(name, "older", text, change("auto")).is_err());
        assert!(save_settings(name, text, text, change("always")).is_err());
        save_settings(name, text, text, change("auto")).unwrap();
        assert_eq!(settings(name).unwrap()["text"], text.replace("ask", "auto"));

        let looks = || project::requests(&p).unwrap().iter().filter(|r| r["command"] == "look").count();
        let read = || std::fs::read_to_string(p.config_path()).unwrap();
        assert_eq!((&load(name).unwrap()["autoStart"], &load(name).unwrap()["autoMerge"]), (&json!(false), &json!(true)));
        assert!(auto_start(name, true).unwrap_err().contains("No ticket tool"));
        let text = "# X\n\n## Settings\n\n- merge: ask\n- next: ask\n\nProse.\n\n## Tickets\n\n- source: github\n";
        std::fs::write(p.config_path(), text).unwrap();
        auto_start(name, false).unwrap();
        assert_eq!((read(), looks()), (text.to_string(), 0), "it was off already");
        auto_start(name, true).unwrap();
        auto_start(name, true).unwrap();
        assert_eq!((read(), looks()), (text.replace("next: ask", "next: auto"), 1), "only that line, and the session looks once");
        assert_eq!(load(name).unwrap()["autoStart"], json!(true));
        std::fs::write(p.path("requests.json"), "[]").unwrap();
        auto_start(name, false).unwrap();
        assert_eq!((read(), looks()), (text.to_string(), 0));
        save_settings(name, text, text, vec![("Settings".into(), "next".into(), "auto".into())]).unwrap();
        assert_eq!(looks(), 1, "the settings do the same");
        for url in ["http://x.y", "file:///etc/passwd", "https://x y", "--version"] {
            assert!(open_url(url).is_err());
        }
        std::fs::remove_dir_all(&root).unwrap();
        assert!(load(name).unwrap_err().contains("gone"));
        forget(name).unwrap();
        assert_eq!(projects().unwrap()["projects"], json!([]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A listed project with an empty board, away from FACTORY_HOME.
    fn project(test: &str, name: &str) -> Project {
        let root = std::env::temp_dir().join(format!("factory-notify-{test}-{}", std::process::id())).join(name);
        std::fs::create_dir_all(root.join(".factory")).unwrap();
        let p = Project { root };
        std::fs::write(p.path("board.json"), r#"{ "jobs": [] }"#).unwrap();
        p
    }

    fn listed(projects: &[&Project]) -> Result<Value> {
        let roots: Vec<_> = projects.iter().map(|p| p.root.to_str().unwrap()).collect();
        Ok(json!({ "projects": roots, "selected": roots.first() }))
    }

    fn done(p: &Project) {
        std::fs::remove_dir_all(p.root.parent().unwrap()).unwrap();
    }

    fn notice(title: &str, body: &'static str) -> Notice {
        Notice { title: title.into(), body }
    }

    #[test]
    fn notifies_once_when_a_job_starts_to_wait() {
        let p = project("once", "shop");
        let mut waiting = Waiting::default();
        let mut look = || waiting.look(listed(&[&p]));
        let stop = |id: &str, reason: &str| p.change("stop", id, "needs-human", &[("reason", reason)]).unwrap();
        p.change("add", "old", "", &[("title", "Old")]).unwrap();
        stop("old", "pr");
        p.change("add", "a", "", &[("title", "A")]).unwrap();
        assert_eq!(look(), [], "it waited before the app started");

        stop("a", "input");
        assert_eq!(look(), [notice("shop: A", "Needs your answer")]);
        assert_eq!(look(), []);
        p.change("start", "a", "building", &[]).unwrap();
        assert_eq!(look(), []);
        stop("a", "input");
        assert_eq!(look(), [notice("shop: A", "Needs your answer")], "it left and came back");
        stop("a", "problem");
        assert_eq!(look(), [notice("shop: A", "Something failed")], "it left and came back between two looks");
        assert_eq!(look(), []);

        p.change("add", "new", "", &[("title", "New")]).unwrap();
        stop("new", "review");
        assert_eq!(look(), [notice("shop: New", "Stuck after review")], "it is new on the board");
        p.change("stop", "new", "watched", &[]).unwrap();
        p.change("add", "seen", "", &[("title", "Seen")]).unwrap();
        p.change("stop", "seen", "watched", &[]).unwrap();
        assert_eq!(look(), [], "watched doesn't need anybody");
        done(&p);
    }

    #[test]
    fn notifies_once_when_a_merge_broke_the_base_branch() {
        let p = project("base", "shop");
        let mut waiting = Waiting::default();
        let mut look = || waiting.look(listed(&[&p]));
        let set = |broken: &str| p.change("set", "a", "", &[("broken", broken)]).unwrap();
        p.change("add", "a", "", &[("title", "A"), ("stage", "merged")]).unwrap();
        assert_eq!(look(), []);
        set("true");
        assert_eq!(look(), [notice("shop: A", "Broke the base branch")]);
        assert_eq!(look(), []);
        p.change("set", "a", "", &[("note", "Another note")]).unwrap();
        assert_eq!(look(), []);
        set("false");
        assert_eq!(look(), [], "that it passes again needs nobody");
        done(&p);
    }

    #[test]
    fn notifies_for_every_listed_project() {
        let (shop, blog) = (project("all", "shop"), project("all", "blog"));
        let mut waiting = Waiting::default();
        assert_eq!(waiting.look(listed(&[&shop])), []);
        let wait = |p: &Project, id: &str| {
            p.change("add", id, "", &[("title", id)]).unwrap();
            p.change("stop", id, "needs-human", &[("reason", "pr")]).unwrap();
        };
        wait(&blog, "a");
        assert_eq!(waiting.look(listed(&[&shop, &blog])), [], "it waited before its project was on the list");
        wait(&blog, "b");
        assert_eq!(waiting.look(listed(&[&shop, &blog])), [notice("blog: b", "PR waiting for you")], "the selected project is the other one");

        wait(&blog, "c");
        assert_eq!(waiting.look(listed(&[&shop])), []);
        assert_eq!(waiting.look(listed(&[&shop, &blog])), [], "a project that comes back is new");
        done(&shop);
    }

    #[test]
    fn a_failed_look_repeats_and_loses_nothing() {
        let p = project("broken", "shop");
        let mut waiting = Waiting::default();
        for id in ["a", "b"] {
            p.change("add", id, "", &[("title", id)]).unwrap();
        }
        p.change("stop", "a", "needs-human", &[("reason", "pr")]).unwrap();
        assert_eq!(waiting.look(listed(&[&p])), []);

        let good = std::fs::read_to_string(p.path("board.json")).unwrap();
        for broken in ["", "{", "[]", r#"{ "jobs": [1] }"#] {
            std::fs::write(p.path("board.json"), broken).unwrap();
            assert_eq!(waiting.look(listed(&[&p])), []);
        }
        std::fs::remove_file(p.path("board.json")).unwrap();
        assert_eq!(waiting.look(listed(&[&p])), []);
        assert_eq!(waiting.look(fail("The list is broken.")), []);
        std::fs::write(p.path("board.json"), good).unwrap();
        assert_eq!(waiting.look(listed(&[&p])), [], "it was seen before");

        std::fs::write(p.path("board.json"), "{").unwrap();
        assert_eq!(waiting.look(listed(&[&p])), []);
        let jobs = json!({ "jobs": [{ "id": "a", "stage": "needs-human", "reason": "pr" }, { "id": "b", "stage": "needs-human", "reason": "input" }] });
        std::fs::write(p.path("board.json"), jobs.to_string()).unwrap();
        assert_eq!(waiting.look(listed(&[&p])), [notice("shop: b", "Needs your answer")], "it changed meanwhile");
        done(&p);
    }

    #[test]
    fn a_notification_is_safe_to_show() {
        let p = Project { root: "/x/shop".into() };
        let of = |title: Value, reason: &str| Notice::new(&p, &json!({ "id": "a-job", "stage": "needs-human", "title": title, "reason": reason, "note": "A note" }));
        for (reason, body) in
            [("input", "Needs your answer"), ("review", "Stuck after review"), ("pr", "PR waiting for you"), ("problem", "Something failed"), ("other", "Needs you")]
        {
            assert_eq!(of(json!("Add a cart"), reason), notice("shop: Add a cart", body));
        }
        let page = include_str!("../ui/app.js").lines().find(|l| l.starts_with("const REASONS")).unwrap();
        for reason in ["input", "review", "pr", "problem", "broken"] {
            assert!(page.contains(&format!("{reason}: '{}'", reason_words(reason))), "ui/app.js says something else for {reason}");
        }
        for none in [json!(null), json!(""), json!(" \u{200b}")] {
            assert_eq!(of(none, "pr").title, "shop: a-job");
        }
        assert_eq!(of(json!("a\n\0b\u{202e}"), "pr").title, "shop: a  b ");
        assert_eq!(of(json!("<b>Hi</b> & <img src=x>"), "pr"), notice("shop: <b>Hi</b> & <img src=x>", "PR waiting for you"));
        let long = of(json!("é".repeat(5000)), "pr").title;
        assert_eq!(long.chars().count(), 120);
        assert!(long.starts_with("shop: éé") && long.ends_with("é…"));
        assert_eq!(of(json!("x".repeat(114)), "pr").title.chars().count(), 120);
        assert!(!of(json!("x".repeat(114)), "pr").title.ends_with('…'));
    }
}
