#!/usr/bin/env python3
"""Check that every tracked Rust source file starts with the SPDX and copyright header.

Usage: check_spdx_headers.py [--fix]
Contributors keep their copyright (see CLA.md), so the notice names them collectively. --fix prepends the header to files that lack it.
"""
import subprocess
import sys
from pathlib import Path

HEADER = (
    "// SPDX-License-Identifier: MIT\n"
    "// Copyright (c) 2026 netspeed-cli contributors\n"
)


def tracked_rust_files(root: Path) -> list[Path]:
    out = subprocess.run(
        ["git", "ls-files", "-z", "--", "*.rs"],
        cwd=root, check=True, capture_output=True, text=True,
    ).stdout
    return [root / name for name in out.split("\0") if name]


def missing_header(files: list[Path]) -> list[Path]:
    return [path for path in files if not path.read_text(encoding="utf-8").startswith(HEADER)]


def main(argv: list[str]) -> int:
    root = Path(__file__).resolve().parent.parent
    fix = "--fix" in argv
    missing = missing_header(tracked_rust_files(root))
    if fix:
        for path in missing:
            path.write_text(HEADER + path.read_text(encoding="utf-8"), encoding="utf-8")
        print(f"added the header to {len(missing)} file(s)")
        return 0
    for path in missing:
        print(f"missing SPDX/copyright header: {path.relative_to(root)}", file=sys.stderr)
    if missing:
        print("run: python3 scripts/check_spdx_headers.py --fix", file=sys.stderr)
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
