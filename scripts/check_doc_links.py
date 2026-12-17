#!/usr/bin/env python3
"""Fail when a relative Markdown link points at a file that does not exist.

Used by the docs-only pre-push fast path. External URLs and in-page anchors are
skipped; fenced code blocks are ignored.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

FENCE = re.compile(r"^(```|~~~).*?^\1", re.DOTALL | re.MULTILINE)
LINK = re.compile(r"\]\(([^)\s]+)")
SKIPPED_PREFIXES = ("http://", "https://", "mailto:", "#")


def broken_links(path: Path) -> list[str]:
    text = FENCE.sub("", path.read_text(encoding="utf-8"))
    broken = []
    for target in LINK.findall(text):
        if target.startswith(SKIPPED_PREFIXES):
            continue
        relative = target.split("#", 1)[0]
        if relative and not (path.parent / relative).exists():
            broken.append(target)
    return broken


def main(argv: list[str]) -> int:
    files = [Path(arg) for arg in argv] or sorted(Path("docs").glob("*.md"))
    failed = False
    for path in files:
        for target in broken_links(path):
            print(f"{path}: broken relative link: {target}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
