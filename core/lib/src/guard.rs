//! The plugin's hooks. They run for every command in all of the user's projects, so they must be fast, and silent
//! about everything that isn't the factory's. This catches accidents. It isn't a wall.

use crate::board::{self, text};
use crate::github;
use crate::project::{self, Project};
use serde_json::{Value, json};
use std::path::Path;

const OURS: [&str; 10] =
    ["board.json", "run.json", "agents.json", "watch.json", "base.json", "person.json", "requests.json", "session.json", "log.jsonl", "projects.json"];

/// Handles one event. The answer is what the hook prints, if anything.
pub fn hook(input: &str) -> Option<String> {
    let event: Value = serde_json::from_str(input).ok()?;
    let project = Project::find(Path::new(event["cwd"].as_str()?)).ok()?;
    if !project.path("board.json").exists() {
        return None;
    }
    match event["hook_event_name"].as_str()? {
        "UserPromptExpansion" => {
            typed(&project, &event);
            None
        }
        "PreToolUse" => {
            let input = &event["tool_input"];
            let why = match event["tool_name"].as_str()? {
                "Bash" => shell(&project, input["command"].as_str()?),
                _ => file(input["file_path"].as_str().or(input["notebook_path"].as_str())?),
            }?;
            Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": why } }).to_string())
        }
        _ => None,
    }
}

/// Notes that a person typed a command that needs one. A model that starts a skill doesn't cause this event.
fn typed(project: &Project, event: &Value) {
    if event["expansion_type"] != "slash_command" || event["agent_id"].is_string() {
        return;
    }
    let args = event["command_args"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let command = match event["command_name"].as_str() {
        Some("factory:approve") => "approve",
        Some("factory:revert") => "revert",
        // What follows the job is for the builder.
        Some("factory:fix") => {
            let _ = project::person_did(project, "fix", args.split_whitespace().next().unwrap_or(""));
            return;
        }
        Some("factory:watch") if !args.is_empty() => "watch",
        Some("factory:review") => "review",
        Some("factory:talk") => "talk",
        _ => return,
    };
    let _ = project::person_did(project, command, &args);
}

fn is_ours(path: &str) -> bool {
    let path = path.trim_matches(['"', '\'', ')', ';']);
    let name = path.rsplit('/').next().unwrap_or(path);
    OURS.contains(&name) && (path.contains(".factory/") || path.contains(".software-factory/"))
}

fn file(path: &str) -> Option<String> {
    is_ours(path).then(|| "Only the `factory` command changes this file. Use `factory board` for a change to the board.".to_string())
}

fn shell(project: &Project, command: &str) -> Option<String> {
    for part in command.split(['\n', ';', '|', '&']) {
        let words: Vec<&str> = part.split_whitespace().collect();
        let first = words.iter().position(|w| !w.contains('=')).unwrap_or(0);
        let program = words.get(first).map_or("", |w| w.rsplit('/').next().unwrap_or(w));
        for (i, word) in words.iter().enumerate() {
            let target = word.trim_start_matches(['0', '1', '2', '&']).trim_start_matches('>');
            let redirect = word.contains('>') && target != *word || i > 0 && words[i - 1].ends_with('>');
            let changes = match program {
                "mv" | "rm" | "tee" | "truncate" | "ln" => i > first,
                "cp" => i > first && i == words.len() - 1,
                "sed" | "perl" => words.iter().any(|w| w.starts_with("-i")),
                _ => false,
            };
            if (redirect || changes) && is_ours(target) {
                return file(target);
            }
        }
        if program == "git" && words.contains(&"push") {
            let force = words.iter().any(|w| ["-f", "--force", "--mirror"].contains(w) || w.starts_with("--force-") || w.starts_with('+'));
            let names = words.iter().any(|w| w.contains("factory/"));
            let current = || crate::git::line(&project.root, &["branch", "--show-current"]).is_ok_and(|b| b.starts_with("factory/"));
            if force && (names || part.contains(".claude/worktrees") || current()) {
                return Some("The factory never force-pushes its branches.".into());
            }
        }
        if program == "gh" && words.windows(2).any(|w| w == ["pr", "merge"]) {
            return merge(project, &words);
        }
    }
    None
}

fn merge(project: &Project, words: &[&str]) -> Option<String> {
    let at = words.iter().position(|w| *w == "merge")?;
    let target = words[at + 1..].iter().map(|w| w.trim_matches(['"', '\''])).find_map(|w| w.trim_start_matches('#').parse().ok().or(github::number(w)));
    let all = project.board().ok()?;
    let waits = |j: &&Value| !["merged"].contains(&text(j, "stage")) && !j["pr"].is_null();
    let job = match target {
        Some(number) => board::jobs(&all).iter().filter(waits).find(|j| github::number(text(j, "pr")) == Some(number))?,
        // Without a number, `gh` takes the PR of the current branch.
        None => board::jobs(&all).iter().filter(waits).find(|j| words.iter().any(|w| *w == text(j, "branch")))?,
    };
    let id = text(job, "id");
    if job["external"] == true {
        return Some("This PR is on the factory's board, and the factory never merges a PR that it didn't open. The user can merge it themselves.".into());
    }
    if job["stage"] == "stopped" {
        return Some(format!("The user stopped the factory's job {id}, so the factory doesn't merge this PR any more. The user can merge it on GitHub themselves."));
    }
    let can = project.commands(&all, job).contains(&"approve");
    let how = if job["stage"] == "paused" {
        format!("The user paused that job. They can go on with /factory:resume {id}, or click Resume in the app.")
    } else if can {
        format!("The user can type /factory:approve {id}, or click Approve in the app.")
    } else {
        "It isn't ready yet.".into()
    };
    Some(format!("This PR belongs to the factory's job {id}, and only `factory` merges it, after it checked every rule. {how}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> Project {
        let root = std::env::temp_dir().join(format!("factory-guard-{}-{name}", std::process::id()));
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let p = Project { root };
        project::write_json(
            &p.path("board.json"),
            &json!({ "jobs": [
            { "id": "a", "stage": "needs-human", "reason": "pr", "branch": "factory/a", "pr": "https://github.com/x/y/pull/12" },
            { "id": "pr-13", "stage": "watched", "external": true, "pr": "https://github.com/x/y/pull/13" },
            { "id": "c", "stage": "merged", "pr": "https://github.com/x/y/pull/14" },
            { "id": "d", "stage": "paused", "branch": "factory/d", "pr": "https://github.com/x/y/pull/15" },
            { "id": "e", "stage": "stopped", "branch": "factory/e", "pr": "https://github.com/x/y/pull/16" }
        ] }),
        )
        .unwrap();
        p
    }

    #[test]
    fn denies_only_what_is_ours() {
        let p = project("deny");
        for bad in [
            "jq . x > .factory/board.json",
            "jq . x >.factory/board.json",
            "mv x .factory/board.json",
            "cd a && rm /r/.factory/person.json",
            "echo '[]' | tee .factory/requests.json",
            "sed -i '' s/a/b/ .factory/jobs/a/run.json",
            "cp x .factory/board.json",
            "echo {} > .factory/jobs/a/agents.json",
            "echo {} > .factory/jobs/a/base.json",
            "git push --force origin factory/a",
            "git push origin +HEAD:refs/heads/factory/a",
            "git push --force-with-lease origin factory/a",
            "gh pr merge 12 --squash",
            "gh pr merge https://github.com/x/y/pull/12",
            "gh pr merge 13",
            "gh pr merge factory/a",
        ] {
            assert!(shell(&p, bad).is_some(), "{bad}");
        }
        for good in [
            "jq . .factory/board.json",
            "cat .factory/board.json > /tmp/x",
            "cp .factory/board.json /tmp/x",
            "git push origin factory/a",
            "git push --force origin mine",
            "gh pr merge 99",
            "gh pr merge 14",
            "gh pr view 12",
            "echo board.json > x",
            "rm board.json",
            "",
        ] {
            assert_eq!(shell(&p, good), None, "{good}");
        }
        let paused = shell(&p, "gh pr merge 15").unwrap();
        assert!(paused.contains("/factory:resume d") && !paused.contains("approve"), "{paused}");
        let stopped = shell(&p, "gh pr merge 16").unwrap();
        assert!(stopped.contains("stopped the factory's job e") && stopped.contains("merge it on GitHub themselves"), "{stopped}");
        assert!(!stopped.contains("/factory:"), "{stopped}");
        assert!(file("/r/.factory/board.json").is_some());
        assert!(file("/r/.factory/jobs/a/base.json").is_some());
        assert!(file("/r/.factory/inbox/a.md").is_none());
        assert!(file("/r/src/board.json").is_none());
        std::fs::remove_dir_all(p.root).unwrap();
    }

    #[test]
    fn only_a_typed_command_is_proof() {
        let p = project("typed");
        let event = |more: Value| {
            let mut e = json!({ "cwd": p.root, "hook_event_name": "UserPromptExpansion", "expansion_type": "slash_command", "command_name": "factory:approve", "command_args": "a" });
            more.as_object().unwrap().iter().for_each(|(k, v)| e[k] = v.clone());
            hook(&e.to_string())
        };
        event(json!({ "command_name": "other:approve" }));
        event(json!({ "hook_event_name": "UserPromptSubmit" }));
        event(json!({ "agent_id": "x" }));
        assert!(!project::take_proof(&p, "approve", "a").unwrap());
        event(json!({}));
        assert!(!project::take_proof(&p, "approve", "b").unwrap());
        assert!(project::take_proof(&p, "approve", "a").unwrap());
        assert!(!project::take_proof(&p, "approve", "a").unwrap(), "it counts only once");
        // An approval is no proof for a revert, and the other way round.
        event(json!({ "command_name": "factory:revert", "agent_id": "x" }));
        event(json!({ "command_name": "other:revert" }));
        event(json!({}));
        assert!(!project::take_proof(&p, "revert", "a").unwrap());
        assert!(project::take_proof(&p, "approve", "a").unwrap());
        event(json!({ "command_name": "factory:revert", "command_args": " a " }));
        assert!(!project::take_proof(&p, "approve", "a").unwrap());
        assert!(project::take_proof(&p, "revert", "a").unwrap());
        assert!(!project::take_proof(&p, "revert", "a").unwrap(), "it counts only once");
        event(json!({ "command_name": "factory:fix", "command_args": "a Keep the\nold name.", "agent_id": "x" }));
        assert!(!project::take_proof(&p, "fix", "a").unwrap());
        event(json!({ "command_name": "factory:fix", "command_args": "a Keep the\nold name." }));
        assert!(!project::take_proof(&p, "revert", "a").unwrap());
        assert!(project::take_proof(&p, "fix", "a").unwrap());

        event(json!({ "command_name": "factory:talk", "agent_id": "x" }));
        event(json!({ "command_name": "factory:talk", "expansion_type": "other" }));
        event(json!({ "command_name": "other:talk" }));
        assert!(!project::take_proof(&p, "talk", "a").unwrap());
        event(json!({ "command_name": "factory:talk", "command_args": " a   end " }));
        assert!(!project::take_proof(&p, "talk", "a").unwrap(), "the end of a talk doesn't start one");
        assert!(project::take_proof(&p, "talk", "a end").unwrap());
        event(json!({ "command_name": "factory:talk" }));
        assert!(!project::take_proof(&p, "talk", "a end").unwrap());
        assert!(project::take_proof(&p, "talk", "a").unwrap());
        std::fs::remove_dir_all(p.root).unwrap();
    }
}
