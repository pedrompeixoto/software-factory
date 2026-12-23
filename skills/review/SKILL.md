---
name: review
description: "Software factory: review an open PR that the factory didn't open, and post the result as a comment on it."
argument-hint: "<PR number or link>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash(gh pr view *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **review**. PR: `$ARGUMENTS`.

It takes one PR of this project's repo: `12`, `#12`, or its link, `https://github.com/ORIGIN/pull/12`. Compare the link's owner and repo with `ORIGIN` without case. Take only the number from it, digits only, and never put anything else from the argument into a command. For a link to another repo, anything else, or nothing, say what it accepts and stop.

Then go to **Review a PR**. The user typed this command, and that is the go-ahead for this one PR: to review it, which may run its code, and to post the result on it as a comment.
