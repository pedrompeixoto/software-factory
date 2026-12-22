---
name: intake
description: "Software factory: take in new labelled tickets now. Only for when the user types it or its schedule runs it; never start it for any other reason."
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/usage.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/usage.py *), Bash(gh issue list *), Bash(gh issue view *), CronList, CronCreate, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **intake**. Go to **Automatic intake**. If `source` is `none` or missing, say that `## Tickets` in `.claude/factory.md` must name a tool first, and stop.

This usually runs on a schedule with nobody watching. Approve, merge and answer nothing, and start no builds. If nothing is new, say so in one short line.
