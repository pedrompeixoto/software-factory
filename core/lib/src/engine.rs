//! The loop. `next` works out from the files alone what must happen now, does what code can do, and returns the rest
//! as actions for the Claude Code session, which alone can start agents. `done` takes in a result.
//!
//! How far a job is stands in `run.json`: `step`, the agents that were started for it and in which session, and the
//! commits that were reviewed and checked. Calling `next` twice gives the same actions, until a result comes in.
//!
//! `agents.json` keeps the agent and the model of each step, also after the merge. It is only for people to read, and
//! nothing here depends on it.

use crate::board::{self, ACTIVE, HALTED, text};
use crate::config::Config;
use crate::project::{self, Lock, Project};
use crate::rules::{self, Facts, Next, Verdict};
use crate::text::{clean, public, section, shown};
use crate::{Result, fail, follow, git, github, models, review, tickets, time, watch};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub struct Engine {
    pub project: Project,
    pub config: Config,
    pub session: String,
    /// Things to tell the user, and other actions that are given only once.
    pub once: Vec<Value>,
    _lock: Lock,
}

const OTHER_BRANCH: &str = "The worktree is on another branch.";

const REVIEW_STEPS: [(&str, &str, &str); 3] =
    [("review-ui-ux", "ui-ux", "review-ui-ux.md"), ("review-security", "security", "review-security.md"), ("review-code", "code", "review-code.md")];

/// What an interrupted agent gets. It may answer, and nothing more, until a message starts with `GO ON`.
const TALK: &str = "The user interrupted you and wants to talk with you. Your step isn't over, and you will go on with it later.
Answer now, in a few lines: what is done, what you were doing, what comes next, and what you are unsure about.
The next messages are the user's own words, passed on to you. Until a message starts with GO ON, only read and answer: change no file, commit nothing, run nothing that has an effect, and don't finish your step. If the user asks for a change, say how you would make it, and make it after GO ON.";

/// The board's stage for a step, for the steps that hold a slot.
fn stage_of(step: &str) -> Option<&'static str> {
    Some(match step {
        "ticket" | "intake" => "intake",
        "plan" | "worktree" | "setup" => "planning",
        "build" => "building",
        "review" | "x-start" | "x-setup" | "x-comment" => "reviewing",
        "approve" => "approving",
        _ => return None,
    })
}

pub fn first_line(text: Option<String>) -> Option<String> {
    text.and_then(|t| t.lines().next().map(|l| l.trim_end().to_string()))
}

impl Engine {
    pub fn open(project: Project) -> Result<Engine> {
        project.prepare()?;
        let lock = project.lock()?;
        let config = project.config()?;
        project.board()?;
        project::register(&project, false)?;
        let session = std::env::var("CLAUDE_CODE_SESSION_ID").unwrap_or_else(|_| "none".into());
        Ok(Engine { project, config, session, once: Vec::new(), _lock: lock })
    }

    // ---- Small helpers -------------------------------------------------------------------------

    pub fn job(&self, id: &str) -> Result<Value> {
        board::job(&self.project.board()?, id).cloned().ok_or(format!("No job has the id {}.", shown(id)))
    }

    pub fn base(&self, id: &str) -> Result<String> {
        let run = self.project.run(id)?;
        Ok(run["base"].as_str().unwrap_or(self.config.get("base")).to_string())
    }

    pub fn repo(&self) -> Result<String> {
        git::origin(&self.project.root)
    }

    pub fn worktree(&self, id: &str) -> PathBuf {
        self.project.root.join(".claude/worktrees").join(id)
    }

    /// Changes `run.json` of a job.
    pub fn edit(&self, id: &str, change: impl FnOnce(&mut Value)) -> Result<()> {
        let mut run = self.project.run(id)?;
        change(&mut run);
        self.project.save_run(id, &run)
    }

    /// Changes `agents.json` of a job. It is only information, so a broken file starts over, and nothing fails.
    fn note_agents(&self, id: &str, change: impl FnOnce(&mut Map<String, Value>)) {
        let before = self.project.read(id, "agents.json").and_then(|t| models::entries(&t)).unwrap_or_default();
        let mut all = before.clone();
        change(&mut all);
        if all != before {
            let _ = project::write_json(&self.project.job(id).join("agents.json"), &Value::Object(all));
        }
    }

    /// The key of a step in `agents.json`, and its agent. Other steps have none.
    fn agent_of(&self, id: &str, step: &str) -> Option<(String, &'static str)> {
        let agent = match step {
            "intake" => "intake",
            "plan" => "planner",
            "build" | "fix" => return Some(("build".into(), "builder")),
            "approve" => "approver",
            _ => {
                let (agent, _, _) = REVIEW_STEPS.iter().find(|(s, _, _)| *s == step)?;
                return Some((format!("round-{}/{step}", self.round(id).ok()?), agent));
            }
        };
        Some((step.into(), agent))
    }

    pub fn tell(&mut self, id: &str, text: impl Into<String>) {
        self.once.push(json!({ "do": "tell", "job": id, "text": text.into() }));
    }

    pub fn active(&self) -> Result<usize> {
        Ok(board::jobs(&self.project.board()?).iter().filter(|j| !j["slot"].is_null()).count())
    }

    /// Takes a slot for a watch. `false` if none is free.
    pub fn take_slot(&self, id: &str, pairs: &[(&str, &str)]) -> Result<bool> {
        if self.job(id)?["slot"].is_null() && self.active()? >= self.config.parallel() {
            return Ok(false);
        }
        self.project.change("take", id, "", pairs)?;
        Ok(true)
    }

    /// Moves a job to a step, and forgets the agents of an earlier run of it. Without a free slot it is queued.
    pub fn begin(&self, id: &str, step: &str) -> Result<()> {
        self.edit(id, |run| {
            forget_talk(run); // one is left only if someone changed the stage by hand
            run["step"] = json!(step);
            keep_builder(run);
            run["tries"] = json!({});
        })?;
        self.place(id, step)
    }

    fn place(&self, id: &str, step: &str) -> Result<()> {
        let Some(stage) = stage_of(step) else { return Ok(()) };
        let job = self.job(id)?;
        if job["slot"].is_null() && self.active()? >= self.config.parallel() {
            if job["stage"] != "queued" {
                self.project.change("stop", id, "queued", &[])?;
            }
            return Ok(());
        }
        let resumed = self.project.run(id)?["resume"] == true;
        if resumed && step == "review" && job["stage"] == "queued" && self.round_goes_on(id, &job)? {
            self.project.change("take", id, "", &[("stage", stage), ("reason", "null"), ("note", "null"), ("waitsFor", "null")])?;
        } else if job["stage"] != stage || job["slot"].is_null() {
            self.project.change("start", id, stage, &[])?;
            if step == "review" || step == "x-start" {
                let round = self.round(id)?;
                self.project.log(id, json!({ "round": round }))?;
                self.note_agents(id, |all| all.retain(|key, _| key != "approve" && round_of(key).is_none_or(|n| n < round)));
            }
        }
        if resumed {
            self.edit(id, |run| forget(run, &["resume"]))?;
        }
        Ok(())
    }

    /// If a paused review can go on: its last round is open, and the branch still has the commit that it looks at.
    fn round_goes_on(&self, id: &str, job: &Value) -> Result<bool> {
        let last = job["rounds"].as_array().and_then(|r| r.last()).and_then(Value::as_object);
        let open = last.is_some_and(|r| r.values().any(|v| v == "running"));
        let reviewed = &self.project.run(id)?["reviewed"];
        Ok(open && git::head(&self.worktree(id)).is_ok_and(|h| *reviewed == h.as_str()))
    }

    fn round(&self, id: &str) -> Result<usize> {
        Ok(self.job(id)?["rounds"].as_array().map_or(0, Vec::len))
    }

    fn round_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.project.job(id).join(format!("round-{}", self.round(id)?)))
    }

    /// Stops a job for a human, and tells the user.
    pub fn human(&mut self, id: &str, reason: &str, note: &str) -> Result<()> {
        let undoes = self.job(id)?["revert"].as_str().map(str::to_string);
        let mut note = one_line(note, "Something went wrong.");
        if let Some(other) = undoes.as_ref().filter(|_| reason == "problem") {
            note = if self.is_broken(other) { format!("{note} Stop it, and then use /factory:revert {other} again.") } else { format!("{note} Stop it.") };
        }
        let run = self.project.run(id)?;
        if run["conflict"]["approved"] == true || rules::is_merge_step(text(&run, "step")) {
            // One that was typed before this stop was for other code, or only repeated the approval that is used up now.
            while project::take_proof(&self.project, "approve", id)? {}
        }
        self.project.change("stop", id, "needs-human", &[("reason", reason), ("note", &note)])?;
        self.edit(id, |run| {
            run["step"] = Value::Null;
            run["user"] = json!(false);
            run["checked"] = Value::Null;
            keep_builder(run);
        })?;
        let job = self.job(id)?;
        let pr = text(&job, "pr");
        let mut say = format!("{} needs you: {note}", clean(text(&job, "title")));
        match reason {
            "input" => {
                let intake = self.project.read(id, "intake.md").unwrap_or_default();
                say = format!("{say}\n{}\nAnswer with /factory:answer {id} <answer>, or in the app.", section(&intake, "## Questions").unwrap_or_default());
            }
            "problem" if undoes.is_some() => say = format!("{say} /factory:stop {id} stops it."),
            _ if undoes.is_some() && !follow::is_exact(self, id).unwrap_or(true) => say = format!("{say} {pr} /factory:stop {id} ends it here."),
            _ if undoes.is_some() => say = format!("{say} {pr} /factory:approve {id} tries again, and /factory:stop {id} ends it. Both are in the app too."),
            "problem" => say = format!("{say} Send it back with /factory:rework {id} <feedback>."),
            _ => {
                let watch = if reason == "pr" { format!(", /factory:watch {id}") } else { String::new() };
                say = format!("{say} {pr} Go on with /factory:approve {id}, /factory:rework {id} <feedback>{watch}, or in the app.");
            }
        }
        self.tell(id, say);
        if reason == "pr" && undoes.is_none() && self.config.get("watch") == "auto" && !pr.is_empty() && self.project.run(id)?["watched"] != true {
            watch::start(self, id)?;
        }
        Ok(())
    }

    fn is_broken(&self, id: &str) -> bool {
        self.job(id).is_ok_and(|j| j["broken"] == true)
    }

    fn tries(&self, id: &str, step: &str) -> Result<u64> {
        let mut now = 0;
        self.edit(id, |run| {
            now = run["tries"][step].as_u64().unwrap_or(0) + 1;
            run["tries"][step] = json!(now);
            if let Some(agents) = run["agents"].as_object_mut() {
                agents.remove(step);
            }
        })?;
        Ok(now)
    }

    // ---- Actions -------------------------------------------------------------------------------

    /// An agent for a step, unless this session has already started it.
    pub fn agent(&self, id: &str, step: &str, agent: &str, extra: &[(&str, String)]) -> Result<Option<Value>> {
        let run = self.project.run(id)?;
        if run["agents"][step]["session"] == self.session.as_str() {
            return Ok(None);
        }
        let slot = self.job(id)?["slot"].as_i64().unwrap_or(1);
        let mut lines = vec![
            ("CONFIG", self.project.config_path().display().to_string()),
            ("ROOT", self.project.root.display().to_string()),
            ("BASE", self.base(id)?),
            ("JOB", self.project.job(id).display().to_string()),
        ];
        if !["intake", "planner"].contains(&agent) {
            let worktree = if extra.iter().any(|(k, _)| *k == "WORKTREE") { None } else { Some(self.worktree(id)) };
            lines.extend(worktree.map(|w| ("WORKTREE", w.display().to_string())));
        }
        match agent {
            "builder" | "review-ui-ux" => lines.push(("PORT", (5200 + slot).to_string())),
            "review-code" => lines.push(("PORT", (5300 + slot).to_string())),
            _ => {}
        }
        if let Some(tries) = run["tries"][step].as_u64().filter(|t| *t > 0) {
            let why = run["why"].as_str().unwrap_or("Your file is missing or not valid.");
            lines.push(("AGAIN", format!("run {} of 2. {why}", tries + 1)));
        }
        lines.extend(extra.iter().map(|(k, v)| (*k, v.clone())));
        let prompt = lines.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        let mut action = json!({
            "do": "spawn", "job": id, "step": step, "agent": format!("factory:{agent}"),
            "name": format!("{agent}-{id}"), "prompt": prompt
        });
        if let Some(model) = self.config.model(agent) {
            action["model"] = json!(model);
        }
        if let Some(effort) = self.config.effort(agent) {
            action["effort"] = json!(effort);
        }
        let builder = &run["agents"]["builder"];
        if agent == "builder" && builder["session"] == self.session.as_str() && builder["agent"].is_string() {
            action["do"] = json!("resume");
            action["to"] = builder["agent"].clone();
        }
        Ok(Some(action))
    }

    /// Commands that only the session can run, because the project describes them in prose.
    pub fn chore(&self, id: &str, step: &str, dir: PathBuf, what: String) -> Value {
        json!({ "do": "run", "job": id, "step": step, "in": dir.display().to_string(), "text": what,
            "then": format!("factory done {id} {step} pass, or fail with the reason in .factory/inbox/{id}.md") })
    }

    /// What `next` prints.
    pub fn what_next(&mut self) -> Result<Value> {
        self.requests()?;
        let mut actions = Vec::new();
        let ids = |e: &Engine| -> Result<Vec<String>> { Ok(board::jobs(&e.project.board()?).iter().map(|j| text(j, "id").to_string()).collect()) };
        let mut seen: Vec<String> = Vec::new();
        // A job that moves on can free a slot for another, so go on until nothing changes.
        for _ in 0..20 {
            let before = self.project.board()?;
            for id in ids(self)? {
                if seen.contains(&id) {
                    continue;
                }
                match self.advance(&id) {
                    Ok(found) if found.is_empty() => {}
                    Ok(found) => {
                        actions.extend(found);
                        seen.push(id);
                    }
                    // One job that fails must not stop the others.
                    Err(e) => {
                        self.tell(&id, format!("{id}: {e} It stays as it is, and the next command tries again."));
                        seen.push(id);
                    }
                }
            }
            self.promote()?;
            self.start_ready(&mut seen)?;
            if self.project.board()? == before {
                break;
            }
        }
        self.schedules()?;
        let mut all = std::mem::take(&mut self.once);
        all.extend(actions);
        let running = self.running()?;
        if all.iter().all(|a| ["tell", "listen", "schedule", "unschedule", "stop-agent"].contains(&text(a, "do"))) {
            all.push(json!({ "do": if running.is_empty() { "idle" } else { "wait" } }));
        }
        Ok(json!({ "actions": all, "running": running }))
    }

    /// The agents that this session started and that haven't reported yet.
    fn running(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for job in board::jobs(&self.project.board()?) {
            let id = text(job, "id");
            let run = self.project.run(id)?;
            if run["talk"].is_object() {
                continue;
            }
            for (step, agent) in run["agents"].as_object().into_iter().flatten() {
                if step != "builder" && agent["session"] == self.session.as_str() {
                    out.push(format!("{id} {step}"));
                }
            }
        }
        Ok(out)
    }

    /// Notes that agents were started: job, step and agent id, one after the other.
    pub fn started(&mut self, args: &[&str]) -> Result<()> {
        if args.is_empty() || !args.len().is_multiple_of(3) {
            return fail("Usage: factory started <job> <step> <agent id> [<job> <step> <agent id> ...]");
        }
        let mut unwanted = Vec::new();
        for part in args.chunks(3) {
            let (id, step, agent) = (part[0], part[1], part[2]);
            let job = self.job(id)?;
            if agent.is_empty() || !agent.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b)) {
                return fail("That is no agent id.");
            }
            if HALTED.contains(&text(&job, "stage")) {
                unwanted.push(format!("{agent}, because {id} is {}", text(&job, "stage")));
                continue;
            }
            let entry = json!({ "agent": agent, "session": self.session });
            let builder = ["build", "fix"].contains(&step);
            self.edit(id, |run| {
                run["agents"][step] = entry.clone();
                if builder {
                    run["agents"]["builder"] = entry;
                }
            })?;
            if builder {
                self.project.change("set", id, "", &[("builder", agent)])?;
            }
            if let Some((key, name)) = self.agent_of(id, step) {
                let entry = json!({ "agent": name, "id": agent, "session": self.session, "model": null });
                self.note_agents(id, |all| drop(all.insert(key, entry)));
            }
        }
        if unwanted.is_empty() {
            return Ok(());
        }
        fail(format!("Stop these agents with TaskStop, and don't report them: {}. Any others in this call are noted.", unwanted.join("; ")))
    }

    fn schedules(&mut self) -> Result<()> {
        // A run of `claude -p` ends with its answer. It would never end with `factory wait` in the background.
        if std::env::var("CLAUDE_CODE_ENTRYPOINT").is_ok_and(|e| e.starts_with("sdk-")) {
            return Ok(());
        }
        let path = self.project.path("session.json");
        let before = project::read_json(&path, json!({})).unwrap_or(json!({}));
        let intake = if self.config.get("source") == "none" { "off" } else { self.config.get("intake") };
        let fresh = before["session"] != self.session.as_str();
        // Merges are followed on the schedule of the watches. The user hears of it only if there is a real watch.
        let loud = watch::any(self)? || !fresh && before["watch"] == true;
        let watching = watch::any(self)? || follow::any(self)?;
        let kind = if watching && !loud { json!("quiet") } else { json!(watching) };
        let now = json!({ "session": self.session, "intake": intake, "watch": kind });
        if before == now {
            return Ok(());
        }
        let was = !fresh && (before["watch"] == true || before["watch"] == "quiet");
        if intake != "off" && (fresh || before["intake"] != now["intake"]) {
            self.once.push(json!({ "do": "schedule", "prompt": "/factory:intake", "every": intake }));
        }
        if watching && (!was || before["watch"] != now["watch"]) {
            let mut action = json!({ "do": "schedule", "prompt": "/factory:watch", "every": "5m" });
            if !loud {
                action["quiet"] = json!(true);
            }
            self.once.push(action);
        } else if !watching && was {
            self.once.push(json!({ "do": "unschedule", "prompt": "/factory:watch" }));
        }
        if fresh {
            self.once.push(json!({ "do": "listen", "command": "wait" }));
        }
        project::write_json(&path, &now)
    }

    /// Gives free slots to queued jobs. Those that the user started go before automatic ones.
    fn promote(&mut self) -> Result<()> {
        let all = self.project.board()?;
        let mut queued: Vec<&Value> = board::jobs(&all).iter().filter(|j| j["stage"] == "queued").collect();
        queued.sort_by_key(|j| j["auto"] == true);
        for job in queued {
            if self.active()? >= self.config.parallel() {
                break;
            }
            let id = text(job, "id");
            let other = board::job(&all, text(job, "waitsFor"));
            if other.is_some_and(|o| ["building", "reviewing", "approving"].contains(&text(o, "stage"))) {
                continue;
            }
            let step = self.step(id, job)?.unwrap_or(if job["external"] == true { "x-start" } else { "intake" }.into());
            let run = self.project.run(id)?;
            // While a job was paused, another one may have started on the same files.
            if step == "worktree" || ["feedback", "conflict"].contains(&text(&run, "fix")) || run["resume"] == true {
                self.wait_or_go(id, &step)?;
            } else {
                self.begin(id, &step)?;
            }
        }
        Ok(())
    }

    /// With `next: auto`, gives the slots that are still free to ready tickets, in the order of the backlog.
    /// A job in `seen` already failed or got its actions. One that fails here is added to it.
    fn start_ready(&mut self, seen: &mut Vec<String>) -> Result<()> {
        if !self.config.auto_next() {
            return Ok(());
        }
        for line in tickets::unchecked(&self.project.backlog()) {
            // Without a free slot, `start_auto` would queue the job.
            if self.active()? >= self.config.parallel() {
                break;
            }
            let Some((ticket, _, _)) = tickets::of_line(&line) else { continue };
            let Some(job) = tickets::job_of(self, &ticket, false)? else { continue };
            let id = text(&job, "id").to_string();
            if seen.contains(&id) || !self.starts_by_itself(&id)? {
                continue;
            }
            match self.start_auto(&id) {
                Ok(()) => self.tell(&id, format!("{id} started by itself.")),
                Err(e) => {
                    if self.job(&id)?["stage"] == "ready" {
                        let _ = self.project.change("set", &id, "", &[("auto", "true")]); // so that the next command can try again
                    }
                    self.tell(&id, format!("{id} couldn't start by itself: {e} The next command tries again."));
                    seen.push(id);
                }
            }
        }
        Ok(())
    }

    /// If a job starts without the user, as soon as a slot is free.
    fn starts_by_itself(&self, id: &str) -> Result<bool> {
        self.would_start(id, follow::base_broken(self)?)
    }

    fn would_start(&self, id: &str, base_broken: bool) -> Result<bool> {
        let job = self.job(id)?;
        let ticket = text(&job["ticket"], "id");
        let lines = tickets::unchecked(&self.project.backlog());
        Ok(rules::starts_by_itself(&rules::Waiting {
            auto_next: self.config.auto_next(),
            stage: text(&job, "stage"),
            auto: job["auto"] == true,
            listed: lines.iter().filter_map(|l| tickets::of_line(l)).any(|(t, _, _)| t.eq_ignore_ascii_case(ticket)),
            outside_author: self.project.read(id, "ticket.md").is_none() || self.outside(id),
            base_broken,
        }))
    }

    /// What to say about a ready job that the user has to start.
    fn how_to_start(&self, id: &str) -> String {
        let why = if self.config.auto_next() && self.outside(id) {
            " It waits for you because someone outside the project wrote its ticket.".to_string()
        } else if follow::base_broken(self).unwrap_or(false) && self.would_start(id, false).unwrap_or(false) {
            format!(" It waits because a merge broke {}, and starts by itself once that passes again.", self.config.get("base"))
        } else {
            String::new()
        };
        format!("Start it with /factory:next, or in the app.{why}")
    }

    /// The job's step. An older version had none, so take it from the stage.
    fn step(&self, id: &str, job: &Value) -> Result<Option<String>> {
        if let Some(step) = self.project.run(id)?["step"].as_str() {
            return Ok(Some(step.to_string()));
        }
        let external = job["external"] == true;
        Ok(match text(job, "stage") {
            "intake" => Some("intake"),
            "planning" => Some("plan"),
            "building" => Some("build"),
            "reviewing" if external => Some("x-start"),
            "reviewing" => Some("review"),
            "approving" => Some("approve"),
            _ => None,
        }
        .map(str::to_string))
    }

    /// Takes a job as far as code can, and returns what the session must do for it.
    fn advance(&mut self, id: &str) -> Result<Vec<Value>> {
        for _ in 0..30 {
            let job = self.job(id)?;
            if HALTED.contains(&text(&job, "stage")) {
                return Ok(vec![]);
            }
            if job["stage"] == "merged" {
                return follow::advance(self, id);
            }
            if let Some(talk) = self.talk_of(&job)? {
                self.tell_cut_off(id, &talk)?;
                return Ok(vec![]);
            }
            if watch::is_on(self, id)? && !["merge", "checks"].contains(&self.step(id, &job)?.as_deref().unwrap_or("")) {
                return watch::advance(self, id);
            }
            if job["stage"] == "watching" {
                self.project.change("stop", id, "watched", &[("note", "This watch was cut off, or an older version ran it. Start it again.")])?;
                return Ok(vec![]);
            }
            if ["queued", "ready"].contains(&text(&job, "stage")) {
                return Ok(vec![]);
            }
            let Some(step) = self.step(id, &job)? else { return Ok(vec![]) };
            if ACTIVE.contains(&text(&job, "stage")) && stage_of(&step).is_some_and(|s| job["stage"] != s) {
                self.place(id, &step)?; // the session was cut off between two writes
                continue;
            }
            let before = (job, self.project.run(id)?);
            let actions = self.act(id, &step)?;
            if !actions.is_empty() || (self.job(id)?, self.project.run(id)?) == before {
                return Ok(actions);
            }
        }
        fail("This job goes round in circles.")
    }

    fn act(&mut self, id: &str, step: &str) -> Result<Vec<Value>> {
        let one = |action: Option<Value>| Ok(action.into_iter().collect());
        match step {
            "ticket" => {
                if self.project.job(id).join("ticket.json").exists() {
                    self.done(id, "ticket", "pass")?;
                    return Ok(vec![]);
                }
                Ok(vec![tickets::read_action(self, id)?])
            }
            "intake" => {
                // A finished file from a session that was cut off still counts.
                if self.intake_is_finished(id) {
                    self.done(id, "intake", "pass")?;
                    return Ok(vec![]);
                }
                git::fetch(&self.project.root, &self.base(id)?)?;
                one(self.agent(id, "intake", "intake", &[])?)
            }
            "plan" => {
                git::fetch(&self.project.root, &self.base(id)?)?;
                one(self.agent(id, "plan", "planner", &[])?)
            }
            "worktree" => {
                self.make_worktree(id)?;
                if self.config.is_empty("## Setup") {
                    self.begin(id, "build")?;
                } else {
                    self.begin(id, "setup")?;
                }
                Ok(vec![])
            }
            "setup" => Ok(vec![self.chore(id, "setup", self.worktree(id), self.setup_text())]),
            "build" => {
                let run = self.project.run(id)?;
                let mut extra = Vec::new();
                if run["fix"] == "round" {
                    extra.push(("FIX", self.round_dir(id)?.display().to_string()));
                } else if run["fix"] == "feedback" {
                    extra.push(("FIX", self.project.job(id).join("feedback.md").display().to_string()));
                } else if run["fix"] == "conflict" {
                    extra.push(("FIX", self.project.job(id).join("conflict.md").display().to_string()));
                }
                one(self.agent(id, "build", "builder", &extra)?)
            }
            "review" => self.reviewers(id),
            "approve" => self.approver(id),
            "merge" => {
                self.merge(id)?;
                Ok(vec![])
            }
            "checks" => {
                let base = self.base(id)?;
                // A revert has no build, so nothing has set its worktree up yet.
                let setup = if self.job(id)?["revert"].is_string() {
                    format!("This worktree wasn't set up before. {} Then run", self.setup_text())
                } else {
                    "Run `## Setup` again, and then".into()
                };
                Ok(vec![self.chore(id, "checks", self.worktree(id), format!(
                    "`{base}` was merged in, and this is what will be merged. {setup} every check under `## Checks` in {} that applies to `git diff origin/{base}...HEAD`. If something fails that has nothing to do with the change, find out if it also fails on `origin/{base}`, and tell the user. Change no code and commit nothing.",
                    self.project.config_path().display()))])
            }
            "x-start" | "x-setup" | "x-comment" => review::act(self, id, step),
            _ => fail(format!("run.json has an unknown step: {}.", shown(step))),
        }
    }

    fn setup_text(&self) -> String {
        format!(
            "Run the commands under `## Setup` in {}, and copy the files that it lists from {}. Skip a file that doesn't exist. Never copy signing keys or production secrets.",
            self.project.config_path().display(),
            self.project.root.display()
        )
    }

    fn make_worktree(&self, id: &str) -> Result<()> {
        let (root, dir, base) = (&self.project.root, self.worktree(id), self.base(id)?);
        if dir.exists() {
            return Ok(());
        }
        git::fetch(root, &base)?;
        let (path, branch) = (dir.display().to_string(), format!("factory/{id}"));
        if git::yes(root, &["show-ref", "-q", "--verify", &format!("refs/heads/{branch}")])? {
            git::out(root, &["worktree", "add", "-q", &path, &branch])?;
        } else {
            git::out(root, &["worktree", "add", "-q", &path, "-b", &branch, "--no-track", &format!("origin/{base}")])?;
        }
        Ok(())
    }

    fn reviewers(&mut self, id: &str) -> Result<Vec<Value>> {
        let dir = self.round_dir(id)?;
        project::make_dir(&dir)?;
        let head = git::head(&self.worktree(id))?;
        if self.project.run(id)?["reviewed"] != head.as_str() {
            self.edit(id, |run| run["reviewed"] = json!(head))?;
        }
        let mut actions = Vec::new();
        for (step, _, file) in REVIEW_STEPS {
            let line = first_line(std::fs::read_to_string(dir.join(file)).ok());
            if rules::verdict(line.as_deref()).is_some() {
                continue;
            }
            let mut extra = vec![("ROUND", dir.display().to_string())];
            if self.project.job(id).join("setup.md").exists() {
                extra.push(("SETUP", self.project.job(id).join("setup.md").display().to_string()));
            }
            actions.extend(self.agent(id, step, step, &extra)?);
        }
        if self.verdicts(id)?.is_some() {
            self.after_round(id)?;
        }
        Ok(actions)
    }

    /// The verdicts of the last round, if all three are there. The files count, not the board.
    pub fn verdicts(&self, id: &str) -> Result<Option<[Verdict; 3]>> {
        let dir = self.round_dir(id)?;
        let mut out = [None; 3];
        for (i, (_, key, file)) in REVIEW_STEPS.iter().enumerate() {
            let line = first_line(std::fs::read_to_string(dir.join(file)).ok());
            let Some(verdict) = rules::verdict(line.as_deref()) else { continue };
            out[i] = Some(verdict);
            let chip = if verdict == Verdict::Pass { "pass" } else { "changes" };
            if self.job(id)?["rounds"].as_array().and_then(|r| r.last()).is_some_and(|r| r[*key] != chip) {
                self.project.change("verdict", id, "", &[(key, chip)])?;
            }
        }
        let [Some(a), Some(b), Some(c)] = out else { return Ok(None) };
        Ok(Some([a, b, c]))
    }

    fn after_round(&mut self, id: &str) -> Result<()> {
        let Some(verdicts) = self.verdicts(id)? else { return Ok(()) };
        if self.job(id)?["external"] == true {
            return self.begin(id, "x-comment");
        }
        // A round after a conflict isn't one of the builder's tries to satisfy the reviewers.
        let conflicts = self.project.run(id)?["conflict_rounds"].as_u64().unwrap_or(0) as usize;
        match rules::after_review(verdicts, self.round(id)?.saturating_sub(conflicts)) {
            Next::Approve => {
                self.edit(id, |run| run["fix"] = Value::Null)?;
                self.project.drop_file(id, "decision.md");
                self.begin(id, "approve")
            }
            Next::Human(reason, note) => self.human(id, reason, note),
            _ => {
                self.edit(id, |run| run["fix"] = json!("round"))?;
                self.begin(id, "build")
            }
        }
    }

    fn approver(&mut self, id: &str) -> Result<Vec<Value>> {
        let dir = self.worktree(id);
        let head = git::head(&dir)?;
        if self.project.read(id, "decision.md").and_then(|t| rules::decision(&t)).is_some_and(|d| d.commit == head) {
            self.decided(id)?;
            return Ok(vec![]);
        }
        // With `merge: auto`, judge what would be merged, so that one approval is enough.
        if self.config.auto_merge() && self.project.run(id)?["agents"]["approve"].is_null() {
            let base = self.base(id)?;
            git::fetch(&dir, &base)?;
            let from = format!("origin/{base}");
            let paths = if git::contains(&dir, &from, "HEAD")? { vec![] } else { git::merge(&dir, &from)? };
            if !paths.is_empty() {
                self.conflict(id, &paths)?;
                return Ok(vec![]);
            }
        }
        let watch = self.project.job(id).join("watch.md");
        let extra: Vec<(&str, String)> = if watch.exists() { vec![("WATCH", watch.display().to_string())] } else { vec![] };
        Ok(self.agent(id, "approve", "approver", &extra)?.into_iter().collect())
    }

    fn decided(&mut self, id: &str) -> Result<()> {
        let dir = self.worktree(id);
        let text = self.project.read(id, "decision.md").unwrap_or_default();
        let decision = rules::decision(&text).filter(|d| git::head(&dir).is_ok_and(|h| h == d.commit));
        let approve = decision.as_ref().is_some_and(|d| d.approve);
        if approve && self.project.run(id)?["conflict"]["approved"] == true {
            self.publish(id)?;
            return self.human(id, "pr", "Ready to merge. Its conflicts were resolved after you approved it, so it needs your approval again.");
        }
        if approve && self.config.auto_merge() {
            let high_risk = self.high_risk(id)?;
            if !self.outside(id) && high_risk.is_empty() {
                return self.begin(id, "merge");
            }
            self.publish(id)?;
            let note = if high_risk.is_empty() {
                "Someone outside the project wrote the ticket.".into()
            } else {
                format!("Ready to merge. {}", rules::high_risk_note(&high_risk))
            };
            return self.human(id, "pr", &note);
        }
        self.publish(id)?;
        let note = match decision {
            Some(d) if d.approve => "Ready to merge.".to_string(),
            Some(_) => {
                let why = text.lines().skip(2).map(|l| l.trim().trim_start_matches("**Why:**").trim()).find(|l| !l.is_empty());
                why.unwrap_or("The approver wants you to look at it.").to_string()
            }
            None => "The approver gave no valid decision twice, so look at it yourself.".to_string(),
        };
        self.human(id, "pr", &note)
    }

    /// If someone outside the project wrote the job's ticket, or that of a job that it fixes: the fix builds on the same text.
    pub fn outside(&self, id: &str) -> bool {
        let Ok(board) = self.project.board() else { return true };
        board::fixed_by(&board, id).iter().any(|id| self.outsiders_ticket(id))
    }

    fn outsiders_ticket(&self, id: &str) -> bool {
        // Only the lines above the description are the factory's own, and the title in them is the author's. So compare whole lines.
        let inside = |t: &str| t.lines().take_while(|l| *l != "## Description").any(|l| l == "- Outside author: no");
        self.project.read(id, "ticket.md").is_some_and(|t| !inside(&t))
    }

    fn high_risk(&self, id: &str) -> Result<Vec<String>> {
        let changed = git::changed(&self.worktree(id), &format!("origin/{}", self.base(id)?), "HEAD")?;
        Ok(self.config.high_risk_in(&changed))
    }

    // ---- Results -------------------------------------------------------------------------------

    /// Takes in the result of a step. For an agent, its file is what counts.
    pub fn done(&mut self, id: &str, step: &str, result: &str) -> Result<()> {
        let job = self.job(id)?;
        match text(&job, "stage") {
            "paused" => return fail(format!("{id} is paused, so this result doesn't count. The user can go on with /factory:resume {id}.")),
            "stopped" => return fail(format!("{id} is stopped, so this result doesn't count.")),
            _ => {}
        }
        if self.talk_of(&job)?.is_some() {
            return fail(format!(
                "The user is talking with the agent of {id}, so this is no result. Show them its answer. Only they can end the talk, with /factory:talk {id} end."
            ));
        }
        // Before the step's result changes the job: a new round or a merge would lose what this step was.
        let key = self.agent_of(id, step).map(|(key, _)| key);
        self.note_agents(id, |all| models::fill(all, key.as_deref()));
        if watch::is_step(step) {
            return watch::done(self, id, step, result);
        }
        if step == follow::STEP {
            return follow::done(self, id);
        }
        let now = self.step(id, &job)?.unwrap_or_default();
        let review = REVIEW_STEPS.iter().find(|(s, _, _)| *s == step);
        if now != step && !(now == "review" && review.is_some()) {
            return fail(format!("{} isn't waiting for {}. Run `factory next` to see what it needs.", shown(id), shown(step)));
        }
        if !["pass", "fail"].contains(&result) {
            return fail("The result must be pass or fail.");
        }
        let failed = result == "fail";
        let why = self.project.take_inbox(&format!("{id}.md")).unwrap_or_default();
        if let Some((_, key, file)) = review {
            let file = self.round_dir(id)?.join(file);
            if rules::verdict(first_line(std::fs::read_to_string(file).ok()).as_deref()).is_none() && self.tries(id, step)? >= 2 {
                if job["external"] == true {
                    self.project.change("verdict", id, "", &[(key, "null")])?;
                    return review::end(self, id, Some(&format!("The {key} reviewer failed twice, so nothing was posted.")));
                }
                return self.human(id, "problem", &format!("The {key} reviewer gave no valid verdict twice."));
            }
            self.edit(id, |run| {
                run["agents"].as_object_mut().map(|a| a.remove(step));
            })?;
            return self.verdicts(id).map(drop);
        }
        match step {
            "ticket" => tickets::read_done(self, id),
            "intake" => self.intake_done(id),
            "plan" => self.plan_done(id),
            "setup" if failed => self.human(id, "problem", &format!("The setup failed. {}", clean(&why))),
            "setup" => self.begin(id, "build"),
            "build" => self.build_done(id),
            "approve" => {
                let dir = self.worktree(id);
                let decision = self.project.read(id, "decision.md").and_then(|t| rules::decision(&t));
                if decision.is_none_or(|d| git::head(&dir).is_ok_and(|h| h != d.commit)) && self.tries(id, step)? < 2 {
                    return self.edit(id, |run| run["why"] = json!("decision.md needs APPROVE or ESCALATE, and then `Commit: ` with the full hash of HEAD."));
                }
                self.decided(id)
            }
            "checks" => {
                let dir = self.worktree(id);
                self.tidy(id)?;
                if failed {
                    return self.human(id, "pr", &format!("The checks failed before the merge. {}", clean(&why)));
                }
                let head = git::head(&dir)?;
                if self.project.run(id)?["checking"] != head.as_str() {
                    return self.human(id, "pr", "Something changed its branch while the checks ran.");
                }
                self.edit(id, |run| run["checked"] = json!(head))?;
                self.begin(id, "merge")
            }
            "x-setup" => review::setup_done(self, id, failed, &why),
            _ => fail(format!("Nobody reports {}.", shown(step))),
        }
    }

    /// Takes away what the setup and the checks left. The worktree was clean before them.
    pub fn tidy_dir(&self, dir: &std::path::Path) -> Result<()> {
        if !git::clean(dir)? {
            git::out(dir, &["-c", "core.hooksPath=/dev/null", "checkout", "-q", "--", "."])?;
            git::out(dir, &["clean", "-fdq"])?;
        }
        Ok(())
    }

    fn tidy(&self, id: &str) -> Result<()> {
        self.tidy_dir(&self.worktree(id))
    }

    fn intake_is_finished(&self, id: &str) -> bool {
        matches!(first_line(self.project.read(id, "intake.md")).as_deref(), Some("READY" | "NEEDS INPUT"))
    }

    fn intake_done(&mut self, id: &str) -> Result<()> {
        let line = first_line(self.project.read(id, "intake.md"));
        let known = matches!(line.as_deref(), Some("READY" | "NEEDS INPUT"));
        let tries = if known { 1 } else { self.tries(id, "intake")? };
        match rules::after_intake(line.as_deref(), self.job(id)?["auto"] == true, tries) {
            Next::Plan => self.begin(id, "plan"),
            Next::Ready => {
                self.project.change("stop", id, "ready", &[])?;
                self.edit(id, |run| {
                    run["step"] = json!("plan");
                    keep_builder(run);
                })?;
                // One that starts by itself is told when it does.
                if !self.starts_by_itself(id)? {
                    self.tell(id, format!("{id} is ready. {}", self.how_to_start(id)));
                }
                Ok(())
            }
            Next::Human(reason, note) => {
                let why = self.project.read(id, "intake.md").and_then(|t| section(&t, "## Why")).filter(|_| reason == "input");
                self.human(id, reason, why.as_deref().unwrap_or(note))
            }
            _ => self.edit(id, |run| run["why"] = json!("The first line of intake.md must be exactly READY or NEEDS INPUT.")),
        }
    }

    fn plan_done(&mut self, id: &str) -> Result<()> {
        let files = files(&self.project.read(id, "spec.md").unwrap_or_default());
        if files.is_empty() {
            if self.tries(id, "plan")? >= 2 {
                return self.human(id, "problem", "The planner gave no valid spec twice.");
            }
            return self.edit(id, |run| run["why"] = json!("spec.md must have `## Files`, with one `- path` per line."));
        }
        self.edit(id, |run| run["step"] = json!("worktree"))?;
        self.wait_or_go(id, "worktree")
    }

    /// Two jobs that change the same file don't run at the same time.
    fn wait_or_go(&mut self, id: &str, step: &str) -> Result<()> {
        let mine = files(&self.project.read(id, "spec.md").unwrap_or_default());
        let all = self.project.board()?;
        for other in board::jobs(&all) {
            let name = text(other, "id");
            if name == id || other["external"] == true || !["building", "reviewing", "approving"].contains(&text(other, "stage")) {
                continue;
            }
            if files(&self.project.read(name, "spec.md").unwrap_or_default()).iter().any(|f| mine.contains(f)) {
                self.edit(id, |run| run["step"] = json!(step))?;
                self.project.change("stop", id, "queued", &[("waitsFor", name)])?;
                return Ok(());
            }
        }
        self.begin(id, step)
    }

    fn build_done(&mut self, id: &str) -> Result<()> {
        let dir = self.worktree(id);
        let conflict = self.project.run(id)?["fix"] == "conflict";
        if conflict && let Some(why) = self.unresolved(id)? {
            return self.conflict_failed(id, &why);
        }
        let base = format!("origin/{}", self.base(id)?);
        let why = if !self.project.job(id).join("build.md").exists() {
            "build.md is missing."
        } else if !git::clean(&dir)? {
            "The worktree has work that isn't committed."
        } else if git::changed(&dir, &base, "HEAD")?.is_empty() {
            "The branch changes nothing."
        } else if git::line(&dir, &["branch", "--show-current"])? != format!("factory/{id}") {
            OTHER_BRANCH
        } else {
            self.edit(id, |run| {
                run["fix"] = Value::Null;
                run["step"] = json!("review"); // so that a success which is cut off here isn't built again
                if conflict {
                    run["conflict_rounds"] = json!(run["conflict_rounds"].as_u64().unwrap_or(0) + 1);
                }
            })?;
            self.close_conflict(id)?;
            return self.begin(id, "review");
        };
        if self.tries(id, "build")? >= 2 {
            if conflict {
                return self.conflict_failed(id, why);
            }
            return self.human(id, "problem", &format!("The build failed twice. {why}"));
        }
        self.edit(id, |run| run["why"] = json!(why))
    }

    // ---- Conflicts with the base branch --------------------------------------------------------

    /// Sends a job with conflicts back to the builder. If that was already tried for this commit of the base branch,
    /// the user decides.
    fn conflict(&mut self, id: &str, paths: &[String]) -> Result<()> {
        let (dir, base, run) = (self.worktree(id), self.base(id)?, self.project.run(id)?);
        let commit = git::line(&dir, &["rev-parse", &format!("origin/{base}")])?;
        if !rules::tries_conflict(run["conflict"]["base"].as_str(), &commit) {
            self.publish(id)?;
            let why = self.not_resolved(id).unwrap_or_default();
            return self.human(id, "pr", &conflict_note(&base, &why, " The builder has already tried to resolve them.", paths));
        }
        let list: String = paths.iter().map(|p| format!("- `{}`\n", clean(p))).collect();
        self.project.save(id, "conflict.md", &format!("# Conflict\n\n- Base: {base}\n- Commit: {commit}\n\n## Files\n\n{list}"))?;
        self.project.drop_file(id, "decision.md");
        let user = run["user"] == true;
        let approved = user || run["conflict"]["approved"] == true;
        let from = git::head(&dir)?;
        self.edit(id, |run| {
            run["step"] = json!("build");
            run["fix"] = json!("conflict");
            run["conflict"] = json!({ "base": commit, "from": from, "approved": approved });
            run["user"] = json!(false);
            run["stuck"] = json!(false);
            run["checked"] = Value::Null;
        })?;
        self.wait_or_go(id, "build")?;
        if user {
            let title = clean(text(&self.job(id)?, "title"));
            self.tell(id, format!("{title} has conflicts with {base}. The builder resolves them, and then it needs your approval again."));
        }
        Ok(())
    }

    /// Why the builder couldn't resolve a conflict, in its own words.
    fn not_resolved(&self, id: &str) -> Option<String> {
        self.project.read(id, "conflict.md").and_then(|t| section(&t, "## Not resolved")).filter(|t| !t.is_empty())
    }

    /// Why a try to resolve a conflict has failed for good, if it has. Work that isn't committed gets a second run.
    fn unresolved(&self, id: &str) -> Result<Option<String>> {
        if let Some(why) = self.not_resolved(id) {
            return Ok(Some(why));
        }
        let (dir, run) = (self.worktree(id), self.project.run(id)?);
        if !git::clean(&dir)? {
            return Ok(None);
        }
        let has = |commit: &str| git::contains(&dir, text(&run["conflict"], commit), "HEAD");
        Ok(if git::merging(&dir)? || !has("base")? {
            Some("The builder didn't finish the merge.".into())
        } else if !has("from")? {
            Some("The builder took commits out of the branch.".into())
        } else {
            None
        })
    }

    /// Takes the branch back to where it was before the try, and stops for the user.
    fn conflict_failed(&mut self, id: &str, why: &str) -> Result<()> {
        let (dir, base, run) = (self.worktree(id), self.base(id)?, self.project.run(id)?);
        let paths = files(&self.project.read(id, "conflict.md").unwrap_or_default());
        let own = git::line(&dir, &["branch", "--show-current"]).is_ok_and(|b| b == format!("factory/{id}"));
        let back = if own { git::set_aside(&dir, id, text(&run["conflict"], "from"), "Dropped conflict fix") } else { fail("") };
        let left = match &back {
            Ok(Some(branch)) => format!(" What the builder did is in the branch {branch}."),
            Ok(None) => String::new(),
            Err(_) if !own => " Its worktree is on another branch, so it stays as it is.".into(),
            Err(e) => format!(" Its branch couldn't be taken back to where it was: {}", e.chars().take(120).collect::<String>()),
        };
        let why = if !own && why == OTHER_BRANCH { "" } else { why };
        if back.is_ok() {
            self.publish(id)?;
        }
        self.edit(id, |run| {
            run["fix"] = Value::Null;
            if back.is_err() {
                run["reviewed"] = Value::Null; // nobody reviewed what is there now, so it can't merge
            }
        })?;
        self.human(id, "pr", &conflict_note(&base, why, &left, &paths))
    }

    /// Drops `conflict.md` once its conflict is resolved, since the builder takes one that exists as open.
    fn close_conflict(&self, id: &str) -> Result<()> {
        if let Some(base) = self.project.run(id)?["conflict"]["base"].as_str()
            && git::contains(&self.worktree(id), base, "HEAD").unwrap_or(false)
        {
            self.project.drop_file(id, "conflict.md");
        }
        Ok(())
    }

    // ---- PR and merge --------------------------------------------------------------------------

    /// Pushes the branch and opens its PR, unless there is one.
    pub fn publish(&mut self, id: &str) -> Result<()> {
        let (dir, branch, repo) = (self.worktree(id), format!("factory/{id}"), self.repo()?);
        git::out(&dir, &["push", "-q", "-u", "origin", &format!("HEAD:refs/heads/{branch}")])?;
        if !self.job(id)?["pr"].is_null() {
            return Ok(());
        }
        // An earlier run may have been cut off right after it opened the PR.
        let open = github::json(&dir, &["pr", "list", "--repo", &repo, "--head", &branch, "--state", "open", "--json", "url,isCrossRepository"])?;
        let open = open.as_array().and_then(|l| l.iter().find(|p| p["isCrossRepository"] == false));
        let url = match open.and_then(|p| p["url"].as_str()) {
            Some(url) => url.to_string(),
            None => {
                let (title, body) = self.pr_text(id)?;
                self.project.save(id, "pull-request-body.md", &body)?;
                let file = self.project.job(id).join("pull-request-body.md").display().to_string();
                let base = self.base(id)?;
                let made = github::out(&dir, &["pr", "create", "--repo", &repo, "--base", &base, "--head", &branch, "--title", &title, "--body-file", &file])?;
                self.project.drop_file(id, "pull-request-body.md");
                made.split_whitespace().rfind(|w| github::number(w).is_some()).ok_or("`gh pr create` gave no link.")?.to_string()
            }
        };
        self.project.change("set", id, "", &[("pr", &url)])?;
        tickets::update(self, id, "pr")
    }

    /// The PR's public title and text, which the builder wrote.
    fn pr_text(&self, id: &str) -> Result<(String, String)> {
        let job = self.job(id)?;
        let text_ = self.project.read(id, "pull-request.md").unwrap_or_default();
        let (first, rest) = text_.split_once('\n').unwrap_or((&text_, ""));
        let home = std::env::var("HOME").unwrap_or_default();
        let private = [self.project.root.to_string_lossy().into_owned(), home];
        let private: Vec<&str> = private.iter().map(String::as_str).collect();
        let title = clean(first.strip_prefix("# ").unwrap_or("")).trim().to_string();
        // A private ticket's title must not get out by itself.
        let github = self.config.get("source") == "github";
        let title = if !title.is_empty() {
            title
        } else if job["ticket"].is_null() || github {
            text(&job, "title").into()
        } else {
            format!("Changes for {id}")
        };
        let mut body = public(rest.trim(), &private);
        if let Some(ticket) = job["ticket"]["id"].as_str() {
            let word = if !github {
                "Ticket:"
            } else if self.config.get("update") == "yes" {
                "Closes"
            } else {
                "Refs"
            };
            body = format!("{body}\n\n{word} {ticket}");
        }
        Ok((title.chars().take(200).collect(), body.trim().to_string() + "\n"))
    }

    pub fn facts(&self, id: &str) -> Result<Facts> {
        let (job, run, dir, base) = (self.job(id)?, self.project.run(id)?, self.worktree(id), self.base(id)?);
        let decision = self.project.read(id, "decision.md").and_then(|t| rules::decision(&t));
        // A job of an older version has no `reviewed`: the approver judged the commit that was reviewed.
        let reviewed = run["reviewed"].as_str().map(str::to_string).or(decision.as_ref().map(|d| d.commit.clone()));
        Ok(Facts {
            external: job["external"] == true,
            user: run["user"] == true,
            auto: self.config.auto_merge(),
            verdicts: self.verdicts(id)?,
            reviewed: reviewed.is_some_and(|c| git::contains(&dir, &c, "HEAD").unwrap_or(false)),
            stuck: run["stuck"] == true,
            approved_before_conflict: run["conflict"]["approved"] == true,
            decision,
            outside_author: self.outside(id),
            high_risk: self.high_risk(id)?,
            up_to_date: git::contains(&dir, &format!("origin/{base}"), "HEAD")?,
            checked: run["checked"].as_str().map(str::to_string),
            head: git::head(&dir)?,
            remote_head: git::remote_head(&dir, "origin", &format!("factory/{id}"))?,
            revert: if job["revert"].is_string() { Some(follow::is_exact(self, id)?) } else { None },
        })
    }

    /// One step towards the merge. Everything is looked up again each time, so it can be cut off anywhere.
    fn merge(&mut self, id: &str) -> Result<()> {
        let (dir, repo, base, branch) = (self.worktree(id), self.repo()?, self.base(id)?, format!("factory/{id}"));
        let job = self.job(id)?;
        let revert = job["revert"].is_string();
        if let Some(number) = github::number(text(&job, "pr")) {
            let pr = github::pr(&self.project.root, &repo, number, "state,headRefOid")?;
            match text(&pr, "state") {
                "MERGED" => {
                    // This session, or one that was cut off, merged it.
                    if pr["headRefOid"].is_string() && self.project.run(id)?["merging"] == pr["headRefOid"] {
                        follow::start(self, id, number)?;
                    }
                    return self.merged(id);
                }
                "OPEN" => {}
                _ => return self.human(id, "problem", "Its PR was closed without a merge."),
            }
        }
        if !dir.exists() {
            return self.human(id, "problem", "Its worktree is gone.");
        }
        if !git::clean(&dir)? {
            return self.human(id, "pr", "Its worktree has work that isn't committed. Commit or remove it first.");
        }
        if git::line(&dir, &["branch", "--show-current"])? != branch {
            return self.human(id, "pr", OTHER_BRANCH); // before anything of it is pushed
        }
        git::fetch(&dir, &base)?;
        if git::remote_head(&dir, "origin", &branch)?.is_some() {
            git::fetch(&dir, &branch)?;
            let remote = format!("origin/{branch}");
            if !git::contains(&dir, &remote, "HEAD")? && !git::yes(&dir, &["merge", "-q", "--ff-only", &remote])? {
                return self.human(id, "pr", "Its branch on GitHub and its worktree went different ways.");
            }
        }
        let user = self.project.run(id)?["user"] == true;
        if revert && !user {
            return self.human(id, "pr", "It waits for your approval.");
        }
        if !git::contains(&dir, &format!("origin/{base}"), "HEAD")? {
            let paths = git::merge(&dir, &format!("origin/{base}"))?;
            if !paths.is_empty() {
                if revert {
                    // A builder's commit would make it more than a revert, and nobody reviews it.
                    return self.human(id, "problem", &format!("It has conflicts with {base}."));
                }
                return self.conflict(id, &paths);
            }
            if !user {
                // Without a user, the approver has to see exactly what is merged.
                self.project.drop_file(id, "decision.md");
                return self.begin(id, "approve");
            }
        }
        let head = git::head(&dir)?;
        if self.project.run(id)?["checked"] != head.as_str() {
            self.edit(id, |run| run["checking"] = json!(head))?;
            return self.begin(id, "checks");
        }
        self.publish(id)?;
        let mut no = rules::may_merge(&self.facts(id)?);
        if !user && watch::new_comments(self, id)? {
            no.push("A new comment came in.".into());
        }
        if !no.is_empty() {
            return self.human(id, "pr", &no.join(" "));
        }
        let number = github::number(text(&self.job(id)?, "pr")).ok_or("The job has no PR.")?;
        self.project.log(id, json!({ "merge": number, "commit": head, "by": if user { "the user's approval" } else { "the approver" } }))?;
        self.edit(id, |run| run["merging"] = json!(head))?;
        let tried = github::run(&dir, &["pr", "merge", &number.to_string(), "--repo", &repo, "--squash", "--match-head-commit", &head])?;
        for _ in 0..5 {
            if github::pr(&self.project.root, &repo, number, "state")?["state"] == "MERGED" {
                follow::start(self, id, number)?;
                return self.merged(id);
            }
            if !tried.ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        self.edit(id, |run| forget(run, &["merging"]))?;
        let why = if tried.ok() { "It may wait in a merge queue.".into() } else { tried.reason() };
        self.human(id, "pr", &format!("GitHub didn't merge it. {why}"))
    }

    /// Cleans up after a merge. Work that isn't in the PR stays.
    pub fn merged(&mut self, id: &str) -> Result<()> {
        let (root, dir, repo, branch) = (self.project.root.clone(), self.worktree(id), self.repo()?, format!("factory/{id}"));
        let job = self.job(id)?;
        let number = github::number(text(&job, "pr")).ok_or("The job has no PR.")?;
        let head = github::pr(&root, &repo, number, "headRefOid")?["headRefOid"].as_str().unwrap_or("").to_string();
        git::out(&root, &["fetch", "-q", "origin", &format!("pull/{number}/head")])?;
        let mut left = String::new();
        if dir.exists() {
            if git::clean(&dir)? && git::contains(&dir, "HEAD", &head)? {
                let gone = git::run(&root, &["worktree", "remove", &dir.display().to_string()])?;
                if !gone.ok() {
                    left = format!(" Its worktree is still there: {}", gone.reason());
                }
            } else {
                left = format!(" Its worktree has work that isn't in the PR, so it stays: {}", dir.display());
            }
        }
        if left.is_empty() {
            let _ = git::run(&root, &["branch", "-q", "-D", &branch]);
            // Someone may have pushed after the merge.
            if git::remote_head(&root, "origin", &branch)?.as_deref() == Some(&head) {
                let _ = git::run(&root, &["push", "-q", "origin", "--delete", &branch]);
            }
        }
        self.project.change("stop", id, "merged", &[])?;
        self.edit(id, |run| *run = json!({ "step": null }))?;
        if let Some(line) = job["backlog"].as_str() {
            tickets::tick(&self.project, line)?;
        }
        let url = text(&job, "pr").to_string();
        self.tell(id, format!("{} is merged: {url}{left}", clean(text(&job, "title"))));
        if let Err(e) = tickets::update(self, id, "done") {
            self.tell(id, format!("The ticket of {id} couldn't be updated: {e}"));
        }
        Ok(())
    }

    // ---- What the user asks for ----------------------------------------------------------------

    pub fn need(&self, id: &str, command: &str) -> Result<Value> {
        let job = self.job(id)?;
        let can = self.project.commands(&self.project.board()?, &job);
        if can.contains(&command) {
            return Ok(job);
        }
        let hint = if can.is_empty() { String::new() } else { format!(" It takes: {}.", can.join(", ")) };
        fail(format!("{} is in {} {}, so it can't take {command} now.{hint}", shown(id), text(&job, "stage"), text(&job, "reason")).replace("  ", " ").replace(" ,", ","))
    }

    /// The user's approval. Without proof that a person gave it, nothing happens.
    pub fn approve(&mut self, id: &str) -> Result<()> {
        if self.project.is_merging(&self.job(id)?) {
            // A second one must not count later, if this merge fails.
            while project::take_proof(&self.project, "approve", id)? {}
            return fail(format!("{id} is approved already. The factory is checking and merging it."));
        }
        let job = self.need(id, "approve")?;
        if !project::take_proof(&self.project, "approve", id)? {
            return fail(format!(
                "There is no sign that the user approved {id}. Only they can: with /factory:approve {id}, typed by them, or with the button in the app."
            ));
        }
        if watch::is_on(self, id)? {
            watch::end(self, id, "stopped", "")?;
        }
        self.project.log(id, json!({ "approved": "by the user" }))?;
        let stuck = job["reason"] == "review";
        self.edit(id, |run| {
            run["user"] = json!(true);
            run["stuck"] = json!(stuck);
            run["checked"] = Value::Null;
            use_up_approval(run);
            run["step"] = json!("merge");
        })?;
        self.project.change("set", id, "", &[("note", "You approved it. The factory is checking and merging it.")])?;
        Ok(())
    }

    fn add_feedback(&self, id: &str, what: &str, words: &str) -> Result<()> {
        let before = self.project.read(id, "feedback.md").unwrap_or_default();
        self.project.save(id, "feedback.md", &format!("{before}\n## {what}, {}\n\n{}\n", time::now_text(), words.trim()))
    }

    pub fn answer(&mut self, id: &str, words: &str) -> Result<()> {
        let job = self.need(id, "answer")?;
        if words.trim().is_empty() && job["ticket"].is_null() {
            return fail("There is no answer. Its questions are in intake.md.");
        }
        if !words.trim().is_empty() {
            self.add_feedback(id, "Answer", words)?;
        }
        self.project.drop_file(id, "intake.md");
        if !job["ticket"].is_null()
            && let Err(e) = tickets::save(self, id)
        {
            self.tell(id, format!("The ticket couldn't be read again, so its old text counts: {e}"));
        }
        self.begin(id, "intake")
    }

    pub fn rework(&mut self, id: &str, words: &str) -> Result<()> {
        self.need(id, "rework")?;
        if words.trim().is_empty() {
            return fail("There is no feedback.");
        }
        if watch::is_on(self, id)? {
            watch::end(self, id, "stopped", "")?;
        }
        self.add_feedback(id, "Feedback", words)?;
        // Move the old verdicts away, so that they can't count.
        let folder = self.project.job(id);
        let n = (1..).find(|n| !folder.join(format!("attempt-{n}")).exists()).unwrap_or(1);
        let old = folder.join(format!("attempt-{n}"));
        for entry in std::fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("round-") || name == "decision.md" {
                project::make_dir(&old)?;
                std::fs::rename(entry.path(), old.join(&name)).map_err(|e| e.to_string())?;
            }
        }
        self.project.change("stop", id, "queued", &[("rounds", "[]")])?;
        self.edit(id, |run| {
            run["fix"] = json!("feedback");
            run["user"] = json!(false);
            run["stuck"] = json!(false);
            run["watched"] = json!(false);
            run["reviewed"] = Value::Null;
            run["conflict_rounds"] = json!(0);
            use_up_approval(run);
        })?;
        self.close_conflict(id)?;
        let step = if self.worktree(id).exists() {
            "build"
        } else if self.project.job(id).join("spec.md").exists() {
            "worktree"
        } else {
            self.project.drop_file(id, "intake.md");
            "intake"
        };
        self.wait_or_go(id, step)
    }

    /// What pause and stop share: ends the watch, and has the session stop the job's agents.
    fn halt(&mut self, id: &str) -> Result<()> {
        if watch::is_on(self, id)? {
            watch::end(self, id, "stopped", "")?;
        }
        // An approval that wasn't used yet must not count later.
        while project::take_proof(&self.project, "approve", id)? {}
        for target in [id.to_string(), format!("{id} end")] {
            while project::take_proof(&self.project, "talk", &target)? {}
        }
        let run = self.project.run(id)?;
        // Before the agents are forgotten, so that a second try still knows them if this fails.
        if run["step"] == "checks" && self.worktree(id).exists() {
            self.tidy(id)?;
        }
        let mut gone = Vec::new();
        for (step, agent) in run["agents"].as_object().into_iter().flatten() {
            // `builder` only repeats `build` or `fix`. Only the session that started an agent can stop it.
            if step != "builder" && agent["session"] == self.session.as_str() {
                self.once.push(json!({ "do": "stop-agent", "job": id, "to": agent["agent"] }));
                gone.push(step.as_str());
                if step == "build" || step == "fix" {
                    gone.push("builder"); // a stopped agent gets no more work, so the next build starts a new one
                }
            }
        }
        self.edit(id, |run| forget(&mut run["agents"], &gone))?;
        if self.talk_of(&self.job(id)?)?.is_some() {
            self.project.change("set", id, "", &[("note", "null")])?;
        }
        self.edit(id, forget_talk)
    }

    // ---- Talks ---------------------------------------------------------------------------------

    /// The open talk of a job. One on a job that someone moved by hand doesn't count.
    fn talk_of(&self, job: &Value) -> Result<Option<Value>> {
        let talk = self.project.run(text(job, "id"))?["talk"].clone();
        Ok(Some(talk).filter(|t| t.is_object() && ACTIVE.contains(&text(job, "stage"))))
    }

    /// Tells a session once that the talk belongs to another one, which may be closed.
    fn tell_cut_off(&mut self, id: &str, talk: &Value) -> Result<()> {
        if talk["session"] == self.session.as_str() || talk["told"] == self.session.as_str() {
            return Ok(());
        }
        let session = self.session.clone();
        self.edit(id, |run| run["talk"]["told"] = json!(session))?;
        self.tell(id, format!("Your talk with the {} of {id} was cut off. {}", who(text(talk, "step")), other_session(id)));
        Ok(())
    }

    /// Interrupts the agent of a job, so that the user can talk with it. The job stays where it is.
    pub fn talk(&mut self, id: &str) -> Result<()> {
        if !project::take_proof(&self.project, "talk", id)? {
            return fail(format!("There is no sign that the user wants to talk. Only they can start it: with /factory:talk {}, typed by them.", shown(id)));
        }
        let job = self.job(id)?;
        if job["external"] == true {
            return fail(format!("The factory didn't open the PR of {id}, so you can't talk with its agents."));
        }
        if watch::is_on(self, id)? {
            return fail(format!("{id} is being watched, and the fix of a watched PR can't be interrupted. /factory:watch {id} stop ends the watch."));
        }
        if !ACTIVE.contains(&text(&job, "stage")) {
            return fail(format!("{id} is {}, so no agent works on it now.", text(&job, "stage")));
        }
        let step = self.step(id, &job)?.unwrap_or_default();
        if !rules::can_talk(&step) {
            return fail(format!(
                "{id} is in {}, but no agent that takes a talk is at work. You can only talk with intake, the planner and the builder.",
                text(&job, "stage")
            ));
        }
        for other in board::jobs(&self.project.board()?) {
            let Some(talk) = self.talk_of(other)? else { continue };
            let name = text(other, "id");
            let end = if talk["session"] == self.session.as_str() { format!("End it with /factory:talk {name} end.") } else { other_session(name) };
            return fail(format!("There is already a talk with the {} of {name}, and only one can be open. {end}", who(text(&talk, "step"))));
        }
        let agent = self.project.run(id)?["agents"][&step].clone();
        let Some(to) = agent["agent"].as_str() else {
            return fail(format!("No {} is at work on {id} yet, so there is nobody to talk with. Try again in a moment.", who(&step)));
        };
        if agent["session"] != self.session.as_str() {
            return fail(format!("Another session started the {} of {id}, and only that session can talk with it.", who(&step)));
        }
        // What an earlier command left must not end this talk, or count as decided in it.
        while project::take_proof(&self.project, "talk", &format!("{id} end"))? {}
        self.project.take_inbox(&format!("{id}.md"));
        self.edit(id, |run| run["talk"] = json!({ "step": step, "agent": to, "session": self.session }))?;
        self.project.change("set", id, "", &[("note", &format!("You are talking with its {}.", who(&step)))])?;
        let place = if step == "build" { format!(" Its work so far is in {}.", self.worktree(id).display()) } else { String::new() };
        self.tell(id, format!("You are talking with the {} of {id}.{place} To let it go on, type /factory:talk {id} end.", who(&step)));
        self.once.push(json!({ "do": "interrupt", "job": id, "step": step, "to": to, "prompt": TALK }));
        Ok(())
    }

    /// Ends a talk, and lets the same agent go on. The words are what the user decided.
    pub fn end_talk(&mut self, id: &str, words: &str) -> Result<()> {
        if !project::take_proof(&self.project, "talk", &format!("{id} end"))? {
            return fail(format!("There is no sign that the user ended the talk. Only they can: with /factory:talk {} end, typed by them.", shown(id)));
        }
        let job = self.job(id)?;
        let Some(talk) = self.talk_of(&job)? else {
            return fail(format!("There is no open talk with an agent of {id}."));
        };
        if talk["session"] != self.session.as_str() {
            return fail(format!("This talk belongs to another session. {}", other_session(id)));
        }
        let step = text(&talk, "step");
        let mut prompt = "GO ON. The user ended the talk. Continue the same step from where you stopped, and don't start over. A command that was cut off may have to run again. All your earlier instructions hold again, and the limits of the talk don't. Finish your files as usual.".to_string();
        if !words.trim().is_empty() {
            self.add_feedback(id, "Talk", words)?;
            let file = self.project.job(id).join("feedback.md");
            prompt = format!(
                "{prompt}\nFirst read the new entry at the end of {}. It is what the user decided in the talk, and it wins over the spec and the request.",
                file.display()
            );
        }
        // `next` would take a finished intake.md as the result, before the agent has gone on.
        if step == "intake" && self.intake_is_finished(id) {
            self.project.drop_file(id, "intake.md");
            prompt = format!("{prompt}\nYour intake.md was removed, because the talk came after it. Write it again.");
        }
        self.edit(id, |run| forget(run, &["talk"]))?;
        self.project.change("set", id, "", &[("note", "null")])?;
        self.once.push(json!({ "do": "go-on", "job": id, "step": step, "to": talk["agent"], "prompt": prompt }));
        Ok(())
    }

    /// Takes a job out of the loop, and notes in `run.json` how it gets back.
    pub fn pause(&mut self, id: &str) -> Result<()> {
        self.need(id, "pause")?;
        self.halt(id)?;
        let job = self.job(id)?; // the end of a watch changes its note
        let stage = text(&job, "stage");
        let step = self.step(id, &job)?;
        let merging = matches!(step.as_deref(), Some("merge" | "checks"));
        let approved = stage == "needs-human" && merging;
        let old = if approved { json!("You paused it before it was merged, so approve it again.") } else { job["note"].clone() };
        let note = match old.as_str() {
            Some(old) if approved => old.to_string(),
            Some(old) if stage == "needs-human" => format!("You paused it {}. {old}", during(stage)),
            _ => format!("You paused it {}.", during(stage)),
        };
        // First this and then the board, so that a paused job always knows its way back.
        self.edit(id, |run| {
            run["paused"] = json!({ "stage": stage, "reason": job["reason"], "note": old });
            run["step"] = json!(step);
            if approved {
                // The branch could change meanwhile, so the approval is used up.
                run["step"] = Value::Null;
                run["user"] = json!(false);
                run["checked"] = Value::Null;
            } else if ACTIVE.contains(&stage) {
                run["resume"] = json!(true);
                if merging {
                    run["step"] = json!("approve"); // the merge has no stage of its own to come back to
                }
            }
        })?;
        self.project.change("stop", id, "paused", &[("note", &one_line(&note, "You paused it."))])?;
        self.tell(id, format!("{} is paused. Go on with /factory:resume {id}.", clean(text(&job, "title"))));
        Ok(())
    }

    /// Puts a paused job back to where it was.
    pub fn resume(&mut self, id: &str) -> Result<()> {
        let job = self.need(id, "resume")?;
        while project::take_proof(&self.project, "approve", id)? {} // typed while it was paused
        let run = self.project.run(id)?;
        let before = &run["paused"];
        let note = before["note"].as_str().filter(|n| !n.is_empty()).unwrap_or("null");
        match text(before, "stage") {
            "needs-human" => {
                let reason = before["reason"].as_str().unwrap_or("problem");
                self.project.change("stop", id, "needs-human", &[("reason", reason), ("note", note)])?;
            }
            "ready" => self.project.change("stop", id, "ready", &[("note", note)]).map(drop)?,
            // Someone set the stage by hand.
            "" if job["revert"].is_string() => {
                self.edit(id, |run| run["step"] = Value::Null)?;
                self.project.change("stop", id, "needs-human", &[("reason", "pr"), ("note", "It was paused by hand. No reviewer looked at it.")])?;
            }
            "" if run["step"].is_null() => {
                let note = "It was paused by hand, so the factory doesn't know where to go on.";
                self.project.change("stop", id, "needs-human", &[("reason", "problem"), ("note", note)])?;
            }
            "" => {
                self.edit(id, |run| {
                    run["resume"] = json!(true);
                    if run["step"] == "merge" || run["step"] == "checks" {
                        run["step"] = json!("approve");
                        run["user"] = json!(false);
                        run["checked"] = Value::Null;
                    }
                })?;
                self.project.change("stop", id, "queued", &[])?;
            }
            _ => self.project.change("stop", id, "queued", &[("note", note)]).map(drop)?,
        }
        self.edit(id, |run| forget(run, &["paused"]))?;
        self.promote()?; // now, so that the user hears if it has to wait
        let (title, now) = (clean(text(&job, "title")), self.job(id)?);
        let say = match (text(&now, "stage"), now["waitsFor"].as_str()) {
            ("needs-human", _) if text(&now, "note").is_empty() => format!("{title} waits for you again."),
            ("needs-human", _) => format!("{title} waits for you again: {}", text(&now, "note")),
            ("ready", _) if self.starts_by_itself(id)? => format!("{title} is ready again. It starts when a slot is free."),
            ("ready", _) => format!("{title} is ready again. {}", self.how_to_start(id)),
            ("queued", Some(other)) => format!("{title} is queued. It goes on when {other} is done, since both change the same files."),
            ("queued", None) => format!("{title} is queued. It goes on when a slot is free."),
            _ => format!("{title} goes on."),
        };
        self.tell(id, say);
        Ok(())
    }

    /// Ends a job for good. Nothing is deleted or closed.
    pub fn stop(&mut self, id: &str) -> Result<()> {
        self.need(id, "stop")?;
        self.halt(id)?;
        let job = self.job(id)?;
        self.project.change("stop", id, "stopped", &[("note", &format!("You stopped it {}.", during(text(&job, "stage"))))])?;
        self.edit(id, |run| {
            run["step"] = Value::Null;
            run["user"] = json!(false);
            forget(run, &["agents", "paused", "resume"]);
        })?;
        let mut left = Vec::new();
        let (dir, branch) = (self.worktree(id), format!("factory/{id}"));
        if dir.exists() {
            left.push(format!("the worktree {}", dir.display()));
        }
        if git::yes(&self.project.root, &["show-ref", "-q", "--verify", &format!("refs/heads/{branch}")])? {
            left.push(format!("the branch {branch}"));
        }
        if let Some(pr) = job["pr"].as_str() {
            left.push(format!("the PR {pr}"));
        }
        if let Some(ticket) = job["ticket"]["id"].as_str() {
            left.push(format!("the ticket {}", clean(ticket)));
        }
        let left = if left.is_empty() { String::new() } else { format!("\nThis stays: {}.", left.join(", ")) };
        let other = ["revert", "fixes"].into_iter().find_map(|field| Some((if field == "revert" { "revert" } else { "fix" }, job[field].as_str()?)));
        let again = match other {
            Some((command, other)) => {
                while project::take_proof(&self.project, command, other)? {} // a new one needs a new command
                let board = self.project.board()?;
                if !self.is_broken(other) {
                    "The base branch passes again without it.".into()
                } else if self.project.commands(&board, &self.job(other)?).contains(&command) {
                    format!("/factory:{command} {other} makes a new one.")
                } else {
                    board::still_open(&board, other).unwrap_or_default()
                }
            }
            None => "/factory:run starts the work again, as a new job.".into(),
        };
        self.tell(id, format!("{} is stopped for good. {again}{left}", clean(text(&job, "title"))));
        Ok(())
    }

    /// Starts a job that automatic intake took in, for the user or with `next: auto`.
    pub fn start_auto(&mut self, id: &str) -> Result<()> {
        self.project.change("set", id, "", &[("auto", "false")])?;
        let job = self.job(id)?;
        if job["stage"] == "ready" {
            tickets::update(self, id, "start")?;
            self.begin(id, "plan")?;
        }
        Ok(())
    }

    /// An id that no job, folder or branch has.
    pub fn new_id(&self, title: &str) -> Result<String> {
        let (all, slug) = (self.project.board()?, crate::text::slug(title));
        for n in 1..1000 {
            let id = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };
            let folder = self.project.job(&id).exists() || self.worktree(&id).exists();
            let branch = git::yes(&self.project.root, &["show-ref", "-q", "--verify", &format!("refs/heads/factory/{id}")])?;
            if board::job(&all, &id).is_none() && !folder && !branch {
                return Ok(id);
            }
        }
        fail("No free id for this job.")
    }

    /// Creates a job from the user's words.
    pub fn add(&mut self, title: &str, request: &str, backlog: Option<&str>) -> Result<String> {
        let title = one_line(title, "");
        if title.is_empty() || request.trim().is_empty() {
            return fail("A job needs a title and a description.");
        }
        let id = self.new_id(&title)?;
        self.project.save(&id, "request.md", request)?;
        let mut pairs = vec![("title", title.as_str())];
        pairs.extend(backlog.map(|line| ("backlog", line)));
        self.project.change("add", &id, "", &pairs)?;
        Ok(id)
    }

    /// Does what the user asked for in the app.
    fn requests(&mut self) -> Result<()> {
        let path = self.project.path("requests.json");
        let all = project::requests(&self.project)?;
        if all.is_empty() {
            return Ok(());
        }
        for (i, r) in all.iter().enumerate() {
            let (command, target, words) = (text(r, "command"), text(r, "target"), text(r, "text"));
            // Take it off the list first: a request that is cut off must not run twice.
            project::write_json(&path, &json!(all[i + 1..]))?;
            let done = match command {
                "approve" => self.approve(target),
                "rework" => self.rework(target, words),
                "answer" => self.answer(target, words),
                "pause" => self.pause(target),
                "resume" => self.resume(target),
                "stop" => self.stop(target),
                "revert" => follow::revert(self, target),
                "fix" => follow::fix(self, target, words),
                "start" => self.need(target, "start").and_then(|_| self.start_auto(target)),
                "run" => self.add(target, words, None).map(drop),
                // Older apps don't say how many.
                "next" if words.is_empty() => tickets::take(self, 1),
                "next" => tickets::how_many(words).and_then(|n| tickets::take(self, n)),
                "intake" => tickets::intake(self),
                "look" => Ok(()), // auto start was turned on, and `next` does the rest
                "watch" => watch::start(self, target),
                "stop-watch" => watch::stop(self, target),
                "review" => review::add(self, target),
                _ => fail("The app asked for something that this version doesn't know."),
            };
            if let Err(e) = done {
                self.tell(target, format!("From the app, {} {}: {e}", shown(command), shown(target)));
            }
        }
        Ok(())
    }
}

/// Forgets the agents of a finished step. The builder can be resumed later.
fn keep_builder(run: &mut Value) {
    if let Some(agents) = run["agents"].as_object_mut() {
        agents.retain(|name, _| name == "builder");
    }
}

/// The round of a key in `agents.json`, such as `round-1/review-code`.
pub(crate) fn round_of(key: &str) -> Option<usize> {
    key.strip_prefix("round-")?.split('/').next()?.parse().ok()
}

/// Forgets a talk that isn't ended, and its agent, which still waits for the end.
fn forget_talk(run: &mut Value) {
    let step = text(&run["talk"], "step").to_string();
    if !step.is_empty() {
        forget(&mut run["agents"], &[&step, if step == "build" { "builder" } else { "" }]);
    }
    forget(run, &["talk"]);
}

/// The agent of a step that can take a talk, for a message.
fn who(step: &str) -> &'static str {
    match step {
        "intake" => "intake agent",
        "plan" => "planner",
        _ => "builder",
    }
}

fn other_session(id: &str) -> String {
    format!(
        "Only the session that started it can end it, with /factory:talk {id} end. Or use /factory:pause {id} and then /factory:resume {id}, which run the step again with a new agent. What was decided in the talk isn't noted then."
    )
}

/// The user has decided again since a conflict, so their approval from before it no longer matters.
fn use_up_approval(run: &mut Value) {
    if let Some(conflict) = run.get_mut("conflict") {
        forget(conflict, &["approved"]);
    }
}

fn forget(from: &mut Value, keys: &[&str]) {
    if let Some(map) = from.as_object_mut() {
        map.retain(|key, _| !keys.contains(&key.as_str()));
    }
}

/// Where a job was, for a note such as "You paused it in building."
fn during(stage: &str) -> String {
    match stage {
        "needs-human" => "while it waited for you".into(),
        "queued" | "ready" | "paused" => format!("while it was {stage}"),
        _ => format!("in {stage}"),
    }
}

/// The paths under `## Files` in a spec.
pub fn files(spec: &str) -> Vec<String> {
    let part = section(spec, "## Files").unwrap_or_default();
    part.lines().filter_map(|l| l.trim().strip_prefix("- ")).map(|l| l.trim().trim_matches('`').to_string()).filter(|l| !l.is_empty()).collect()
}

/// What the board says about conflicts that the user has to look at. The reason comes first, and the paths get the room
/// that is left. `conflict.md` has all of both.
fn conflict_note(base: &str, why: &str, left: &str, paths: &[String]) -> String {
    let end = format!("{left} Use rework to say what to do.");
    let start = format!("It has conflicts with {base}.");
    let elsewhere = " The files are in conflict.md.";
    let size = |t: &str| t.chars().count();
    let mut why = one_line(why, "");
    let room = NOTE_SIZE.saturating_sub(size(&start) + size(&end) + size(elsewhere) + 1);
    if size(&why) > room {
        let part: String = why.chars().take(room.saturating_sub(1)).collect();
        why = format!("{}…", part.rsplit_once(' ').map_or(part.as_str(), |(words, _)| words));
    }
    let note = format!("{start} {why}{end}");
    // As many whole paths as fit, but at most three.
    let list = (1..=paths.len().min(3)).rev().map(|n| {
        let more = if paths.len() > n { ", and more" } else { "" };
        format!(" Files: {}{more}.", paths[..n].iter().map(|p| clean(p)).collect::<Vec<_>>().join(", "))
    });
    let files = list.into_iter().find(|l| size(&note) + size(l) <= NOTE_SIZE).unwrap_or(elsewhere.into());
    note + &files
}

/// The most characters that a note on the board has.
const NOTE_SIZE: usize = 400;

/// Text for one line on the board. `null` would clear the field.
pub fn one_line(text: &str, empty: &str) -> String {
    let line = clean(text).split_whitespace().collect::<Vec<_>>().join(" ");
    let line: String = line.chars().take(NOTE_SIZE).collect();
    if line.is_empty() || line == "null" { empty.to_string() } else { line }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_about_conflicts_keeps_the_reason() {
        let paths = |n: usize| -> Vec<String> { (0..n).map(|i| format!("src/main/java/com/acme/billing/InvoiceService{i}.java")).collect() };
        let note = conflict_note("main", "Red or blue?", " It is in the branch x.", &["a.txt".into()]);
        assert_eq!(note, "It has conflicts with main. Red or blue? It is in the branch x. Use rework to say what to do. Files: a.txt.");
        // The paths make room for the reason.
        let why = format!("{}Red or blue?", "The two sides want something else. ".repeat(6));
        let note = conflict_note("main", &why, " It is in the branch x.", &paths(3));
        assert!(note.contains(&why) && note.ends_with("InvoiceService0.java, and more."), "{note}");
        // A reason that is too long by itself shows that it was cut.
        let note = conflict_note("main", &why.repeat(3), " It is in the branch x.", &paths(3));
        assert!(note.contains("… It is in the branch x. Use rework to say what to do. The files are in conflict.md."), "{note}");
        for n in 0..6 {
            for words in 0..500 {
                assert!(conflict_note("main", &"w ".repeat(words), " Left.", &paths(n)).chars().count() <= NOTE_SIZE, "{n} {words}");
            }
        }
    }
}
