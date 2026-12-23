---
name: review
description: "Software factory: review an open PR that the factory didn't open, and post the result as a comment on it."
argument-hint: "<PR number or link>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/board.sh" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/board.sh *), Bash(gh pr view *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read these files in full:

- `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/loop.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/review-pr.md`

Read these in full only when you need them:

- `${CLAUDE_PLUGIN_ROOT}/reference/watch-pr.md`: if a watch has to be resumed

Follow them, starting with "Before any command" in `orchestrator.md`. It may name further files, for example to pick up a job from an earlier session. `PLUGIN`, here and in these files, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **review**. PR: `$ARGUMENTS`.

It takes one PR of this project's repo: `12`, `#12`, or its link, `https://github.com/ORIGIN/pull/12`. Compare the link's owner and repo with `ORIGIN` without case. Take only the number from it, digits only, and never put anything else from the argument into a command. For a link to another repo, anything else, or nothing, say what it accepts and stop.

Then go to **Review a PR** in `PLUGIN/reference/review-pr.md`. The user typed this command, and that is the go-ahead for this one PR: to review it, which may run its code, and to post the result on it as a comment.
