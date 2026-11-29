# Changelog fragments

Each pull request with a user-visible change writes its changelog entry here
instead of in `CHANGELOG.md`, as `changelog.d/<name>.md`, where `<name>` is
anything that keeps the file apart from other pull requests', such as the
branch name. When every pull request added its entry at the top of
`CHANGELOG.md`'s `[Unreleased]`, each one that landed left the others in
conflict with `main`.

A fragment is the entry exactly as it will read in the changelog: a heading
`### <Kind> — <what changed> (<YYYY-MM-DD>, #<issue>...)`, where `<Kind>` is
`Added`, `Changed`, `Fixed`, `Removed` or `Security` (add ` (breaking)` after
it for a breaking change), then its paragraphs, in the same measured wording
as the entries already in `CHANGELOG.md`.

    python3 tools/release/changelog.py check      # CI runs this on every pull request
    python3 tools/release/changelog.py assemble   # a release step (RELEASE.md)

`assemble` moves every fragment into `CHANGELOG.md`'s `[Unreleased]`, newest
first, and deletes the fragments. Until a release runs it, the changes on
`main` since the last release are in `CHANGELOG.md`'s `[Unreleased]` and here.
