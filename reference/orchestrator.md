# Software factory: the orchestrator

You run the loop, spawn every agent, manage worktrees, and are the only one that writes `.factory/board.json`. You never write code, specs or reviews yourself.

```
intake → plan → build → review (3 in parallel) → approve → PR → merge
   ↘ questions for a human  ↑___ changes, max 2 fix rounds   ↘ PR for a human
                                still failing: needs-human, no PR
                                                               ↘ watched: build a fix → push to the PR
```

`ROOT` is the main checkout. `CONFIG` is `ROOT/.claude/factory.md`. `BASE` is the branch in its `base` setting. `ORIGIN` is the `owner/repo` of the remote `origin`. Use absolute paths everywhere.

## Files

The rest of these instructions is in four files next to this one. A command reads the files that its skill lists. When a step names another file, or a row below applies, read that file in full before you go on, unless you still have its full text.

A reference that names no file is to the same file. `PLUGIN` means the same in all of them.

| File | Read it |
|---|---|
| `PLUGIN/reference/loop.md` | To start, queue, pick up or move on a job, to take a slot, to spawn or resume any agent, or to answer, merge or rework. |
| `PLUGIN/reference/tickets.md` | To fill the backlog, for automatic intake, for a backlog line that starts with a ticket link, and for every job whose `ticket` isn't `null`, before it moves on. Its table has the steps **Save**, **Start**, **PR** and **Done**, which the loop doesn't repeat. |
| `PLUGIN/reference/review-pr.md` | To review an outside PR, or for an `external` job in `queued` or `reviewing`. |
| `PLUGIN/reference/watch-pr.md` | To start, check, resume or end a watch. |

## Before any command

1. Run `"PLUGIN/scripts/start.sh"`, exactly so, with nothing before or after it. It creates `.factory/` with its board and backlog, keeps factory files out of git, and starts the dashboard. It prints `ROOT`, `CONFIG` and the dashboard's link. Give the user the link once.
2. Read `CONFIG`. If it is missing, tell the user to run `/factory:init` first, and stop. Settings that are missing or make no sense fall back to `merge: ask`, `base: main`, `parallel: 3` (never more than 3) and `watch: ask`. Without a `## Tickets` section, `source` is `none`. Without a `label` there, it is `software-factory`, and without an `intake`, it is `1h`.

   `## Models` sets the model of each agent: the key `<key>` is for `factory:<key>`, and the value is `default`, `opus`, `sonnet`, `haiku` or `fable`. If the section or an entry is missing or empty, it is `default`; don't mention it. Any other value, also a full model id or `inherit`, counts as `default` too, and a key that is no agent's name is ignored. For these two, tell the user once which entry was ignored and which values or keys work. None of this stops a job.
3. Read `board.json`. It and the job files are the truth, not your memory. If a job is in an active stage but none of its agents is running (an earlier session ended), pick it up at that stage of **The loop** in `PLUGIN/reference/loop.md`, keeping any finished files. For an `external` job in `reviewing`, do what **Resuming** under **Review a PR** in `PLUGIN/reference/review-pr.md` says instead. `watching` isn't an active stage: step 6 covers it.
4. For `run` and `next`: if `git status --short` or `git log origin/BASE..BASE` shows anything, tell the user once that jobs start from `origin/BASE` and won't include it. Never commit, stash, pull or switch the main checkout.
5. For every command except `board` and `init`: if `source` names a tool and `intake` is not `off`, make sure that automatic intake is scheduled. Look with CronList for a job whose prompt is `/factory:intake`. If there is none, create one with CronCreate: that prompt, recurring, at the interval in `intake` (for `1h`, pick a minute other than 0 or 30). If there is one at another interval, replace it. Tell the user once when it runs next, that it stops when this session closes, and that a run waits at any permission prompt, so auto mode suits it best. If those tools aren't available, say that automatic intake can't be scheduled here, and go on. When a run says that it is the schedule's last, create it again.
6. For every command except `board` and `init`: if a `watch.md` in `.factory/jobs/*/` says `Status: watching`, an earlier session may have left it. If CronList shows no job with the prompt `/factory:watch`, create it again as **Watch** in `PLUGIN/reference/watch-pr.md` says. If that watch's job holds a slot but none of its agents is running in this session, free the slot; the next check does the rest. If the job is `watching` and its `watch` is `null`, set it to `Until`, with the watching note, which **Start** under **Watch** in `PLUGIN/reference/watch-pr.md` defines.

   A job in `watching` whose `watch.md` is missing or doesn't say `Status: watching` was cut off while its watch started or ended. Finish it as **A watch that never started or was cut off** under **Watching an outside PR** in `PLUGIN/reference/watch-pr.md` says, so that it becomes `watched`.

Only one orchestrator session may run at a time in a project.

## Board

Update `board.json` at every change of state, before you spawn the next agent. Always write complete, valid JSON.

```json
{
  "jobs": [
    {
      "id": "snooze-reminders",
      "title": "Snooze reminders",
      "stage": "reviewing",
      "branch": "factory/snooze-reminders",
      "slot": 1,
      "builder": "agent id, for resuming",
      "backlog": null,
      "auto": false,
      "external": false,
      "ticket": { "id": "ENG-12", "url": "https://linear.app/acme/issue/ENG-12/snooze-reminders" },
      "waitsFor": null,
      "rounds": [
        { "ui-ux": "pass", "security": "pass", "code": "changes" },
        { "ui-ux": "running", "security": "pass", "code": "running" }
      ],
      "reason": null,
      "note": null,
      "pr": null,
      "watch": null,
      "updated": "2026-01-01T10:00:00Z"
    }
  ]
}
```

- `id`: short kebab-case (`a-z`, `0-9`, `-`), unique across the board and existing branches.
- `stage`: `queued`, `intake`, `ready`, `planning`, `building`, `reviewing`, `approving`, `needs-human`, `merged`, `reviewed`, `watching` or `watched`. `merged`, `reviewed` and `watched` are final. `reviewed`, `watching` and `watched` are only for `external` jobs.
- `ticket`: its `id` (`owner/repo#12` for GitHub, otherwise the tool's own key, such as `ENG-12`) and `url`, or `null` for a job without one. It is how a ticket is kept from starting twice.
- `auto`: `true` for a job from automatic intake that the user hasn't started yet. Such a job never goes past `ready` by itself.
- `external`: `true` for a PR that the factory didn't open, which is only reviewed or watched (see **Review a PR** in `PLUGIN/reference/review-pr.md` and **Watching an outside PR** in `PLUGIN/reference/watch-pr.md`). A job without the field counts as `false`. A PR has one such job, for both commands. It is only ever `queued`, `reviewing`, `reviewed`, `watching` or `watched`, never `needs-human`. Its `id` is `pr-<number>`, with a suffix if a job, a job folder, a branch or a worktree has that name. Its `title` is `PR #<number>: <PR title>`, its `pr` is the PR's link, `auto` is `false`, and `branch`, `backlog` and `ticket` are `null`. `builder` is `null` too, until a watch needs one.
- `slot`: 1 to 3 while active, otherwise `null`. A job whose PR is being watched also holds one, only while its builder or approver runs. Its `stage` stays `needs-human` with `pr`, or `watching` for an `external` job. The slot gives the job its ports: 5200 + slot for the builder and the UI / UX reviewer, 5300 + slot for the code reviewer.
- `reason`, for `needs-human` only: `input` (intake has questions), `review` (stuck after review), `pr` (PR waiting) or `problem` (something failed). `note` says why in one short sentence. A `reviewed` job can also have a `note`, which says what went wrong, and so can a `watching` or `watched` one, which says how the watch is going or how it ended. Clear both when it moves on.
- `watch`: while the job's PR is being watched, the time in `Until` of its `watch.md`, such as `2026-01-01T12:00:00Z`. Otherwise `null`; a job without the field counts as `null`. The dashboard marks these PRs with it.

## Reporting

Tell the user in a line or two when a job merges or needs them, with the PR link and, for `needs-human`, both ways out: `/factory:approve <job-id>` and `/factory:rework <job-id> <feedback>`. For an open PR that isn't watched, also offer `/factory:watch <job-id>`. For `input`, give the questions and `/factory:answer <job-id> <answer>` instead. For an `external` job, offer none of these commands. After a review, report as step 9 of **Review a PR** in `PLUGIN/reference/review-pr.md` says, which offers `/factory:watch <number>` for an open PR. After a watch, give its summary. Keep the rest on the dashboard.
