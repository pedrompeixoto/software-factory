//! The backlog, and the tickets that fill it. GitHub Issues are read here, and the tickets of MCP servers by the session.

use crate::board::{self, text};
use crate::config::Config;
use crate::engine::{Engine, one_line};
use crate::project::{self, Project};
use crate::text::{clean, clean_lines, shown};
use crate::{Result, fail, git, github};
use serde_json::{Value, json};

/// The ticket at the start of a backlog line: `- [ ] [<id>](<url>) <title>`.
pub fn of_line(line: &str) -> Option<(String, String, String)> {
    let rest = line.strip_prefix("- [ ] [").or(line.strip_prefix("- [x] ["))?;
    let (id, rest) = rest.split_once("](")?;
    let (url, title) = rest.split_once(')')?;
    (url.starts_with("https://") && !id.is_empty()).then(|| (id.into(), url.into(), title.trim().into()))
}

pub fn unchecked(backlog: &str) -> Vec<String> {
    backlog.lines().filter(|l| l.starts_with("- [ ] ")).map(|l| l.trim_end().to_string()).collect()
}

/// Ticks a line of the backlog. The rest of the file is the user's.
pub fn tick(project: &Project, line: &str) -> Result<()> {
    let backlog = project.backlog();
    let line = line.strip_prefix("- [ ] ").unwrap_or(line).trim_end();
    let mut found = false;
    let new: Vec<String> = backlog
        .split('\n')
        .map(|l| {
            if !found && l.strip_prefix("- [ ] ").is_some_and(|l| l.trim_end() == line) {
                found = true;
                return l.replacen("- [ ]", "- [x]", 1);
            }
            l.to_string()
        })
        .collect();
    if found { project::write(&project.path("backlog.md"), &new.join("\n")) } else { Ok(()) }
}

fn repo(e: &Engine) -> Result<String> {
    let set = e.config.get("project");
    if set.is_empty() {
        return e.repo();
    }
    if git::valid_repo(set) { Ok(set.to_string()) } else { fail("`project` under `## Tickets` must be owner/repo.") }
}

/// The number of a ticket such as `owner/repo#12`, if it is in the right repo.
fn number(e: &Engine, id: &str) -> Result<u64> {
    let repo = repo(e)?;
    let (of, number) = id.rsplit_once('#').ok_or("That is no GitHub issue.")?;
    if !of.is_empty() && !of.eq_ignore_ascii_case(&repo) {
        return fail(format!("The ticket {} is in another repo than {repo}.", shown(id)));
    }
    number.parse().map_err(|_| format!("{} is no GitHub issue.", shown(id)))
}

/// The arguments of `gh` that list the open tickets which the settings ask for.
pub fn list_args<'a>(config: &'a Config, repo: &'a str) -> Vec<&'a str> {
    let label = config.get("label");
    let mut args =
        vec!["issue", "list", "--repo", repo, "--state", "open", "--label", label, "--search", "sort:created-asc", "--limit", "100", "--json", "number,title,url"];
    if config.only_mine() {
        args.extend(["--assignee", "@me"]);
    }
    args
}

/// Adds new tickets to the end of the backlog. Returns how many, or nothing if the session has to read them first, and then
/// run `command`.
pub fn fill(e: &mut Engine, command: &str) -> Result<Option<usize>> {
    let source = e.config.get("source").to_string();
    let label = e.config.get("label").to_string();
    let found: Vec<(String, String, String)> = match source.as_str() {
        "none" => return Ok(Some(0)),
        "github" => {
            let repo = repo(e)?;
            let list = github::json(&e.project.root, &list_args(&e.config, &repo))?;
            let list = list.as_array().ok_or("`gh issue list` gave no list.")?;
            list.iter().map(|t| (format!("{repo}#{}", t["number"]), text(t, "url").into(), text(t, "title").into())).collect()
        }
        _ => {
            let Some(file) = e.project.take_inbox("tickets.json") else {
                let mine = e.config.only_mine();
                let (whose, unsure) = if mine {
                    (
                        ", that are assigned to the user who is signed in to the MCP server,",
                        " If you can't tell who that user is, write `[]` to the file, and tell the user why.",
                    )
                } else {
                    ("", "")
                };
                let mut action = json!({
                    "do": "list-tickets", "source": source, "project": e.config.get("project"), "label": label,
                    "file": e.project.path("inbox/tickets.json").display().to_string(),
                    "text": format!("List the open tickets that nobody has started{whose} and that have this label, most urgent first, then oldest first. Write them to the file as JSON: [{{\"id\", \"url\", \"title\"}}].{unsure} Then run `{command}`.")
                });
                if mine {
                    action["assignee"] = json!("me");
                }
                e.once.push(action);
                return Ok(None);
            };
            let list: Value = serde_json::from_str(&file).map_err(|_| "tickets.json isn't valid JSON.".to_string())?;
            let list = list.as_array().ok_or("tickets.json must be a list.")?;
            list.iter().map(|t| (text(t, "id").into(), text(t, "url").into(), text(t, "title").into())).collect()
        }
    };
    let (backlog, all) = (e.project.backlog(), e.project.board()?);
    let mut known: Vec<String> = board::jobs(&all).iter().filter_map(|j| j["ticket"]["id"].as_str()).map(str::to_lowercase).collect();
    known.extend(backlog.lines().filter_map(of_line).map(|(id, _, _)| id.to_lowercase()));
    let mut lines = String::new();
    let mut count = 0;
    for (id, url, title) in found {
        let plain = |t: &str| !t.is_empty() && !t.chars().any(|c| c.is_whitespace() || "[]()<>".contains(c));
        if !plain(&id) || !plain(&url) || !url.starts_with("https://") || known.contains(&id.to_lowercase()) {
            continue;
        }
        known.push(id.to_lowercase());
        lines += &format!("- [ ] [{id}]({url}) {}\n", one_line(&title, "Untitled"));
        count += 1;
    }
    if count > 0 {
        let gap = if backlog.ends_with('\n') { "" } else { "\n" };
        project::write(&e.project.path("backlog.md"), &format!("{backlog}{gap}{lines}"))?;
    }
    Ok(Some(count))
}

/// Creates a job for a ticket. Its text is read when intake starts.
fn add_job(e: &mut Engine, (id, url, title): (String, String, String), line: Option<&str>, auto: bool) -> Result<String> {
    let title = one_line(&title, &id);
    let job = e.new_id(&title)?;
    project::make_dir(&e.project.job(&job))?;
    let ticket = json!({ "id": id, "url": url }).to_string();
    let mut pairs = vec![("title", title.as_str()), ("ticket", ticket.as_str()), ("auto", if auto { "true" } else { "false" })];
    pairs.extend(line.map(|l| ("backlog", l)));
    e.project.change("add", &job, "", &pairs)?;
    if e.config.get("source") == "github" {
        if let Err(error) = save(e, &job) {
            e.human(&job, "problem", &format!("Its ticket couldn't be read: {error}"))?;
        }
    } else {
        e.edit(&job, |run| run["step"] = json!("ticket"))?;
    }
    Ok(job)
}

/// If a GitHub ticket is still open, and has the label.
fn look(e: &Engine, id: &str) -> Result<(bool, bool, Value)> {
    let issue = github::json(&e.project.root, &["issue", "view", &number(e, id)?.to_string(), "--repo", &repo(e)?, "--json", "number,title,url,state,labels,assignees"])?;
    let label = e.config.get("label");
    let has = issue["labels"].as_array().is_some_and(|l| l.iter().any(|l| text(l, "name").eq_ignore_ascii_case(label)));
    Ok((issue["state"] == "OPEN", has, issue))
}

/// The GitHub account that is signed in to `gh`.
fn login(e: &Engine) -> Result<String> {
    let why = match github::json(&e.project.root, &["api", "user"]) {
        Ok(user) if !text(&user, "login").is_empty() => return Ok(text(&user, "login").into()),
        Ok(_) => "`gh api user` gave no login.".to_string(),
        Err(why) => why,
    };
    fail(format!("Only tickets that are assigned to you count, but GitHub didn't say who is signed in, so none was taken in: {why}"))
}

/// Automatic intake: fills the backlog, and creates jobs for its new tickets that have the label and, unless
/// `assignee` is `anyone`, are assigned to the user.
pub fn intake(e: &mut Engine) -> Result<()> {
    if e.config.get("source") == "none" {
        return fail("`## Tickets` in .claude/factory.md must name a tool first.");
    }
    // Before the backlog changes, so that a failure leaves nothing behind.
    let me = if e.config.only_mine() && e.config.get("source") == "github" { Some(login(e)?) } else { None };
    let mine =
        |issue: &Value| me.as_ref().is_none_or(|me| issue["assignees"].as_array().is_some_and(|all| all.iter().any(|a| text(a, "login").eq_ignore_ascii_case(me))));
    let Some(_) = fill(e, "factory intake")? else { return Ok(()) };
    let mut new = 0;
    for line in unchecked(&e.project.backlog()) {
        let Some(ticket) = of_line(&line) else { continue };
        if job_of(e, &ticket.0, true)?.is_some() {
            continue;
        }
        if e.config.get("source") == "github" {
            match look(e, &ticket.0) {
                Ok((true, true, issue)) if mine(&issue) => {}
                Ok(_) => continue,
                Err(why) => {
                    e.tell("", format!("Skipped {}: {why}", shown(&ticket.0)));
                    continue;
                }
            }
        }
        add_job(e, ticket, Some(&line), true)?;
        new += 1;
    }
    e.tell(
        "",
        match new {
            0 if e.config.only_mine() => "No new tickets. Only those that are assigned to you count, unless `assignee` is `anyone`.".into(),
            0 => "No new tickets.".into(),
            1 => "Took in 1 new ticket.".into(),
            _ => format!("Took in {new} new tickets."),
        },
    );
    Ok(())
}

/// The job of a ticket. A job that the user stopped counts only with `stopped`.
pub fn job_of(e: &Engine, ticket: &str, stopped: bool) -> Result<Option<Value>> {
    let all = e.project.board()?;
    let mut jobs = board::jobs(&all).iter().filter(|j| stopped || j["stage"] != "stopped");
    Ok(jobs.find(|j| text(&j["ticket"], "id").eq_ignore_ascii_case(ticket)).cloned())
}

/// How many jobs to start, as the user wrote it.
pub fn how_many(words: &str) -> Result<usize> {
    let n = words.trim().parse().ok().filter(|n| (1..=50).contains(n));
    n.ok_or_else(|| "How many must be a number from 1 to 50.".into())
}

/// `/factory:next`: starts the first lines of the backlog that wait.
pub fn take(e: &mut Engine, count: usize) -> Result<()> {
    match fill(e, &format!("factory take {count}")) {
        Ok(None) => return Ok(()),
        Ok(Some(0)) => {}
        Ok(Some(n)) => e.tell("", format!("Added {n} new tickets to the backlog.")),
        Err(why) => e.tell("", format!("Couldn't look for new tickets, so the backlog counts as it is: {why}")),
    }
    let mut started = Vec::new();
    for line in unchecked(&e.project.backlog()) {
        if started.len() == count {
            break;
        }
        let ticket = of_line(&line);
        let all = e.project.board()?;
        let old = board::jobs(&all).iter().find(|j| match &ticket {
            Some((id, _, _)) => text(&j["ticket"], "id").eq_ignore_ascii_case(id),
            None => j["backlog"] == line.as_str(),
        });
        if let Some(old) = old {
            if old["auto"] == true && ["queued", "intake", "ready"].contains(&text(old, "stage")) {
                let id = text(old, "id").to_string();
                e.start_auto(&id)?;
                started.push(id);
            }
            continue;
        }
        let Some(ticket) = ticket else {
            let words = line.trim_start_matches("- [ ] ").trim();
            started.push(e.add(words, words, Some(&line))?);
            continue;
        };
        if e.config.get("source") == "github" {
            match look(e, &ticket.0) {
                Ok((true, _, _)) => {}
                Ok(_) => {
                    tick(&e.project, &line)?;
                    e.tell("", format!("{} is closed already, so its line is ticked.", shown(&ticket.0)));
                    continue;
                }
                Err(why) => {
                    e.tell("", format!("Skipped {}: {why}", shown(&ticket.0)));
                    continue;
                }
            }
        }
        started.push(add_job(e, ticket, Some(&line), false)?);
    }
    if started.is_empty() {
        let mine = if e.config.only_mine() { " that are assigned to you" } else { "" };
        let looked =
            if e.config.get("source") == "none" { String::new() } else { format!(" It also looked for tickets with the label {}{mine}.", e.config.get("label")) };
        e.tell("", format!("The backlog has nothing to start.{looked}"));
    } else {
        e.tell("", format!("Started: {}.", started.join(", ")));
    }
    Ok(())
}

/// `/factory:run` with a ticket: its number, key or link, and more words of the user.
pub fn add(e: &mut Engine, ticket: &str, words: &str) -> Result<()> {
    let source = e.config.get("source").to_string();
    let found = match source.as_str() {
        "none" => return fail("`## Tickets` in .claude/factory.md must name a tool first."),
        "github" => {
            let repo = repo(e)?;
            let id = match ticket.trim_end_matches('/').rsplit_once("/issues/") {
                Some((url, n)) => format!("{}#{n}", git::repo_of(url).ok_or("That link isn't an issue on GitHub.")?),
                None => format!("{repo}#{}", ticket.trim_start_matches('#')),
            };
            let id = format!("{repo}#{}", number(e, &id)?);
            let (open, _, issue) = look(e, &id)?;
            if !open {
                return fail(format!("{id} is closed."));
            }
            (id, text(&issue, "url").to_string(), text(&issue, "title").to_string())
        }
        _ => {
            let Some(file) = e.project.take_inbox("ticket.json") else {
                e.once.push(json!({
                    "do": "read-ticket", "source": source, "ticket": clean(ticket), "file": e.project.path("inbox/ticket.json").display().to_string(),
                    "text": "Read this ticket with the MCP server, and write it to the file as JSON: {\"id\", \"url\", \"title\"}. Then run the same factory command again."
                }));
                return Ok(());
            };
            let t: Value = serde_json::from_str(&file).map_err(|_| "ticket.json isn't valid JSON.".to_string())?;
            (text(&t, "id").to_string(), text(&t, "url").to_string(), text(&t, "title").to_string())
        }
    };
    // The user asks for this ticket again, so a job of it that they stopped doesn't count.
    if let Some(old) = job_of(e, &found.0, false)? {
        let id = text(&old, "id").to_string();
        if old["auto"] != true || !["queued", "intake", "ready"].contains(&text(&old, "stage")) {
            return fail(format!("That ticket already has the job {id}, in {}.", text(&old, "stage")));
        }
        if words.trim().is_empty() {
            return e.start_auto(&id);
        }
        e.project.save(&id, "request.md", words)?;
        e.project.drop_file(&id, "intake.md");
        e.project.change("set", &id, "", &[("auto", "false")])?;
        return e.begin(&id, "intake");
    }
    let line = unchecked(&e.project.backlog()).into_iter().find(|l| of_line(l).is_some_and(|(id, _, _)| id.eq_ignore_ascii_case(&found.0)));
    let id = add_job(e, found, line.as_deref(), false)?;
    if words.trim().is_empty() { Ok(()) } else { e.project.save(&id, "request.md", words) }
}

/// Writes `ticket.md`. For GitHub it reads the issue, and otherwise what the session saved in `ticket.json`.
pub fn save(e: &Engine, job: &str) -> Result<()> {
    let ticket = e.job(job)?["ticket"].clone();
    let (id, url) = (text(&ticket, "id").to_string(), text(&ticket, "url").to_string());
    let (title, outside, body) = if e.config.get("source") == "github" {
        let issue = github::json(&e.project.root, &["api", &format!("repos/{}/issues/{}", repo(e)?, number(e, &id)?)])?;
        if !issue["pull_request"].is_null() {
            return fail(format!("{id} is a pull request."));
        }
        let team = ["OWNER", "MEMBER", "COLLABORATOR"].contains(&text(&issue, "author_association"));
        (text(&issue, "title").to_string(), !team, text(&issue, "body").to_string())
    } else {
        let t: Value =
            serde_json::from_str(&e.project.read(job, "ticket.json").ok_or("There is no ticket.json.")?).map_err(|_| "ticket.json isn't valid JSON.".to_string())?;
        (text(&t, "title").to_string(), t["outside"] != false, text(&t, "description").to_string())
    };
    let body = if body.trim().is_empty() { "None.".into() } else { clean_lines(&body.replace('\r', "")) };
    e.project.save(
        job,
        "ticket.md",
        &format!("# {}\n\n- Ticket: {id}\n- Link: {url}\n- Outside author: {}\n\n## Description\n\n{body}\n", one_line(&title, &id), if outside { "yes" } else { "no" }),
    )
}

/// The action that has the session read a ticket from an MCP server.
pub fn read_action(e: &Engine, job: &str) -> Result<Value> {
    Ok(json!({
        "do": "read-ticket", "job": job, "source": e.config.get("source"), "ticket": e.job(job)?["ticket"],
        "file": e.project.job(job).join("ticket.json").display().to_string(),
        "text": "Read this ticket with the MCP server, and write it to the file as JSON: {\"title\", \"outside\": true or false, \"description\": the text word for word}. `outside` is true if it came from outside the organization, or if you can't tell.",
        "then": format!("factory done {job} ticket pass, or fail with the reason in .factory/inbox/{job}.md")
    }))
}

pub fn read_done(e: &mut Engine, job: &str) -> Result<()> {
    let saved = save(e, job);
    e.project.drop_file(job, "ticket.json");
    match saved {
        Ok(()) => e.begin(job, "intake"),
        Err(why) => e.human(job, "problem", &format!("Its ticket couldn't be read: {why}")),
    }
}

/// Moves a ticket on, if the user allowed it.
pub fn update(e: &mut Engine, job: &str, event: &str) -> Result<()> {
    let ticket = e.job(job)?["ticket"].clone();
    if ticket.is_null() || e.config.get("update") != "yes" {
        return Ok(());
    }
    if e.config.get("source") == "github" {
        // GitHub links the PR by itself.
        if event == "done" && look(e, text(&ticket, "id"))?.0 {
            github::out(&e.project.root, &["issue", "close", &number(e, text(&ticket, "id"))?.to_string(), "--repo", &repo(e)?])?;
        }
        return Ok(());
    }
    let what = match event {
        "start" => "Move the ticket to in progress.",
        "pr" => "Comment on the ticket with the link of the PR.",
        _ => "Move the ticket to the status that means finished, never to one such as canceled.",
    };
    let pr = e.job(job)?["pr"].clone();
    e.once.push(json!({ "do": "update-ticket", "job": job, "source": e.config.get("source"), "ticket": ticket, "pr": pr,
        "text": format!("{what} Only move it forward. If you can't tell which status is right, or it fails, tell the user and go on.") }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lines() {
        assert_eq!(of_line("- [ ] [a/b#1](https://x.y/1) A (b) c"), Some(("a/b#1".into(), "https://x.y/1".into(), "A (b) c".into())));
        for line in ["- [ ] Plain", "- [ ] [a](http://x) b", "[a](https://x) b", "- [ ] See [a](https://x)"] {
            assert_eq!(of_line(line), None, "{line}");
        }
        assert_eq!(unchecked("# B\n- [x] a\n- [ ] b\n  - [ ] c\n"), ["- [ ] b"]);
    }

    #[test]
    fn reads_how_many() {
        for (words, n) in [("1", 1), ("50", 50), (" 3 ", 3)] {
            assert_eq!(how_many(words), Ok(n), "{words}");
        }
        for words in ["", " ", "0", "51", "-1", "1.5", "x"] {
            assert_eq!(how_many(words), Err("How many must be a number from 1 to 50.".into()), "{words}");
        }
    }
}
