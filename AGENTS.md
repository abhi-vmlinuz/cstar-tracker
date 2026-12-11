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

To enforce it on every repo on the machine, install the same hook globally:

```sh
mkdir -p ~/.config/git/hooks
cp .githooks/commit-msg ~/.config/git/hooks/commit-msg
chmod +x ~/.config/git/hooks/commit-msg
git config --global core.hooksPath ~/.config/git/hooks
```

A repo-local `core.hooksPath` overrides the global one; keep both copies of
the script identical.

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
