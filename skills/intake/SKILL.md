---
name: intake
description: "Software factory: take in new labelled tickets now. Only for when the user types it or its schedule runs it; never start it for any other reason."
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Run `factory intake`.

Then do the actions that it prints. This usually runs on a schedule with nobody watching: approve, merge and answer nothing. If nothing is new, say so in one short line.
