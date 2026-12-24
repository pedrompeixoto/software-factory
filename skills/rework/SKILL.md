---
name: rework
description: "Software factory: send a waiting job back to the builder with your feedback."
argument-hint: "<job-id> <feedback>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

The first word is the job id and the rest is the feedback:

$ARGUMENTS

Write the feedback, word for word, to `.factory/inbox/<job-id>.md` with the Write tool, and run `factory rework <job-id>`. A job id has only `a-z`, `0-9` and `-`. If the first word has anything else, say so and stop. If there is no feedback, ask for it and stop. If it is only a question, answer it and don't start a rework.

Then do the actions that it prints.
