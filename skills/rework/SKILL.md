---
name: rework
description: "Software factory: send a waiting job back to the builder with your feedback."
argument-hint: "<job-id> <feedback>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/usage.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/usage.py *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **rework**. The first word is the job id and the rest is the feedback:

$ARGUMENTS

Only for a job in `needs-human`. Go to **Rework**. If the job doesn't exist, is in another stage, or there is no feedback, say so and stop.
