# <img src="assets/logo.svg" alt="" width="40"> Software Factory

A [Claude Code](https://code.claude.com) plugin that takes a coding job from a one-line description to a reviewed pull request.

```
intake → plan → build → review (UI / UX, security, code) → approve → PR → merge
   ↓               ↑_______ changes, max 2 fix rounds
questions for you
```

- **Each job is isolated.** It gets its own branch and git worktree, so your checkout isn't touched. Up to three jobs run at once, and jobs that would edit the same files wait for each other.
- **It asks before it guesses.** Intake reads each job against your code. If it is clear, it goes on. If it needs a decision from you, it stops with short questions before anything is built.
- **Seven agents, each with one role.** They work from files (`spec.md`, `build.md`, the reviews), not from a long conversation.
- **You decide what merges.** By default every job stops at a pull request and waits for you.
- **A live dashboard** on your own computer shows every job, its reviews and its files.

> **Early version.** This loop was built for one project and has merged real work there. The packaged, general version is new and hasn't been through many projects yet. Start with a small job, and please open an issue if something breaks.

## What's new

**0.3.0** (22 December 2026)

- The dashboard shows the project's name, so you can tell several factories apart.
- Ticket links have an icon for GitHub, Linear, Jira or another tool.
- Review marks have the reviewer's name beside them.

**0.2.0** (22 December 2026)

- Jobs can come from GitHub Issues, Linear, Jira and other tools.
- A new intake step asks you when a job is unclear, before anything is built.
- The dashboard has a new design and a logo.

To update, run these and restart Claude Code:

```sh
claude plugin marketplace update software-factory
claude plugin update factory@software-factory
```

Details and older versions are in the [releases](https://github.com/pedrompeixoto/software-factory/releases).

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
| `/factory:run <description>` | Creates a job from your own words and takes it through the loop. No ticket needed |
| `/factory:run <ticket>` | Optional: the same, from a ticket: `#12`, `ENG-12` or its link |
| `/factory:next [n]` | Adds new tickets to `.factory/backlog.md`, if you connected a tool, and starts its first `n` unchecked lines |
| `/factory:intake` | Takes in new labelled tickets now. Also runs by itself every hour |
| `/factory:answer <job-id> <answer>` | Answers the questions of a job that needs your input |
| `/factory:approve <job-id>` | Merges a job that is waiting for you |
| `/factory:rework <job-id> <feedback>` | Sends a waiting job back to the builder |
| `/factory:board` | Shows the jobs and the dashboard link |
| `/factory:init` | Writes or reviews `.claude/factory.md` |

For example:

```
/factory:run Let me snooze a reminder for 10 minutes
```

The session you start it from runs the loop, so keep it open. If it closes, start any factory command except `board` or `init` in a new session and unfinished jobs are picked up. Use one session per project at a time.

## Tickets

Tickets are optional. `/factory:run <description>` always works without one, and so do your own lines in `.factory/backlog.md`.

The backlog is the one queue. `/factory:next` always takes its jobs from there, and GitHub Issues, Linear, Jira or another tool can fill it too:

```md
- [ ] Snooze reminders
- [ ] [ENG-12](https://linear.app/acme/issue/ENG-12) Export reminders as CSV
```

New tickets go at the end, each only once. Reorder the lines as you like: the first unchecked one goes first. To skip a ticket, tick its line: if you delete it, it is added again. `/factory:init` asks which tool to use, or edit `## Tickets` in `.claude/factory.md`:

```md
## Tickets

- source: linear
- project: ENG
- label: software-factory
- intake: 1h
- update: yes
```

| `source` | `project` | Also needs |
|---|---|---|
| `none` (default) | | |
| `github` | `owner/repo`, or empty for this repo | `gh`, signed in |
| An MCP server's name, such as `linear` or `jira` | Team, project or board, such as `ENG` | That server, connected to Claude Code |

The factory has no API keys of its own. To connect Linear or Jira, run one of these, then sign in with `/mcp`:

```sh
claude mcp add --transport http linear https://mcp.linear.app/mcp
claude mcp add --transport http jira https://mcp.atlassian.com/v1/mcp
```

- **Automatic intake** looks for new tickets every hour. It takes open ones with the `software-factory` label that nobody has started, adds them to the backlog, and checks if each is ready. Clear ones wait under "Ready" for `/factory:next`. Unclear ones wait with questions. It never starts a build. Set another `label` or interval (`intake: 15m`, or `off`) in the settings, or run `/factory:intake` to look now.
- **The schedule lives in your Claude Code session.** Any factory command except `board` and `init` starts it, and it stops when the session closes. Use auto mode for it: otherwise a run stops at the first permission prompt until you answer.
- **A ticket that you send needs no label**: `/factory:run ENG-12`, or a line that you add to the backlog.
- **Unclear tickets** wait for your answer. Use `/factory:answer`, or edit the ticket and run `/factory:answer <job-id>` alone. Questions are never posted on the ticket.
- **`update`**: with `yes`, a ticket moves to in progress when its job starts, gets a link to the PR, and is done when the job merges. GitHub issues are only linked and closed. If you merge a PR on GitHub instead of with `/factory:approve`, the factory doesn't mark a ticket in Linear, Jira or another tool done. The default is `no`: tickets are read and never changed.
- Only the title and description are read, not comments or attachments.
- **Tickets can come from strangers.** On a public repo anyone can write an issue, and can edit it after you label it. Agents are told to treat tickets as data and to leave merging an outsider's issue to you, even with `merge: auto`, but models can be fooled. Read an issue before you label it.

## Before you use it

- **It uses a lot of your plan.** A job runs at least seven agents, and up to fifteen agent runs if it needs both fix rounds. Each time you answer questions, intake runs once more. Intake runs on Opus 5.6 at high effort, once for every labelled ticket, even if you never build it.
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

In this repo, `reference/orchestrator.md` is the loop, `agents/` has the seven agents, `skills/` has the commands, and `scripts/start.sh` prepares a project and starts its dashboard.

The dashboard is a small local web server that only your computer can reach. It shows the project's folder name in its header and browser tab, so you can tell several projects apart. It keeps running after you close Claude Code. To stop it, run `kill $(cat .factory/server.pid)` in the project.

## Roadmap

- [ ] Configurable factory: choose the stages, reviewers, models and number of fix rounds. Project rules, checks, the merge mode and parallel jobs can already be set in `.claude/factory.md`.
- [ ] Observability: time and cost per job

## Develop

```sh
git clone https://github.com/pedrompeixoto/software-factory
claude --plugin-dir ./software-factory
claude plugin validate ./software-factory --strict
```

To release:

1. Raise `version` in `.claude-plugin/plugin.json`, and add the version to "What's new" above. Keep the last two or three there.
2. Push to `main`. Without a new version, installed copies don't update.
3. Tag that commit, such as `v0.4.0`, and publish a GitHub release with the full notes.

## License

[MIT](LICENSE)
