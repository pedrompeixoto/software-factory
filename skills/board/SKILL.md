---
name: board
description: "Software factory: show the commands, the current jobs and the dashboard link."
disable-model-invocation: true
allowed-tools: CronList, Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full and follow it, starting with "Before any command". This command needs no other file. `PLUGIN`, here and in that file, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **board**. Do steps 1 to 3 of "Before any command" in `PLUGIN/reference/orchestrator.md`, without picking up any jobs, then show, in a few lines:

- the commands: `/factory:run <description or ticket>`, `/factory:next [n]`, `/factory:intake`, `/factory:answer <job-id> <answer>`, `/factory:approve <job-id>`, `/factory:rework <job-id> <feedback>`, `/factory:watch <job-id or PR>`, `/factory:review <PR>`, `/factory:init`
- how many unchecked lines `.factory/backlog.md` has, and which tool also fills it: `source`, `project` and `label` under `## Tickets`
- when automatic intake runs next, from CronList, or that it isn't scheduled in this session
- each job with its stage and ticket, and for `needs-human` its note and PR. For an `external` job, also its PR link, and its note if it has one
- which PRs are being watched and until when (in UTC), from each `watch.md` with `Status: watching`, and if CronList shows no `/factory:watch`, that the watch is paused until you use a factory command other than `board` and `init`
- the dashboard link

Start no jobs and resume none. If `.claude/factory.md` is missing, say that `/factory:init` comes first, and stop.
