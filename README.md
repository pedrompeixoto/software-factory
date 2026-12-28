# <img src="assets/logo.svg" alt="" width="40"> Software Factory

A [Claude Code](https://code.claude.com) plugin that takes tickets or descriptions and implements it.

<img src="assets/flow.svg" alt="Each job goes through intake, plan, build, review (UI / UX, security and code), approve, PR and merge, and the PR waits for you by default. Intake may stop with questions for you, and review can send a job back to build with changes, for at most 2 fix rounds. If a PR is watched, fixes are added to it while it waits." width="720">

- **Each job is isolated.** It gets its own git worktree, and its own branch if it changes code. Up to three jobs run at once, and jobs that would edit the same files wait for each other.
- **It asks before it guesses.** Intake reads each job against your code. If it is clear, it goes on. If it needs a decision from you, it asks for your input. 
- **Multiple agents, each with one role.** They get their context from files (`spec.md`, `build.md`, the reviews).
- **You decide what merges.** By default every job that changes code stops at a pull request and waits for you, with the option to auto merge low risk changes.
- **A desktop app** shows every job of all your projects, with its reviews and files. Approve, send back, answer, start, pause and stop jobs there, and change the settings.
- **Its rules are code, not prompts.** A small Rust program owns the board, git, GitHub and the merge rules. It merges only after it has checked every rule.

## Install

You need a Mac with Apple silicon or Linux, Claude Code, `git`, `curl`, the [GitHub CLI](https://cli.github.com) signed in (`gh auth login`), and a project whose `origin` is on GitHub.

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

The first command downloads the factory's program from this repo's releases to `~/.cache/software-factory/`. It runs only if its SHA-256 is the one in the plugin.

## Use

| Command | What it does |
|---|---|
| `/factory:run <description>` | Creates a job from a description and takes it through the loop. |
| `/factory:run <ticket>` | Creates a job from a ticket: `#12`, `ENG-12` or its link |
| `/factory:next [n]` | Adds new tickets to `.factory/backlog.md`, if you connected a tool, and starts its first `n` unchecked lines |
| `/factory:intake` | Takes in new labelled tickets, and builds none of them unless [`next`](#starting-tickets-automatically) is `auto`. Also runs by itself every hour (the intake frequency is configurable) |
| `/factory:answer <job-id> <answer>` | Answers the questions of a job that needs your input |
| `/factory:approve <job-id>` | Merges a job that is waiting for your review |
| `/factory:rework <job-id> <feedback>` | Sends a waiting job back to the builder |
| `/factory:pause <job-id>` | Stops a job's agents now, and keeps its work so far |
| `/factory:resume <job-id>` | Goes on with a paused job from where it was |
| `/factory:stop <job-id>` | Ends a job for good, and deletes nothing |
| `/factory:fix <job-id> [words]` | Starts a job that fixes what a merge [broke on your base branch](#after-a-merge). The words are for the builder |
| `/factory:revert <job-id>` | Opens a PR that undoes a merge which [broke your base branch](#after-a-merge) |
| `/factory:talk <job-id>` | Interrupts a job's agent, so that you can [talk with it](#talk-with-an-agent). Add `end` to let it go on |
| `/factory:watch <job-id or PR>` | Looks after an open PR until it is ready: a job's, or one that the factory didn't open, `#12` or its link. Add `stop` to end it |
| `/factory:review <PR>` | Reviews an open PR that the factory didn't open, `#12` or its link, and posts the result on it |
| `/factory:app` | Opens the desktop app, and downloads it the first time |
| `/factory:connect` | Connects the session to the app, and goes on with the jobs that are under way |
| `/factory:board` | Shows the unfinished jobs, the backlog and the watches |
| `/factory:init` | Writes or reviews `.claude/factory.md` |

### Pause and stop

You can pause or stop any unfinished job that the factory opened. Both stop its agents at once, free its slot and end its watch.

- **A paused job** keeps its worktree, also work that isn't committed. `/factory:resume` puts it back to where it was, and a step that was cut off runs again. In a review, the verdicts that are in still count, unless the branch has a new commit. If no slot is free, or another job now changes the same files, it waits.
- **Your approval doesn't survive a pause.** If you pause a job after you approved it and before it is merged, approve it again.
- **A stopped job can't be resumed.** Its worktree, branch, PR and ticket stay, and so do its files in `.factory/`. Remove what you don't need. The factory doesn't take its ticket or backlog line by itself again, but `/factory:run` starts the work again as a new job.
- **Only a Claude Code session can stop agents.** A click in the app waits until the connected session takes it, and agents of another session go on until they end. Their results don't count while the job is paused or stopped.

### Talk with an agent

`/factory:talk <job-id>` interrupts the agent that works on a job. It says where it is, and your next messages in the session go to it. `/factory:talk <job-id> end` lets the same agent go on from where it stopped.

- **You can talk with** intake, the planner and the builder, also while it fixes what a review found. Not with the reviewers or the approver, and not during a fix of a [watched PR](#watching-a-pr).
- **Nothing starts over.** The agent keeps its context, and the job keeps its stage and its worktree, also work that isn't committed. Only a command that was cut off may run again. After `/factory:pause`, the step runs again with a new agent.
- **What you decide counts.** At the end, it is added to the job's `feedback.md`, which wins over the spec.
- **During the talk, the agent is told to only read and answer.** That is an instruction and not a lock, but nothing it does counts as a result until you end the talk.
- **Only you start and end a talk,** by typing the command, and only one can be open at a time.
- **It works only in the session that started the agent.** If that session is gone, use `/factory:pause` and then `/factory:resume`. What was decided in the talk isn't noted then.
- **The job keeps its slot** until you end the talk. There is no time limit.

## The app

`/factory:app` opens it. It shows the projects in which you have used the factory, one at a time.

- **Buttons:** Approve, Rework, Answer, Start, Pause, Resume, Stop, Fix, Revert, Watch and Review do the same as the commands. New job, Start next, Get tickets and Review / watch PR do the same as `/factory:run`, `/factory:next`, `/factory:intake`, and `/factory:review` or `/factory:watch`. Start next asks how many jobs to start. Review / watch PR lists the repo's open PRs that the factory didn't open, so that you can search them by title or number, and choose one. A click counts as your approval, as typing the command does. Once you approve a job, Approve is gone until the job needs your approval again.
- **Auto start** is a switch at the top. It shows if [ready tickets start by themselves](#starting-tickets-automatically) in this project, and turns that on or off.
- **Pause and Stop** are in a job's panel, which opens from its card. A paused card shows Resume.
- **A Claude Code session does the work,** since only it can start agents. If none is connected, your requests wait, and Open a session starts one in a terminal. To connect a session that is open already, type `/factory:connect` in it. A busy session takes a request after its current step. If it hasn't come back after 10 minutes, the app says that no session is connected.
- **What a builder is doing:** while it works, the job's card shows its current step, such as "Running the tests · 4 min", and says when nothing has happened for 5 minutes. Steps, in the job's details, lists what it did, and also shows the commands. The app reads this from Claude Code's own transcript on this computer. It can show private values, such as the arguments of a command, but it is never published. The list is gone once Claude Code deletes the transcript, if you stop the job, or if you pause it during a build.
- **Which model works on a job:** the job's card shows the Claude model and the effort of the agent that works on it now, such as "Opus 5.6 · high effort". That is what the agent really runs with, also if you set nothing. A review can show more than one. Nothing shows until the model is known, which is after the agent's first reply.
- **How many tokens a job has used:** the job's card shows a total, such as "84k tokens", until the job is merged. It is the input, output and cache writes of all agents that worked on the job, in every attempt. Cache reads aren't included, and neither is the Claude Code session itself. The app counts them in Claude Code's own transcripts on this computer. Once Claude Code deletes the transcript of a run, that run is missing from the total, and if none is left, nothing shows.
- **Settings** and the Auto start switch change `.claude/factory.md` in your main checkout. Commit the file afterwards.
- **A job's details** show its files, and under Agents the agent and the Claude model of each step. The model comes from Claude Code's own transcripts on this computer. If it can't be read there, only the agent shows.
- **A job that broke your base branch** stays at the top of "Done" until that branch passes again, with the check that failed, and the buttons Fix and Revert. See [After a merge](#after-a-merge).
- **What a job's tokens were spent on:** Tokens, in the job's details, shows the total, and the tokens of each step, agent, tool and skill. Tokens are input, output and cache writes, and cache reads are a separate number. The Claude Code session that runs the factory isn't included. The numbers of the tools are an estimate, since Claude Code counts tokens for each reply. The app reads all this from Claude Code's transcripts on this computer and doesn't save it, so the numbers are gone once Claude Code deletes the transcripts.
- **It notifies you when a job needs you or broke your base branch,** in any project on its list. This works only while the app is open, also when it is minimized. macOS asks for your permission first. To turn it off, use the notification settings of your system.
- **It opens no port, and loads nothing from the network,** with one exception: when you open the Review / watch PR dialog, it asks GitHub for the repo's open PRs, through your own `gh`. Links open in your browser.
- **It is optional.** Every command works without it. On Linux it needs WebKitGTK, such as `sudo apt install libwebkit2gtk-4.1-0`.

## What stops a merge

The program merges a job only if all of this holds: the factory opened the PR, the last round has three passes, your base branch is merged in, the checks passed for exactly that commit, and that commit is the PR's head on GitHub. On top of that, either you approved the job, or `merge` is `auto`, the approver approved exactly that commit, the ticket isn't from an outsider, no new comment came in, no high-risk path changed, and the job had no conflicts that were resolved after you approved it. If you approve a job that is stuck after 3 rounds, it merges in spite of the open findings.

There is one exception: a [revert](#undoing-a-merge) that you asked for. No reviewer or approver looks at it, so it needs no passes. It never merges without your approval, also with `merge: auto`. With it, it merges only if its branch has nothing but the revert that the program made and clean merges of your base branch, and all other rules hold: your base branch is merged in, and the checks passed for exactly the commit that is the PR's head.

Say which paths are high risk in `.claude/factory.md`. You can protect a wide folder, and make an exception for a safe place inside it:

```md
## Risk levels

- core/**: high
- core/app/ui/**: low
```

- **`high`:** a job that changes one of these files waits for you. One such file is enough, whatever else the job changes.
- **`low`:** an exception inside a `high` path. It only lets the approver decide, as for a path without a level. The reviews, the checks and all other rules above still apply, and the approver can still leave the job to you.
- **The more specific path wins.** If it isn't clear which one that is, as with `**/*.sql` and `src/**`, `high` wins. A level that isn't exactly `low` counts as `high`, and a path that can't be read makes every file high.
- **`.claude/**` and `.github/**` are always high.** No `low` path changes that.
- **`## Protected paths` still works.** It lists paths without a level, such as `- migrations/**`, and each one is `high`.

What else to know about merges:

- **Your approval needs proof:** you typed `/factory:approve`, which a hook notes, or clicked in the app. A model can't start that command. The same goes for `/factory:revert` and `/factory:fix`.
- **Hooks also run in your other projects,** where they do nothing. In a project with a factory, they stop changes to the factory's own files, force-pushes to its branches, and `gh pr merge` for its PRs.
- **This isn't a wall.** Agents run commands as you, so one that is out to get around the program could. For a real wall, turn on [branch protection](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) for your base branch.

### Conflicts with the base branch

If a job has conflicts with your base branch when it is about to be approved or merged, it goes back to the builder by itself, once for each new state of the base branch. Only a [revert](#undoing-a-merge) doesn't: it stops for you.

- **The result is reviewed like new code:** the checks and all three reviews run again. These rounds don't count as fix rounds.
- **An earlier approval doesn't cover it.** If you had approved the job, it needs your approval again, also with `merge: auto`.
- **It waits for you** if the builder can't resolve the conflicts, or if you have to choose between two behaviors. The job then shows the reason and the files, with the full text under Conflict in the app, and its branch is as it was before. `/factory:rework` tells the builder what to do.
- **Work that was dropped** is kept in a local branch, `factory-dropped/<job-id>-<n>`.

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
- assignee: me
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

- **Automatic intake** looks for new tickets every hour. It takes open ones that have the `software-factory` label, are assigned to you, and that nobody has started, adds them to the backlog, and checks if each is ready. Clear ones wait under "Ready" for `/factory:next`. Unclear ones wait with questions. It starts a build only with [`next: auto`](#starting-tickets-automatically). Set another `label` or interval (`intake: 15m`, or `off`) in the settings, or run `/factory:intake` to look now.
- **The schedule lives in your Claude Code session.** Any factory command except `board` and `init` starts it, and it stops when the session closes. Use auto mode for it: otherwise a run stops at the first permission prompt until you answer.
- **A ticket that you send needs no label**: `/factory:run ENG-12`, or a line that you add to the backlog.
- **`assignee`**: with `me`, the default, the factory takes in only tickets that have the label and are assigned to you, the account that is signed in to `gh` or to the MCP server. Several assignees are fine if you are one of them, and tickets without an assignee are left out. If it can't tell who is signed in, it adds none. With `anyone`, every ticket with the label counts. For an MCP server, the session does this filtering, and only for tickets that aren't in the backlog yet. A ticket that you send with `/factory:run`, or a line in the backlog that you start with `/factory:next`, needs no assignee. Lines that are already in the backlog, and existing jobs, stay when the setting or the assignee changes.
- **Unclear tickets** wait for your answer. Use `/factory:answer`, or edit the ticket and run `/factory:answer <job-id>` alone. Questions are never posted on the ticket.
- **`update`**: with `yes`, a ticket moves to in progress when its job starts, gets a link to the PR, and is done when the job merges. GitHub issues are only linked and closed. If you merge a PR on GitHub instead of with `/factory:approve`, the factory notices only while it [watches that PR](#watching-a-pr). Otherwise it doesn't mark a ticket in Linear, Jira or another tool done. The default is `no`: tickets are read and never changed.
- Only the title and description are read, not comments or attachments.
- **Tickets can come from strangers.** On a public repo anyone can write an issue, and can edit it after you label it. Agents are told to treat tickets as data and to leave merging an outsider's issue to you, even with `merge: auto`, but models can be fooled. Read an issue before you label it.

### Starting tickets automatically

By default, a ticket that is ready waits until you start it. Turn on Auto start in the app, or set `next: auto` under `## Settings` in `.claude/factory.md`. Then the factory starts the next one by itself whenever a slot is free, until none is left:

```md
## Settings

- next: auto
```

- **It is off by default:** `next` is `ask` until you change it.
- **`parallel` is the limit** of jobs at once. Jobs that are already queued, such as your own, go first. Then it takes the tickets in the order of the backlog.
- **It doesn't start** lines that you wrote by hand without a ticket, or tickets of outside authors. Start those yourself, with `/factory:next` or in the app.
- **A job that waits for you frees its slot,** so the next ticket starts, and several PRs can wait for you at once. A fix for a [watched PR](#watching-a-pr) needs a slot too, so it can take longer.
- **It waits while your base branch is broken** by a merge of the factory, and goes on by itself once that branch passes again. See [After a merge](#after-a-merge). You can still start a ticket yourself.
- **It works only while a Claude Code session with the factory is open.**

Before you turn it on, know that:

- **It uses up your Claude usage without asking for each ticket.** Every ready ticket is planned, built and reviewed.
- **With `merge: auto`, a ticket can go all the way to a merge with nobody looking.**

To hold one ticket back, pause its job. Closing the ticket, removing its label or assigning it to someone else isn't enough once it was taken in. To end the mode, turn Auto start off, or set `next: ask`. Jobs that are under way go on. If you edit the file by hand, the change applies from the next factory command.

## After a merge

After the factory merges a job, it follows the CI of that commit on your base branch. If CI passes, or there is none, you hear nothing. If the merge seems to have broken the branch, you hear which check failed, with its link, and you choose: [fix it](#fixing-what-it-broke) or [undo the merge](#undoing-a-merge). The factory never does either by itself.

- **It looks every 5 minutes, for at most 2 hours,** and only while your Claude Code session is open. In a new session, the next factory command except `board` and `init` picks it up again. If CI isn't done after 2 hours, it tells you so and stops.
- **It follows only what the factory merged,** and not a PR that you merged on GitHub or that waited in a merge queue. It looks at every check of a push to that commit, also those of other services, but not at nightly runs.
- **A check that failed before the merge doesn't count.** It looks at up to 10 commits before it. If the run before was canceled, nobody can tell which merge did it: you hear of the check, and nothing else happens.
- **A check that looks flaky runs again once.** That works only for GitHub Actions. If it fails again, the merge is blamed. The rerun repeats every failed job of that workflow run and the jobs that depend on them, also one that deploys. If something newer was deployed meanwhile, that can put the older version back.
- **While the branch is broken, no ticket starts by itself.** With [`next: auto`](#starting-tickets-automatically), ready tickets wait. Jobs that are under way go on, and `/factory:next` still starts one. The wait ends by itself once the failed checks pass on a newer commit, or all checks of the newest commit pass. A newest commit for which your CI skips the failed check, such as one that changes only docs, can end it too early. To notice when the branch passes, it goes on looking every 5 minutes, also after the 2 hours, which uses some of your Claude usage.

### Fixing what it broke

`/factory:fix <job-id>`, or Fix in the app, starts a new job that makes the failed checks pass again and keeps what the merge was for.

- **It is a normal job.** It gets the failed checks and their logs, and is planned, built and reviewed. All rules of a merge apply, so with `merge: auto` a fix that changes no high-risk path can merge without you. If an outsider wrote the ticket of the job that it fixes, it waits for you.
- **You can tell the builder more:** `/factory:fix <job-id> Keep the old name`.
- **It takes longer than a revert,** and the branch stays broken meanwhile. You can still ask for the revert. Then stop the fix, or it goes on.
- **If the branch passes again while a fix or a revert is open,** the factory names it and leaves it to you. Stop it if you don't need it any more.
- **One at a time.** If the fix is merged and the branch is still broken, you can start another one.

### Undoing a merge

`/factory:revert <job-id>`, or Revert in the app, opens a PR that undoes a merge which broke your base branch.

- **It starts only when you ask for it, and merges only after you approve it,** with `/factory:approve` or in the app, also with `merge: auto`. Then the factory merges your base branch in, runs your checks, and merges it.
- **No reviewer looks at it.** If its branch gets any other commit, the factory doesn't merge it. You still can, on GitHub.
- **You can't rework or watch it,** since a fix would make it more than a revert. Stop it, and ask for a new one.
- **If later commits changed the same lines,** it can't be undone automatically. Then it says so and opens nothing. If that happens while its PR is open, it stops when you approve it.
- **The ticket and the backlog stay as they are.** Start the work again with `/factory:run`.

## Watching a PR

A PR that waits for you can fail its checks, get conflicts or collect comments. `/factory:watch <job-id>` looks after it until it is merged, closed or ready, and then shows a summary. The app marks a watched PR and shows until when, or that the watch is paused because its session closed.

- **It fixes** failed checks, merge conflicts and review comments that ask for a clear change. It retries a flaky check once, runs your checks before each push, and replies to comments.
- **It leaves to you** design questions, unclear comments, failures that are also on your base branch, and changes to CI, deployment, secrets or dependencies that weren't planned. After 2 failed attempts at the same fix, it stops and asks.
- **It merges only with `merge: auto`,** and only PRs that change no high-risk path and that the approver approves again. With `merge: ask`, the default, it never merges.
- **It never approves or force-pushes,** and is told never to skip or weaken a test.
- **It checks every 5 minutes, for at most 2 hours,** and only while your Claude Code session is open. A fix that is under way may take up to half an hour longer. In a new session, the next factory command except `board` and `init` picks the watch up again. Use auto mode for it: otherwise a check stops at the first permission prompt until you answer.
- **To end it early,** use `/factory:watch <job-id> stop`. `/factory:approve`, `/factory:rework`, `/factory:pause` and `/factory:stop` end it too, and `/factory:resume` doesn't start it again. A fix that isn't pushed yet is taken out of the worktree and kept in a local branch, `factory-dropped/<job-id>-<n>`.
- **`watch`** under `## Settings` in `.claude/factory.md` is `ask` by default: a watch starts only when you type the command. With `auto`, it starts by itself for every PR of the factory that waits for you.

Before you use it, know that:

- **It pushes commits that the three reviewers haven't seen.** The summary lists them. Look at them before you merge.
- **With `merge: auto`, it can merge those commits with nobody looking,** also in a watch that you start yourself. The approver must have approved the job before, and must approve the whole PR again with the new commits. The PR waits for you if the approver escalates it, its ticket is from an outsider, a person pushed to it after the approver's first decision, someone on the team asked for changes or asked to wait, or it has comments from bots or people outside the repo.
- **It posts public replies from your GitHub account.** Each one says that it is automated.
- **It acts only on comments from owners, members and collaborators** of the repo. It lists comments from others and from bots for you, without reading or answering them. Models can still be fooled by a comment or a log.
- **Each push runs your CI,** with the secrets that it has.

### A PR from outside the factory

`/factory:watch <PR>` does the same for an open PR in this project's repo that the factory didn't open: yours, a teammate's, or one from a fork. Give its number or its link. The PR shows under "In review" in the app, then under "Done", also if something is left for you: its note and the summary say what.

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
- **You get the result** in the session, in the app (under "In review" while it runs, then under "Done"), and as one comment on the PR.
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
| `intake`, `planner`, `builder`, `approver` | `opus` |
| `review-ui-ux`, `review-security`, `review-code` | `sonnet` |

- **Values** are `default`, `opus`, `sonnet`, `haiku` and `fable`. An agent that you leave out, or set to `default`, uses the model in the table. Full model ids don't work here.
- **A change applies from the next factory command.** `/tasks` shows the model that a running agent uses. The app shows it too: on the job's card while the agent works, and in the job's details also after the job is done.
- **A weaker model for `approver` or `review-security` weakens a safety check**, above all with `merge: auto`.

## Effort

Effort is how much an agent thinks. To save cost on easy work or get more thinking on hard work, set it for each agent under `## Effort` in `.claude/factory.md`, or in the app's settings:

```md
## Effort

- planner: high
- review-ui-ux: low
```

- **Values** are `default`, `low`, `medium`, `high`, `xhigh` and `max`. An agent that you leave out, or set to `default`, uses what the plugin sets: `high` for `intake`, and no effort of its own for the others. An agent without one runs at your session's effort if it uses the session's model.
- **It needs Claude Code 2.1.292 or later.** With an older version, agents start without it.
- **The environment variable `CLAUDE_CODE_EFFORT_LEVEL` wins over it.**
- **A model without the level that you chose** uses the highest one it has below it. Some older models, such as Haiku 4.5, have no levels.
- **Ultracode isn't a value.** It is a mode of a whole Claude Code session and not an effort level, so an agent can't have it. `xhigh` is the level that `claude --effort ultracode` sets.
- **A change applies to agents that start after it.** A builder that goes on after a review keeps its effort. In the app, the job's card shows the effort of the agent at work.
- **Higher effort costs more.**
- **Lower effort for `approver` or `review-security` weakens a safety check**, above all with `merge: auto`.

## Files

In your project:

| Path | What | In git? |
|---|---|---|
| `.claude/factory.md` | Settings, models, effort, checks and rules | Yes, commit it |
| `.factory/` | Board, backlog, specs, reviews, and for each job a log and the agents and models that ran | No, excluded locally |
| `.claude/worktrees/` | A working copy for each job | No, excluded locally |

The list of your projects is in `~/.software-factory/`.

In this repo, `core/` has the Rust program and the app, `reference/orchestrator.md` tells the session how to do what the program says, `agents/` has the seven agents, `skills/` has the commands, `hooks/` has the hooks, and `scripts/factory` downloads and starts the program.

## Develop

```sh
git clone https://github.com/pedrompeixoto/software-factory
cd software-factory/core && cargo build --release && cargo build --release -p factory-app && cargo test && cd ../..
claude --plugin-dir ./software-factory
claude plugin validate ./software-factory --strict
```

A checkout with a build uses that one, and downloads nothing.

The plugin and the program share one version number. To release:

1. On a branch, raise `version` in `.claude-plugin/plugin.json`, and add a section for it at the top of [CHANGELOG.md](CHANGELOG.md), such as `## 0.7.0: <title> (<date>)`. Move the entries of all files in [`changelog/`](changelog/) into it, with one heading for each group, in the order New, Changed, Fixed, Removed. Then delete those files, except `changelog/README.md`.
2. If `core/` changed, raise `version` in `core/Cargo.toml` too, and push a tag such as `v0.7.0` on the branch. CI builds the programs and publishes the release. Replace `scripts/core.lock` with the lines at the end of its notes.
3. Merge to `main`. Without a new version, installed copies don't update.
4. If `core/` didn't change, push the tag on `main` now. CI publishes only the notes, and the plugin keeps using the programs of the last release that has them.

## License

[MIT](LICENSE)
