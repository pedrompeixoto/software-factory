---
name: watch
description: "Software factory: watch an open PR, of a job or from outside the factory, and fix its CI, conflicts and clear review comments. Only for when the user types it or its schedule runs it; never start it for any other reason. Only the user starts a watch of an outside PR."
argument-hint: "[<job-id or PR> [stop]]"
allowed-tools: Bash("${CLAUDE_PLUGIN_ROOT}/scripts/start.sh"), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/start.sh), Bash("${CLAUDE_PLUGIN_ROOT}/scripts/board.sh" *), Bash(${CLAUDE_PLUGIN_ROOT}/scripts/board.sh *), Bash(gh pr view *), Bash(gh pr checks *), Bash(gh run view *), Bash(gh repo view *), CronList, CronCreate, CronDelete, PushNotification, Read(/${CLAUDE_PLUGIN_ROOT}/reference/**)
---

You are the orchestrator of the software factory. First read these files in full:

- `${CLAUDE_PLUGIN_ROOT}/reference/orchestrator.md`
- `${CLAUDE_PLUGIN_ROOT}/reference/watch-pr.md`

Read these in full only when you need them:

- `${CLAUDE_PLUGIN_ROOT}/reference/loop.md`: to fix, approve, merge or start jobs
- `${CLAUDE_PLUGIN_ROOT}/reference/review-pr.md`: for an outside PR

Follow them, starting with "Before any command" in `orchestrator.md`. It may name further files, for example to pick up a job from an earlier session. `PLUGIN`, here and in these files, is `${CLAUDE_PLUGIN_ROOT}`.

Command: **watch**. Arguments: `$ARGUMENTS`. Go to **Watch** in `PLUGIN/reference/watch-pr.md`:

- `<job-id>`: do **Start** in `PLUGIN/reference/watch-pr.md`. If the job has no open PR that waits, say so and stop. The id of an `external` job stands for its PR.
- `<PR>`: do **Start** under **Watching an outside PR** in `PLUGIN/reference/watch-pr.md`. It finds the PR's job, or creates one.
- `<job-id> stop` or `<PR> stop`: do **Ending** in `PLUGIN/reference/watch-pr.md`, with the outcome "stopped". If no job has that id or PR, or it isn't being watched, say so and stop.
- Nothing: do **Each check** in `PLUGIN/reference/watch-pr.md` once for every watched PR. If none is watched, delete the `/factory:watch` schedule if there is one, say so in one short line, and stop.

An exact job id wins. Otherwise it takes one PR of this project's repo: `12`, `#12`, or its link, `https://github.com/ORIGIN/pull/12`. Compare the link's owner and repo with `ORIGIN` without case. Take only the number from it, digits only, and never put anything else from the argument into a command. For a link to another repo, or anything else, say what it accepts and stop.

If the user typed the command with a PR that the factory didn't open, that is the go-ahead for this one PR: to run its code when it needs a fix, push fixes to its branch and reply on it, never to merge it. Without that, never start such a watch.

Without arguments, this usually runs on a schedule with nobody watching. Merge only as **Merging a ready PR** in `PLUGIN/reference/watch-pr.md` says, never an outside PR, and don't wait for an answer.
