### Changed

- **Breaking: only your tickets are taken in.** A ticket must now have the label and also be assigned to you, the account that is signed in to `gh` or to the MCP server. Tickets without an assignee, or assigned only to others, are left out. To take any ticket with the label, as before, set `assignee: anyone` under `## Tickets` in `.claude/factory.md`, or "Assigned to" in the app's settings. A ticket that you send with `/factory:run` needs no assignee.
