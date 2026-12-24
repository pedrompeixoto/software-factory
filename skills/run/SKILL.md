---
name: run
description: "Software factory: create a job from a description or a ticket and take it through intake, plan, build, review and approval."
argument-hint: "<description or ticket>"
disable-model-invocation: true
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/factory" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/factory *), CronList, CronCreate, CronDelete, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. Read `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md` in full, unless you still have its text, and follow it. `PLUGIN` there is `${CLAUDE_PLUGIN_ROOT}`, and `factory` is `"${CLAUDE_PLUGIN_ROOT}/scripts/factory"`.

Create one job from this:

$ARGUMENTS

- **A description:** write `.factory/inbox/request.md` with the Write tool: a first line `# <short title>`, an empty line, and then the text above, word for word. Then run `factory add`. A ticket that is only mentioned in it doesn't make it a ticket.
- **A ticket,** if it starts with a ticket's number, key or link, such as `#12`, `ENG-12` or a URL: if more words follow, write them to `.factory/inbox/request.md`, word for word. Then run `factory add --ticket '<ticket>'`. Put only the reference in the command, and only if it has no other characters than letters, digits and `#:/._-`.

If it is empty, ask for one and stop.

Then do the actions that it prints.
