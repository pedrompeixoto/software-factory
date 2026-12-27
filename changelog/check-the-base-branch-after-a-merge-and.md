### New

- **The base branch is checked after a merge:** after the factory merges a job, it follows the CI of that commit for up to 2 hours, while your session is open. If the merge seems to have broken the base branch, you hear which check failed, with its link, in the session and in the app. If CI passes, or there is none, you hear nothing.
- **Fix what a merge broke:** `/factory:fix <job-id>`, or Fix in the app, starts a job that repairs the base branch and keeps the change. It is planned, built and reviewed like any other job. You choose between this and a revert.
- **Undo a merge:** `/factory:revert <job-id>`, or Revert in the app, opens a PR that undoes a merge which broke the base branch. It waits for your approval, also with `merge: auto`. No reviewer looks at it, and after you approve it, it merges only if it has nothing but the revert and your checks pass.

### Changed

- **Auto start waits while the base branch is broken:** with `next: auto`, no ticket starts by itself after a merge of the factory broke the base branch, until that passes again. `/factory:next` still starts one.
