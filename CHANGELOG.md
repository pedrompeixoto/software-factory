# Changelog

What changed for users in each version. The release workflow copies a version's section into its GitHub release. Changes that aren't released yet are in [`changelog/`](changelog/).

## 0.8.0: Start ready tickets automatically (2026-12-25)

### New

- **Start ready tickets automatically:** with the new setting `next: auto`, the factory starts the next ready ticket by itself whenever a slot is free. It is `ask` by default, so nothing changes until you turn it on. The Auto start switch at the top of the app shows if it is on, and turns it on or off. (#68)
- **Start several jobs at once:** Start next in the app asks how many jobs to start, as `/factory:next <n>` does. (#65)
- **The model on the card:** in the app, a job's card shows which Claude model works on it now, such as "Opus 5.6". (#64)

### Changed

- **Choose a PR from a list:** in the app, the button Outside PR is now Review / watch PR. Its dialog lists the repo's open PRs that the factory didn't open, instead of asking for a number or link. (#69)

### Fixed

- **A ticket's title can no longer hide that its author is an outsider.** With `merge: auto`, a title that copied the factory's own words could get around the rule that such a ticket waits for you. (#68)
- **A connected session stays connected after a click:** the app no longer says that no session is connected while the session picks up your request. (#66)

## 0.7.0: Pause, resume and stop jobs (2026-12-25)

### New

- **Pause, resume and stop a job:** `/factory:pause`, `/factory:resume` and `/factory:stop`, or buttons in the app. Pause stops a job's agents at once and keeps its work. Stop ends the job for good, and deletes and closes nothing. (#53)
- **Notifications:** the app tells you when a job of any listed project needs you, also while its window is minimized. macOS asks for your permission first. (#50)
- **What a builder is doing:** in the app, a job's card shows the builder's current step and for how long it has been running, and the job's details list its steps live. (#52)
- **Agents and models:** a job's details in the app show which agent and Claude model did each step. (#54)
- **Get tickets:** a button in the app that looks for new tickets now, as `/factory:intake` does. (#51)

### Changed

- **`/factory:intake` says so when it finds no new tickets.** (#51)
- **One version number:** the program and the desktop app now have the plugin's version, and a release has one tag, such as `v0.7.0`. (#43)

### Removed

- **Intel Macs** are no longer supported: a Mac needs Apple silicon. (#44)

## 0.6.0: A Rust core and a desktop app (2026-12-24)

The factory's rules are now code instead of prompts, and the dashboard is a desktop app. (#42)

### New

- **Desktop app:** `/factory:app` opens it. It shows the jobs of all your projects, and opens no port.
- **Buttons:** approve, rework, answer, start, watch and review jobs, and create new ones, from the app. A Claude Code session does the work, and `/factory:connect` connects an open one.
- **Settings screen** for `.claude/factory.md`.
- **Protected paths:** files listed under `## Protected paths` in `.claude/factory.md` never merge without you. `.claude/**` and `.github/**` are always protected.

### Changed

- **A Rust program runs the loop.** It owns the board, git, GitHub, watches and merges. Claude reads far fewer instructions for each job, and a board change takes about 5 ms.
- **A merge that needs your approval needs proof:** you typed `/factory:approve`, or clicked in the app. Every merge rule is checked again right before the merge.
- **`python3` and `jq` are no longer needed.** The first command downloads the program for your computer, and runs it only if its SHA-256 is in the plugin.

### Removed

- The dashboard in the browser, and its local web server.

### Known limits

- It hasn't yet taken a job through a pull request on the real GitHub, or run a watch with real agents. Start with a small job and `merge: ask`.
- The downloads for Linux and Intel Macs were built and tested by CI, but the published files haven't been tried there. On Linux the app needs WebKitGTK.
- The Mac app isn't signed by Apple.
- "Open a session" in the app takes over from a session that is already connected, without a warning.
- The app has no button to close a job that is no longer needed.

### Updating

- Your board, jobs and `.claude/factory.md` keep working.
- Use one session for each project.

## 0.5.0: Review and watch any PR (2026-12-23)

- **Review any PR:** `/factory:review <PR>` has the three reviewers check an open PR that the factory didn't open, and posts the result on it. (#31)
- **Watch any PR:** `/factory:watch <PR>` fixes failed checks, conflicts and clear review comments on it. It never merges these PRs. (#32)
- **Dashboard:** new "Intake" and "In review" columns, and "Merged" is now "Done". (#30, #31)

## 0.4.0: Watch a PR, and a model for each agent (2026-12-23)

- **Watch a PR:** `/factory:watch <job-id>` looks after a job's PR while it waits for you. With `merge: auto`, it can merge a low-risk PR after the approver has checked it again. (#26)
- **Models:** choose the Claude model of each agent under `## Models` in `.claude/factory.md`. (#24)
- **Flow diagram** in the README. (#22)

## 0.3.0: Project name, ticket icons and reviewer names (2026-12-22)

- **Project name** in the dashboard's header and browser tab. (#9)
- **Ticket icons** show which tool a ticket comes from. (#13)
- **Reviewer names** beside the review marks on each card. (#16)

## 0.2.0: Jobs from tickets, intake questions and a new dashboard (2026-12-22)

- **Tickets:** fill the backlog from GitHub Issues, Linear, Jira and other tools. (#1)
- **Intake:** a new agent checks each job first, and asks you if something is unclear. Labelled tickets are taken in every hour. (#1)
- **Redesigned dashboard,** with what needs you first. (#8)
- **Logo and favicon.** (#6)

## 0.1.0: First version (2026-12-22)

- **The loop:** a planner, a builder, three reviewers and an approver take a job from a description to a reviewed pull request, each job in its own git worktree.
- **A backlog** and a live dashboard on your own computer.
