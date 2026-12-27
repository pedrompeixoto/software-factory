//! `git`, with time limits and without a shell.

use crate::config::valid_branch;
use crate::run::Output;
use crate::{Result, fail};
use std::path::Path;

/// Before the arguments of a command that must run no hooks.
pub const NO_HOOKS: [&str; 2] = ["-c", "core.hooksPath=/dev/null"];

pub fn run(dir: &Path, args: &[&str]) -> Result<Output> {
    let limit = if args.iter().any(|a| ["fetch", "push", "ls-remote"].contains(a)) { 120 } else { 60 };
    crate::run::run("git", args, dir, limit, None)
}

/// The output of a command that must work.
pub fn out(dir: &Path, args: &[&str]) -> Result<String> {
    let done = run(dir, args)?;
    if done.ok() {
        return Ok(done.stdout);
    }
    let name = args.iter().find(|a| !a.starts_with('-') && !a.contains('=')).unwrap_or(&"");
    fail(format!("`git {name}` failed: {}", done.reason()))
}

pub fn line(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(out(dir, args)?.trim().to_string())
}

pub fn yes(dir: &Path, args: &[&str]) -> Result<bool> {
    Ok(run(dir, args)?.ok())
}

pub fn head(dir: &Path) -> Result<String> {
    line(dir, &["rev-parse", "HEAD"])
}

pub fn clean(dir: &Path) -> Result<bool> {
    Ok(out(dir, &["status", "--porcelain"])?.is_empty())
}

pub fn contains(dir: &Path, old: &str, new: &str) -> Result<bool> {
    yes(dir, &["merge-base", "--is-ancestor", old, new])
}

pub fn fetch(dir: &Path, branch: &str) -> Result<()> {
    if !valid_branch(branch) {
        return fail(format!("The branch name {} isn't allowed.", crate::text::shown(branch)));
    }
    out(dir, &["fetch", "-q", "origin", &format!("+refs/heads/{branch}:refs/remotes/origin/{branch}")]).map(drop)
}

/// The commit of a branch on the remote, or nothing if there is no such branch.
pub fn remote_head(dir: &Path, remote: &str, branch: &str) -> Result<Option<String>> {
    let text = out(dir, &["ls-remote", remote, &format!("refs/heads/{branch}")])?;
    Ok(text.split_whitespace().next().map(str::to_string))
}

/// The paths that changed since the branch point.
pub fn changed(dir: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let text = out(dir, &["diff", "--name-only", "--no-renames", "-z", &format!("{from}...{to}")])?;
    Ok(text.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
}

/// Merges a branch of the remote. It returns the paths in conflict, and if there are any, nothing has changed.
pub fn merge(dir: &Path, from: &str) -> Result<Vec<String>> {
    let done = run(dir, &["merge", "--no-edit", "--no-gpg-sign", from])?;
    if done.ok() {
        return Ok(vec![]);
    }
    // Each path is there up to three times, one after the other.
    let text = out(dir, &["ls-files", "--unmerged", "-z"])?;
    let mut paths: Vec<String> = text.split('\0').filter_map(|l| l.split_once('\t')).map(|(_, path)| path.to_string()).collect();
    paths.dedup();
    let _ = run(dir, &["merge", "--abort"]);
    if paths.is_empty() { fail(format!("`git merge` failed: {}", done.reason())) } else { Ok(paths) }
}

pub fn merging(dir: &Path) -> Result<bool> {
    yes(dir, &["rev-parse", "-q", "--verify", "MERGE_HEAD"])
}

/// Takes a worktree back to a commit, with no merge in progress. What it had since then stays in a new local branch,
/// whose name is returned. It runs no hooks.
pub fn set_aside(dir: &Path, id: &str, to: &str, message: &str) -> Result<Option<String>> {
    let git = |args: &[&str]| out(dir, &[&NO_HOOKS, args].concat());
    if merging(dir)? || !clean(dir)? {
        git(&["add", "-A"])?;
        git(&["commit", "-q", "--no-verify", "--no-gpg-sign", "--allow-empty", "-m", message])?;
    }
    if head(dir)? == to {
        return Ok(None);
    }
    let n = (1..1000).find(|n| yes(dir, &["show-ref", "-q", "--verify", &format!("refs/heads/factory-dropped/{id}-{n}")]).is_ok_and(|there| !there));
    let branch = format!("factory-dropped/{id}-{}", n.ok_or("Too many dropped fixes.")?);
    git(&["branch", &branch, "HEAD"])?;
    git(&["reset", "-q", "--hard", to])?;
    Ok(Some(branch))
}

/// If every commit of the branch since `from` is one of `mine`, or a clean merge of the base branch.
pub fn only_known(dir: &Path, from: &str, base: &str, mine: &[&str]) -> Result<bool> {
    for line in out(dir, &["log", "--first-parent", "--format=%H %P", &format!("{from}..HEAD")])?.lines() {
        let ids: Vec<&str> = line.split_whitespace().collect();
        if mine.iter().any(|m| ids[0].starts_with(m)) {
            continue;
        }
        // For a merge, this shows only what was resolved by hand.
        let clean = ids.len() == 3
            && contains(dir, ids[2], &format!("origin/{base}"))?
            && out(dir, &["show", "--remerge-diff", "--ignore-submodules=none", "--format=", ids[0]])?.trim().is_empty();
        if !clean {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Commits from `from` back, along the first parents, and `from` itself first.
pub fn history(dir: &Path, from: &str, most: usize) -> Result<Vec<String>> {
    Ok(out(dir, &["rev-list", "--first-parent", &format!("--max-count={most}"), from])?.lines().map(str::to_string).collect())
}

/// `owner/repo` from the address of `origin`, if that is on github.com.
pub fn origin(dir: &Path) -> Result<String> {
    let url = line(dir, &["config", "--get", "remote.origin.url"]).map_err(|_| "There is no remote `origin`.".to_string())?;
    repo_of(&url).ok_or("`origin` isn't a plain owner/repo on github.com.".to_string())
}

pub fn repo_of(url: &str) -> Option<String> {
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => rest.rsplit_once('@').map_or(rest, |(_, r)| r).split_once('/')?,
        None => url.split_once(':')?,
    };
    let host = host.rsplit('@').next()?.split(':').next()?.to_lowercase();
    // The same owner/repo on another host would be someone else's.
    if !["github.com", "www.github.com", "ssh.github.com"].contains(&host.as_str()) {
        return None;
    }
    let path = path.trim_matches('/');
    let repo = path.strip_suffix(".git").unwrap_or(path);
    valid_repo(repo).then(|| repo.to_string())
}

pub fn valid_repo(repo: &str) -> bool {
    let ok = |part: &str| !part.is_empty() && !part.starts_with(['-', '.']) && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    repo.split_once('/').is_some_and(|(owner, name)| ok(owner) && (ok(name) || name.starts_with('.') && ok(&name[1..])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_repo_from_an_address() {
        for url in
            ["git@github.com:acme/app.git", "https://github.com/acme/app", "https://user:token@github.com/acme/app.git", "ssh://git@ssh.github.com:443/acme/app.git"]
        {
            assert_eq!(repo_of(url).as_deref(), Some("acme/app"), "{url}");
        }
        for url in ["git@gitlab.com:acme/app.git", "https://github.com.evil.io/acme/app", "/local/path", "https://github.com/a/b/c", "https://github.com/-a/b"] {
            assert_eq!(repo_of(url), None, "{url}");
        }
    }
}
