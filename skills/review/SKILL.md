---
name: review
description: "Software factory: review an open PR that the factory didn't open, and post the result as a comment on it."
argument-hint: "<PR number or link>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Run `factory review '<PR>'` for this PR: `$ARGUMENTS`. It takes `12`, `#12`, or the link of a PR of this repo. If it has other characters than letters, digits and `#:/._-`, say so and stop. The user typed this command, and that is the go-ahead for this one PR: to run its code, and to post the result on it.

Then do the actions that it prints.
