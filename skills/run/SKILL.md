---
name: run
description: "Software factory: create a job from a description or a ticket and take it through intake, plan, build, review and approval."
argument-hint: "<description or ticket>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/board.sh" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/board.sh *), Bash(gh issue list *), Bash(gh issue view *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read these files in full:

- `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/loop.md`

Read these in full only when you need them:

- `${CLAUDE_PLUGIN_ROOT}/reference/tickets.md`: for a ticket, or if `source` names a tool
- `${CLAUDE_PLUGIN_ROOT}/reference/watch-pr.md`: when a PR starts to wait

Follow them, starting with "Before any command" in `orchestrator.md`. It may name further files, for example to pick up a job from an earlier session. `PLUGIN`, here and in these files, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **run**. Create one job from this, kept word for word, and run it through **The loop** in `PLUGIN/reference/loop.md`:

$ARGUMENTS

**A description** is the normal case and needs no ticket, whatever `source` says. Leave the job's `ticket` at `null`, don't look for or create a ticket, and don't check that the ticketing tool is connected. A ticket mentioned in the middle of a description doesn't make it a ticket job.

**A ticket:** if it starts with a ticket's number, key or link (such as `#12`, `ENG-12` or a URL) and `source` under `## Tickets` in `CONFIG` names a tool, the job is that ticket: get it as **Tickets** in `PLUGIN/reference/tickets.md` says and add the job with its `ticket`. If the backlog has a line for it, add that line as `backlog`, so that it is ticked too. It needs no label: the user sent it. Any words after it are the user's additions, for `request.md`. If the ticket already has an `auto` job in `queued`, `intake` or `ready`, start that one: if the user added words, put them in its `request.md` and take it through intake again. If it has any other job on the board, say so and stop.

If `source` is `none` or missing and there is nothing but a ticket reference, say that `## Tickets` in `.claude/factory.md` must name a source first, and stop.

If it is empty, ask for one and stop.
