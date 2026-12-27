### New

- **Risk levels:** protect a wide folder and still let safe places inside it merge without you. Under the new, optional section `## Risk levels` in `.claude/factory.md`, give paths a level, such as `- core/**: high` and `- core/app/ui/**: low`. With `merge: auto`, a job that changes a `high` path waits for you. `low` only lets the approver decide, and skips no check. `## Protected paths` still works, and nothing changes until you add the section. It needs this release: an older version ignores the section, so keep a path under `## Protected paths` if someone still uses one.
