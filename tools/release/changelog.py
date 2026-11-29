#!/usr/bin/env python3
"""Changelog fragments: each pull request writes its entry as a file under
changelog.d/ instead of editing CHANGELOG.md, and a release moves them in.

Why: entries stopped being written when every pull request had to add one at
the top of the same `[Unreleased]` section, since each one that landed left the
others in conflict with main. A fragment conflicts with nothing.

A fragment is one entry exactly as CHANGELOG.md has them: a heading
`### <Kind> — <what changed> (<YYYY-MM-DD>, #<issue>...)`, where <Kind> is
Added, Changed, Fixed, Removed or Security, optionally followed by ` (breaking)`,
and then its paragraphs.

    python3 tools/release/changelog.py check      # CI, in the PII guard job
    python3 tools/release/changelog.py assemble   # a release step (RELEASE.md)

How it fails: `check` exits 1 naming each fragment whose first line is not
such a heading, that has no paragraph under it, or whose heading CHANGELOG.md
already holds (an entry carried over from before it landed). `assemble` exits
1 when CHANGELOG.md has no `## [Unreleased]` heading, and writes nothing then.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHANGELOG = ROOT / "CHANGELOG.md"
FRAGMENTS = ROOT / "changelog.d"
HEADING = re.compile(
    r"^### (Added|Changed|Fixed|Removed|Security)( \(breaking\))? — .+ \((\d{4}-\d{2}-\d{2})[^()]*#\d+[^()]*\)$"
)


def fragments():
    found, problems = [], []
    held = set(CHANGELOG.read_text(encoding="utf-8").splitlines())
    for path in sorted(FRAGMENTS.glob("*.md")):
        if path.name == "README.md":
            continue
        name = path.relative_to(ROOT)
        lines = path.read_text(encoding="utf-8").strip("\n").splitlines()
        if not lines or not HEADING.match(lines[0]):
            problems.append(f"{name}: the first line must be `### <Kind> — <what> (<YYYY-MM-DD>, #<n>)`")
            continue
        if not any(line.strip() for line in lines[1:]):
            problems.append(f"{name}: no paragraph under its heading")
            continue
        if lines[0] in held:
            problems.append(f"{name}: CHANGELOG.md already has this heading")
            continue
        found.append((HEADING.match(lines[0]).group(3), path, "\n".join(lines)))
    for path in FRAGMENTS.rglob("*"):
        if path.is_file() and path.parent != FRAGMENTS:
            problems.append(f"{path.relative_to(ROOT)}: fragments go directly in changelog.d/")
    return found, problems


def main(argv):
    if len(argv) != 2 or argv[1] not in ("check", "assemble"):
        sys.exit("usage: changelog.py check|assemble")
    found, problems = fragments()
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    if argv[1] == "check":
        print(f"changelog.d: {len(found)} fragment(s), each one entry not yet in CHANGELOG.md")
        return 0
    text = CHANGELOG.read_text(encoding="utf-8")
    marker = "## [Unreleased]\n"
    if marker not in text:
        print("CHANGELOG.md has no `## [Unreleased]` heading", file=sys.stderr)
        return 1
    # Newest first, as the section already reads.
    entries = "\n\n".join(body for _, _, body in sorted(found, key=lambda f: f[0], reverse=True))
    head, tail = text.split(marker, 1)
    CHANGELOG.write_text(f"{head}{marker}\n{entries}\n\n{tail.lstrip(chr(10))}", encoding="utf-8")
    for _, path, _ in found:
        path.unlink()
    print(f"assembled {len(found)} fragment(s) into CHANGELOG.md's [Unreleased]")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
