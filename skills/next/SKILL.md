---
name: next
description: "Software factory: add new tickets to the backlog, if a ticketing tool is set, and start its next jobs."
argument-hint: "[n]"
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

Command: **next**. How many: `$ARGUMENTS` (1 if empty).

1. If `source` under `## Tickets` in `CONFIG` names a tool, fill the backlog from it as **Tickets** in `PLUGIN/reference/tickets.md` says. Tell the user how many tickets were added.
2. Take that many of the first unchecked `- [ ]` lines of `.factory/backlog.md` that have no job on the board yet, or whose job is `auto`, in `queued`, `intake` or `ready`. It doesn't matter if the user or a ticket put them there. Run them in parallel; a job that is `ready` has passed intake and starts at step 1 of **The loop** in `PLUGIN/reference/loop.md`. Add each new job with its line as `backlog`, and for a ticket line also with its `ticket`. Change the line to `- [x]` only when that job merges.

If there are none, say so and stop. If a tool is set, name the project and label that you looked for.
