# Software factory

Every factory agent reads this file. Keep it short and true.

## Settings

- merge: ask
- base: main
- parallel: 3
- next: ask
- watch: ask

<!-- merge: `ask` opens a PR and waits for /factory:approve. `auto` lets the approver merge jobs with nobody looking, except those that change high-risk paths.
base: the branch jobs start from and merge into. parallel: 1 to 3 jobs at once.
next: what happens to tickets that automatic intake found ready. `ask` leaves them until you start them, with /factory:next or in the app. `auto` starts them by itself when a slot is free, in the order of the backlog, without asking for each. Tickets of outside authors still wait for you.
watch: fixes CI, conflicts and clear review comments on a waiting PR, and replies to comments. `ask` starts only with /factory:watch. `auto` starts by itself for every PR that waits. With `merge: auto`, a watch may also merge a PR that changes no high-risk path, if the approver approves it again. -->

## Models

- intake: default
- planner: default
- builder: default
- review-ui-ux: default
- review-security: default
- review-code: default
- approver: default

<!-- The Claude model of each factory agent: `default`, `opus`, `sonnet`, `haiku` or `fable`. Full model ids don't work here.
default: the model that the plugin sets for that agent. -->

## Effort

- intake: default
- planner: default
- builder: default
- review-ui-ux: default
- review-security: default
- review-code: default
- approver: default

<!-- How much each factory agent thinks: `default`, `low`, `medium`, `high`, `xhigh` or `max`. More effort costs more. Needs Claude Code 2.1.292 or later.
default: the effort that the plugin sets for that agent, if any. -->

## Tickets

- source: none
- project:
- label: software-factory
- assignee: me
- intake: 1h
- update: no

<!-- The tool that also fills .factory/backlog.md, where /factory:next takes its jobs. /factory:run can take its tickets by number, key or link.
source: `none`, `github` (GitHub Issues, through `gh`), or the name of an MCP server connected to Claude Code, such as `linear` or `jira`.
project: github: owner/repo, or empty for this repo. Otherwise the team, project or board, such as ENG.
label: automatic intake takes only tickets with this label. A ticket that you send with /factory:run needs none.
assignee: `me` takes only tickets with the label that are also assigned to you: the account that is signed in to `gh` or to the MCP server. Tickets without an assignee are left out. `anyone` takes any ticket with the label. /factory:run ignores this.
intake: how often to look for them while a factory session is open, such as `15m`, `1h` or `1d`, or `off`.
update: `yes` lets the factory change tickets: in progress when a job starts, a link to the PR, done when it merges. -->

## Project

<!-- Folders and what is in them, the stack, where specs or docs live and when they must be updated, rules that a change must not break. 5 to 10 lines. Is the repo public? -->

## Style

<!-- What isn't obvious from the code: formatting, comments, commit messages. -->

## Setup

<!-- Commands to run in a new worktree, such as `npm ci`. -->

Files to copy from the main checkout, because git ignores them:

<!-- One per line, such as `- .env.local`. Local development values only, never production keys or signing files. -->

## Checks

<!-- Commands that must pass, from the root, and when each one applies. -->

## Run the app

<!-- How to start it on a given port (`PORT`), and any browser or end-to-end test. "None" for a library. -->

## Review

<!-- What reviewers should look for here, beyond the usual: UI / UX, security, code. -->

## Protected paths

<!-- Files that never merge without a human here, one glob per line, such as `- migrations/**`. The factory checks these by itself. `.claude/**` and `.github/**` are always protected. A path here has the level `high`. -->

## Risk levels

<!-- Optional: a level for paths, one per line, as `- <glob>: high` or `- <glob>: low`, such as `- core/**: high` and `- core/app/ui/**: low`. With `merge: auto`, a job that changes a `high` path waits for a human. The factory checks these by itself.
The more specific path wins, so `low` makes an exception inside a `high` or protected path. If it isn't clear which one is more specific, `high` wins. A job has the highest level of its files. A path without a level isn't high.
low: only lets the approver decide. It skips no check, review or rule. `.claude/**` and `.github/**` are always `high`. -->

## Always ask a human

<!-- Kinds of change that must never merge by themselves here and that a path can't tell, on top of the approver's own list. The approver judges these. -->
