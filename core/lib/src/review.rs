//! Reviewing a PR that the factory didn't open. It only reports: nothing is pushed, approved or merged.

use crate::board::{self, text};
use crate::engine::{Engine, one_line};
use crate::project::{self, Project};
use crate::rules::Verdict;
use crate::text::{clean, clean_lines, public, section};
use crate::{Result, config, fail, git, github, watch};
use serde_json::{Value, json};
use std::path::Path;

pub const MARK: &str = "<!-- software-factory -->";
const NO_HOOKS: [&str; 2] = ["-c", "core.hooksPath=/dev/null"];

/// The last job on the board that has this PR.
fn job_with(board: &Value, number: u64) -> Option<&Value> {
    board::jobs(board).iter().rfind(|j| github::number(text(j, "pr")) == Some(number))
}

/// The job that has this PR.
pub fn job_of(e: &Engine, number: u64) -> Result<Option<Value>> {
    Ok(job_with(&e.project.board()?, number).cloned())
}

/// The open PRs that the user can choose to review or watch, the newest first.
pub fn choices(p: &Project) -> Result<Vec<Value>> {
    let repo = git::origin(&p.root)?;
    // Without a limit, `gh` gives only 30.
    let open = github::json(&p.root, &["pr", "list", "--repo", &repo, "--state", "open", "--limit", "1000", "--json", "number,title"])?;
    not_ours(&p.board()?, &open)
}

/// Leaves out the PRs that the factory opened, since `add` refuses them. Titles may come from strangers.
fn not_ours(board: &Value, open: &Value) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for pr in open.as_array().ok_or("`gh pr list` gave no list.")? {
        let number = pr["number"].as_u64().ok_or("`gh pr list` gave a PR without a number.")?;
        if job_with(board, number).is_none_or(|job| job["external"] == true) {
            out.push(json!({ "number": number, "title": one_line(text(pr, "title"), "Untitled") }));
        }
    }
    Ok(out)
}

/// Puts an outside PR on the board, or its old job back.
pub fn open_job(e: &Engine, number: u64, pr: &Value) -> Result<String> {
    let title = one_line(&format!("PR #{number}: {}", text(pr, "title")), "PR");
    if let Some(old) = job_of(e, number)? {
        let id = text(&old, "id").to_string();
        e.project.change("reopen", &id, "", &[("title", &title)])?;
        return Ok(id);
    }
    let id = e.new_id(&format!("pr {number}"))?;
    e.project.change("add", &id, "", &[("title", &title), ("external", "true"), ("branch", "null"), ("pr", text(pr, "url"))])?;
    Ok(id)
}

/// What the user should know before code of the PR runs here.
pub fn warning(number: u64, pr: &Value, what: &str) -> String {
    let fork = if pr["isCrossRepository"] == true { ", from a fork" } else { "" };
    format!("PR #{number} by {}{fork}: {what}", clean(text(&pr["author"], "login")))
}

pub fn add(e: &mut Engine, target: &str) -> Result<()> {
    let repo = e.repo()?;
    let number = github::pr_number(target, &repo)?;
    if let Some(job) = job_of(e, number)? {
        let (id, stage) = (text(&job, "id"), text(&job, "stage"));
        if job["external"] != true {
            return fail(format!("The factory opened that PR itself, for the job {id}."));
        }
        if !["reviewed", "watched"].contains(&stage) {
            let hint = if stage == "watching" { format!(" Stop that first with /factory:watch {number} stop.") } else { String::new() };
            return fail(format!("That PR is {stage} already.{hint}"));
        }
    }
    if !project::take_proof(&e.project, "review", target.trim())? {
        return fail(format!("Reviewing PR #{number} may run its code, so only the user can start it: with /factory:review {number}, typed by them, or in the app."));
    }
    let pr = github::pr(&e.project.root, &repo, number, "number,title,url,state,isDraft,author,isCrossRepository")?;
    if pr["state"] != "OPEN" {
        return fail(format!("PR #{number} isn't open."));
    }
    let id = open_job(e, number, &pr)?;
    e.edit(&id, |run| *run = json!({ "step": "x-start" }))?;
    e.tell(&id, warning(number, &pr, "reviewing it may run its code on this computer, and the result is posted from your account."));
    Ok(())
}

/// Saves the PR's text and commit, so that nobody retypes it.
pub fn save_pr(e: &Engine, id: &str, number: u64) -> Result<(String, String)> {
    let pr = github::json(&e.project.root, &["api", &format!("repos/{}/pulls/{number}", e.repo()?)])?;
    let (base, commit) = (text(&pr["base"], "ref").to_string(), text(&pr["head"], "sha").to_string());
    if !config::valid_branch(&base) {
        return fail("The name of its base branch isn't allowed.");
    }
    if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return fail("GitHub gave no commit for this PR.");
    }
    let from = text(&pr["head"]["repo"], "full_name");
    let fork = if from.is_empty() {
        "yes, since deleted"
    } else if from == text(&pr["base"]["repo"], "full_name") {
        "no"
    } else {
        "yes"
    };
    let author = text(&pr["user"], "login");
    let body = clean_lines(&text(&pr, "body").replace('\r', ""));
    e.project.save(
        id,
        "pr.md",
        &format!(
            "# {}\n\n- PR: {}\n- Author: {} ({})\n- From a fork: {fork}\n- Base: {base}\n- Commit: {commit}\n\n## Description\n\n{}\n",
            one_line(text(&pr, "title"), "Untitled"),
            text(&pr, "html_url"),
            if author.is_empty() { "ghost" } else { author },
            text(&pr, "author_association"),
            if body.trim().is_empty() { "None." } else { body.trim() }
        ),
    )?;
    Ok((base, commit))
}

fn number(e: &Engine, id: &str) -> Result<u64> {
    github::number(text(&e.job(id)?, "pr")).ok_or("The job has no PR.".into())
}

pub fn act(e: &mut Engine, id: &str, step: &str) -> Result<Vec<Value>> {
    match step {
        "x-start" => {
            if let Err(why) = start(e, id) {
                end(e, id, Some(&why))?;
            }
            Ok(vec![])
        }
        "x-setup" => Ok(vec![e.chore(
            id,
            "x-setup",
            e.worktree(id),
            format!(
                "Run the commands under `## Setup` in {}. This may be a stranger's code, so never copy or link the files listed there.",
                e.project.config_path().display()
            ),
        )]),
        _ => {
            let done = comment(e, id);
            end(e, id, done.as_ref().err().map(String::as_str))?;
            Ok(vec![])
        }
    }
}

fn start(e: &mut Engine, id: &str) -> Result<()> {
    let (root, number, repo) = (e.project.root.clone(), number(e, id)?, e.repo()?);
    if github::pr(&root, &repo, number, "state")?["state"] != "OPEN" {
        return fail("The PR isn't open any more, so nothing was reviewed.");
    }
    for old in ["pr.md", "comment.md", "setup.md"] {
        e.project.drop_file(id, old);
    }
    let (base, commit) = save_pr(e, id, number)?;
    git::fetch(&root, &base)?;
    git::out(&root, &["fetch", "-q", "origin", &format!("pull/{number}/head")])?;
    let dir = e.worktree(id);
    remove(&root, &dir)?;
    let path = dir.display().to_string();
    git::out(&root, &[NO_HOOKS[0], NO_HOOKS[1], "worktree", "add", "-q", "--detach", &path, &commit])?;
    e.edit(id, |run| {
        run["base"] = json!(base);
        run["commit"] = json!(commit);
    })?;
    e.begin(id, if e.config.is_empty("## Setup") { "review" } else { "x-setup" })
}

/// Removes a review's worktree. Nothing in it is the user's.
fn remove(root: &Path, dir: &Path) -> Result<()> {
    if dir.exists() { git::out(root, &["worktree", "remove", "--force", &dir.display().to_string()]).map(drop) } else { Ok(()) }
}

pub fn setup_done(e: &mut Engine, id: &str, failed: bool, why: &str) -> Result<()> {
    if failed {
        e.project.save(id, "setup.md", &format!("The setup failed, so the app may not start. {}\n", clean(why)))?;
    }
    e.begin(id, "review")
}

/// The public comment: the verdicts and findings as the reviewers wrote them.
fn comment(e: &mut Engine, id: &str) -> Result<()> {
    let (root, number, repo) = (e.project.root.clone(), number(e, id)?, e.repo()?);
    let round = e.job(id)?["rounds"].as_array().map_or(1, Vec::len);
    let commit = e.project.run(id)?["commit"].as_str().unwrap_or("").to_string();
    let first = format!("Automated review by Software Factory, round {round}, of commit `{commit}`. This is not an approval.");
    // An earlier session may have posted it just before it was cut off.
    let posted = github::list(&root, &format!("repos/{repo}/issues/{number}/comments"))?;
    let old = posted.iter().find(|c| text(c, "body").lines().next() == Some(&first) && text(c, "body").trim_end().ends_with(MARK));
    if let Some(old) = old {
        return e.edit(id, |run| run["comment"] = old["html_url"].clone());
    }
    let verdicts = e.verdicts(id)?.ok_or("A verdict is missing, so nothing was posted.")?;
    let home = std::env::var("HOME").unwrap_or_default();
    let root_text = root.display().to_string();
    let mut body = String::new();
    for optional in [true, false] {
        body = first.clone();
        for (name, file, verdict) in
            [("UI / UX", "review-ui-ux.md", verdicts[0]), ("Security", "review-security.md", verdicts[1]), ("Code", "review-code.md", verdicts[2])]
        {
            let words = e.project.read(id, &format!("round-{round}/{file}")).unwrap_or_default();
            body += &format!("\n\n## {name}: {}", if verdict == Verdict::Pass { "Pass" } else { "Changes suggested" });
            for part in ["Required", "Optional"] {
                let items = section(&words, &format!("## {part}")).filter(|t| !t.is_empty() && (optional || part == "Required"));
                if let Some(items) = items {
                    let items = public(&items, &[&root_text, &home]);
                    body += &format!("\n\n### {part}\n\n{}", if optional { items } else { items.chars().take(18000).collect() });
                }
            }
        }
        if body.len() < 60000 {
            break;
        }
        body += "\n\nThis was shortened, because it was too long.";
    }
    e.project.save(id, "comment.md", &format!("{body}\n\n{MARK}\n"))?;
    if github::pr(&root, &repo, number, "state")?["state"] != "OPEN" {
        return fail("The PR isn't open any more, so nothing was posted.");
    }
    let file = e.project.job(id).join("comment.md").display().to_string();
    let url = github::out(&root, &["pr", "comment", &number.to_string(), "--repo", &repo, "--body-file", &file])?;
    e.edit(id, |run| run["comment"] = json!(url.trim()))
}

pub fn end(e: &mut Engine, id: &str, note: Option<&str>) -> Result<()> {
    let number = number(e, id)?;
    let (root, dir) = (e.project.root.clone(), e.worktree(id));
    let gone = remove(&root, &dir);
    let note = one_line(note.unwrap_or(""), "null");
    e.project.change("stop", id, "reviewed", &[("note", &note)])?;
    let job = e.job(id)?;
    let last = job["rounds"].as_array().and_then(|r| r.last()).cloned().unwrap_or(json!({}));
    let link = e.project.run(id)?["comment"].as_str().unwrap_or("").to_string();
    e.edit(id, |run| *run = json!({ "step": null }))?;
    let chips: Vec<String> = board::REVIEWERS.iter().map(|r| format!("{r} {}", last[*r].as_str().unwrap_or("no verdict"))).collect();
    let mut say = if note == "null" { format!("PR #{number} is reviewed: {}. {link}", chips.join(", ")) } else { format!("PR #{number}: {note}") };
    if let Err(why) = gone {
        say += &format!(" Its worktree is still there: {why}");
    }
    e.tell(
        id,
        format!(
            "{say} The findings are in {}. /factory:review {number} looks at new commits, and /factory:watch {number} fixes its checks, conflicts and comments.",
            e.project.job(id).display()
        ),
    );
    debug_assert!(!watch::is_step("review"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_prs_that_the_factory_did_not_open() {
        let job = |number: u64, external: bool| json!({ "id": "x", "pr": format!("https://github.com/acme/app/pull/{number}"), "external": external });
        // The last job with a number counts, as in `add`.
        let board = json!({ "jobs": [{ "id": "new", "pr": null }, job(8, true), job(7, false), job(5, false), job(5, true), job(4, true), job(4, false)] });
        let pr = |number: u64, title: &str| json!({ "number": number, "title": title });
        let open = json!([pr(9, "New"), pr(8, "<b>Seen</b>"), pr(7, "Ours"), pr(5, "a\n\u{202e}b\u{200b}"), pr(4, "Ours again"), pr(3, " \u{200b}")]);
        assert_eq!(not_ours(&board, &open).unwrap(), [pr(9, "New"), pr(8, "<b>Seen</b>"), pr(5, "a b"), pr(3, "Untitled")]);
        assert_eq!(not_ours(&board, &json!([])).unwrap(), Vec::<Value>::new());
        for wrong in [json!({ "message": "Not Found" }), json!(null), json!([{ "title": "No number" }])] {
            assert!(not_ours(&board, &wrong).is_err(), "{wrong}");
        }
    }
}
