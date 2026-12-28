# A Rust core for the factory

Status: built, all five steps at once. This is the reasoning behind it, and the code is what counts. What turned out differently:

- **The user's approval has proof.** A trial showed that the hook `UserPromptExpansion` gets the command and the job id when a person types `/factory:approve`. The core accepts only that, or a click in the app.
- **The app has buttons and settings from the start.** A click leaves a request in `.factory/requests.json`. `factory wait`, which the session runs in the background, ends when there is one, and that wakes the session.
- **`factory next` gives a `tell` only once.** All other actions are repeated until a result comes in.
- **The builder writes the PR's text,** in `pull-request.md`, which saves a step.
- **The session judges comments and failed checks,** with a file of questions and a file of answers. Everything else in a watch is code.
- **A job that is stuck after 3 rounds can still be merged by the user,** as before.

## Summary

Move the factory's rules out of prompts and into a small Rust program, `factory`. The program owns state, git, GitHub and the merge rules. The skills ask it what to do next, start the agents, and talk to the user. The agents keep the work that needs judgment.

The dashboard becomes a desktop app with its own window, in the same Rust project. It is optional: the factory works without it.

Hardening and speed are both priorities. Moving the bookkeeping from prompts to code serves both: code follows a rule every time, and it takes no model time or tokens.

## Why

Today the orchestrator is a model that follows about 12,000 words of instructions. That has four problems:

- **Safety rules are requests.** "Never merge without approval" and "always ask a human" hold only if a model reads them and follows them.
- **Nothing tests them.** A change to the loop is checked by reading it. No run proves that round 3 with `CHANGES` stops, or that a stale approval doesn't count.
- **They drift.** When the orchestrator was split into five files, the "Always ask a human" list still named one. Reviewers noticed, but nothing would have stopped a merge.
- **They cost time and tokens.** Watching a PR takes almost half of the words, and most of that is bookkeeping that code does better.

`board.sh` and `state.sh` were the first step. They showed that commands are better than hand-written JSON, but they have no lock and no tests, and they don't decide anything.

## Goals

1. A job can't reach `merged` unless code has checked every merge rule.
2. Every change of state is made by one tested function.
3. Text from outsiders never passes through a shell.
4. A session that is cut off can always go on from a known state.
5. Users need only Claude Code, `git` and `gh`: no `python3` and no `jq`. Only the desktop app may need more, on Linux.
6. The factory is faster: a job and a watch spend less time and fewer tokens outside the agents' own work than they do today. Measure both before step 1, and again after each step.
7. The dashboard is a desktop app that shows all of the user's projects in one window, with no local web server and no open port.

**Not goals:** a hosted service, a database, Windows, or replacing Claude Code's own agents. The core doesn't call a model.

## Who does what

| Core | Skills | Agents | Desktop app |
|---|---|---|---|
| Stages, slots, rounds, queue | Ask the core for the next step | Intake, plan, build, review, approve | Shows the jobs, their reviews and files |
| Worktrees, branches, pushes, PRs | Start and resume agents | Decide if a comment is clear | Shows several projects |
| Merge rules | Pass on questions and results | Fix code and conflicts | |
| Reading CI, tickets and comments | Schedule intake and watches | | |
| Downloading and opening the app | Tickets from MCP servers | | |

The core can't start an agent: only the Claude Code session can. It also can't reach MCP servers, so the skill reads Linear or Jira tickets and hands them over as a file.

## How a skill uses it

```
factory next   → what to do now, as JSON
  start the agents that it names, or tell the user what it says
factory done <job> <step>   → the core reads the result file and moves the job on
  repeat until next says "wait" or "idle"
```

An answer of `factory next`:

```json
{
  "actions": [
    {
      "do": "spawn",
      "job": "snooze-reminders",
      "step": "review-code",
      "agent": "factory:review-code",
      "model": null,
      "prompt": "CONFIG: ...\nBASE: main\nJOB: ...\nWORKTREE: ...\nROUND: ...\nPORT: 5301"
    },
    { "do": "tell", "job": "export-csv", "text": "PR #12 waits for you." }
  ]
}
```

Actions are `spawn`, `resume`, `ask`, `tell`, `run-checks`, `wait` and `idle`. `next` changes nothing that can't be asked for again: calling it twice gives the same actions until `done` reports a result.

### Commands

| Command | Does |
|---|---|
| `factory state` | Prints what `state.sh` prints now |
| `factory board ...` | Same commands and arguments as `board.sh` |
| `factory add`, `answer`, `rework` | Create a job or give it input, with the text from a file |
| `factory next`, `factory done` | Drive the loop |
| `factory merge <job>` | Checks every merge rule, then merges |
| `factory watch <job or PR>` | One check of a watched PR: CI, conflicts, new comments |
| `factory app` | Opens the desktop app at this project, and downloads it the first time |
| `factory guard` | The hook below |

## The merge rules

`factory merge` refuses, and says why, unless all of these hold:

1. The job is one that the factory built. An outside PR is never merged.
2. The last round has three `PASS` verdicts, given for the commit that is being merged or for one that the approver has judged since.
3. Either the user approved this job, or `merge` is `auto`, the approver wrote `APPROVE` for exactly this commit, the ticket isn't from an outsider, and no high-risk path changed.
4. `BASE` is merged in, and the checks passed after that.
5. The head on GitHub is the commit that was checked.

If merging in `BASE` makes a new commit, `auto` needs a new `APPROVE`. A user's approval still holds, as it does today.

**High-risk paths** are matched by code. Two optional sections in `.claude/factory.md` list them:

```md
## Protected paths

- reference/**
- core/**

## Risk levels

- skills/**: high
- core/app/ui/**: low
```

A path under `## Protected paths` is `high`. A `low` path is an exception to a `high` one only if it is clearly inside it, or is one exact file where the `high` one has a wildcard. Otherwise `high` wins. A job with one high file waits for a human. A level that isn't exactly `low` is `high`, and a path that can't be read makes every file high. `.claude/**` and `.github/**` are always high. The "Always ask a human" section stays, for rules that need judgment, and the approver still reads it. A project without these sections works as it does now.

## What this can and can't stop

Agents run shell commands as the user. They can write any file that the user can, also the board or `decision.md`, and can call `gh` directly. So the core protects against mistakes, drift and most injected instructions, not against a determined attacker on the same computer. Three layers cover more of that:

1. **The core** is the only path that the instructions name, and it checks its rules every time.
2. **A plugin hook** runs `factory guard` before Bash, Write and Edit calls. It denies direct changes to `board.json`, force-pushes to factory branches, and `gh pr merge` for a PR on the board. It must stay silent about everything else, because a plugin's hooks run in all of the user's projects. Claude Code's docs call hook filters on Bash commands best effort, so this catches accidents and isn't a wall.
3. **Branch protection on GitHub** is the only real wall. `main` in this repo has none today. `/factory:init` should check for it and recommend it, above all with `merge: auto`.

**Proving that the user approved.** The core can't tell who ran `factory merge`. A hook on the prompt that the user types could record `/factory:approve <job>` before the model sees it, and the core would accept only that record. This needs a short trial first. A button in the desktop app is another option. For both, see the open questions.

Hooks that fail to start let the call go ahead by default. Setting `onFailure` to `block` changes that, but needs Claude Code 2.1.295 or later, and a missing binary would then block the user's work everywhere. The guard should therefore fail open.

## State

- `board.json` keeps its place and format, so existing projects go on working. Unknown fields are kept. The desktop app reads it through the shared library and, while it is read-only, never writes it.
- Every write takes a file lock, writes a temporary file and renames it. The lock belongs to the process, so it is released if the process dies.
- Each job gets a `log.jsonl`: time, old stage, new stage, commit and reason. It answers "why did this merge?".
- Before a push, a PR or a merge, the core writes down what it is about to do. If it is cut off, the next run looks at GitHub to see if it happened, and never does it twice.
- `next` works out what to do from the files alone, so a new session goes on where the last one stopped.

## The desktop app

The dashboard is a desktop app with its own window, not a page in a browser. It is a program of its own, next to `factory`, so that the command that skills call stays small, starts fast and works without a screen.

- **Window:** it is built with [Tauri](https://v2.tauri.app/), which shows HTML in the system's own web view. So `reference/dashboard.html` can be reused as its interface, still as plain HTML, CSS and JavaScript. It is built into the app, and asks the app for files instead of fetching them from a server.
- **No server:** `python3`, the ports 8420 to 8429 and the copy of the page in `.factory/` go away. When a project moves to the app, the factory also stops the old server, if it still runs and answers with the project's `id`.
- **Projects:** each project keeps its own board. The factory adds a project to a list in the user's own folder, outside any repo, when a skill first runs there. The app shows the projects on that list in one window, and says so if a folder is gone.
- **Read-only at first,** as the dashboard is now. Buttons such as approve could come later: see the open questions.
- **Outside text:** the interface can only ask for the board and the job files of a listed project. It can't run a command, and loads nothing from the network, with one exception: when the user opens the dialog to review or watch a PR, the app asks GitHub for the repo's open PRs, through the user's own `gh`. Text is shown as text, never as HTML, and only `https://` links open, in the user's browser.

The factory must work without the app: on a server, over SSH, or when it can't be downloaded. `/factory:board` then still shows the jobs in the session, and a failed download never stops a job.

## Outside text

- `git` and `gh` are started with a list of arguments, never through a shell.
- Titles, comments and logs are printed as JSON strings, without control and invisible characters.
- Comments from people without a role in the repo are listed by author and link only, as now.
- Every network call has a time limit. A failure is never shown as "nothing new".
- Branch names, job ids and `base` are checked against a short list of allowed characters.

The commands under `## Checks` do run in a shell, since they are the project's own. They are read from the main checkout, never from a PR.

## Code

A `core/` folder with one Rust workspace: a shared library and two programs.

| Part | Holds |
|---|---|
| Library: `rules` | The stages and the merge rules, as functions without side effects |
| Library: `board`, `config` | Reading and writing the project's files |
| Library: `git`, `github` | Starting `git` and `gh`, with time limits |
| Program: `factory` | Commands and output |
| Program: the desktop app | The window and its interface, moved from `reference/dashboard.html` |

`rules` takes the current state and a result, and returns the new state and the actions. It is where the tests go. Dependencies stay few: `serde`, `serde_json` and a glob matcher. Only the desktop app depends on Tauri, which brings many more, so `factory` never includes them.

**Tests**

- A table of every stage and result, with what must follow.
- One test for each merge rule that breaks only that rule and expects a refusal.
- `factory board` against `board.sh`: the same calls must give the same board.
- The app gives its interface only the files of a listed project, changes none of them, and opens no port.
- `factory` runs on a computer with no screen and no web view library.
- Whole runs in temporary repos with a fake `gh`, also cut off at each step.

## Getting it to users

The plugin is installed from git, so it has no build step to compile Rust on the user's computer.

1. CI builds `factory` for macOS (arm64) and Linux (arm64, x86_64, static), and publishes them as a GitHub release, `v<version>`.
2. The plugin has a file, `scripts/core.lock`, with that release and the SHA-256 of each download.
3. `scripts/factory`, a short `sh` script, finds the binary in `~/.cache/software-factory/<version>/`. If it isn't there, it downloads it, checks the SHA-256, and only then runs it. If the sum is wrong, it deletes the file and stops.

The desktop app is in the same release, but apart: `factory app` downloads it only when the user first opens it, with the same version and SHA-256 checks. What it costs:

- **Larger downloads.** The app is larger than the command. Users who never open it don't pay for that.
- **Signing on macOS.** If people download the app in a browser, macOS warns about it unless it is signed and notarized, which needs a paid Apple Developer account and secrets in CI. A download by `factory app` should avoid the warning, but that needs a trial.
- **A web view library on Linux.** The app needs WebKitGTK (`webkit2gtk-4.1`), so it can't be one static file as `factory` is. If the library is missing, `factory app` says what to install.

The sums are in the plugin's own repo, so a changed release file alone can't reach users.

Two other ways were considered:

- **Binaries in the repo:** simplest for users and works offline, but every release adds several megabytes to the history for ever.
- **A top-level `bin/` folder in the plugin:** puts `factory` on the path, but claude.ai and Cowork don't install plugins that have one.

"No build step" in `.claude/factory.md` changes to "no build step for users".

## Steps

Each step is a release of its own, and the factory works after each one.

| Step | Adds | Removes | Done when |
|---|---|---|---|
| 1. State | `state`, `board`, lock, CI, releases, `scripts/factory` | `board.sh`, `state.sh`, `jq` | Same output as the scripts, and two writers at once lose nothing |
| 2. Loop | `add`, `next`, `done`, `answer`, `rework` | Most of `loop.md` and `tickets.md` | A job runs from description to PR, also when cut off at any step |
| 3. Merge | `merge`, high-risk paths, `guard` | The merge steps in `loop.md` | Every merge rule has a test that expects a refusal |
| 4. Watch | `watch`, outside PRs | Most of `watch-pr.md` and `review-pr.md` | A PR with failed CI, a conflict and a comment gets ready |
| 5. Desktop app | The app, `factory app`, the list of projects | `python3`, the local server and its ports, `reference/dashboard.html` | The app shows what the dashboard shows now, for two projects in one window, and a job still runs without the app |

Step 1 comes first because it proves the hardest part to change later: building and delivering a binary. Steps 2 and 4 are where most of the speed comes from, since they remove most of the instructions that a model follows today. Step 3 is where most of the safety comes from. If steps 1 and 2 go well, step 3 could be moved forward. Step 5 comes last because nothing else needs it, and until then the dashboard works as it does now.

**The jobs that are under way.** `use-board-script` and `load-state` are still worth merging. They make the instructions call commands, and step 1 only changes which program answers. A separate job to harden `state.sh` isn't needed, since step 1 replaces it.

## Risks

- **Two sets of rules during the move.** Each step must delete the instructions that it replaces, in the same PR.
- **The factory changes itself.** It runs from the installed copy, so a bad change shows only after a release. Try each release in a test project first.
- **More to maintain.** CI, releases, four binaries of `factory` and a desktop app for each system are new work for a project that has none of it.
- **Less flexible.** A model can improvise when something odd happens; code stops. Every refusal must say what is wrong and how to go on.
- **The app looks different on each system.** It uses the system's web view, so an old one can lack something that the interface needs. Test it on macOS and Linux, and keep the interface plain.

## Open questions

1. **Download or commit the binaries?** Recommended: download, with the sums in the repo.
2. **Can a prompt hook record the user's approval?** Try it before step 3. If it can't, the core trusts the skill, which only the user can start. Another option, after step 5, is an approve button in the desktop app: a click there could be the proof, since a model can't type it in the session. Neither is a wall, because an agent that runs as the user could still write the record itself.
3. **Should checks have a form that code can read?** `## Checks` is prose with conditions, such as "if `start.sh` changed". Recommended: start with the `run-checks` action, where the session runs them and reports, and add a stricter form later if it is needed.
4. **Turn on branch protection for `main` now?** Recommended: yes. It doesn't depend on any of this.
5. **Should the app get buttons, such as approve, answer and rework?** Recommended: start read-only, and decide after step 5. The app would then have to change state through the same tested functions as `factory`.
6. **Sign and notarize the macOS app?** Recommended: first try if a download by `factory app` opens without a warning. If it does, sign only when people need to download the app in a browser.
