---
name: intake
description: "Software factory: take in new labelled tickets now. Only for when the user types it or its schedule runs it; never start it for any other reason."
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/board.sh" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/board.sh *), Bash(gh issue list *), Bash(gh issue view *), CronList, CronCreate, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read these files in full:

- `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/tickets.md`

Read these in full only when you need them:

- `${CLAUDE_PLUGIN_ROOT}/reference/loop.md`: when a job goes through step 0

Follow them, starting with "Before any command" in `orchestrator.md`. It may name further files, for example to pick up a job from an earlier session. `PLUGIN`, here and in these files, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **intake**. Go to **Automatic intake** in `PLUGIN/reference/tickets.md`. If `source` is `none` or missing, say that `## Tickets` in `.claude/factory.md` must name a tool first, and stop.

This usually runs on a schedule with nobody watching. Approve, merge and answer nothing, and start no builds. If nothing is new, say so in one short line.
