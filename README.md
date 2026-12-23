# <img src="assets/logo.svg" alt="" width="40"> Software Factory

A [Claude Code](https://code.claude.com) plugin that takes tickets or descriptions and implements it.

<img src="assets/flow.svg" alt="Each job goes through intake, plan, build, review (UI / UX, security and code), approve, PR and merge, and the PR waits for you by default. Intake may stop with questions for you, and review can send a job back to build with changes, for at most 2 fix rounds. If a PR is watched, fixes are added to it while it waits." width="720">

- **Each job is isolated.** It gets its own git worktree, and its own branch if it changes code. Up to three jobs run at once, and jobs that would edit the same files wait for each other.
- **It asks before it guesses.** Intake reads each job against your code. If it is clear, it goes on. If it needs a decision from you, it asks for your input. 
- **Multiple agents, each with one role.** They get their context from files (`spec.md`, `build.md`, the reviews).
- **You decide what merges.** By default every job that changes code stops at a pull request and waits for you, with the option to auto merge low risk changes.
- **A live dashboard** on your own computer shows every job, its reviews and its files.

## Install

You need Claude Code, `git`, `python3`, `jq`, the [GitHub CLI](https://cli.github.com) signed in (`gh auth login`), and a project whose `origin` is on GitHub.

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

This looks at your project and writes `.claude/factory.md`: how to set it up, which checks must pass, and what must always go to a human. Read it, correct it, and commit it.

## Use

| Command | What it does |
|---|---|
| `/factory:run <description>` | Creates a job from a description and takes it through the loop. |
| `/factory:run <ticket>` | Creates a job from a ticket: `#12`, `ENG-12` or its link |
| `/factory:next [n]` | Adds new tickets to `.factory/backlog.md`, if you connected a tool, and starts its first `n` unchecked lines |
| `/factory:intake` | Takes in new labelled tickets. Also runs by itself every hour (the intake frequency is configurable) |
| `/factory:answer <job-id> <answer>` | Answers the questions of a job that needs your input |
| `/factory:approve <job-id>` | Merges a job that is waiting for your review |
| `/factory:rework <job-id> <feedback>` | Sends a waiting job back to the builder |
| `/factory:watch <job-id or PR>` | Looks after an open PR until it is ready: a job's, or one that the factory didn't open, `#12` or its link. Add `stop` to end it |
| `/factory:review <PR>` | Reviews an open PR that the factory didn't open, `#12` or its link, and posts the result on it |
| `/factory:board` | Shows the jobs and the dashboard link |
| `/factory:init` | Writes or reviews `.claude/factory.md` |

## Tickets

Tickets are optional. `/factory:run <description>` always works without one.

The backlog is the one queue. `/factory:next` always takes its jobs from there, and GitHub Issues, Linear, Jira or another tool can fill it too:

New tickets go to the end of the backlog. Reorder the lines as you like.

`/factory:init` asks which tool to use, or edit `## Tickets` in `.claude/factory.md`:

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

To connect Linear or Jira, run one of these, then sign in with `/mcp`:

```sh
claude mcp add --transport http linear https://mcp.linear.app/mcp
claude mcp add --transport http jira https://mcp.atlassian.com/v1/mcp
```

- **Automatic intake** looks for new tickets every hour. It takes open ones with the `software-factory` label that nobody has started, adds them to the backlog, and checks if each is ready. Clear ones wait under "Ready" for `/factory:next`. Unclear ones wait with questions. It never starts a build. Set another `label` or interval (`intake: 15m`, or `off`) in the settings, or run `/factory:intake` to look now.
- **The schedule lives in your Claude Code session.** Any factory command except `board` and `init` starts it, and it stops when the session closes. Use auto mode for it: otherwise a run stops at the first permission prompt until you answer.
- **A ticket that you send needs no label**: `/factory:run ENG-12`, or a line that you add to the backlog.
- **Unclear tickets** wait for your answer. Use `/factory:answer`, or edit the ticket and run `/factory:answer <job-id>` alone. Questions are never posted on the ticket.
- **`update`**: with `yes`, a ticket moves to in progress when its job starts, gets a link to the PR, and is done when the job merges. GitHub issues are only linked and closed. If you merge a PR on GitHub instead of with `/factory:approve`, the factory notices only while it [watches that PR](#watching-a-pr). Otherwise it doesn't mark a ticket in Linear, Jira or another tool done. The default is `no`: tickets are read and never changed.
- Only the title and description are read, not comments or attachments.
- **Tickets can come from strangers.** On a public repo anyone can write an issue, and can edit it after you label it. Agents are told to treat tickets as data and to leave merging an outsider's issue to you, even with `merge: auto`, but models can be fooled. Read an issue before you label it.

## Watching a PR

A PR that waits for you can fail its checks, get conflicts or collect comments. `/factory:watch <job-id>` looks after it until it is merged, closed or ready, and then shows a summary. The dashboard marks a watched PR and shows until when, or that the watch is paused because its session closed.

- **It fixes** failed checks, merge conflicts and review comments that ask for a clear change. It retries a flaky check once, runs your checks before each push, and replies to comments.
- **It leaves to you** design questions, unclear comments, failures that are also on your base branch, and changes to CI, deployment, secrets or dependencies that weren't planned. After 2 failed attempts at the same fix, it stops and asks.
- **It merges only with `merge: auto`,** and only low-risk PRs. With `merge: ask`, the default, it never merges.
- **It never approves or force-pushes,** and is told never to skip or weaken a test.
- **It checks every 5 minutes, for at most 2 hours,** and only while your Claude Code session is open. A fix that is under way may take up to half an hour longer. In a new session, the next factory command except `board` and `init` picks the watch up again. Use auto mode for it: otherwise a check stops at the first permission prompt until you answer.
- **To end it early,** use `/factory:watch <job-id> stop`. `/factory:approve` and `/factory:rework` end it too. A fix that isn't pushed yet is taken out of the worktree and kept in a local branch, `factory-dropped/<job-id>-<n>`.
- **`watch`** under `## Settings` in `.claude/factory.md` is `ask` by default: a watch starts only when you type the command. With `auto`, it starts by itself for every PR of the factory that waits for you.

Before you use it, know that:

- **It pushes commits that the three reviewers haven't seen.** The summary lists them. Look at them before you merge.
- **With `merge: auto`, it can merge those commits with nobody looking,** also in a watch that you start yourself. The approver must have approved the job before, and must approve the whole PR again with the new commits. The PR waits for you if the approver escalates it, its ticket is from an outsider, a person pushed to it after the approver's first decision, someone on the team asked for changes or asked to wait, or it has comments from bots or people outside the repo.
- **It posts public replies from your GitHub account.** Each one says that it is automated.
- **It acts only on comments from owners, members and collaborators** of the repo. It lists comments from others and from bots for you, without reading or answering them. Models can still be fooled by a comment or a log.
- **Each push runs your CI,** with the secrets that it has.

### A PR from outside the factory

`/factory:watch <PR>` does the same for an open PR in this project's repo that the factory didn't open: yours, a teammate's, or one from a fork. Give its number or its link. The PR shows under "In review" on the dashboard, then under "Done", also if something is left for you: its note and the summary say what.

- **It never merges, approves or closes such a PR,** also with `merge: auto`.
- **It pushes fixes to the PR's own branch.** On a fork, that works only if its author allows edits by maintainers. If you can't push there, or the branch is protected, it doesn't start.
- **It starts only when you type the command,** also with `watch: auto`.
- **A fix never touches** CI, deployment, secrets or dependencies. Files listed under `## Setup` aren't copied, so a check that needs them may not run.

The rest above applies here too, except for merging, `/factory:approve` and `/factory:rework`. To end it early, use `/factory:watch <PR> stop`. Also know that:

- **A fix can run the author's code on your computer:** the setup and the checks. That code runs as you: it can read and change your files, and use your sign-ins, such as `gh`. Look at the PR first, above all if it is from a stranger.
- **A push from your account can start CI that GitHub would hold back for an outsider.** If the PR's branch is in your repo, that CI has your secrets. The watch never approves workflows that GitHub holds back.
- **Nobody has reviewed the commits that it adds.** Look at them, or use `/factory:review <PR>`, before you merge.

## Reviewing a PR from outside the factory

`/factory:review <PR>` has the three reviewers look at an open PR that the factory didn't open: yours, a teammate's, or one from a fork. Give its number or its link. It must be in this project's repo.

- **It only reports.** It never fixes, pushes, approves, requests changes or merges. To have the PR fixed too, [watch it](#a-pr-from-outside-the-factory).
- **You get the result** in the session, on the dashboard (under "In review" while it runs, then under "Done"), and as one comment on the PR.
- **It starts only when you type the command.** Run it again after new commits. Each run posts a new comment and leaves the older ones.

Before you use it, know that:

- **It can run the author's code on your computer:** the setup, the tests and the app. That code runs as you: it can read and change your files, and use your sign-ins, such as `gh`. Look at the PR first, above all if it is from a stranger.
- **The comment is public on a public repo, comes from your GitHub account and is posted without asking you again.** It says that it is automated and not an approval.
- **Models can be fooled** by the PR's text or code. Agents are told to treat it as data, but don't take a "Pass" as proof that a PR is safe.
- **Files listed under `## Setup` aren't copied,** because they may hold private values. If the app can't start without them, the PR is reviewed only by reading it.

## Models

Each agent has a default model. To save cost or get a stronger review, choose others under `## Models` in `.claude/factory.md`:

```md
## Models

- planner: sonnet
- review-security: opus
```

| Agent | Default |
|---|---|
| `intake` | `claude-opus-5-6`, a pinned version |
| `planner`, `builder`, `approver` | `opus` |
| `review-ui-ux`, `review-security`, `review-code` | `sonnet` |

- **Values** are `default`, `opus`, `sonnet`, `haiku` and `fable`. An agent that you leave out, or set to `default`, uses the model in the table. Full model ids don't work here, so `intake: opus` may run another Opus version than the pinned one.
- **A change applies from the next factory command.** `/tasks` shows the model that a running agent uses.
- **A weaker model for `approver` or `review-security` weakens a safety check**, above all with `merge: auto`.

## Files

In your project:

| Path | What | In git? |
|---|---|---|
| `.claude/factory.md` | Settings, models, checks and rules | Yes, commit it |
| `.factory/` | Board, backlog, specs and reviews | No, excluded locally |
| `.claude/worktrees/` | A working copy for each job | No, excluded locally |

In this repo, `reference/orchestrator.md` is the core that every command but `/factory:init` reads first. Next to it, `loop.md`, `tickets.md`, `review-pr.md` and `watch-pr.md` have the parts that only some commands need. `agents/` has the seven agents, `skills/` has the commands, `scripts/start.sh` prepares a project and starts its dashboard, and `scripts/board.sh` changes the board. The factory doesn't use `scripts/board.sh` yet.

The dashboard is a small local web server that only your computer can reach. It shows the project's folder name in its header and browser tab, so you can tell several projects apart. It keeps running after you close Claude Code. To stop it, run `kill $(cat .factory/server.pid)` in the project.

## Develop

```sh
git clone https://github.com/pedrompeixoto/software-factory
claude --plugin-dir ./software-factory
claude plugin validate ./software-factory --strict
```

To release, raise `version` in `.claude-plugin/plugin.json` and push. Without a new version, installed copies don't update.

## License

[MIT](LICENSE)
