# AGENTS.md — rules for every agent working in this repo

## Commits: always co-authored by both accounts (mandatory)

Every commit in this repository MUST carry both of these trailers, regardless
of which account authored the commit:

```
Co-authored-by: Abhishek Vincent <104521568+abhi-vmlinuz@users.noreply.github.com>
Co-authored-by: darwinXNU <306391379+darwinXNU@users.noreply.github.com>
```

This applies to all agents (Hermes, Codex, Claude, Gemini, Cursor, ...) and to
every commit — features, fixes, docs, chores. No exceptions.

### Enforcement

A `commit-msg` hook appends any missing trailer automatically. Enable it once
per clone:

```sh
git config core.hooksPath .githooks
```

This is **per-repo opt-in only**. Do not set `core.hooksPath` globally
(`git config --global`) — injection must happen only in repos that explicitly
opt in. For a repo without its own `.githooks`, point its local config at a
hooks directory containing the same `commit-msg` script:

```sh
# in that repo only:
git config core.hooksPath ~/.config/git/hooks
```

### Before pushing

Verify the trailers are present (the hook should have added them; add them
manually with a second `-m` if hooks are not enabled):

```sh
git log -1 --format=%B | grep -i '^Co-authored-by:'
```

Both lines must appear. Do not squash-merge in a way that drops trailers;
rebase-merge or merge-commit preserves them.

### Why the noreply addresses

The `ID+username@users.noreply.github.com` form always resolves to the GitHub
account, even with "keep my email private" on. A plain Gmail address only
counts if it is a verified email on that account.
