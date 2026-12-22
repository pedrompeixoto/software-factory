---
name: answer
description: "Software factory: answer the questions of a job that needs your input before it is built."
argument-hint: "<job-id> <answer>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/usage.py" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/usage.py *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **answer**. The first word is the job id and the rest is the answer:

$ARGUMENTS

Only for a job in `needs-human` with the reason `input`. Go to **Answer**. If the job doesn't exist or is waiting for something else, say so and stop. If there is no answer, show the questions in its `intake.md` and stop, unless the job has a ticket: then the user may have answered by editing it.
