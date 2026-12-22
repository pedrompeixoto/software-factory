---
name: next
description: "Software factory: add new tickets to the backlog, if a ticketing tool is set, and start its next jobs."
argument-hint: "[n]"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/usage.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/usage.py *), Bash(gh issue list *), Bash(gh issue view *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **next**. How many: `$ARGUMENTS` (1 if empty).

1. If `source` under `## Tickets` in `CONFIG` names a tool, fill the backlog from it as **Tickets** says. Tell the user how many tickets were added.
2. Take that many of the first unchecked `- [ ]` lines of `.factory/backlog.md` that have no job on the board yet, or whose job is `auto`, in `queued`, `intake` or `ready`. It doesn't matter if the user or a ticket put them there. Run them in parallel; a job that is `ready` has passed intake and starts at step 1. Store each line's text in its job's `backlog` field, and for a ticket line also set `ticket`. Change the line to `- [x]` only when that job merges.

If there are none, say so and stop. If a tool is set, name the project and label that you looked for.
