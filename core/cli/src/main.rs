//! The `factory` command: the skills call it for everything that code can do.

use factory_core::board::text;
use factory_core::engine::Engine;
use factory_core::project::{self, Project};
use factory_core::{Result, fail, follow, guard, review, state, tickets, time, watch};
use serde_json::json;
use std::io::Read;
use std::time::Duration;

const HELP: &str = "\
factory next                              what to do now, as JSON
factory started <job> <step> <agent id>   note that agents were started (more triples can follow)
factory done <job> <step> pass|fail       take in a result, then the same as next

factory add                               a job from .factory/inbox/request.md: `# <title>`, then the description
factory add --ticket <number, key or link>  a job from a ticket, with more words from .factory/inbox/request.md
factory take [n]                          start the next n lines of the backlog
factory intake                            take in new tickets
factory approve <job>                     merge it. The user must have typed /factory:approve or clicked in the app
factory answer|rework <job>               with the user's words from .factory/inbox/<job>.md
factory pause <job>                       stop its agents now, and keep its work and its place
factory resume <job>                      go on with a paused job
factory stop <job>                        end a job for good. Nothing is deleted or closed
factory fix <job>                         start a job that fixes what a merge broke, with the user's words from .factory/inbox/<job>.md, if
                                          there are any. The user must have asked, as for approve
factory revert <job>                      open a PR that undoes a merge which broke the base branch. The user must have asked, as for approve
factory talk <job>                        interrupt its agent, so that the user can talk with it. They must have typed it
factory talk <job> end                    let the same agent go on, with what the user decided from .factory/inbox/<job>.md
factory watch [<job or PR> [stop]]        start or stop a watch, or have all of them look now
factory review <PR>                       review a PR that the factory didn't open

factory init                              create .factory/ and stop an old dashboard server
factory state                             settings, unfinished jobs, backlog, watches and new tickets
factory board <command> <job> ...         change the board by hand
factory app                               open the desktop app at this project
factory wait                              wait until the app asks for something";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.first() == Some(&"hook") {
        // Whatever goes wrong here, the user's work goes on.
        let mut input = String::new();
        if std::io::stdin().read_to_string(&mut input).is_ok()
            && let Some(answer) = guard::hook(&input)
        {
            println!("{answer}");
        }
        return;
    }
    if let Err(why) = run(&args) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

fn run(args: &[&str]) -> Result<()> {
    match args {
        ["next"] => go(|_| Ok(())),
        ["started", rest @ ..] => Engine::open(Project::here()?)?.started(rest),
        ["done", job, step] => go(|e| e.done(job, step, "pass")),
        ["done", job, step, result] => go(|e| e.done(job, step, result)),
        ["add"] => go(|e| {
            let words = e.project.take_inbox("request.md").ok_or("There is no .factory/inbox/request.md.")?;
            let (title, request) = words.trim_start().split_once('\n').unwrap_or((&words, &words));
            let title = title.trim().strip_prefix("# ").unwrap_or(title);
            e.add(title, if request.trim().is_empty() { title } else { request.trim_start() }, None).map(drop)
        }),
        ["add", "--ticket", ticket] => go(|e| {
            let words = e.project.take_inbox("request.md").unwrap_or_default();
            tickets::add(e, ticket, &words)
        }),
        ["take"] => go(|e| tickets::take(e, 1)),
        ["take", n] => {
            let n = tickets::how_many(n)?;
            go(|e| tickets::take(e, n))
        }
        ["intake"] => go(tickets::intake),
        ["approve", job] => go(|e| e.approve(job)),
        ["answer", job] => go(|e| {
            let words = e.project.take_inbox(&format!("{job}.md")).unwrap_or_default();
            e.answer(job, &words)
        }),
        ["rework", job] => go(|e| {
            let words = e.project.take_inbox(&format!("{job}.md")).unwrap_or_default();
            e.rework(job, &words)
        }),
        ["pause", job] => go(|e| e.pause(job)),
        ["resume", job] => go(|e| e.resume(job)),
        ["stop", job] => go(|e| e.stop(job)),
        ["revert", job] => go(|e| follow::revert(e, job)),
        ["fix", job] => go(|e| {
            let words = e.project.take_inbox(&format!("{job}.md")).unwrap_or_default();
            follow::fix(e, job, &words)
        }),
        ["talk", job] => go(|e| e.talk(job)),
        ["talk", job, "end"] => go(|e| {
            let words = e.project.take_inbox(&format!("{job}.md")).unwrap_or_default();
            e.end_talk(job, &words)
        }),
        ["watch"] => go(watch::check_all),
        ["watch", target] => go(|e| watch::start(e, target)),
        ["watch", target, "stop"] => go(|e| watch::stop(e, target)),
        ["review", target] => go(|e| review::add(e, target)),
        ["init"] => init(),
        ["state"] => {
            print!("{}", state::print(&Project::here()?));
            Ok(())
        }
        ["board", rest @ ..] => board(rest),
        ["app"] => app(),
        ["wait"] => wait(),
        ["--version"] => {
            println!("factory {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [] | ["help" | "--help" | "-h", ..] => {
            println!("{HELP}");
            Ok(())
        }
        _ => fail(format!("That isn't a factory command.\n\n{HELP}")),
    }
}

/// Does something, and prints what follows from it.
fn go(what: impl FnOnce(&mut Engine) -> Result<()>) -> Result<()> {
    let mut engine = Engine::open(Project::here()?)?;
    what(&mut engine)?;
    let next = engine.what_next()?;
    println!("{}", serde_json::to_string_pretty(&next).map_err(|e| e.to_string())?);
    Ok(())
}

fn board(args: &[&str]) -> Result<()> {
    let [command, id, rest @ ..] = args else { return fail("Usage: factory board <command> <job> [<stage>] [field=value ...] [+text]") };
    let (stage, rest) = match (["start", "stop"].contains(command), rest) {
        (true, [stage, rest @ ..]) => (*stage, rest),
        (true, []) => return fail(format!("The command {command} needs a stage.")),
        _ => ("", rest),
    };
    let project = Project::here()?;
    let _lock = project.lock()?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut from_file = false;
    for pair in rest {
        if *pair == "+text" {
            if *command == "verdict" || from_file {
                return fail("Use +text only once, and not with verdict.");
            }
            from_file = true;
            let words = project.read(id, "board.txt").ok_or("There is no board.txt for +text.")?;
            for line in words.lines().filter(|l| !l.trim().is_empty()) {
                let (name, value) = line.split_once('=').ok_or("Every line of board.txt must look like name=value.")?;
                if !["title", "note", "backlog", "ticket", "pr"].contains(&name) {
                    return fail("board.txt is only for title, note, backlog, ticket and pr.");
                }
                pairs.push((name.into(), value.into()));
            }
        } else {
            let (name, value) = pair.split_once('=').ok_or("Every change must look like name=value, or be +text.")?;
            pairs.push((name.into(), value.into()));
        }
    }
    if *command == "round" && !pairs.is_empty() {
        return fail("The command round takes no changes.");
    }
    if pairs.is_empty() && ["set", "verdict"].contains(command) {
        return fail(format!("The command {command} needs a change, such as name=value."));
    }
    let pairs: Vec<(&str, &str)> = pairs.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    if let Some(slot) = project.change(command, id, stage, &pairs)? {
        println!("{slot}");
    }
    if from_file {
        project.drop_file(id, "board.txt");
    }
    Ok(())
}

fn init() -> Result<()> {
    let project = Project::here()?;
    project.prepare()?;
    project::register(&project, false)?;
    println!("ROOT: {}", project.root.display());
    let config = project.config_path();
    println!("CONFIG: {}", if config.exists() { config.display().to_string() } else { "missing, run /factory:init".into() });
    if stop_old_server(&project) {
        println!("Stopped the old dashboard server. /factory:app opens the desktop app instead.");
    }
    Ok(())
}

/// Versions before 0.6 served the dashboard with python3. Stop that server only if it is surely this project's.
fn stop_old_server(project: &Project) -> bool {
    let file = project.path("server.pid");
    let Ok(pid) = std::fs::read_to_string(&file) else { return false };
    let pid = pid.trim();
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let run = |program: &str, args: &[&str]| factory_core::run::run(program, args, &project.root, 5, None);
    let ours = run("ps", &["-p", pid, "-o", "command="]).is_ok_and(|o| o.stdout.contains("http.server"))
        && run("lsof", &["-a", "-p", pid, "-d", "cwd", "-Fn"])
            .is_ok_and(|o| o.stdout.lines().any(|l| l == format!("n{}", project.path("").display()).trim_end_matches('/')));
    let stopped = ours && run("kill", &[pid]).is_ok_and(|o| o.ok());
    if stopped || !run("kill", &["-0", pid]).is_ok_and(|o| o.ok()) {
        for old in ["server.pid", "dashboard.html", "id", "name"] {
            let _ = std::fs::remove_file(project.path(old));
        }
    }
    stopped
}

/// Waits in the background until the app asks for something. Its end wakes the session.
fn wait() -> Result<()> {
    let project = Project::here()?;
    let (beat, parent) = (project.path("listener.json"), std::os::unix::process::parent_id());
    let me = std::process::id();
    project::write_json(&beat, &json!({ "at": time::now(), "pid": me }))?;
    loop {
        if std::os::unix::process::parent_id() != parent {
            // The session was closed. The file may belong to another session by now.
            if project::read_json(&beat, json!({})).is_ok_and(|now| now["pid"] == me) {
                let _ = std::fs::remove_file(&beat);
            }
            return Ok(());
        }
        if !project::requests(&project)?.is_empty() {
            // The session wakes up when this ends. It is still connected, but doesn't listen until it runs this again.
            project::write_json(&beat, &json!({ "woke": time::now() }))?;
            println!("The app asked for something. Start `factory wait` in the background again, then run `factory next`.");
            return Ok(());
        }
        let now = project::read_json(&beat, json!({})).unwrap_or(json!({}));
        if now["pid"].is_u64() && now["pid"] != me && time::now() - now["at"].as_i64().unwrap_or(0) < 10 {
            println!("Another `factory wait` took over. There is nothing to do.");
            return Ok(());
        }
        project::write_json(&beat, &json!({ "at": time::now(), "pid": me }))?;
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn app() -> Result<()> {
    let project = Project::here()?;
    project::register(&project, true)?;
    // scripts/factory downloads the app and says where it is. In a checkout it is next to this program.
    let near = || std::env::current_exe().ok().map(|p| p.with_file_name("factory-app")).filter(|p| p.exists());
    let path = std::env::var_os("FACTORY_APP").map(Into::into).or_else(near);
    let path: std::path::PathBuf = path.ok_or("The desktop app isn't here. The factory works without it.")?;
    let name = path.display().to_string();
    let bundle = path.extension().is_some_and(|e| e == "app");
    if bundle {
        let done = factory_core::run::run("open", &[&name], &project.root, 20, None)?;
        if !done.ok() {
            return fail(format!("The app didn't open: {}", done.reason()));
        }
    } else {
        use std::process::{Command, Stdio};
        let mut child = Command::new(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("The app didn't open: {e}"))?;
        std::thread::sleep(Duration::from_millis(700));
        if let Ok(Some(status)) = child.try_wait()
            && !status.success()
        {
            let mut why = String::new();
            child.stderr.take().map(|mut s| s.read_to_string(&mut why));
            let hint = if why.contains("webkit2gtk") { " Install WebKitGTK first, such as `sudo apt install libwebkit2gtk-4.1-0`." } else { "" };
            return fail(format!("The app didn't open: {}{hint}", why.lines().next().unwrap_or("no reason given")));
        }
    }
    println!("The app is open, at {}.", project.name());
    let all = project.board().unwrap_or(json!({ "jobs": [] }));
    let waiting = factory_core::board::jobs(&all).iter().filter(|j| text(j, "stage") == "needs-human").count();
    if waiting > 0 {
        println!("Jobs that wait for you: {waiting}.");
    }
    Ok(())
}
