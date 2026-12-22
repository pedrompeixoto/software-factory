---
name: approve
description: "Software factory: merge a job that is waiting for you."
argument-hint: "<job-id>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/usage.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/usage.py *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **approve**. Job: `$ARGUMENTS`.

Only for a job in `needs-human`, and not one with the reason `input`: nothing is built yet, so show its questions, point to `/factory:answer`, and stop. The user typed this command, and that is the approval to merge: go to **Merge**. If the job doesn't exist or is in another stage, say so and stop.
