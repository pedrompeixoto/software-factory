---
name: watch
description: "Software factory: watch a job's open PR and fix its CI, conflicts and clear review comments. Only for when the user types it or its schedule runs it; never start it for any other reason."
argument-hint: "[<job-id> [stop]]"
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash(gh pr view *), Bash(gh pr checks *), Bash(gh run view *), CronList, CronCreate, CronDelete, PushNotification, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". `PLUGIN` in that file is `${CLAUDE_PLUGIN_ROOT}`.

Command: **watch**. Arguments: `$ARGUMENTS`. Go to **Watch**:

- `<job-id>`: do **Start**. If the job doesn't exist or has no open PR that waits, say so and stop.
- `<job-id> stop`: do **Ending**, with the outcome "stopped". If the job isn't being watched, say so and stop.
- Nothing: do **Each check** once for every watched PR. If none is watched, delete the `/factory:watch` schedule if there is one, say so in one short line, and stop.

Without arguments, this usually runs on a schedule with nobody watching. Merge only as **Merging a ready PR** says, and don't wait for an answer.
