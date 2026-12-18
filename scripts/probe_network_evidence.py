#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 netspeed-cli contributors
"""Summarize the network attempts in an `strace -f -e trace=network` log.

Used by scripts/probe-loopback-rehearsal.sh to show that the real client only
attempted connections to the selected loopback Probe: no other address, no DNS
(port 53), and no UNIX-socket resolver such as nscd. Attempts that fail count:
a blocked outbound connect is still an attempt.
"""

import argparse
import re
import sys

SYSCALLS = ("connect", "sendto", "sendmsg", "sendmmsg")
CALL = re.compile(r"^(?:\d+\s+)?(?:\[pid\s+\d+\]\s+)?(connect|sendto|sendmsg|sendmmsg)\(")
INET = re.compile(r'sa_family=AF_INET, sin_port=htons\((\d+)\), sin_addr=inet_addr\("([^"]+)"\)')
INET6 = re.compile(
    r'sa_family=AF_INET6, sin6_port=htons\((\d+)\).*?inet_pton\(AF_INET6, "([^"]+)"'
)
UNIX = re.compile(r'sa_family=AF_UNIX, sun_path="?([^"}]*)')


def destinations(lines):
    for number, line in enumerate(lines, 1):
        if not CALL.match(line):
            continue
        for pattern, family in ((INET, "inet"), (INET6, "inet6")):
            match = pattern.search(line)
            if match:
                yield number, family, f"{match.group(2)}:{match.group(1)}", int(match.group(1))
                break
        else:
            match = UNIX.search(line)
            if match:
                yield number, "unix", match.group(1), 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace")
    parser.add_argument("--allow", action="append", default=[], help="HOST:PORT that may be contacted")
    parser.add_argument("--require-attempt", action="store_true", help="fail if no attempt was seen")
    parser.add_argument("--report-only", action="store_true", help="print attempts, never fail")
    args = parser.parse_args()

    with open(args.trace, encoding="utf-8", errors="replace") as handle:
        lines = handle.read().splitlines()

    seen = {}
    violations = []
    for number, family, address, port in destinations(lines):
        seen[address] = seen.get(address, 0) + 1
        if family == "unix":
            violations.append(f"line {number}: UNIX socket destination {address} (possible resolver)")
        elif port == 53:
            violations.append(f"line {number}: DNS traffic to {address}")
        elif address not in args.allow:
            violations.append(f"line {number}: unexpected destination {address}")

    print(f"trace: {args.trace}")
    print(f"allowed: {', '.join(args.allow) or '(none)'}")
    print(f"connect/send attempts: {sum(seen.values())}")
    for address, count in sorted(seen.items()):
        print(f"  {address} x{count}")
    if args.report_only:
        return 0
    if args.require_attempt and not seen:
        violations.append("no connection attempt was recorded (is the trace empty?)")
    for violation in violations:
        print(f"VIOLATION {violation}")
    print("result: " + ("FAIL" if violations else "PASS"))
    return 1 if violations else 0


if __name__ == "__main__":
    sys.exit(main())
