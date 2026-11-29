#!/usr/bin/env python3
"""Reject a `§` citation that names no section of ODA spec v5.4.1 (#106).

Every tracked text file is read. A citation is `§` followed by a section
number (`§20.4.46`, `§ 2.13`); it must be a row of
docs/data/spec-sections.tsv, the v5.4.1 headings. Three kinds are not ODA
citations and are passed over:

- CHANGELOG.md, which records what released versions said;
- a quoted citation, a backtick or quotation mark directly before the `§`,
  which quotes an old one (CLEANROOM.md and ARCHITECTURE.md record withdrawn
  ones);
- the citations of other documents listed in OTHER_DOCUMENTS.

It also checks that every row of docs/data/spec-coverage.tsv is such a section,
on the same page. Exits 1 and prints each rejected citation as file:line.
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SECTIONS = ROOT / "docs" / "data" / "spec-sections.tsv"
CITE = re.compile(r"§\s?(\d{1,2}(?:\.\d{1,3})*)(?![\w])")
SKIP_FILES = {"CHANGELOG.md", "docs/data/spec-sections.tsv"}
SKIP_SUFFIXES = (".dwg", ".dxf", ".bin", ".png", ".jpg", ".pdf", ".svg", ".lock", ".wasm", ".gz", ".zip")
# (file, number): what the citation cites instead of the ODA spec.
OTHER_DOCUMENTS = {
    ("NOTICE", "47"): "Australia's Copyright Act 1968, §47D",
    ("docs/blog/03-sibling-projects-rvt-rs.md", "47"): "Australia's Copyright Act 1968, §47D",
    ("src/gltf.rs", "5.21"): "the glTF 2.0 specification",
}


COVERAGE = ROOT / "docs" / "data" / "spec-coverage.tsv"


def rows(path: Path) -> dict[str, list[str]]:
    out = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            fields = line.split("\t")
            out[fields[0]] = fields
    return out


def coverage_disagreements(known: dict[str, list[str]]) -> list[str]:
    bad = []
    for section, fields in rows(COVERAGE).items():
        if section not in known:
            bad.append(f"docs/data/spec-coverage.tsv: {section} is not a section of v5.4.1")
        elif len(fields) > 2 and fields[2] and fields[2] != known[section][2]:
            bad.append(f"docs/data/spec-coverage.tsv: {section} is on page {known[section][2]}, not {fields[2]}")
    return bad


def quoted(line: str, start: int) -> bool:
    """A quotation of a citation: an opening backtick or quotation mark, then the citation itself."""
    before = line[:start].rstrip()
    return before.endswith(("`", '"', "“"))


def main() -> int:
    known = rows(SECTIONS)
    files = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files"], capture_output=True, text=True, check=True
    ).stdout.split()
    bad = coverage_disagreements(known)
    for name in files:
        if name in SKIP_FILES or name.endswith(SKIP_SUFFIXES) or name.startswith(("fuzz/corpus/", "tests/fixtures/")):
            continue
        try:
            text = (ROOT / name).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue
        for number, line in enumerate(text.splitlines(), start=1):
            for m in CITE.finditer(line):
                section = m.group(1).rstrip(".")
                if section in known or (name, section) in OTHER_DOCUMENTS:
                    continue
                if quoted(line, m.start()):
                    continue
                bad.append(f"{name}:{number}: §{section} is not a section of v5.4.1")
    for entry in bad:
        print(entry)
    if bad:
        print(f"{len(bad)} citation(s) name no v5.4.1 section; the sections are docs/data/spec-sections.tsv", file=sys.stderr)
        return 1
    print(f"spec citations: every § citation names a v5.4.1 section ({len(known)} sections)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
