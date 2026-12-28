---
name: fix
description: "Software factory: start a job that fixes what a merge broke on the base branch."
argument-hint: "<job-id> [what the builder should know]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

The first word is the job id. The rest, if there is any, is what the builder should know:

$ARGUMENTS

A job id has only `a-z`, `0-9` and `-`. If the first word has anything else, say so and stop. If there are more words, write them, word for word, to `.factory/inbox/<job-id>.md` with the Write tool. Then run `factory fix <job-id>`. The user typed this command, and the plugin's hook noted that as the proof.

It starts a new job that repairs the base branch, with reviews like any other. Then do the actions that it prints.
