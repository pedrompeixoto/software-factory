# Software Factory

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
| `/factory:run <ticket>` | The same, from a ticket: `#12`, `ENG-12` or its link |
| `/factory:next [n]` | Starts the next `n` jobs from your backlog or ticketing tool |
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

Jobs can come from GitHub Issues, Linear, Jira or another tool. `/factory:init` asks which, or edit `## Tickets` in `.claude/factory.md`:

```md
## Tickets

- source: linear
- project: ENG
- label: factory
- update: yes
```

| `source` | `project` | Also needs |
|---|---|---|
| `backlog` (default) | | Lines in `.factory/backlog.md` |
| `github` | `owner/repo`, or empty for this repo | `gh`, signed in |
| `linear` | Team key, such as `ENG` | `LINEAR_API_KEY` |
| `jira` (Cloud) | Project key, such as `APP` | `site: https://example.atlassian.net`, `JIRA_EMAIL` and `JIRA_API_TOKEN` (a classic token, without scopes) |
| `mcp` | The MCP server's name, and which tickets to take | That server, connected in Claude Code |

Set the keys in the environment that you start Claude Code from, never in `.claude/factory.md`. To use Linear or Jira without a key, connect their MCP server and choose `mcp`.

- **`label`**: `/factory:next` takes only open tickets with this label that nobody has started: `factory` if you don't set it, `none` for all. Urgent ones go first in Linear and Jira, the oldest in GitHub.
- **Unclear tickets** wait for your answer. Use `/factory:answer`, or edit the ticket and run `/factory:answer <job-id>` alone. Questions are never posted on the ticket.
- **`update`**: with `yes`, a ticket moves to in progress when its job starts, gets a link to the PR, and is done when the job merges. GitHub issues are only linked and closed. If you merge a PR on GitHub instead of with `/factory:approve`, the factory doesn't mark a Linear or Jira ticket done. The default is `no`: tickets are read and never changed.
- Only the title and description are read, not comments or attachments.
- **Tickets can come from strangers.** On a public repo anyone can write an issue, and can edit it after you label it. Agents are told to treat tickets as data and to leave merging an outsider's issue to you, even with `merge: auto`, but models can be fooled. Read an issue before you label it.

## Before you use it

- **It uses a lot of your plan.** A job runs at least seven agents, and up to fifteen agent runs if it needs both fix rounds. Each time you answer questions, intake runs once more. Intake runs on Opus 5.6 at high effort.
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

In this repo, `reference/orchestrator.md` is the loop, `agents/` has the seven agents, `skills/` has the commands, and `scripts/start.sh` prepares a project and starts its dashboard, and `scripts/tickets.py` talks to ticketing tools.

The dashboard is a small local web server that only your computer can reach. It keeps running after you close Claude Code. To stop it, run `kill $(cat .factory/server.pid)` in the project.

## Roadmap

- [ ] Configurable factory: choose the stages, reviewers, models and number of fix rounds. Project rules, checks, the merge mode and parallel jobs can already be set in `.claude/factory.md`.
- [ ] Observability: time and cost per job

## Develop

```sh
git clone https://github.com/pedrompeixoto/software-factory
claude --plugin-dir ./software-factory
claude plugin validate ./software-factory --strict
cd software-factory && python3 -m unittest discover tests
```

To release, raise `version` in `.claude-plugin/plugin.json` and push. Without a new version, installed copies don't update.

## License

[MIT](LICENSE)
