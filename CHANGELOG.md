# Changelog

What changed for users in each version. The release workflow copies a version's section into its GitHub release. Changes that aren't released yet are in [`changelog/`](changelog/).

## 0.9.0: Repair a broken base branch, and talk with agents (2026-12-28)

### New

- **The base branch is checked after a merge:** after the factory merges a job, it follows the CI of that commit for up to 2 hours, while your session is open. If the merge seems to have broken the base branch, you hear which check failed, with its link, in the session and in the app. If CI passes, or there is none, you hear nothing. (#86)
- **Fix what a merge broke:** `/factory:fix <job-id>`, or Fix in the app, starts a job that repairs the base branch and keeps the change. It is planned, built and reviewed like any other job. You choose between this and a revert. (#86)
- **Undo a merge:** `/factory:revert <job-id>`, or Revert in the app, opens a PR that undoes a merge which broke the base branch. It waits for your approval, also with `merge: auto`. No reviewer looks at it, and after you approve it, it merges only if it has nothing but the revert and your checks pass. (#86)
- **Talk with an agent at work:** `/factory:talk <job-id>` interrupts the intake, planner or builder agent of a job, and your next messages go to it. `/factory:talk <job-id> end` lets the same agent go on from where it stopped, with what you decided. Nothing starts over. (#83)
- **Risk levels:** protect a wide folder and still let safe places inside it merge without you. Under the new, optional section `## Risk levels` in `.claude/factory.md`, give paths a level, such as `- core/**: high` and `- core/app/ui/**: low`. With `merge: auto`, a job that changes a `high` path waits for you. `low` only lets the approver decide, and skips no check. `## Protected paths` still works, and nothing changes until you add the section. It needs this release: an older version ignores the section, so keep a path under `## Protected paths` if someone still uses one. (#84)
- **Effort of each agent:** choose how much each agent thinks, from `low` to `max`, under `## Effort` in `.claude/factory.md` or in the app's settings. Nothing changes until you set it. It needs Claude Code 2.1.292 or later. (#72)
- **The effort on the card:** in the app, a job's card shows the effort next to the model that works on it now, such as "Opus 5.6 · high effort". (#72)
- **Tokens of a job:** in the app, a job's card shows how many tokens its agents have used so far, such as "84k tokens". Cache reads and the Claude Code session itself aren't included. (#92)
- **What a job's tokens were spent on:** in the app, a job's details have a new entry, Tokens. It shows the total, and the tokens of each step, agent, tool and skill. The numbers of the tools are an estimate. All numbers come from Claude Code's transcripts on this computer, and are gone once Claude Code deletes them. (#93)

### Changed

- **Breaking: only your tickets are taken in.** A ticket must now have the label and also be assigned to you, the account that is signed in to `gh` or to the MCP server. Tickets without an assignee, or assigned only to others, are left out. To take any ticket with the label, as before, set `assignee: anyone` under `## Tickets` in `.claude/factory.md`, or "Assigned to" in the app's settings. A ticket that you send with `/factory:run` needs no assignee. (#76)
- **Auto start waits while the base branch is broken:** with `next: auto`, no ticket starts by itself after a merge of the factory broke the base branch, until that passes again. `/factory:next` still starts one. (#86)
- **Conflicts are resolved without asking you:** a job that has conflicts with the base branch goes back to the builder by itself, and is then checked and reviewed again. You hear from it only if the conflicts can't be resolved or need a choice, or if you had approved the job: then the result needs your approval again. (#85)
- **What a builder is doing, in plain words:** in the app, a job's card says "Running the tests" instead of "Running `npm test`". Steps, in the job's details, also shows the command. A command that the app has no words for still shows as it is. (#77)
- **The model of `intake`:** it now uses `opus`, like the planner, the builder and the approver, and not one fixed version. It follows Claude Code to newer versions of Opus. (#73)
- **Tests are protected in every build:** the builder never skips, deletes or weakens a test, except to match behavior that the job changes on purpose. Before, this rule was only for fixes on open pull requests. (#73)
- **Shorter UI reviews:** the UI / UX reviewer looks at the change first, and stops there if it has no UI. This costs less. (#73)

### Fixed

- **No flicker behind an open dialog:** in the app, when a job moves to another column while a dialog, Settings or a job's details are open, the board behind updates without an animation, and no card shows over what you have open. (#91)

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
