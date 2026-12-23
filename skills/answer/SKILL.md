---
name: answer
description: "Software factory: answer the questions of a job that needs your input before it is built."
argument-hint: "<job-id> <answer>"
disable-model-invocation: true
allowed-tools: CronList, CronCreate, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/board.sh" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/board.sh *), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read these files in full:

- `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/loop.md`

Read these in full only when you need them:

- `${CLAUDE_PLUGIN_ROOT}/reference/tickets.md`: for a job with a ticket
- `${CLAUDE_PLUGIN_ROOT}/reference/watch-pr.md`: when the PR is watched or starts to wait

Follow them, starting with "Before any command" in `orchestrator.md`. It may name further files, for example to pick up a job from an earlier session. `PLUGIN`, here and in these files, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **answer**. The first word is the job id and the rest is the answer:

$ARGUMENTS

Only for a job in `needs-human` with the reason `input`. Go to **Answer** in `PLUGIN/reference/loop.md`. If the job doesn't exist or is waiting for something else, say so and stop. If there is no answer, show the questions in its `intake.md` and stop, unless the job has a ticket: then the user may have answered by editing it.
