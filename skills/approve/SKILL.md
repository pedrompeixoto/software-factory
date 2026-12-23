---
name: approve
description: "Software factory: merge a job that is waiting for you."
argument-hint: "<job-id>"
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

Command: **approve**. Job: `$ARGUMENTS`.

Only for a job in `needs-human`, and not one with the reason `input`: nothing is built yet, so show its questions, point to `/factory:answer`, and stop. The user typed this command, and that is the approval to merge: go to **Merge** in `PLUGIN/reference/loop.md`. If the job doesn't exist or is in another stage, say so and stop.
