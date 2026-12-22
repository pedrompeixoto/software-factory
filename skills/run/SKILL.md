---
name: run
description: "Software factory: create a job from a description or a ticket and take it through intake, plan, build, review and approval."
argument-hint: "<description or ticket>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/tickets.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/tickets.py *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **run**. Create one job from this, kept word for word, and run it through the loop:

$ARGUMENTS

If it starts with a ticket's number, key or link (such as `#12`, `ENG-12` or a URL) and `source` under `## Tickets` in `CONFIG` is not `backlog`, the job is that ticket: get it as **Tickets** says and set the job's `ticket` field. The user chose it, so it needs no label. Any words after it are the user's additions, for `request.md`. If the ticket already has a job on the board, say so and stop.

If the source is `backlog` and there is nothing but a ticket reference, say that `## Tickets` in `.claude/factory.md` must name a source first, and stop.

If it is empty, ask for one and stop.
