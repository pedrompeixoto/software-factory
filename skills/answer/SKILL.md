---
name: answer
description: "Software factory: answer the questions of a job that needs your input before it is built."
argument-hint: "<job-id> <answer>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

The first word is the job id and the rest is the answer:

$ARGUMENTS

Write the answer, word for word, to `.factory/inbox/<job-id>.md` with the Write tool, and run `factory answer <job-id>`. A job id has only `a-z`, `0-9` and `-`. If the first word has anything else, say so and stop. If there is no answer, run the command without the file: it works if the job has a ticket, which the user may have edited. If it then says that there is no answer, show the questions in `.factory/jobs/<job-id>/intake.md`.

Then do the actions that it prints.
