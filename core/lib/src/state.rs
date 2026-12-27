//! What `factory state` prints: settings, unfinished jobs, backlog, active watches, the base branch and
//! new tickets. It changes nothing.

use crate::board::{self, text};
use crate::config::{AGENTS, Config};
use crate::project::{self, Project};
use crate::text::clean;
use crate::{git, github, tickets, time};
use serde_json::{Value, json};

pub fn print(p: &Project) -> String {
    let mut out = format!("ROOT: {}\n\n## Settings\n\n", p.root.display());
    let config = match std::fs::read_to_string(p.config_path()) {
        Ok(text) => Some(Config::parse(&text)),
        Err(e) => {
            let missing = e.kind() == std::io::ErrorKind::NotFound;
            out += if missing { "Missing, run /factory:init\n" } else { "Could not read .claude/factory.md.\n" };
            None
        }
    };
    if let Some(config) = &config {
        out += &settings(config);
    }

    out += "\n## Unfinished jobs\n\n";
    let there = p.path("board.json").exists();
    let all = if there { p.board() } else { Ok(json!({ "jobs": [] })) };
    match &all {
        _ if !there => out += "Missing: there is no .factory/board.json.\n",
        Err(why) => out += &format!("Could not read .factory/board.json: {why}\n"),
        Ok(all) => {
            let lines: Vec<String> =
                board::jobs(all).iter().filter(|j| !["merged", "reviewed", "watched", "stopped"].contains(&text(j, "stage"))).map(job_line).collect();
            out += &list(&lines);
        }
    }

    out += "\n## Backlog\n\n";
    if p.path("backlog.md").exists() {
        let lines: Vec<String> = tickets::unchecked(&p.backlog()).iter().map(|l| clean(l)).collect();
        if !lines.is_empty() {
            out += &format!("Unchecked lines: {}\n", lines.len());
        }
        out += &list(&lines);
    } else {
        out += "Missing: there is no .factory/backlog.md.\n";
    }

    out += "\n## Active watches\n\n";
    let mut watches = Vec::new();
    for job in all.iter().flat_map(board::jobs) {
        let id = text(job, "id");
        let w = project::read_json(&p.job(id).join("watch.json"), json!({})).unwrap_or(json!({}));
        if w["status"] == "watching" {
            let late = time::parse(text(&w, "until")).is_some_and(|t| time::now() > t + 1800);
            watches.push(format!(
                "- {}: PR {}, until {} (UTC){}",
                clean(id),
                clean(text(&w, "pr")),
                text(&w, "until"),
                if late { ", but it paused, as its session was closed" } else { "" }
            ));
        }
    }
    out += &list(&watches);

    out += "\n## The base branch after merges\n\n";
    let mut merges = Vec::new();
    for job in all.iter().flat_map(board::jobs).filter(|j| j["stage"] == "merged") {
        let id = text(job, "id");
        let b = project::read_json(&p.job(id).join("base.json"), json!({})).unwrap_or(json!({}));
        if job["broken"] == true {
            let can: Vec<String> = all.iter().flat_map(|b| board::commands(b, job)).map(|c| format!("/factory:{c} {}", clean(id))).collect();
            let mut parts = vec![format!("- {}: broke it. {}", clean(id), clean(text(job, "note")))];
            parts.extend(all.iter().find_map(|b| board::still_open(b, id)));
            if !can.is_empty() {
                parts.push(format!("The user can choose: {}", can.join(" or ")));
            }
            merges.push(parts.join(" "));
        } else if b["status"] == "following" {
            merges.push(format!("- {}: its merge is followed until {} (UTC)", clean(id), text(&b, "until")));
        }
    }
    out += &list(&merges);

    out += "\n## The app\n\n";
    let requests = project::requests(p).unwrap_or_default();
    out += &format!("{}. Requests that wait: {}\n", if listening(p) { "Connected to a session" } else { "No session is connected" }, requests.len());

    out += "\n## New tickets\n\n";
    match (&config, &all) {
        (Some(config), Ok(all)) => out += &new_tickets(p, config, all),
        _ => out += "Not checked: the settings or the board couldn't be read.\n",
    }
    out
}

fn list(lines: &[String]) -> String {
    if lines.is_empty() { "None.\n".into() } else { lines.join("\n") + "\n" }
}

fn settings(config: &Config) -> String {
    let mut out = String::new();
    for section in ["Settings", "Models", "Effort", "Tickets"] {
        if section != "Settings" {
            out += &format!("\n{section}:\n");
        }
        for s in config.settings.iter().filter(|s| s.section == section) {
            out += &format!("{}\n", format!("- {}: {}", s.key, s.value).trim_end());
        }
        for s in config.settings.iter().filter(|s| s.section == section) {
            if let Some(ignored) = &s.ignored {
                out += &format!("- Ignored, not a valid value: `{}: {ignored}`\n", s.key);
            }
        }
        for (_, key, value) in config.no_agents.iter().filter(|(s, _, _)| *s == section) {
            out += &format!("- Ignored, not an agent: `{key}: {value}`. The agents are {}.\n", AGENTS.join(", "));
        }
    }
    out
}

fn job_line(job: &Value) -> String {
    let quoted = |v: &Value| if v.is_string() { json!(clean(v.as_str().unwrap_or(""))).to_string() } else { clean(&v.to_string()) };
    let mut line = format!("- {}: {}, title {}", clean(text(job, "id")), clean(text(job, "stage")), quoted(&job["title"]));
    if let Some(ticket) = job["ticket"]["id"].as_str() {
        line += &format!(", ticket {}", quoted(&json!(ticket)));
    }
    for key in ["reason", "note", "pr", "waitsFor", "slot", "auto", "external"] {
        if !job[key].is_null() && job[key] != false && job[key] != "" {
            line += &format!(", {key} {}", quoted(&job[key]));
        }
    }
    line
}

fn new_tickets(p: &Project, config: &Config, all: &Value) -> String {
    match config.get("source") {
        "none" => return "Not checked: no ticket tool is set.\n".into(),
        "github" => {}
        other => return format!("Not checked here: the tickets are in {other}.\n"),
    }
    let label = config.get("label");
    let found = (|| {
        let repo = if config.get("project").is_empty() { git::origin(&p.root)? } else { config.get("project").to_string() };
        if !git::valid_repo(&repo) {
            return Err("`project` isn't a plain owner/repo.".to_string());
        }
        Ok((github::json(&p.root, &tickets::list_args(config, &repo))?, repo))
    })();
    let (list, repo) = match found {
        Ok((Value::Array(list), repo)) => (list, repo),
        Ok(_) => return "Could not check GitHub: the answer isn't a list. There may be new tickets.\n".into(),
        Err(why) => return format!("Could not check GitHub: {why} There may be new tickets.\n"),
    };
    let mut known: Vec<String> = board::jobs(all).iter().filter_map(|j| j["ticket"]["id"].as_str()).map(str::to_lowercase).collect();
    known.extend(p.backlog().lines().filter_map(tickets::of_line).map(|(id, _, _)| id.to_lowercase()));
    let new: Vec<String> = list
        .iter()
        .map(|t| (format!("{repo}#{}", t["number"]), t))
        .filter(|(id, _)| !known.contains(&id.to_lowercase()))
        .map(|(id, t)| format!("- [{id}]({}) {}", clean(text(t, "url")), clean(text(t, "title"))))
        .collect();
    let cut = if list.len() >= 100 { " Only the 100 oldest were looked at, so there may be more." } else { "" };
    let mine = if config.only_mine() { ", and only for tickets that are assigned to you" } else { "" };
    if new.is_empty() { format!("None. Looked in {repo} for the label `{label}`{mine}.{cut}\n") } else { format!("{}\n{cut}", new.join("\n")) }
}

/// How many seconds a session that was woken for a request counts as connected, until it listens again.
const WAKING: i64 = 10 * 60;

/// If a session is connected to the app. `factory wait` writes the time every 2 seconds, and ends to wake the session
/// for a request. A woken session is still connected, but a busy one only reacts after its current command, which can
/// take minutes.
pub fn listening(p: &Project) -> bool {
    let beat = project::read_json(&p.path("listener.json"), json!({})).unwrap_or(json!({}));
    connected(&beat, time::now())
}

fn connected(beat: &Value, now: i64) -> bool {
    let age = |key: &str| now - beat[key].as_i64().unwrap_or(0);
    age("at") < 10 || age("woke") < WAKING
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_woken_session_stays_connected_for_a_while() {
        let now = 1_800_000_000;
        assert!(!connected(&json!({}), now));
        assert!(connected(&json!({ "at": now - 9, "pid": 1 }), now));
        assert!(!connected(&json!({ "at": now - 10, "pid": 1 }), now));
        assert!(connected(&json!({ "woke": now - 9 * 60 }), now));
        assert!(!connected(&json!({ "woke": now - 10 * 60 }), now));
    }
}
