### Changed

- **The model of `intake`:** it now uses `opus`, like the planner, the builder and the approver, and not one fixed version. It follows Claude Code to newer versions of Opus.
- **Tests are protected in every build:** the builder never skips, deletes or weakens a test, except to match behavior that the job changes on purpose. Before, this rule was only for fixes on open pull requests.
- **Shorter UI reviews:** the UI / UX reviewer looks at the change first, and stops there if it has no UI. This costs less.
