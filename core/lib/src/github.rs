//! GitHub, through the user's own `gh`.

use crate::run::Output;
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
