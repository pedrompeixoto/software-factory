//! What must follow from a result, and what may merge. No side effects, so that every case can be tested.

use crate::board::ACTIVE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Changes,
}

/// What a job does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Ask the same agent once more: its file was missing or not valid.
    Again,
    Plan,
    /// Intake is done, and the user starts it.
    Ready,
    Approve,
    /// Back to the builder with the reviews.
    Fix,
    /// Merge without a human.
    Merge,
    /// Stop for a human: the reason, and what to say if no agent said it.
    Human(&'static str, &'static str),
}

pub const MAX_ROUNDS: usize = 3;

fn again_or(tries: u64, note: &'static str) -> Next {
    if tries < 2 { Next::Again } else { Next::Human("problem", note) }
}

pub fn after_intake(first_line: Option<&str>, auto: bool, tries: u64) -> Next {
    match first_line {
        Some("READY") if auto => Next::Ready,
        Some("READY") => Next::Plan,
        Some("NEEDS INPUT") => Next::Human("input", "It has questions for you."),
        _ => again_or(tries, "Intake gave no valid answer twice."),
    }
}

/// All that decides if a ready job starts without the user.
#[derive(Debug, Clone, Copy)]
pub struct Waiting<'a> {
    /// `next` is `auto`.
    pub auto_next: bool,
    pub stage: &'a str,
    /// Automatic intake took it in, and nobody has started it yet.
    pub auto: bool,
    /// The backlog still has its ticket, on a line that isn't ticked.
    pub listed: bool,
    /// Also if nobody knows who wrote the ticket.
    pub outside_author: bool,
}

pub fn starts_by_itself(w: &Waiting) -> bool {
    w.auto_next && w.stage == "ready" && w.auto && w.listed && !w.outside_author
}

pub fn verdict(first_line: Option<&str>) -> Option<Verdict> {
    match first_line {
        Some("VERDICT: PASS") => Some(Verdict::Pass),
        Some("VERDICT: CHANGES") => Some(Verdict::Changes),
        _ => None,
    }
}

/// If the factory resolves a conflict without the user: once for each commit of the base branch.
/// `tried` is the commit of its last try.
pub fn tries_conflict(tried: Option<&str>, base: &str) -> bool {
    tried != Some(base)
}

/// Only for a round in which all three reviewers gave a verdict. `round` doesn't count those after a conflict.
pub fn after_review(verdicts: [Verdict; 3], round: usize) -> Next {
    if verdicts == [Verdict::Pass; 3] {
        Next::Approve
    } else if round < MAX_ROUNDS {
        Next::Fix
    } else {
        Next::Human("review", "A reviewer still asks for changes after 3 rounds.")
    }
}

/// What the approver wrote, and for which commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub approve: bool,
    pub commit: String,
}

pub fn decision(text: &str) -> Option<Decision> {
    let mut lines = text.lines().map(str::trim_end);
    let approve = match lines.next()? {
        "APPROVE" => true,
        "ESCALATE" => false,
        _ => return None,
    };
    let commit = lines.next()?.strip_prefix("Commit: ")?.trim();
    (commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())).then(|| Decision { approve, commit: commit.into() })
}

/// All that decides if a job may merge.
#[derive(Debug, Clone)]
pub struct Facts {
    pub external: bool,
    /// The user approved this job, by typing the command or with the button.
    pub user: bool,
    pub auto: bool,
    /// The last round, if it is complete.
    pub verdicts: Option<[Verdict; 3]>,
    /// The commit that the round looked at is in the branch.
    pub reviewed: bool,
    /// The job stopped after its last round, and the user approved it in spite of that.
    pub stuck: bool,
    /// The user approved it before its conflicts were resolved, and not since.
    pub approved_before_conflict: bool,
    pub decision: Option<Decision>,
    pub outside_author: bool,
    /// The changed files that are high risk.
    pub high_risk: Vec<String>,
    /// `BASE` is merged in.
    pub up_to_date: bool,
    /// The commit that the checks passed for.
    pub checked: Option<String>,
    pub head: String,
    /// The PR's head on GitHub.
    pub remote_head: Option<String>,
}

/// Names up to three of the changed files that are high risk.
pub fn high_risk_note(files: &[String]) -> String {
    let more = if files.len() > 3 { ", and more" } else { "" };
    format!("It changes high-risk paths: {}{more}.", files[..files.len().min(3)].join(", "))
}

/// The reasons why a job may not merge. Only an empty list lets it.
pub fn may_merge(f: &Facts) -> Vec<String> {
    let mut no = Vec::new();
    let mut need = |ok: bool, why: &str| {
        if !ok {
            no.push(why.to_string());
        }
    };
    let approved = f.decision.as_ref().is_some_and(|d| d.approve && d.commit == f.head);
    need(!f.external, "The factory didn't open this PR, so it never merges it.");
    if f.user {
        need(f.stuck || f.verdicts == Some([Verdict::Pass; 3]), "The last round doesn't have three PASS verdicts.");
        need(f.reviewed, "The branch doesn't contain the commit that was reviewed.");
    } else {
        need(f.auto, "It waits for the user's approval.");
        need(f.verdicts == Some([Verdict::Pass; 3]), "The last round doesn't have three PASS verdicts.");
        need(f.reviewed, "The branch doesn't contain the commit that was reviewed.");
        need(approved, "The approver didn't approve exactly this commit.");
        need(!f.approved_before_conflict, "Its conflicts were resolved after you approved it, so it needs your approval again.");
        need(!f.outside_author, "Someone outside the project wrote the ticket.");
        need(f.high_risk.is_empty(), &high_risk_note(&f.high_risk));
    }
    need(f.up_to_date, "The base branch has new commits that aren't merged in.");
    need(f.checked.as_deref() == Some(f.head.as_str()), "The checks didn't pass for this commit.");
    need(f.remote_head.as_deref() == Some(f.head.as_str()), "The PR's branch on GitHub has another commit than the one that was checked.");
    no
}

/// The commands that make sense for a job now. The app shows a button for each.
pub fn commands(stage: &str, reason: &str, external: bool, watched: bool, auto: bool) -> Vec<&'static str> {
    let mut can = match (external, stage) {
        (true, "watching") => return vec!["stop-watch"],
        (true, "reviewed" | "watched") => return vec!["review", "watch"],
        (true, _) => return vec![],
        (_, "paused") => return vec!["resume", "stop"],
        (_, "ready") => vec!["start"],
        (_, "queued") if auto => vec!["start"],
        (_, "needs-human") => match reason {
            "input" => vec!["answer"],
            "pr" if watched => vec!["approve", "rework", "stop-watch"],
            "pr" => vec!["approve", "rework", "watch"],
            "review" => vec!["approve", "rework"],
            _ => vec!["rework"],
        },
        (_, "queued") => vec![],
        (_, stage) if ACTIVE.contains(&stage) => vec![],
        _ => return vec![],
    };
    can.extend(["pause", "stop"]);
    can
}

/// If the user can interrupt the agent of this step and talk with it. Reviews and the approval stay independent.
pub fn can_talk(step: &str) -> bool {
    ["intake", "plan", "build"].contains(&step)
}

/// How far a watch is, for its problems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ci {
    pub pending: bool,
    /// `gh` says that there are no checks, for the second time for this commit.
    pub known: bool,
    pub mergeable: Option<bool>,
    pub open: usize,
    pub for_human: usize,
    pub on_base: usize,
    pub draft: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Watch {
    Fix,
    Wait,
    Ready,
    NeedsYou,
}

pub fn after_check(ci: &Ci) -> Watch {
    if ci.open > 0 {
        Watch::Fix
    } else if ci.pending || !ci.known || ci.mergeable.is_none() {
        Watch::Wait
    } else if ci.for_human + ci.on_base > 0 || ci.draft || ci.mergeable == Some(false) {
        Watch::NeedsYou
    } else {
        Watch::Ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Verdict::{Changes, Pass};

    #[test]
    fn intake() {
        for (line, auto, tries, next) in [
            (Some("READY"), false, 1, Next::Plan),
            (Some("READY"), true, 1, Next::Ready),
            (None, false, 1, Next::Again),
            (Some("ready"), false, 1, Next::Again),
            (Some("READY, but"), true, 1, Next::Again),
        ] {
            assert_eq!(after_intake(line, auto, tries), next);
        }
        assert!(matches!(after_intake(Some("NEEDS INPUT"), true, 1), Next::Human("input", _)));
        assert!(matches!(after_intake(None, false, 2), Next::Human("problem", _)));
    }

    /// Each case breaks one condition only, and that alone must stop the start.
    #[test]
    fn every_condition_stops_a_start() {
        let good = Waiting { auto_next: true, stage: "ready", auto: true, listed: true, outside_author: false };
        assert!(starts_by_itself(&good));
        for (name, bad) in [
            ("next: ask", Waiting { auto_next: false, ..good }),
            ("queued", Waiting { stage: "queued", ..good }),
            ("paused", Waiting { stage: "paused", ..good }),
            ("has questions", Waiting { stage: "needs-human", ..good }),
            ("not from automatic intake", Waiting { auto: false, ..good }),
            ("not in the backlog", Waiting { listed: false, ..good }),
            ("outside author", Waiting { outside_author: true, ..good }),
        ] {
            assert!(!starts_by_itself(&bad), "{name}");
        }
    }

    #[test]
    fn review() {
        for round in 1..=3 {
            assert_eq!(after_review([Pass; 3], round), Next::Approve);
        }
        for bad in [[Changes, Pass, Pass], [Pass, Changes, Pass], [Pass, Pass, Changes]] {
            assert_eq!(after_review(bad, 1), Next::Fix);
            assert_eq!(after_review(bad, 2), Next::Fix);
            assert!(matches!(after_review(bad, 3), Next::Human("review", _)));
        }
        assert_eq!(verdict(Some("VERDICT: PASS")), Some(Pass));
        assert_eq!(verdict(Some(" VERDICT: PASS")), None);
        assert_eq!(verdict(Some("VERDICT: PASS with notes")), None);
    }

    #[test]
    fn a_conflict_is_tried_once_for_each_base() {
        assert!(tries_conflict(None, "a"));
        assert!(!tries_conflict(Some("a"), "a"));
        assert!(tries_conflict(Some("a"), "b"));
    }

    #[test]
    fn decisions() {
        let hash = "a".repeat(40);
        assert_eq!(decision(&format!("APPROVE\nCommit: {hash}\nwhy")), Some(Decision { approve: true, commit: hash.clone() }));
        assert!(!decision(&format!("ESCALATE\nCommit: {hash}")).unwrap().approve);
        for bad in ["", "APPROVE", "APPROVE\nCommit: abc", "Approve\nCommit: x", &format!("\nAPPROVE\nCommit: {hash}")] {
            assert_eq!(decision(bad), None, "{bad}");
        }
    }

    fn good() -> Facts {
        let head = "a".repeat(40);
        Facts {
            external: false,
            user: false,
            auto: true,
            verdicts: Some([Pass; 3]),
            reviewed: true,
            stuck: false,
            approved_before_conflict: false,
            decision: Some(Decision { approve: true, commit: head.clone() }),
            outside_author: false,
            high_risk: vec![],
            up_to_date: true,
            checked: Some(head.clone()),
            remote_head: Some(head.clone()),
            head,
        }
    }

    /// Each case breaks one rule only, and that alone must stop the merge.
    #[test]
    fn every_merge_rule_stops_a_merge() {
        type Break = fn(&mut Facts);
        let both: [(&str, Break); 9] = [
            ("external", |f| f.external = true),
            ("no round", |f| f.verdicts = None),
            ("changes", |f| f.verdicts = Some([Pass, Pass, Changes])),
            ("not reviewed", |f| f.reviewed = false),
            ("behind", |f| f.up_to_date = false),
            ("not checked", |f| f.checked = None),
            ("checked another", |f| f.checked = Some("b".repeat(40))),
            ("no branch", |f| f.remote_head = None),
            ("pushed since", |f| f.remote_head = Some("b".repeat(40))),
        ];
        let only_auto: [(&str, Break); 7] = [
            ("merge: ask", |f| f.auto = false),
            ("escalated", |f| f.decision.as_mut().unwrap().approve = false),
            ("no decision", |f| f.decision = None),
            ("stale decision", |f| f.decision.as_mut().unwrap().commit = "b".repeat(40)),
            ("approved before a conflict", |f| f.approved_before_conflict = true),
            ("outside author", |f| f.outside_author = true),
            ("high risk", |f| f.high_risk = vec!["scripts/x".into()]),
        ];
        assert_eq!(may_merge(&good()), Vec::<String>::new());
        for (name, change) in both.iter().chain(&only_auto) {
            let mut facts = good();
            change(&mut facts);
            assert_eq!(may_merge(&facts).len(), 1, "auto: {name}");
        }
        for (name, change) in both {
            let mut facts = Facts { user: true, auto: false, decision: None, ..good() };
            assert_eq!(may_merge(&facts), Vec::<String>::new());
            change(&mut facts);
            assert_eq!(may_merge(&facts).len(), 1, "user: {name}");
        }
        for (_, change) in only_auto {
            let mut facts = Facts { user: true, ..good() };
            change(&mut facts);
            assert!(may_merge(&facts).is_empty(), "the user's approval is enough");
        }
    }

    #[test]
    fn names_up_to_three_high_risk_files() {
        let note = |files: &[&str]| high_risk_note(&files.iter().map(|f| f.to_string()).collect::<Vec<_>>());
        assert_eq!(note(&["a"]), "It changes high-risk paths: a.");
        assert_eq!(note(&["a", "b", "c"]), "It changes high-risk paths: a, b, c.");
        assert_eq!(note(&["a", "b", "c", "d"]), "It changes high-risk paths: a, b, c, and more.");
        let facts = Facts { high_risk: vec!["a".into()], ..good() };
        assert_eq!(may_merge(&facts), [note(&["a"])]);
        assert!(may_merge(&Facts { user: true, ..facts }).is_empty());
    }

    #[test]
    fn only_the_user_merges_a_stuck_job() {
        let stuck = Facts { stuck: true, verdicts: Some([Pass, Changes, Pass]), ..good() };
        assert!(!may_merge(&stuck).is_empty());
        assert!(may_merge(&Facts { user: true, ..stuck }).is_empty());
    }

    #[test]
    fn commands_of_every_stage() {
        let own = |stage: &str, reason: &str, watched: bool, auto: bool| commands(stage, reason, false, watched, auto).join(" ");
        for stage in ACTIVE {
            assert_eq!(own(stage, "", false, false), "pause stop", "{stage}");
        }
        for (stage, reason, watched, auto, can) in [
            ("queued", "", false, false, "pause stop"),
            ("queued", "", false, true, "start pause stop"),
            ("ready", "", false, true, "start pause stop"),
            ("needs-human", "input", false, false, "answer pause stop"),
            ("needs-human", "pr", false, false, "approve rework watch pause stop"),
            ("needs-human", "pr", true, false, "approve rework stop-watch pause stop"),
            ("needs-human", "review", false, false, "approve rework pause stop"),
            ("needs-human", "problem", false, false, "rework pause stop"),
            ("paused", "", false, true, "resume stop"),
            ("stopped", "", false, true, ""),
            ("merged", "", false, false, ""),
            ("nonsense", "", false, false, ""),
        ] {
            assert_eq!(own(stage, reason, watched, auto), can, "{stage} {reason}");
        }
        for stage in ACTIVE.iter().chain(&crate::board::RESTING).chain(&["watching"]) {
            let can = commands(stage, "pr", true, false, false);
            assert!(!can.iter().any(|c| ["pause", "resume", "stop"].contains(c)), "the factory didn't open it: {stage}");
        }
    }

    #[test]
    fn only_three_agents_can_take_a_talk() {
        for step in ["intake", "plan", "build"] {
            assert!(can_talk(step), "{step}");
        }
        for step in ["ticket", "worktree", "setup", "review", "review-code", "approve", "merge", "checks", "fix", "x-start", "builder", ""] {
            assert!(!can_talk(step), "{step}");
        }
    }

    #[test]
    fn watch() {
        let ready = Ci { pending: false, known: true, mergeable: Some(true), open: 0, for_human: 0, on_base: 0, draft: false };
        for (ci, next) in [
            (ready, Watch::Ready),
            (Ci { open: 1, pending: true, ..ready }, Watch::Fix),
            (Ci { pending: true, ..ready }, Watch::Wait),
            (Ci { known: false, ..ready }, Watch::Wait),
            (Ci { mergeable: None, ..ready }, Watch::Wait),
            (Ci { for_human: 1, ..ready }, Watch::NeedsYou),
            (Ci { on_base: 1, ..ready }, Watch::NeedsYou),
            (Ci { draft: true, ..ready }, Watch::NeedsYou),
            (Ci { mergeable: Some(false), ..ready }, Watch::NeedsYou),
        ] {
            assert_eq!(after_check(&ci), next, "{ci:?}");
        }
    }
}
