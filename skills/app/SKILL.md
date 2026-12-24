---
name: app
description: "Software factory: open the desktop app, which shows all of your projects."
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Run `factory app` with a time limit of 5 minutes: the first time, it downloads the app. Tell the user in one line that it is open, or why not. The factory works without it. Then run `factory next`, so that the app is connected to this session. If it doesn't say `listen`, start `factory wait` with Bash in the background yourself.

Then do the actions that it prints.
