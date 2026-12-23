# Software factory: the loop

This file belongs with `PLUGIN/reference/orchestrator.md`, which is read first.

## The loop

At most `parallel` jobs are active (intake, planning, building, reviewing or approving, or with a watch whose builder or approver is running). Extra ones are `queued`: a new job already is, and any other gets `stop <job-id> queued`, with the pairs that its `start` would have had. It later goes on from the step that it waited for. Agents run in the background: when one finishes, move that job on, then start queued jobs that can go. Don't wait for one job before serving another.

An `external` job counts as active while it is `reviewing`, and in `watching` only while its builder runs. A review waits in `queued` like any other job. It follows **Review a PR** in `PLUGIN/reference/review-pr.md` or **Watching an outside PR** in `PLUGIN/reference/watch-pr.md`, and not the steps below. It has no `spec.md` and changes at most its PR's own branch, so no job ever waits for it because of its files.

Spawn agents by their type and give only paths and numbers, never a summary of the conversation. Every agent gets `CONFIG`, `BASE` and `JOB`. Do not use the Agent tool's own worktree isolation.

Each time you spawn an agent, look up its entry under `## Models`. If it is `opus`, `sonnet`, `haiku` or `fable`, pass it as the Agent tool's `model` parameter. If it is `default`, leave that parameter out, so that the agent's own file decides. This holds for every spawn, also when you run an agent once more or replace a builder that can't be resumed. A builder that you resume keeps the model it started with.

### 0. Intake

A new job first goes on the board: `add <job-id> +text`, with its `title`, and its `backlog` line and `ticket` if it has them.

`git fetch origin BASE`. Create `.factory/jobs/<job-id>/` if it isn't there, and `start <job-id> intake`. Save the job in files before you spawn anything: the user's description or plain backlog line, word for word, in `request.md`; for a job from a ticket, the ticket in `ticket.md` (see **Save** under **Tickets** in `PLUGIN/reference/tickets.md`), and `request.md` only if the user added something. Then spawn `factory:intake`.

Read the first line of `intake.md`:

- `READY`: go to step 1. With `auto: true`, `stop <job-id> ready` instead, and wait for the user.
- `NEEDS INPUT`: `stop <job-id> needs-human reason=input +text`, with its `## Why` as the `note`. Show the user the questions.
- Anything else, or no file: run it once more; if that fails too, `stop <job-id> needs-human reason=problem +text`, with the `note`.

Never answer the questions yourself, and never skip intake because a job looks clear.

### 1. Plan

`git fetch origin BASE`, `start <job-id> planning`, with `auto=false` for a job that was `auto`, and spawn `factory:planner`.

Then compare the `## Files` list in `spec.md` with those of the other jobs that are building, reviewing or approving, except `external` ones. On any overlap, `stop <job-id> queued waitsFor=<other id>`, and carry on from step 2 when that job has left those stages.

### 2. Worktree

A job that comes here without a slot, because it waited or is reworked, first gets one with `start <job-id> planning`. Its plan is done, so spawn no planner.

```sh
git fetch origin BASE
git worktree add "ROOT/.claude/worktrees/<job-id>" -b factory/<job-id> --no-track origin/BASE
```

In the worktree, run the commands under `## Setup` in `CONFIG` and copy the files it lists from `ROOT`. Skip a copy whose source doesn't exist. Never copy signing keys or production secrets, even if they are listed. If setup fails, `stop <job-id> needs-human reason=problem +text`, with the `note`.

### 3. Build

`start <job-id> building`. Spawn `factory:builder`, named `builder-<job-id>` (if the Agent tool takes no name, use that as the description). Once it exists, save its agent ID with `set <job-id> builder=<agent id>`, also when it replaces an earlier one. Also give it `WORKTREE` and `PORT`.

### 4. Review

`start <job-id> reviewing`, which also adds the round, so never call it again to resume a round. Create `round-<n>/`. In one message, spawn `factory:review-ui-ux`, `factory:review-security` and `factory:review-code`, each with `WORKTREE` and `ROUND` (the round folder), and `PORT` for UI / UX and code.

As each finishes, read the first line of its file and set its chip, such as `verdict <job-id> code=pass` or `code=changes`. If the file is missing or its first line isn't a valid verdict, run that reviewer once more; if that fails too, `stop <job-id> needs-human reason=problem +text`, with the `note`.

The round is done only when all three files exist with verdicts:

- All `PASS`: go to step 5.
- Any `CHANGES` in round 1 or 2: `start <job-id> building` and resume the builder with SendMessage to its saved ID or name, pointing at the round folder. If it can't be resumed, spawn a new one with the same values plus the round folder. Then review again as the next round, with all three reviewers.
- Any `CHANGES` in round 3: `stop <job-id> needs-human reason=review +text`, with the `note`, and don't open a PR.

### 5. Approve

`start <job-id> approving`. Spawn `factory:approver` with `WORKTREE`. Read the first line of `decision.md`:

- `APPROVE` with `merge: auto`: go to **Merge**, unless `ticket.md` says `Outside author: yes`. Then treat it as `merge: ask`.
- `APPROVE` with `merge: ask`: push the branch, open a PR if there is none, and `stop <job-id> needs-human reason=pr note='Ready to merge.'`. If you just opened the PR, add `+text`, with its link as `pr`.
- `ESCALATE`, or anything else: the same, but with `+text` and the approver's reason as the `note`.

A `needs-human` job gives up its slot and keeps its worktree. If its PR is open, go on with "When a PR starts to wait" under **Watch** in `PLUGIN/reference/watch-pr.md`.

## Answer

For a job that waits with `input`:

1. Append the user's answer, word for word, to `.factory/jobs/<job-id>/feedback.md` under a dated heading. If the job has a ticket, fetch it again (see **Save** under **Tickets** in `PLUGIN/reference/tickets.md`), since it may have been edited; if that fails, keep the old `ticket.md` and tell the user.
2. Delete the old `intake.md`, so a stale verdict can't count.
3. When a slot is free, go on from step 0 without writing `request.md` again. If none is free, `stop <job-id> queued`.

If the user answers in the conversation instead of with `/factory:answer`, do the same.

## Merge

If the PR is being watched, end the watch first (see **Ending** under **Watch** in `PLUGIN/reference/watch-pr.md`), with the outcome "stopped". If `watch.md` has a `Not dropped` line, see **Dropping a fix** in `PLUGIN/reference/watch-pr.md` before you go on.

One job at a time. In the job's worktree:

1. `git fetch origin BASE && git merge --no-edit origin/BASE`. On conflicts, `git merge --abort`.
2. Rerun the setup commands and every check in `CONFIG` that applies to the diff. If a test fails that has nothing to do with the change, find out whether it also fails on `BASE`, and tell the user. Merge only after a full run that passes.
3. `git push -u origin factory/<job-id>`, and open a PR if there is none.
4. On conflicts or failures, stop here: `stop <job-id> needs-human reason=pr +text`, with what failed as the `note`. Otherwise merge exactly what was tested:
   `gh pr merge <number> --squash --match-head-commit "$(git rev-parse HEAD)"`
5. Confirm with `gh pr view <number> --json state` that it is `MERGED`. If not (a merge queue or a required check, for example), do the same.
6. Clean up from `ROOT`: `git worktree remove .claude/worktrees/<job-id>`, `git branch -D factory/<job-id>`, and `git push origin --delete factory/<job-id>` if the remote branch still exists. If the worktree won't go because it has changes, leave it and tell the user; don't force it.
7. `stop <job-id> merged`, tick the backlog line if there is one, mark the ticket done if there is one (see **Done** under **Tickets** in `PLUGIN/reference/tickets.md`), and start any job that waited for this one.

If step 3 opened a PR, put its link as `pr` in the `+text` of the `stop` that follows, in step 4, 5 or 7.

When steps 4 or 5 leave the PR open, go on with "When a PR starts to wait" under **Watch** in `PLUGIN/reference/watch-pr.md`.

Never force-push, bypass branch protection, or deploy anything. Merging can trigger the project's own deployment.

**Opening a PR:** `gh pr create --base BASE --head factory/<job-id>`. Write a title and a short body: what changed, how it was checked, and for escalations what to look at. Treat it as public: no secrets, local paths or pasted job files, and nothing quoted from a private ticket. For a job from a ticket, end the body with its id: for `github`, `Closes <id>` if `update` is `yes` and `Refs <id>` if not; for the others, `Ticket: <id>`.

## Rework

For a job that waits with `input`, go to **Answer** instead. If the PR is being watched, end the watch first (see **Ending** under **Watch** in `PLUGIN/reference/watch-pr.md`), with the outcome "stopped". If `watch.md` has a `Not dropped` line, see **Dropping a fix** in `PLUGIN/reference/watch-pr.md` before you go on. Keep `watch.md` where it is, so that handled comments stay handled, but remove its `From` line and empty its `## Commits`: the reviewers will see those commits now.

1. Append the feedback, word for word, to `.factory/jobs/<job-id>/feedback.md` under a dated heading.
2. Move the old `round-*` folders and `decision.md` into `attempt-<k>/` in the job folder, so stale verdicts can't count. The job keeps its `pr`: the same PR is updated later.
3. When a slot is free and its files overlap no active job, `start <job-id> building 'rounds=[]'`, resume the builder pointing at `feedback.md` (or spawn a new one), and go on from step 4 with round 1. If the job stopped before it had a worktree, a spec or a `READY` from intake, start at that step instead, with `'rounds=[]'` in its `start`. If it must wait, `stop <job-id> queued 'rounds=[]'`.
