# Software factory

Every factory agent reads this file. Keep it short and true.

## Settings

- merge: ask
- base: main
- parallel: 3

<!-- merge: `ask` opens a PR and waits for /factory:approve. `auto` lets the approver merge low-risk jobs with nobody looking.
base: the branch jobs start from and merge into. parallel: 1 to 3 jobs at once. -->

## Tickets

- source: backlog
- project:
- site:
- label: factory
- update: no

<!-- Where /factory:next gets jobs from, and what /factory:run can take by its number, key or link.
source: `backlog` (.factory/backlog.md), `github` (GitHub Issues), `linear`, `jira` (Jira Cloud) or `mcp` (any other tool, through an MCP server connected to Claude Code).
project: github: owner/repo, or empty for this repo. linear: the team key, such as ENG. jira: the project key, such as APP. mcp: the server's name and which tickets to take, in words.
site: jira only, such as https://example.atlassian.net.
label: take only tickets with this label. `none` takes every open one, which on a public repo means that strangers can start jobs.
update: `yes` lets the factory change tickets: in progress when a job starts, a link to the PR, done when it merges.
Keys never go in this file. linear reads LINEAR_API_KEY, and jira reads JIRA_EMAIL and JIRA_API_TOKEN, from the environment. github uses `gh`. -->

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

## Always ask a human

<!-- Paths and kinds of change that must never merge by themselves here, on top of the approver's own list. -->
