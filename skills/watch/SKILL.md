---
name: watch
description: "Software factory: watch an open PR, of a job or from outside the factory, and fix its CI, conflicts and clear review comments. Only for when the user types it or its schedule runs it; never start it for any other reason. Only the user starts a watch of an outside PR."
argument-hint: "[<job-id or PR> [stop]]"
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Arguments: `$ARGUMENTS`.

- None: run `factory watch`. This usually runs on a schedule with nobody watching, so don't wait for an answer, and end with one short line for each PR that is being watched. It also checks the base branch after the factory's merges. About those, say only what the program tells you, and nothing about a merge that it only follows.
- A job id or a PR: `factory watch '<it>'`
- With `stop` after it: `factory watch '<it>' stop`

A PR is `12`, `#12`, or its link. If the argument has other characters than letters, digits and `#:/._-`, say so and stop.

Then do the actions that it prints.
