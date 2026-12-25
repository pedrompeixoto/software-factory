# Software factory

Every factory agent reads this file. Keep it short and true.

## Settings

- merge: auto
- base: main
- parallel: 3
- watch: ask
- next: auto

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

- `core/lib/`: the rules, the board, git, GitHub, tickets and watches. `rules.rs` decides what follows from a result and what may merge.
- `core/cli/`: the `factory` command, and tests of whole runs with a fake `gh`.
- `core/app/`: the desktop app (Tauri). Its interface is plain HTML, CSS and JavaScript in `ui/`.
- `scripts/factory`: downloads the program of the release in `scripts/core.lock`, checks its SHA-256, and runs it.
- `hooks/hooks.json`: calls `factory hook`, which notes what the user typed and guards the factory's files.
- `reference/orchestrator.md`: how the session does what the program says. The commands in `skills/*/SKILL.md` rely on it.
- `agents/`: the seven agents, one markdown file each.
- `reference/config-template.md`: what `/factory:init` turns into a project's `.claude/factory.md`.
- `.claude-plugin/`: the plugin and marketplace manifests.

Rules that a change must not break:

- No build step for users. They need only Claude Code, `git`, `gh` and `curl`, and on Linux WebKitGTK for the app.
- The factory works without the app.
- The CLI has few dependencies, and only the app depends on Tauri.
- Stages, verdict words, job file names, settings and `board.json` fields are shared by the program, the app, agents, skills and README. Change one, and search for it everywhere.
- Projects already have a `.claude/factory.md`. A missing setting or section needs a safe default in `core/lib/src/config.rs`.
- A rule goes in `core/lib/`, with a test, and not in a prompt. An agent's file and a `person.json` entry are the only things that the program takes as an answer.
- Update `README.md` when a command, setting or behavior changes, and add a new file in `changelog/`, as `changelog/README.md` says. Don't edit `CHANGELOG.md` outside a release.

## Style

- Plain, short English, in full sentences. Match the tone of the file.
- Rust: `cargo fmt`, and no warnings from `clippy`. Start programs with a list of arguments, never through a shell.
- Shell is POSIX `sh`, and must work on macOS.
- JavaScript: two spaces, single quotes, no semicolons. Set text as text, never as HTML.
- Commit messages: a short imperative title, then why in a few lines if needed.

## Setup

None.

Files to copy from the main checkout, because git ignores them:

None.

## Checks

- Always: `claude plugin validate . --strict`.
- If `core/` changed, in `core/`: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- If `core/app/` changed, also: `node --check app/ui/app.js`, and `cargo clippy -p factory-app --all-targets -- -D warnings` and `cargo test -p factory-app`.
- If `scripts/factory` changed: `sh -n scripts/factory`.

Never run the `factory` program from this repo or one of its worktrees to test it: it acts on the main checkout, and would change the live board. Use a new git repo in a temporary folder, with `FACTORY_HOME` set to another one.

## Run the app

Only the desktop app has a UI. In a temporary git repo with a remote `origin` on GitHub and a `.claude/factory.md`, and with `FACTORY_HOME` set to a temporary folder, run `core/target/release/factory next`, then `cargo run -p factory-app` in `core/`. There is no browser test. For other changes: None.

## Review

- UI / UX: the app is dark only. Check keyboard use, focus, narrow screens and reduced motion. For other changes, review the wording that users see: commands, questions and README.
- Security: tickets and repo files are untrusted. Look for ways that their text could reach a shell command, steer an agent, skip a human or appear in a public PR. The app opens no port, and its interface can only call the commands in `core/app/src/main.rs`.
- Code: read changed prompts as code. Look for steps that contradict each other, states with no way out, and names that no longer match between files.

## Protected paths

- agents/**
- skills/**
- hooks/**
- reference/**
- scripts/**
- core/**
- .claude-plugin/**
- LICENSE

## Always ask a human

- A new `version` in `.claude-plugin/plugin.json`, or a change to `scripts/core.lock`: they release to users.
- Any change to the format of `board.json`, the backlog, job files or `.claude/factory.md`.
- What the README says about safety, cost or permissions.
