---
name: next
description: "Software factory: add new tickets to the backlog, if a ticketing tool is set, and start its next jobs."
argument-hint: "[n]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

How many: `$ARGUMENTS`. Run `factory take <n>`, with 1 if that is empty. If it isn't a number, say so and stop.

Then do the actions that it prints.
