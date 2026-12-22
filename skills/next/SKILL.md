---
name: next
description: "Software factory: start the first unchecked jobs in .factory/backlog.md."
argument-hint: "[n]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **next**. How many: `$ARGUMENTS` (1 if empty).

Take that many of the first unchecked `- [ ]` lines of `.factory/backlog.md` that have no job on the board yet, and run them in parallel. Store each line's text in its job's `backlog` field. Change the line to `- [x]` only when that job merges. If there are none, say so and stop.
