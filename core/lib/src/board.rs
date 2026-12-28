//! `board.json`: the jobs, and the commands that change them. Fields that this version doesn't know are kept.

use crate::text::shown;
use crate::{Result, fail, rules, time};
use serde_json::{Map, Value, json};

pub const ACTIVE: [&str; 5] = ["intake", "planning", "building", "reviewing", "approving"];
pub const RESTING: [&str; 8] = ["queued", "ready", "needs-human", "merged", "reviewed", "watched", "paused", "stopped"];
/// The user took these jobs out of the loop, so nothing happens to them and no result counts.
pub const HALTED: [&str; 2] = ["paused", "stopped"];
pub const REVIEWERS: [&str; 3] = ["ui-ux", "security", "code"];

/// One change to one job. The pairs are applied last, in the same write.
pub struct Change<'a> {
    pub command: &'a str,
    pub id: &'a str,
    pub stage: &'a str,
    pub pairs: Vec<(String, String)>,
}

pub fn parse(text: &str) -> Result<Value> {
    let board: Value = serde_json::from_str(text).map_err(|_| "board.json is broken: it isn't valid JSON.".to_string())?;
    match board.get("jobs").and_then(Value::as_array) {
        Some(jobs) if jobs.iter().all(Value::is_object) => Ok(board),
        _ => fail("board.json is broken: it must be one JSON object with a list of jobs."),
    }
}

pub fn jobs(board: &Value) -> &[Value] {
    board["jobs"].as_array().map_or(&[], Vec::as_slice)
}

pub fn job<'a>(board: &'a Value, id: &str) -> Option<&'a Value> {
    jobs(board).iter().find(|j| j["id"] == id)
}

pub fn text<'a>(job: &'a Value, field: &str) -> &'a str {
    job[field].as_str().unwrap_or("")
}

/// The job that undoes another one. A stopped one doesn't count, so that the user can ask for a new one.
pub fn undone_by<'a>(board: &'a Value, id: &str) -> Option<&'a Value> {
    jobs(board).iter().find(|j| j["revert"] == id && j["stage"] != "stopped")
}

/// The jobs under way that fix or undo another one.
pub fn menders<'a>(board: &'a Value, id: &str) -> Vec<&'a Value> {
    jobs(board).iter().filter(|j| (j["fixes"] == id || j["revert"] == id) && !["merged", "stopped"].contains(&text(j, "stage"))).collect()
}

/// Names the jobs under way that fix or undo another one, for the user.
pub fn still_open(board: &Value, id: &str) -> Option<String> {
    let ids: Vec<&str> = menders(board, id).into_iter().map(|j| text(j, "id")).collect();
    (!ids.is_empty()).then(|| format!("Still open: {}.", ids.join(", ")))
}

/// A job, the job that it fixes or undoes, the one which that fixes or undoes, and so on.
pub fn fixed_by(board: &Value, id: &str) -> Vec<String> {
    let mut all = vec![id.to_string()];
    while let Some(next) = all.last().and_then(|id| job(board, id)).and_then(|j| j["fixes"].as_str().or(j["revert"].as_str())).filter(|n| !all.iter().any(|id| id == n)) {
        all.push(next.to_string());
    }
    all
}

/// If a merge broke the base branch, and the user hasn't chosen yet between a fix and a revert.
pub fn needs_choice(board: &Value, job: &Value) -> bool {
    commands(board, job).contains(&"fix")
}

/// The commands that a job takes, as far as the board knows. It can't tell if an approved job is being merged, so
/// everything else asks `Project::commands`.
pub(crate) fn commands(board: &Value, job: &Value) -> Vec<&'static str> {
    rules::commands(&asked(board, job))
}

/// What the board knows of a job that decides which commands it takes.
pub(crate) fn asked<'a>(board: &Value, job: &'a Value) -> rules::Asked<'a> {
    rules::Asked {
        stage: text(job, "stage"),
        reason: text(job, "reason"),
        external: job["external"] == true,
        watched: !job["watch"].is_null(),
        auto: job["auto"] == true,
        broken: job["broken"] == true,
        undone: undone_by(board, text(job, "id")).is_some(),
        mending: !menders(board, text(job, "id")).is_empty(),
        revert: job["revert"].is_string(),
        merging: false,
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn field(name: &str, value: &str) -> Result<Value> {
    let or_null = |value: &str| if value == "null" { Value::Null } else { json!(value) };
    match name {
        "title" if value.is_empty() => fail("The title is empty."),
        "title" => Ok(json!(value)),
        "stage" if ACTIVE.contains(&value) || RESTING.contains(&value) || value == "watching" => Ok(json!(value)),
        "stage" => fail(format!("Unknown stage: {}.", shown(value))),
        "branch" | "builder" | "backlog" | "waitsFor" | "note" | "pr" if value.is_empty() => fail(format!("The {name} is empty. Use null to clear it.")),
        "branch" | "builder" | "backlog" | "waitsFor" | "note" | "pr" => Ok(or_null(value)),
        "reason" if ["null", "input", "review", "pr", "problem"].contains(&value) => Ok(or_null(value)),
        "reason" => fail(format!("Unknown reason: {}.", shown(value))),
        "revert" | "fixes" if value == "null" || valid_id(value) => Ok(or_null(value)),
        "revert" | "fixes" => fail(format!("The field {name} must be null or the id of a job.")),
        "auto" | "external" | "broken" => match value {
            "true" => Ok(json!(true)),
            "false" => Ok(json!(false)),
            _ => fail(format!("The field {name} must be true or false.")),
        },
        "ticket" if value == "null" => Ok(Value::Null),
        "ticket" => {
            let ticket: Value = serde_json::from_str(value).unwrap_or(Value::Null);
            let part = |key: &str| ticket[key].as_str().filter(|t| !t.is_empty()).map(str::to_string);
            match (part("id"), part("url"), ticket.as_object().map(Map::len)) {
                (Some(id), Some(url), Some(2)) => Ok(json!({ "id": id, "url": url })),
                _ => fail("The ticket must be null or a JSON object with only an id and a url."),
            }
        }
        "watch" if value == "null" || time::parse(value).is_some() => Ok(or_null(value)),
        "watch" => fail("The field watch must be null or a time such as 2026-01-01T12:00:00Z."),
        "rounds" if value == "[]" => Ok(json!([])),
        "rounds" => fail("The field rounds can only be set to []. Use round or verdict for the rest."),
        "slot" => fail("Use take or free to change the slot."),
        "id" | "updated" => fail(format!("The field {name} cannot be set.")),
        _ => fail(format!("Unknown field: {}.", shown(name))),
    }
}

fn rounds(job: &mut Value) -> Result<&mut Vec<Value>> {
    if job["rounds"].is_null() {
        job["rounds"] = json!([]);
    }
    match job["rounds"].as_array_mut() {
        Some(rounds) if rounds.iter().all(Value::is_object) => Ok(rounds),
        _ => fail("The rounds of this job are broken."),
    }
}

/// Makes one change, and returns the job's slot for `start` and `take`. After an error, throw the board away.
pub fn apply(board: &mut Value, change: &Change) -> Result<Option<i64>> {
    let Change { command, id, stage, pairs } = change;
    let (command, id, stage) = (*command, *id, *stage);
    if !["add", "reopen", "start", "stop", "set", "round", "verdict", "take", "free"].contains(&command) {
        return fail("Unknown command. Use add, reopen, start, stop, set, round, verdict, take or free.");
    }
    for (i, (name, _)) in pairs.iter().enumerate() {
        if pairs[..i].iter().any(|(other, _)| other == name) {
            return fail(format!("The field {} is given twice.", shown(name)));
        }
    }
    let given = |name: &str| pairs.iter().any(|(n, _)| n == name);
    if ["add", "reopen"].contains(&command) && !given("title") {
        return fail(format!("The command {command} needs a title."));
    }
    let stages: &[&str] = match command {
        "start" => &ACTIVE,
        "stop" => &RESTING,
        _ => &[],
    };
    if !stages.is_empty() && !stages.contains(&stage) {
        return fail(format!("The command {command} needs one of these stages: {}.", stages.join(", ")));
    }
    if !stages.is_empty() && given("stage") {
        return fail(format!("Give the stage of {command} only once, without stage=."));
    }
    let now = time::now_text();
    let jobs = board["jobs"].as_array_mut().ok_or("board.json is broken: it has no list of jobs.")?;
    let set_fields = |job: &mut Value| -> Result<()> {
        for (name, value) in pairs {
            job[name.as_str()] = field(name, value)?;
        }
        Ok(())
    };

    if command == "add" {
        if !valid_id(id) {
            return fail("The id must be kebab-case: a-z, 0-9 and single hyphens.");
        }
        if jobs.iter().any(|j| j["id"] == id) {
            return fail(format!("The job {id} is already on the board."));
        }
        let mut job = json!({
            "id": id, "title": null, "stage": "queued", "branch": format!("factory/{id}"), "slot": null,
            "builder": null, "backlog": null, "auto": false, "external": false, "ticket": null, "waitsFor": null,
            "rounds": [], "reason": null, "note": null, "pr": null, "watch": null, "broken": false, "revert": null, "fixes": null, "updated": now
        });
        set_fields(&mut job)?;
        jobs.push(job);
        return Ok(None);
    }

    let found: Vec<usize> = (0..jobs.len()).filter(|i| jobs[*i]["id"] == id).collect();
    let mut at = match found[..] {
        [at] => at,
        [] => return fail(format!("No job has the id {}.", shown(id))),
        _ => return fail(format!("More than one job has the id {}.", shown(id))),
    };
    let free: Vec<i64> = (1..=3).filter(|n| !jobs.iter().any(|j| j["slot"] == *n)).collect();
    if command == "reopen" {
        let job = jobs.remove(at);
        jobs.push(job);
        at = jobs.len() - 1;
    }
    let job = &mut jobs[at];
    let clear = |job: &mut Value, fields: &[&str]| fields.iter().for_each(|f| job[*f] = Value::Null);
    let give_slot = |job: &mut Value| -> Result<()> {
        if !matches!(job["slot"].as_i64(), Some(1..=3)) {
            job["slot"] = json!(free.first().ok_or("All three slots are taken.")?);
        }
        Ok(())
    };
    let new_round = || json!({ "ui-ux": "running", "security": "running", "code": "running" });
    match command {
        "set" => set_fields(job)?,
        "reopen" => {
            if job["external"] != true || !["reviewed", "watched"].contains(&text(job, "stage")) {
                return fail("Only an external job in reviewed or watched can be reopened.");
            }
            job["stage"] = json!("queued");
            clear(job, &["reason", "note", "waitsFor", "watch"]);
            set_fields(job)?;
        }
        "start" => {
            give_slot(job)?;
            job["stage"] = json!(stage);
            clear(job, &["reason", "note", "waitsFor"]);
            set_fields(job)?;
            if stage == "reviewing" {
                rounds(job)?.push(new_round());
            }
        }
        "stop" => {
            job["stage"] = json!(stage);
            clear(job, &["slot", "reason", "note", "waitsFor", "watch"]);
            set_fields(job)?;
            if stage == "needs-human" && job["reason"].is_null() {
                return fail("The stage needs-human needs a reason.");
            }
            // A paused job goes on with its round, so that one stays as it is.
            if ["reviewed", "stopped"].contains(&stage) {
                tidy_round(rounds(job)?);
            }
        }
        "round" => rounds(job)?.push(new_round()),
        "verdict" => {
            let round = rounds(job)?.last_mut().ok_or("This job has no round yet. Use round first.")?;
            for (reviewer, verdict) in pairs {
                if !REVIEWERS.contains(&reviewer.as_str()) {
                    return fail(format!("Unknown reviewer: {}.", shown(reviewer)));
                }
                round[reviewer.as_str()] = match verdict.as_str() {
                    "null" => Value::Null,
                    "running" | "pass" | "changes" => json!(verdict),
                    _ => return fail(format!("Unknown verdict: {}.", shown(verdict))),
                };
            }
        }
        "take" => {
            give_slot(job)?;
            set_fields(job)?;
        }
        _ => {
            clear(job, &["slot"]);
            set_fields(job)?;
        }
    }
    job["updated"] = json!(now);
    Ok(job["slot"].as_i64().filter(|_| ["start", "take"].contains(&command)))
}

/// A review that ends early leaves chips that say `running`, or a round without any verdict.
fn tidy_round(rounds: &mut Vec<Value>) {
    let Some(last) = rounds.last_mut().and_then(Value::as_object_mut) else { return };
    if !last.values().any(|v| v == "running") {
        return;
    }
    if last.values().any(|v| v == "pass" || v == "changes") {
        last.values_mut().filter(|v| **v == "running").for_each(|v| *v = Value::Null);
    } else {
        rounds.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(board: &mut Value, command: &str, id: &str, stage: &str, pairs: &[(&str, &str)]) -> Result<Option<i64>> {
        let pairs = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        let mut copy = board.clone();
        let out = apply(&mut copy, &Change { command, id, stage, pairs })?;
        *board = copy;
        Ok(out)
    }

    fn with(ids: &[&str]) -> Value {
        let mut board = json!({ "jobs": [], "later": 1 });
        for id in ids {
            change(&mut board, "add", id, "", &[("title", "T")]).unwrap();
        }
        board
    }

    #[test]
    fn gives_out_three_slots() {
        let mut b = with(&["a", "b", "c", "d"]);
        for (id, slot) in [("a", 1), ("b", 2), ("c", 3)] {
            assert_eq!(change(&mut b, "start", id, "intake", &[]).unwrap(), Some(slot));
        }
        assert!(change(&mut b, "start", "d", "intake", &[]).is_err());
        change(&mut b, "stop", "b", "ready", &[]).unwrap();
        assert_eq!(change(&mut b, "take", "d", "", &[]).unwrap(), Some(2));
        assert_eq!(change(&mut b, "start", "a", "planning", &[]).unwrap(), Some(1));
    }

    #[test]
    fn keeps_what_it_does_not_know() {
        let mut b = with(&["a"]);
        b["jobs"][0]["colour"] = json!("red");
        change(&mut b, "set", "a", "", &[("note", "x")]).unwrap();
        assert_eq!((&b["later"], &b["jobs"][0]["colour"]), (&json!(1), &json!("red")));
    }

    #[test]
    fn refuses_bad_values() {
        let mut b = with(&["a"]);
        for (command, id, stage, pairs) in [
            ("add", "a", "", &[("title", "T")][..]),
            ("add", "A b", "", &[("title", "T")]),
            ("add", "b", "", &[]),
            ("start", "a", "merged", &[]),
            ("stop", "a", "building", &[]),
            ("stop", "a", "needs-human", &[]),
            ("set", "a", "", &[("slot", "1")]),
            ("set", "a", "", &[("id", "b")]),
            ("set", "a", "", &[("nope", "1")]),
            ("set", "a", "", &[("note", "1"), ("note", "2")]),
            ("set", "a", "", &[("watch", "soon")]),
            ("set", "a", "", &[("broken", "null")]),
            ("set", "a", "", &[("revert", "Not an id")]),
            ("set", "a", "", &[("fixes", "Not an id")]),
            ("set", "a", "", &[("ticket", "{\"id\":\"1\"}")]),
            ("set", "x", "", &[("note", "1")]),
            ("verdict", "a", "", &[("code", "pass")]),
            ("reopen", "a", "", &[("title", "T")]),
        ] {
            let before = b.clone();
            assert!(change(&mut b, command, id, stage, pairs).is_err(), "{command} {stage} {pairs:?}");
            assert_eq!(b, before);
        }
    }

    #[test]
    fn a_broken_job_is_undone_once() {
        let mut b = with(&["a"]);
        change(&mut b, "stop", "a", "merged", &[]).unwrap();
        let of = |b: &Value, id: &str| commands(b, job(b, id).unwrap());
        assert!(of(&b, "a").is_empty());
        change(&mut b, "set", "a", "", &[("broken", "true")]).unwrap();
        assert_eq!(of(&b, "a"), ["fix", "revert"]);
        change(&mut b, "add", "f", "", &[("title", "F"), ("fixes", "a")]).unwrap();
        assert_eq!(of(&b, "a"), ["revert"]);
        assert!(!needs_choice(&b, job(&b, "a").unwrap()));
        change(&mut b, "add", "g", "", &[("title", "G"), ("fixes", "f")]).unwrap();
        assert_eq!(fixed_by(&b, "g"), ["g", "f", "a"]);
        change(&mut b, "set", "a", "", &[("fixes", "g")]).unwrap();
        assert_eq!(fixed_by(&b, "g"), ["g", "f", "a"], "a circle ends");
        change(&mut b, "set", "a", "", &[("fixes", "null")]).unwrap();
        change(&mut b, "set", "f", "", &[("fixes", "null"), ("revert", "a")]).unwrap();
        assert_eq!(fixed_by(&b, "g"), ["g", "f", "a"], "the fix of a revert");
        change(&mut b, "set", "f", "", &[("fixes", "a"), ("revert", "null")]).unwrap();
        change(&mut b, "stop", "g", "stopped", &[]).unwrap();
        change(&mut b, "stop", "f", "merged", &[]).unwrap();
        assert!(needs_choice(&b, job(&b, "a").unwrap()));
        assert_eq!(of(&b, "a"), ["fix", "revert"], "the fix didn't help");
        change(&mut b, "add", "r", "", &[("title", "R"), ("stage", "needs-human"), ("reason", "pr"), ("revert", "a")]).unwrap();
        assert!(of(&b, "a").is_empty());
        assert_eq!(of(&b, "r"), ["approve", "pause", "stop"]);
        change(&mut b, "stop", "r", "paused", &[]).unwrap();
        assert!(of(&b, "a").is_empty());
        change(&mut b, "stop", "r", "stopped", &[]).unwrap();
        assert_eq!(of(&b, "a"), ["fix", "revert"]);
        // A job of an older version has neither field.
        let old = parse(r#"{ "jobs": [{ "id": "a", "stage": "merged" }, { "id": "b", "stage": "needs-human", "reason": "pr" }] }"#).unwrap();
        assert!(of(&old, "a").is_empty());
        assert_eq!(of(&old, "b"), ["approve", "rework", "watch", "pause", "stop"]);
    }

    #[test]
    fn tidies_a_review_that_was_cut_off() {
        let mut b = with(&["a"]);
        change(&mut b, "start", "a", "reviewing", &[]).unwrap();
        change(&mut b, "verdict", "a", "", &[("code", "pass")]).unwrap();
        change(&mut b, "stop", "a", "reviewed", &[]).unwrap();
        assert_eq!(b["jobs"][0]["rounds"], json!([{ "ui-ux": null, "security": null, "code": "pass" }]));
        change(&mut b, "round", "a", "", &[]).unwrap();
        change(&mut b, "stop", "a", "reviewed", &[]).unwrap();
        assert_eq!(b["jobs"][0]["rounds"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_stopped_round_is_tidied_and_a_paused_one_is_kept() {
        let mut b = with(&["a"]);
        change(&mut b, "start", "a", "reviewing", &[]).unwrap();
        change(&mut b, "verdict", "a", "", &[("code", "pass")]).unwrap();
        change(&mut b, "stop", "a", "paused", &[("note", "x")]).unwrap();
        assert_eq!(b["jobs"][0]["rounds"], json!([{ "ui-ux": "running", "security": "running", "code": "pass" }]));
        assert_eq!((&b["jobs"][0]["slot"], &b["jobs"][0]["note"]), (&Value::Null, &json!("x")));
        change(&mut b, "stop", "a", "stopped", &[]).unwrap();
        assert_eq!(b["jobs"][0]["rounds"], json!([{ "ui-ux": null, "security": null, "code": "pass" }]));
    }
}
