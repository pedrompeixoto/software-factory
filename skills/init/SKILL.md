---
name: init
description: "Software factory: look at this project and write its .claude/factory.md."
disable-model-invocation: true
---

Set the software factory up for this project by writing `.claude/factory.md`, which every factory agent reads.

1. Run `"${CLAUDE_PLUGIN_ROOT}/scripts/factory" init`. It downloads the factory's program the first time, and prepares `.factory/`. Then check what is needed: a GitHub remote named `origin`, and that `gh auth status` works. Report anything missing. Carry on with the file either way.
2. If `.claude/factory.md` exists, read it, and only suggest changes. Never overwrite it without asking.
3. Read the project: README, CLAUDE.md, manifests, CI workflows, test setup and folder layout. Take commands from there, never from guesses.
4. Fill in `${CLAUDE_PLUGIN_ROOT}/reference/config-template.md`, keeping its headings and the keys under `## Settings`, `## Models` and `## Effort`. Delete the hints. Write "None" where a section doesn't apply. Leave `merge: ask`, `next: ask` and `watch: ask` as they are: only the user turns on `auto`. Fill in `## Protected paths` with paths that must never merge by themselves, such as deployment, migrations and payments, as globs that match real files. Leave every model and every effort at `default` unless the user asks for another; don't ask about them.
5. Jobs are always taken from `.factory/backlog.md`. Ask the user if tickets should be added to it too: from GitHub Issues, from Linear, Jira or another tool through its MCP server, or none. Fill in `## Tickets` with the answer, and add that section if an older file lacks it. Leave `update: no` unless the user says that the factory may change tickets. For an MCP server, check with `claude mcp list` that it is connected, and write its name there as `source`. If it isn't, show the user how to add it and to sign in with `/mcp`; never ask for an API key. Tell the user that tickets with the `label` (`software-factory`, unless they want another name) are taken in automatically every hour while a factory session is open, and ask if they want another interval or `off`. If that label doesn't exist in the tool yet, offer to create it, and do so only if they agree. Ask too if the factory should take only tickets with the label that are assigned to the user, which is the default, or any ticket with the label, and write `assignee: me` or `assignee: anyone`. If an older file has no `assignee` line, say that `me` counts. Then list up to three tickets that match the label and that answer, with `gh` or the server's tools, and show what you find.
6. Try the check commands once and note any that fail. Skip any that deploy, migrate, publish or cost money.
7. Show the user the file's main points, above all the checks, the protected paths and the "Always ask a human" list, and ask them to correct it. Say that they should commit it. Don't commit it yourself. They can change the settings later in the app, which `/factory:app` opens.

Never copy secrets into the file. Name the files that hold them instead.
