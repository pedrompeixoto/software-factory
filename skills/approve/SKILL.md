---
name: approve
description: "Software factory: merge a job that is waiting for you."
argument-hint: "<job-id>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Run `factory approve <job-id>` for this job: `$ARGUMENTS`. A job id has only `a-z`, `0-9` and `-`. If the first word has anything else, say so and stop. The user typed this command, and the plugin's hook noted that as the proof.

Then do the actions that it prints.
