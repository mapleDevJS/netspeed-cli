#!/usr/bin/env python3
"""Close issues that a release shipped.

GitHub only closes `Closes #N` issues when the commit reaches the default branch, and this
project merges feature work into `develop` first. Run this after a release reaches `main`:

    close_shipped_issues.py <since-tag> [--ref REF] [--release TAG] [--apply]

It lists the issues named by closing keywords in commit messages in `<since-tag>..REF`
(default `origin/develop`). Without `--apply` it only prints them.
"""
import argparse
import re
import subprocess
import sys

CLOSING = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s*:?\s+((?:[\w.-]+/[\w.-]+)?#\d+(?:\s*,\s*#\d+)*)", re.IGNORECASE)


def issues_in(messages: str) -> list[int]:
    found = set()
    for match in CLOSING.finditer(messages):
        reference = match.group(1)
        if "/" in reference.split("#")[0]:
            continue  # another repository
        found.update(int(n) for n in re.findall(r"#(\d+)", reference))
    return sorted(found)


def commit_messages(since: str, ref: str, cwd: str | None = None) -> str:
    return subprocess.run(
        ["git", "log", f"{since}..{ref}", "--format=%B%x00"],
        cwd=cwd, check=True, capture_output=True, text=True,
    ).stdout


def is_open(number: int) -> bool:
    out = subprocess.run(
        ["gh", "issue", "view", str(number), "--json", "state", "--jq", ".state"],
        capture_output=True, text=True,
    )
    return out.returncode == 0 and out.stdout.strip() == "OPEN"


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("since", help="previous release tag")
    parser.add_argument("--ref", default="origin/develop")
    parser.add_argument("--release", help="tag named in the closing comment")
    parser.add_argument("--apply", action="store_true", help="close the issues")
    args = parser.parse_args(argv)

    numbers = issues_in(commit_messages(args.since, args.ref))
    open_numbers = [n for n in numbers if is_open(n)]
    print(f"closing keywords found for {len(numbers)} issue(s); {len(open_numbers)} still open")
    for number in open_numbers:
        print(f"  #{number}")
        if args.apply:
            comment = f"Shipped in {args.release}." if args.release else f"Shipped in {args.ref}."
            subprocess.run(
                ["gh", "issue", "close", str(number), "--reason", "completed", "--comment", comment],
                check=True,
            )
    if open_numbers and not args.apply:
        print("dry run: pass --apply to close them")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
