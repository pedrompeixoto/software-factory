# Software factory

Every factory agent reads this file. Keep it short and true.

## Settings

- merge: auto
- base: main
- parallel: 3
- watch: ask

## Models

- intake: default
- planner: default
- builder: default
- review-ui-ux: default
- review-security: default
- review-code: default
- approver: default

## Tickets

- source: github
- project:
- label: software-factory
- intake: 1h
- update: yes

## Project

A Claude Code plugin named `factory`, and the marketplace that lists it. This repo is the source of the factory that is working on it: you run from the installed copy, and edits here don't change how you behave now. The repo is public.

- `reference/orchestrator.md`: the loop. The commands in `skills/*/SKILL.md` rely on it.
- `agents/`: the seven agents, one markdown file each.
- `reference/config-template.md`: what `/factory:init` turns into a project's `.claude/factory.md`.
- `reference/dashboard.html`: the dashboard, one file of plain HTML, CSS and JavaScript.
- `scripts/start.sh`: prepares `.factory/` in a project and starts its dashboard.
- `scripts/board.sh`: changes a job on the board. The orchestrator uses it for every change.
- `.claude-plugin/`: the plugin and marketplace manifests.

Rules that a change must not break:

- No build step and no packages. Users need only Claude Code, `git`, `python3`, `jq` and `gh`.
- Stages, verdict words, job file names, settings and `board.json` fields are shared by the orchestrator, agents, skills, dashboard and README. Change one, and search for it everywhere.
- Projects already have a `.claude/factory.md`. A missing setting or section needs a safe default in the orchestrator.
- `start.sh` must stay safe to run again: it never overwrites a board, backlog or job.
- Update `README.md` when a command, setting or behavior changes.

## Style

- Plain, short English, in full sentences. Match the tone of the file.
- Shell is POSIX `sh`, and must work on macOS.
- JavaScript: two spaces, single quotes, no semicolons. Set text as text, never as HTML.
- Commit messages: a short imperative title, then why in a few lines if needed.

## Setup

None.

Files to copy from the main checkout, because git ignores them:

None.

## Checks

There are no automated tests and no CI. From the root:

- Always: `claude plugin validate . --strict`.
- If `scripts/start.sh` changed: `sh -n scripts/start.sh`, then run it twice from inside a new, empty git repo in a temporary folder. Check that the second run keeps the board, backlog and `id`, then stop the server it started with `kill $(cat .factory/server.pid)` there.
- If `scripts/board.sh` changed: `sh -n scripts/board.sh`, then try its commands from inside a new git repo in a temporary folder, with a `.factory/board.json` of `{ "jobs": [] }`.

Never run `scripts/start.sh` or `scripts/board.sh` from this repo or one of its worktrees to test it: they act on the main checkout, and would replace the live dashboard or change the live board.

## Run the app

Only the dashboard has a UI. If `reference/dashboard.html` changed, copy it to a temporary folder with a sample `board.json` (format in `reference/orchestrator.md`) and sample files in `jobs/<id>/`, then run `python3 -m http.server PORT --bind 127.0.0.1` there and open `/dashboard.html`. There is no browser test. For other changes: None.

## Review

- UI / UX: the dashboard is dark only. Check keyboard use, focus, narrow screens and reduced motion. For other changes, review the wording that users see: commands, questions and README.
- Security: tickets and repo files are untrusted. Look for ways that their text could reach a shell command, steer an agent, skip a human or appear in a public PR. The dashboard must stay on 127.0.0.1.
- Code: read changed prompts as code. Look for steps that contradict each other, states with no way out, and names that no longer match between files.

## Always ask a human

- Anything in `agents/`, `skills/` or `reference/orchestrator.md`: it changes what agents do in every project that uses the plugin.
- `reference/config-template.md`, `scripts/` and `.claude-plugin/`, above all a new `version`, which releases to users.
- Any change to the format of `board.json`, the backlog, job files or `.claude/factory.md`.
- `LICENSE`, and what the README says about safety, cost or permissions.
