#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 netspeed-cli contributors
"""Copy a benchmark run directory to a publishable location with addresses redacted.

    python3 benchmarks/redact_run.py benchmarks/results/<UTC> benchmarks/data/probe/<UTC> \
        [--redact EXTRA_STRING ...]

Every IPv4 and IPv6 literal in every text file is replaced by a stable placeholder
(the first address seen is ``HOST-1``, the next ``HOST-2``, and so on, the same
placeholder everywhere). Each ``--redact`` string (a hostname, a client name, an
interface MAC) is replaced by ``REDACTED-n``. Numbers are never touched, so
``summary.json`` and the raw measurements stay byte-for-byte comparable.

The script then re-scans its own output and exits non-zero if an address literal or
a ``--redact`` string is still present, and it refuses to overwrite a directory that
already exists. Review the output before committing: redaction is a safety net, not
a substitute for reading what you publish.
"""

from __future__ import annotations

import argparse
import ipaddress
import re
import shutil
import sys
from pathlib import Path

IPV4 = re.compile(r"(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?![\w.]*\d)")
IPV6_CANDIDATE = re.compile(r"(?<![\w:.])[0-9A-Fa-f:]{3,39}(?![\w:])")
TIME_OF_DAY = re.compile(r"^\d{1,2}:\d{2}(:\d{2})?$")


def is_ipv4(token: str) -> bool:
    try:
        ipaddress.IPv4Address(token)
    except ValueError:
        return False
    return True


def is_ipv6(token: str) -> bool:
    if token.count(":") < 2 or TIME_OF_DAY.match(token):
        return False
    try:
        ipaddress.IPv6Address(token)
    except ValueError:
        return False
    return True


class Redactor:
    def __init__(self, extras: list[str]) -> None:
        self.addresses: dict[str, str] = {}
        self.extras = sorted({e for e in extras if e}, key=len, reverse=True)

    def placeholder(self, address: str) -> str:
        return self.addresses.setdefault(address, f"HOST-{len(self.addresses) + 1}")

    def redact(self, text: str) -> str:
        for index, extra in enumerate(self.extras, 1):
            text = text.replace(extra, f"REDACTED-{index}")
        text = IPV4.sub(lambda m: self.placeholder(m.group(0)) if is_ipv4(m.group(0)) else m.group(0), text)
        return IPV6_CANDIDATE.sub(
            lambda m: self.placeholder(m.group(0)) if is_ipv6(m.group(0)) else m.group(0), text
        )

    def leftovers(self, text: str) -> list[str]:
        found = [m.group(0) for m in IPV4.finditer(text) if is_ipv4(m.group(0))]
        found += [m.group(0) for m in IPV6_CANDIDATE.finditer(text) if is_ipv6(m.group(0))]
        found += [extra for extra in self.extras if extra in text]
        return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--redact", action="append", default=[], metavar="STRING")
    args = parser.parse_args(argv)

    if not args.source.is_dir():
        print(f"redact_run: {args.source} is not a directory", file=sys.stderr)
        return 2
    if args.destination.exists():
        print(f"redact_run: {args.destination} already exists; refusing to overwrite", file=sys.stderr)
        return 2

    redactor = Redactor(args.redact)
    args.destination.mkdir(parents=True)
    failures: list[str] = []
    for path in sorted(args.source.rglob("*")):
        relative = path.relative_to(args.source)
        target = args.destination / relative
        if path.is_dir():
            target.mkdir(parents=True, exist_ok=True)
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            failures.append(f"{relative}: not UTF-8 text, not copied")
            continue
        cleaned = redactor.redact(text)
        target.write_text(cleaned, encoding="utf-8")
        failures += [f"{relative}: {item!r} still present" for item in redactor.leftovers(cleaned)]

    mapping = args.destination / "REDACTION.md"
    mapping.write_text(
        "# Redaction\n\nAddress literals and any `--redact` strings were replaced by "
        "`redact_run.py`. The mapping is deliberately not recorded.\n\n"
        f"- Distinct addresses redacted: {len(redactor.addresses)}\n"
        f"- Extra strings redacted: {len(redactor.extras)}\n",
        encoding="utf-8",
    )
    if failures:
        print("redact_run: output is NOT safe to publish:", file=sys.stderr)
        for failure in failures:
            print(f"  {failure}", file=sys.stderr)
        return 1
    print(f"redact_run: wrote {args.destination} ({len(redactor.addresses)} address(es) redacted)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
