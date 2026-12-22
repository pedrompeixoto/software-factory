---
name: next
description: "Software factory: start the next jobs from the backlog, or from GitHub Issues, Linear, Jira or another ticketing tool."
argument-hint: "[n]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/tickets.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/tickets.py *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **next**. How many: `$ARGUMENTS` (1 if empty).

Look at `source` under `## Tickets` in `CONFIG`.

**`backlog`, or no such section:** take that many of the first unchecked `- [ ]` lines of `.factory/backlog.md` that have no job on the board yet, and run them in parallel. Store each line's text in its job's `backlog` field. Change the line to `- [x]` only when that job merges.

**Anything else:** get that many tickets as **Tickets** says, and run them in parallel, each as one job with its `ticket` field set.

If there are none, say so and stop. For tickets, name the project and label that you looked for.
