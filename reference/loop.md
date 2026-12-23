# Software factory: the loop

This file belongs with `PLUGIN/reference/orchestrator.md`, which is read first.

## The loop

At most `parallel` jobs are active (intake, planning, building, reviewing or approving, or with a watch whose builder or approver is running). Extra ones are `queued`. Agents run in the background: when one finishes, move that job on, then start queued jobs that can go. Don't wait for one job before serving another.

An `external` job counts as active while it is `reviewing`, and in `watching` only while its builder runs. A review waits in `queued` like any other job. It follows **Review a PR** in `PLUGIN/reference/review-pr.md` or **Watching an outside PR** in `PLUGIN/reference/watch-pr.md`, and not the steps below. It has no `spec.md` and changes at most its PR's own branch, so no job ever waits for it because of its files.

Spawn agents by their type and give only paths and numbers, never a summary of the conversation. Every agent gets `CONFIG`, `BASE` and `JOB`. Do not use the Agent tool's own worktree isolation.

Each time you spawn an agent, look up its entry under `## Models`. If it is `opus`, `sonnet`, `haiku` or `fable`, pass it as the Agent tool's `model` parameter. If it is `default`, leave that parameter out, so that the agent's own file decides. This holds for every spawn, also when you run an agent once more or replace a builder that can't be resumed. A builder that you resume keeps the model it started with.

### 0. Intake

`git fetch origin BASE`. Create `.factory/jobs/<job-id>/` and set `intake`. Save the job in files before you spawn anything: the user's description or plain backlog line, word for word, in `request.md`; for a job from a ticket, the ticket in `ticket.md` (see **Save** under **Tickets** in `PLUGIN/reference/tickets.md`), and `request.md` only if the user added something. Then spawn `factory:intake`.

Read the first line of `intake.md`:

- `READY`: go to step 1. With `auto: true`, set `ready` instead, give up the slot, and wait for the user.
- `NEEDS INPUT`: set `needs-human` with `input`, and its `## Why` in `note`. Show the user the questions.
- Anything else, or no file: run it once more; if that fails too, set `needs-human` with `problem`.

Never answer the questions yourself, and never skip intake because a job looks clear.

### 1. Plan

`git fetch origin BASE`, set `planning`, spawn `factory:planner`.

Then compare the `## Files` list in `spec.md` with those of the other jobs that are building, reviewing or approving, except `external` ones. On any overlap, set `queued` with `waitsFor: "<other id>"`, free the slot, and carry on from step 2 when that job has left those stages.

### 2. Worktree

```sh
git fetch origin BASE
git worktree add "ROOT/.claude/worktrees/<job-id>" -b factory/<job-id> --no-track origin/BASE
```

In the worktree, run the commands under `## Setup` in `CONFIG` and copy the files it lists from `ROOT`. Skip a copy whose source doesn't exist. Never copy signing keys or production secrets, even if they are listed. If setup fails, set `needs-human` with `problem`.

### 3. Build

Set `building`. Spawn `factory:builder`, named `builder-<job-id>` (if the Agent tool takes no name, use that as the description). Save its agent ID in `builder`. Also give it `WORKTREE` and `PORT`.

### 4. Review

Set `reviewing` and add a round with all three `running`. Create `round-<n>/`. In one message, spawn `factory:review-ui-ux`, `factory:review-security` and `factory:review-code`, each with `WORKTREE` and `ROUND` (the round folder), and `PORT` for UI / UX and code.

As each finishes, read the first line of its file and set the chip to `pass` or `changes`. If the file is missing or its first line isn't a valid verdict, run that reviewer once more; if that fails too, set `needs-human` with `problem`.

The round is done only when all three files exist with verdicts:

- All `PASS`: go to step 5.
- Any `CHANGES` in round 1 or 2: set `building` and resume the builder with SendMessage to its saved ID or name, pointing at the round folder. If it can't be resumed, spawn a new one with the same values plus the round folder. Then review again as the next round, with all three reviewers.
- Any `CHANGES` in round 3: set `needs-human` with `review`, and don't open a PR.

### 5. Approve

Set `approving`. Spawn `factory:approver` with `WORKTREE`. Read the first line of `decision.md`:

- `APPROVE` with `merge: auto`: go to **Merge**, unless `ticket.md` says `Outside author: yes`. Then treat it as `merge: ask`.
- `APPROVE` with `merge: ask`: push the branch, open a PR if there is none, and set `needs-human` with `pr` and the note "Ready to merge."
- `ESCALATE`, or anything else: the same, with the approver's reason in `note`.

A `needs-human` job gives up its slot and keeps its worktree. If its PR is open, go on with "When a PR starts to wait" under **Watch** in `PLUGIN/reference/watch-pr.md`.

## Answer

For a job that waits with `input`:

1. Append the user's answer, word for word, to `.factory/jobs/<job-id>/feedback.md` under a dated heading. If the job has a ticket, fetch it again (see **Save** under **Tickets** in `PLUGIN/reference/tickets.md`), since it may have been edited; if that fails, keep the old `ticket.md` and tell the user.
2. Delete the old `intake.md`, so a stale verdict can't count. Clear `reason` and `note`.
3. When a slot is free, go on from step 0 without writing `request.md` again.

If the user answers in the conversation instead of with `/factory:answer`, do the same.

## Merge

If the PR is being watched, end the watch first (see **Ending** under **Watch** in `PLUGIN/reference/watch-pr.md`), with the outcome "stopped". If `watch.md` has a `Not dropped` line, see **Dropping a fix** in `PLUGIN/reference/watch-pr.md` before you go on.

One job at a time. In the job's worktree:

1. `git fetch origin BASE && git merge --no-edit origin/BASE`. On conflicts, `git merge --abort`.
2. Rerun the setup commands and every check in `CONFIG` that applies to the diff. If a test fails that has nothing to do with the change, find out whether it also fails on `BASE`, and tell the user. Merge only after a full run that passes.
3. `git push -u origin factory/<job-id>`, and open a PR if there is none.
4. On conflicts or failures, stop here: `needs-human` with `pr`, and say in `note` what failed. Otherwise merge exactly what was tested:
   `gh pr merge <number> --squash --match-head-commit "$(git rev-parse HEAD)"`
5. Confirm with `gh pr view <number> --json state` that it is `MERGED`. If not (a merge queue or a required check, for example), `needs-human` with `pr`.
6. Clean up from `ROOT`: `git worktree remove .claude/worktrees/<job-id>`, `git branch -D factory/<job-id>`, and `git push origin --delete factory/<job-id>` if the remote branch still exists. If the worktree won't go because it has changes, leave it and tell the user; don't force it.
7. Set `merged`, tick the backlog line if there is one, mark the ticket done if there is one (see **Done** under **Tickets** in `PLUGIN/reference/tickets.md`), and start any job that waited for this one.

When steps 4 or 5 leave the PR open, go on with "When a PR starts to wait" under **Watch** in `PLUGIN/reference/watch-pr.md`.

Never force-push, bypass branch protection, or deploy anything. Merging can trigger the project's own deployment.

**Opening a PR:** `gh pr create --base BASE --head factory/<job-id>`. Write a title and a short body: what changed, how it was checked, and for escalations what to look at. Treat it as public: no secrets, local paths or pasted job files, and nothing quoted from a private ticket. For a job from a ticket, end the body with its id: for `github`, `Closes <id>` if `update` is `yes` and `Refs <id>` if not; for the others, `Ticket: <id>`.

## Rework

For a job that waits with `input`, go to **Answer** instead. If the PR is being watched, end the watch first (see **Ending** under **Watch** in `PLUGIN/reference/watch-pr.md`), with the outcome "stopped". If `watch.md` has a `Not dropped` line, see **Dropping a fix** in `PLUGIN/reference/watch-pr.md` before you go on. Keep `watch.md` where it is, so that handled comments stay handled, but remove its `From` line and empty its `## Commits`: the reviewers will see those commits now.

1. Append the feedback, word for word, to `.factory/jobs/<job-id>/feedback.md` under a dated heading.
2. Move the old `round-*` folders and `decision.md` into `attempt-<k>/` in the job folder, so stale verdicts can't count. Set `rounds` to `[]` and clear `reason` and `note`. Keep `pr`: the same PR is updated later.
3. When a slot is free and its files overlap no active job, set `building`, resume the builder pointing at `feedback.md` (or spawn a new one), and go on from step 4 with round 1. If the job stopped before it had a worktree, a spec or a `READY` from intake, start at that step instead.
