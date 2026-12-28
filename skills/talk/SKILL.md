---
name: talk
description: "Software factory: interrupt a job's agent, talk with it, and let it go on."
argument-hint: "<job-id> [end]"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

The first word is the job id, and the second word can only be `end`:

$ARGUMENTS

A job id has only `a-z`, `0-9` and `-`. If the first word has anything else, say so and stop. If there is none, ask for one and stop. If there is anything after it but `end`, say that `/factory:talk <job-id>` starts a talk and `/factory:talk <job-id> end` ends it, and stop. The user typed this command, and the plugin's hook noted that as the proof.

- **Without `end`,** run `factory talk <job-id>`.
- **With `end`,** first write what the user decided in the talk to `.factory/inbox/<job-id>.md` with the Write tool, in the user's own words. Leave out what only the agent proposed and the user didn't accept. If nothing was decided, write no file. Then run `factory talk <job-id> end`, and show the user what was noted, or say that nothing was.

Then do the actions that it prints.
