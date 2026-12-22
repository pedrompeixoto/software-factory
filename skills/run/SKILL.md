---
name: run
description: "Software factory: create a job from a description or a ticket and take it through intake, plan, build, review and approval."
argument-hint: "<description or ticket>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash(gh issue list *), Bash(gh issue view *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **run**. Create one job from this, kept word for word, and run it through the loop:

$ARGUMENTS

**A description** is the normal case and needs no ticket, whatever `source` says. Set the job's `ticket` to `null`, don't look for or create a ticket, and don't check that the ticketing tool is connected. A ticket mentioned in the middle of a description doesn't make it a ticket job.

**A ticket:** if it starts with a ticket's number, key or link (such as `#12`, `ENG-12` or a URL) and `source` under `## Tickets` in `CONFIG` names a tool, the job is that ticket: get it as **Tickets** says and set the job's `ticket` field. If the backlog has a line for it, store that line in `backlog`, so that it is ticked too. It needs the label like any other ticket. Any words after it are the user's additions, for `request.md`. If the ticket already has a job on the board, say so and stop.

If `source` is `none` or missing and there is nothing but a ticket reference, say that `## Tickets` in `.claude/factory.md` must name a source first, and stop.

If it is empty, ask for one and stop.
