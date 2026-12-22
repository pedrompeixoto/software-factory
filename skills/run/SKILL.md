---
name: run
description: "Software factory: create a job from a description and take it through plan, build, review and approval."
argument-hint: "<description>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **run**. Create one job from this description, kept word for word, and run it through the loop:

$ARGUMENTS

If the description is empty, ask for one and stop.
