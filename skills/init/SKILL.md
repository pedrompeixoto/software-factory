---
name: init
description: "Software factory: look at this project and write its .claude/factory.md."
disable-model-invocation: true
---

Set the software factory up for this project by writing `.claude/factory.md`, which every factory agent reads.

1. Check what is needed: this is a git repository with a GitHub remote named `origin`, and `gh auth status` and `python3 --version` work. Report anything missing. Carry on with the file either way.
2. If `.claude/factory.md` exists, read it, and only suggest changes. Never overwrite it without asking.
3. Read the project: README, CLAUDE.md, manifests, CI workflows, test setup and folder layout. Take commands from there, never from guesses.
4. Fill in `${CLAUDE_PLUGIN_ROOT}/reference/config-template.md`, keeping its headings and the keys under `## Settings`. Delete the hints. Write "None" where a section doesn't apply. Leave `merge: ask` as it is: only the user turns on `auto`.
5. Ask the user where jobs should come from: the local backlog, GitHub Issues, or Linear, Jira or another tool through its MCP server. Fill in `## Tickets` with the answer, and add that section if an older file lacks it. Leave `update: no` unless the user says that the factory may change tickets. For an MCP server, check with `claude mcp list` that it is connected, and write its name there as `source`. If it isn't, show the user how to add it and to sign in with `/mcp`; never ask for an API key. Then list up to three matching tickets, with `gh` or the server's tools, and show what you find.
6. Try the check commands once and note any that fail. Skip any that deploy, migrate, publish or cost money.
7. Show the user the file's main points, above all the checks and the "Always ask a human" list, and ask them to correct it. Say that they should commit it. Don't commit it yourself.

Never copy secrets into the file. Name the files that hold them instead.
