# Software Factory

A [Claude Code](https://code.claude.com) plugin that takes a coding job from a one-line description to a reviewed pull request.

```
plan → build → review (UI / UX, security, code) → approve → PR → merge
         ↑_______ changes, max 2 fix rounds
```

- **Each job is isolated.** It gets its own branch and git worktree, so your checkout isn't touched. Up to three jobs run at once, and jobs that would edit the same files wait for each other.
- **Six agents, each with one role.** They work from files (`spec.md`, `build.md`, the reviews), not from a long conversation.
- **You decide what merges.** By default every job stops at a pull request and waits for you.
- **A live dashboard** on your own computer shows every job, its reviews and its files.

> **Early version.** This loop was built for one project and has merged real work there. The packaged, general version is new and hasn't been through many projects yet. Start with a small job, and please open an issue if something breaks.

## Install

You need Claude Code, `git`, `python3`, the [GitHub CLI](https://cli.github.com) signed in (`gh auth login`), and a project whose `origin` is on GitHub.

In Claude Code:

```
/plugin marketplace add pedrompeixoto/software-factory
/plugin install factory@software-factory
/reload-plugins
```

Then, in your project:

```
/factory:init
```

This looks at your project and writes `.claude/factory.md`: how to set it up, which checks must pass, and what must always go to a human. Read it, correct it, and commit it. The agents are only as good as this file.

## Use

| Command | What it does |
|---|---|
| `/factory:run <description>` | Creates a job and takes it through the loop |
| `/factory:next [n]` | Starts the first `n` unchecked lines of `.factory/backlog.md` |
| `/factory:approve <job-id>` | Merges a job that is waiting for you |
| `/factory:rework <job-id> <feedback>` | Sends a waiting job back to the builder |
| `/factory:board` | Shows the jobs and the dashboard link |
| `/factory:init` | Writes or reviews `.claude/factory.md` |

For example:

```
/factory:run Let me snooze a reminder for 10 minutes
```

The session you start it from runs the loop, so keep it open. If it closes, start any factory command except `board` or `init` in a new session and unfinished jobs are picked up. Use one session per project at a time.

## Before you use it

- **It uses a lot of your plan.** A job runs at least six agents, and up to fourteen agent runs if it needs both fix rounds.
- **It runs your project's commands** and pushes branches to GitHub under your account.
- **Merging can deploy.** The factory never deploys by itself, but your project may do so when its main branch changes.
- **`merge: auto` merges with nobody looking.** It is off by default. When you turn it on in `.claude/factory.md`, the approver may merge small, low-risk jobs. Changes to auth, payments, data formats, dependencies, CI or permissions still go to you. That is a judgment by a model, not a guarantee: keep branch protection on.
- **Reviews by agents miss things.** Read the pull request.

## Files

In your project:

| Path | What | In git? |
|---|---|---|
| `.claude/factory.md` | Settings, checks and rules | Yes, commit it |
| `.factory/` | Board, backlog, specs and reviews | No, excluded locally |
| `.claude/worktrees/` | A working copy for each job | No, excluded locally |

In this repo, `reference/orchestrator.md` is the loop, `agents/` has the six agents, `skills/` has the commands, and `scripts/start.sh` prepares a project and starts its dashboard.

The dashboard is a small local web server that only your computer can reach. It keeps running after you close Claude Code. To stop it, run `kill $(cat .factory/server.pid)` in the project.

## Roadmap

- [ ] Connect to Linear, Jira and other external ticketing tools
- [ ] Configurable factory: choose the stages, reviewers, models and number of fix rounds. Project rules, checks, the merge mode and parallel jobs can already be set in `.claude/factory.md`.
- [ ] An intake step that decides if an issue is ready to build or needs human input first
- [ ] Observability: time and cost per job

## Develop

```sh
git clone https://github.com/pedrompeixoto/software-factory
claude --plugin-dir ./software-factory
claude plugin validate ./software-factory --strict
```

To release, raise `version` in `.claude-plugin/plugin.json` and push. Without a new version, installed copies don't update.

## License

[MIT](LICENSE)
