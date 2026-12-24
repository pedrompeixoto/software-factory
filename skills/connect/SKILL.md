---
name: connect
description: "Software factory: connect this session to the app, and go on with the jobs that are under way."
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Run `factory next`. If it doesn't say `listen`, start `factory wait` with Bash in the background yourself.

Then do the actions that it prints. Then tell the user in one line that the app is connected, and what is under way.
