//! GitHub, through the user's own `gh`.

use crate::board::text;
use crate::rules::Outcome;
use crate::run::Output;
use crate::text::clean;
use crate::{Result, fail};
use serde_json::Value;
use std::path::Path;

pub fn run(dir: &Path, args: &[&str]) -> Result<Output> {
    crate::run::run("gh", args, dir, 60, None)
}

pub fn out(dir: &Path, args: &[&str]) -> Result<String> {
    let done = run(dir, args)?;
    if done.ok() { Ok(done.stdout) } else { fail(format!("`gh {}` failed: {}", args[..args.len().min(2)].join(" "), done.reason())) }
}

pub fn json(dir: &Path, args: &[&str]) -> Result<Value> {
    serde_json::from_str(&out(dir, args)?).map_err(|_| format!("`gh {}` gave an answer that isn't JSON.", args[0]))
}

/// All pages of a list.
pub fn list(dir: &Path, path: &str) -> Result<Vec<Value>> {
    let pages = json(dir, &["api", "--paginate", "--slurp", path])?;
    let pages = pages.as_array().ok_or("`gh api` gave no list.")?;
    pages.iter().map(|page| page.as_array().cloned().ok_or("`gh api` gave no list.".to_string())).collect::<Result<Vec<_>>>().map(|p| p.concat())
}

pub fn pr(dir: &Path, repo: &str, number: u64, fields: &str) -> Result<Value> {
    json(dir, &["pr", "view", &number.to_string(), "--repo", repo, "--json", fields])
}

/// A check of one commit. Its name comes from others.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// `workflow/name`, or the name alone.
    pub key: String,
    /// The same for people.
    pub name: String,
    pub outcome: Outcome,
    pub url: String,
    /// It ran in GitHub Actions.
    pub actions: bool,
}

const CHECKS: &str = "query($owner: String!, $name: String!, $oid: GitObjectID!, $after: String) {
  repository(owner: $owner, name: $name) { object(oid: $oid) { ... on Commit { statusCheckRollup { contexts(first: 100, after: $after) {
    pageInfo { hasNextPage endCursor }
    nodes {
      __typename
      ... on CheckRun { name status conclusion detailsUrl startedAt checkSuite { workflowRun { event workflow { name } } } }
      ... on StatusContext { context state targetUrl createdAt }
    }
  } } } } }
}";

/// The checks of one commit. An empty list means that GitHub says there are none. Every failure is an error.
pub fn checks(dir: &Path, repo: &str, commit: &str) -> Result<Vec<Check>> {
    let (owner, name) = repo.split_once('/').ok_or("That is no owner/repo.")?;
    let fields = [format!("query={CHECKS}"), format!("owner={owner}"), format!("name={name}"), format!("oid={commit}")];
    let mut nodes = Vec::new();
    let mut after = None;
    loop {
        let mut args = vec!["api", "graphql"];
        fields.iter().chain(&after).for_each(|f| args.extend(["-f", f.as_str()]));
        let answer = json(dir, &args)?;
        let object = &answer["data"]["repository"]["object"];
        let Some(rollup) = object.get("statusCheckRollup") else { return fail("GitHub didn't say which checks the commit has.") };
        if rollup.is_null() {
            return Ok(vec![]);
        }
        let page = &rollup["contexts"];
        nodes.extend(page["nodes"].as_array().ok_or("GitHub gave no list of checks.")?.iter().cloned());
        if page["pageInfo"]["hasNextPage"] != true {
            return Ok(read_checks(&nodes));
        }
        after = Some(format!("after={}", page["pageInfo"]["endCursor"].as_str().ok_or("GitHub gave no next page of the checks.")?));
    }
}

/// Keeps the newest of the same check, since a rerun can leave the old one in the list.
fn read_checks(nodes: &[Value]) -> Vec<Check> {
    let mut all: Vec<(String, Check)> = Vec::new();
    for node in nodes {
        let run = &node["checkSuite"]["workflowRun"];
        // Nightly, issue and comment workflows run on the newest commit too, and say nothing about it.
        if run.is_object() && !["push", "dynamic"].contains(&text(run, "event")) {
            continue;
        }
        let status = node["__typename"] == "StatusContext";
        let outcome = match if status { text(node, "state") } else { text(node, "conclusion") } {
            _ if !status && node["status"] != "COMPLETED" => Outcome::Pending,
            "SUCCESS" | "NEUTRAL" => Outcome::Passed,
            "FAILURE" | "TIMED_OUT" | "STARTUP_FAILURE" | "ERROR" => Outcome::Failed,
            "PENDING" | "EXPECTED" => Outcome::Pending,
            "SKIPPED" => Outcome::Absent,
            _ => Outcome::Unknown,
        };
        let (name, url, time) = if status { ("context", "targetUrl", "createdAt") } else { ("name", "detailsUrl", "startedAt") };
        // One that is only queued has no time yet.
        let time = if outcome == Outcome::Pending && node[time].is_null() { "~" } else { text(node, time) }.to_string();
        let (flow, name) = (clean(text(&run["workflow"], "name")), clean(text(node, name)));
        let named = |between: &str| if flow.is_empty() { name.clone() } else { format!("{flow}{between}{name}") };
        let check = Check { key: named("/"), name: named(" / "), outcome, url: text(node, url).into(), actions: run.is_object() };
        match all.iter_mut().find(|(_, c)| c.key == check.key) {
            Some(old) if old.0 <= time => *old = (time, check),
            Some(_) => {}
            None => all.push((time, check)),
        }
    }
    all.into_iter().map(|(_, check)| check).collect()
}

/// The number at the end of a PR's link.
pub fn number(url: &str) -> Option<u64> {
    let (_, number) = url.split_once("/pull/")?;
    number.parse().ok()
}

/// Reads `12`, `#12` or the link of a PR of this repo.
pub fn pr_number(text: &str, repo: &str) -> Result<u64> {
    let text = text.trim();
    let plain = text.strip_prefix('#').unwrap_or(text);
    if !plain.is_empty() && plain.len() < 10 && plain.bytes().all(|b| b.is_ascii_digit()) {
        return plain.parse().map_err(|_| "That is no PR number.".to_string());
    }
    let path = text.strip_prefix("https://github.com/").unwrap_or("");
    let mut parts = path.trim_end_matches('/').split('/');
    if let (Some(owner), Some(name), Some("pull"), Some(number), None) = (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
        && format!("{owner}/{name}").eq_ignore_ascii_case(repo)
        && let Ok(number) = number.parse()
    {
        return Ok(number);
    }
    fail(format!("It takes one PR of this repo: 12, #12, or https://github.com/{repo}/pull/12."))
}

/// If the author of a ticket or comment has a role in the repo.
pub fn on_the_team(item: &Value) -> bool {
    let role = item["author_association"].as_str().unwrap_or("");
    ["OWNER", "MEMBER", "COLLABORATOR"].contains(&role) && item["user"]["type"] != "Bot"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(name: &str, status: &str, conclusion: Value, started: Value, event: &str) -> Value {
        let run = if event.is_empty() { Value::Null } else { json!({ "event": event, "workflow": { "name": "CI" } }) };
        json!({ "__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion, "detailsUrl": "https://x.y/1", "startedAt": started,
            "checkSuite": { "workflowRun": run } })
    }

    #[test]
    fn reads_the_outcome_of_each_check() {
        let of = |nodes: &[Value]| read_checks(nodes).into_iter().map(|c| (c.key, c.outcome)).collect::<Vec<_>>();
        for (conclusion, outcome) in [
            ("SUCCESS", Outcome::Passed),
            ("NEUTRAL", Outcome::Passed),
            ("FAILURE", Outcome::Failed),
            ("TIMED_OUT", Outcome::Failed),
            ("STARTUP_FAILURE", Outcome::Failed),
            ("CANCELLED", Outcome::Unknown),
            ("STALE", Outcome::Unknown),
            ("ACTION_REQUIRED", Outcome::Unknown),
            ("SKIPPED", Outcome::Absent),
        ] {
            assert_eq!(of(&[node("test", "COMPLETED", json!(conclusion), json!("1"), "push")]), [("CI/test".into(), outcome)], "{conclusion}");
        }
        assert_eq!(of(&[node("test", "IN_PROGRESS", Value::Null, json!("1"), "dynamic")]), [("CI/test".into(), Outcome::Pending)]);
        assert_eq!(of(&[node("scan", "COMPLETED", json!("FAILURE"), json!("1"), "")]), [("scan".into(), Outcome::Failed)]);
        for event in ["schedule", "issues", "issue_comment", "workflow_dispatch"] {
            assert!(of(&[node("nightly", "COMPLETED", json!("FAILURE"), json!("1"), event)]).is_empty(), "{event}");
        }
        for (state, outcome) in
            [("SUCCESS", Outcome::Passed), ("ERROR", Outcome::Failed), ("FAILURE", Outcome::Failed), ("PENDING", Outcome::Pending), ("EXPECTED", Outcome::Pending)]
        {
            let status = json!({ "__typename": "StatusContext", "context": "ci/x", "state": state, "targetUrl": null, "createdAt": "1" });
            assert_eq!(of(&[status]), [("ci/x".into(), outcome)], "{state}");
        }
    }

    #[test]
    fn the_newest_of_the_same_check_counts() {
        let old = node("test", "COMPLETED", json!("FAILURE"), json!("2026-01-01T10:00:00Z"), "push");
        let new = node("test", "COMPLETED", json!("SUCCESS"), json!("2026-01-01T11:00:00Z"), "push");
        let queued = node("test", "QUEUED", Value::Null, Value::Null, "push");
        for (nodes, outcome) in [
            (vec![old.clone(), new.clone()], Outcome::Passed),
            (vec![new.clone(), old.clone()], Outcome::Passed),
            (vec![queued.clone(), old.clone()], Outcome::Pending),
            (vec![old, queued, new], Outcome::Pending),
        ] {
            let all = read_checks(&nodes);
            assert_eq!((all.len(), all[0].outcome), (1, outcome));
        }
    }

    #[test]
    fn reads_pr_numbers() {
        for text in ["12", "#12", " https://github.com/Acme/app/pull/12/ "] {
            assert_eq!(pr_number(text, "acme/app"), Ok(12), "{text}");
        }
        for text in ["", "12; rm", "https://github.com/other/app/pull/12", "https://github.com/acme/app/pull/12/files", "-1", "#"] {
            assert!(pr_number(text, "acme/app").is_err(), "{text}");
        }
    }
}
