# Changes that aren't released yet

A pull request that changes something for users adds one new file here. It doesn't edit `CHANGELOG.md` or another pull request's file, so pull requests don't conflict.

Name the file after the pull request's branch, without the `factory/` prefix, such as `changelog/ticket-icons.md`.

The file has one or more groups: `### New`, `### Changed`, `### Fixed` or `### Removed`. Each is followed by an empty line and its entries:

```markdown
### New

- **Ticket icons:** in the app, a job's card shows where its ticket comes from. (#12)
```

The number of the pull request is optional, because it may not have one yet.

At a release, the entries move to [CHANGELOG.md](../CHANGELOG.md), and the files are deleted, except this one. See the [release steps](../README.md#develop), under "To release".
