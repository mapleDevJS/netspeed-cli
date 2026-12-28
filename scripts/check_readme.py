#!/usr/bin/env python3
"""Check README.md against the built CLI and the packaged .crate. Never publishes.

The CLI (`--help`) and Cargo.toml are the sources of truth; the README is never used
to derive behaviour. Machine-checkable claims are checked here:

* every `--flag` in the Options table and in the usage examples exists in `--help`;
* every public flag in `--help` is documented in the Options table;
* value lists and `(default: ...)` notes agree with `--help` where help states them;
* relative links and anchors resolve in the repository (the registry renders them
  against it);
* the `.crate` built by Cargo contains a README identical to the source README, and its
  manifest names it and carries the same description as the source Cargo.toml;
* every file that packaged Rust code embeds with a literal `include_str!` or
  `include_bytes!` path is in that `.crate`.

Explanatory prose (selection algorithm, output semantics, ...) cannot be checked by a
script; it needs the manual review recorded in the PR (see CONTRIBUTING.md).
"""
from __future__ import annotations

import argparse
import os
import posixpath
import re
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FLAG = re.compile(r"(?<![\w-])--[a-z][a-z0-9-]*")
# Standard clap flags that the README need not list.
IMPLICIT_FLAGS = {"--help", "--version"}
# An embed whose path is a string literal; other paths (`concat!(...)`) are not checked.
EMBED = re.compile(r'\binclude_(?:str|bytes)!\(\s*(?:r#*)?"([^"]+)"')


# ── --help parsing ──────────────────────────────────────────────────────────────


def split_help_options(help_text: str) -> dict[str, str]:
    """Map each long flag in the `Options:` section to its help block."""
    section = help_text.split("\nOptions:\n", 1)[1]
    section = re.split(r"\n━+\n", section, maxsplit=1)[0]
    blocks: dict[str, str] = {}
    current: list[str] = []
    flag = None
    for line in section.splitlines():
        header = re.match(r"^ {2}(?:-\w, |    )(--[a-z][a-z0-9-]*)", line)
        if header:
            if flag:
                blocks[flag] = "\n".join(current)
            flag, current = header.group(1), [line]
        elif flag:
            current.append(line)
    if flag:
        blocks[flag] = "\n".join(current)
    return blocks


def help_aliases(block: str) -> set[str]:
    found: set[str] = set()
    for listed in re.findall(r"\[alias(?:es)?: ([^\]]+)\]", block):
        found.update(FLAG.findall(listed))
    return found


def help_values(block: str) -> set[str] | None:
    """Possible values of a flag, or None when help does not enumerate them."""
    listed = re.search(r"\[possible values: ([^\]]+)\]", block)
    if listed:
        return {v.strip() for v in listed.group(1).split(",")}
    items = re.findall(r"^ {10}- ([\w.-]+):", block, re.MULTILINE)
    return set(items) or None


def help_default(block: str) -> str | None:
    found = re.search(r"\[default: ([^\]]*)\]", block)
    return found.group(1) if found else None


# ── README parsing ──────────────────────────────────────────────────────────────


def options_table(readme: str) -> dict[str, str]:
    """Map each flag in the README Options table to its description cell."""
    body = readme.split("\n## Options\n", 1)[1].split("\n## ", 1)[0]
    rows: dict[str, str] = {}
    for line in body.splitlines():
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))]
        if len(cells) < 2 or not cells[0].startswith("`--"):
            continue
        for flag in FLAG.findall(cells[0]):
            rows[flag] = cells[1]
    return rows


def example_flags(readme: str) -> list[tuple[str, str]]:
    """(command line, flag) for each flag used in a fenced `netspeed-cli ...` example."""
    found = []
    for fence in re.finditer(r"```(?:bash|sh|console)?\n(.*?)```", readme, re.DOTALL):
        for line in fence.group(1).splitlines():
            line = line.removeprefix("$ ").strip()
            if line.startswith("netspeed-cli"):
                found.extend((line, flag) for flag in FLAG.findall(line))
    return found


def github_slug(heading: str) -> str:
    text = re.sub(r"[`*_]", "", heading.strip().lower())
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def anchors(markdown: str) -> set[str]:
    return {github_slug(h) for h in re.findall(r"^#{1,6} +(.+?) *#*$", markdown, re.MULTILINE)}


# ── checks (each returns a list of problems) ────────────────────────────────────


def check_cli(readme: str, help_text: str) -> list[str]:
    problems: list[str] = []
    blocks = split_help_options(help_text)
    known = set(blocks) | IMPLICIT_FLAGS
    for block in blocks.values():
        known |= help_aliases(block)
    documented = options_table(readme)

    for flag in sorted(set(documented) - known):
        problems.append(f"README Options table lists {flag}, which --help does not have")
    for line, flag in example_flags(readme):
        if flag not in known:
            problems.append(f"README example `{line}` uses {flag}, which --help does not have")
    aliases = {a for b in blocks.values() for a in help_aliases(b)}
    for flag in sorted(set(blocks) - IMPLICIT_FLAGS):
        if flag not in documented:
            problems.append(f"--help has {flag}, but the README Options table does not list it")
    for flag in sorted(aliases - set(documented)):
        problems.append(f"--help alias {flag} is not mentioned in the README Options table")

    for flag, cell in documented.items():
        block = blocks.get(flag)
        if block is None:
            continue
        values = help_values(block)
        without_default = re.sub(r"\(default: [^)]*\)", "", cell)
        listed = set(re.findall(r"`([A-Za-z0-9][\w.-]*)`", without_default))
        if values and listed and not values <= {"true", "false"} and listed != values:
            problems.append(
                f"{flag} values differ: README {sorted(listed)} vs --help {sorted(values)}")
        default = re.search(r"\(default: (?:`([^`]*)`|([^`,)]+))", cell)
        actual = help_default(block)
        claimed = default and (default.group(1) if default.group(1) is not None else default.group(2))
        if claimed is not None and actual is not None and claimed != actual:
            problems.append(f"{flag} default differs: README {claimed!r} vs --help {actual!r}")
    return problems


def check_links(readme: str, root: Path) -> list[str]:
    problems: list[str] = []
    cache: dict[Path, set[str]] = {}
    own = anchors(readme)
    for target in re.findall(r"\]\(([^)\s]+)\)", readme):
        if re.match(r"^[a-z][a-z0-9+.-]*:", target):
            continue  # absolute URLs need the network; not checked here
        path_part, _, fragment = target.partition("#")
        if path_part:
            path = (root / path_part).resolve()
            if not path.exists():
                problems.append(f"README link {target} points at a missing path")
                continue
            if fragment and path.suffix == ".md":
                cache.setdefault(path, anchors(path.read_text()))
                if fragment not in cache[path]:
                    problems.append(f"README link {target}: no such heading anchor")
        elif fragment and fragment not in own:
            problems.append(f"README link #{fragment}: no such heading in README")
    return problems


def embedded_paths(rust: str) -> list[str]:
    """Literal paths that the source embeds, leaving out whole-line comments."""
    return EMBED.findall(re.sub(r"^\s*//.*$", "", rust, flags=re.MULTILINE))


def check_embeds(sources: dict[str, str], packaged: set[str]) -> list[str]:
    """Verify that each file the packaged Rust sources embed is packaged too."""
    problems: list[str] = []
    for name, rust in sorted(sources.items()):
        for path in embedded_paths(rust):
            target = posixpath.normpath(posixpath.join(posixpath.dirname(name), path))
            if target not in packaged:
                problems.append(f"packaged {name} embeds {target}, which is not in the crate")
    return problems


def check_crate(crate: Path, root: Path) -> list[str]:
    """Verify the README, description and embedded files inside the built archive."""
    if not crate.is_file():
        return [f"packaged crate {crate} was not built"]
    problems: list[str] = []
    source = tomllib.loads((root / "Cargo.toml").read_text())["package"]
    prefix = f"{crate.stem}/"
    with tarfile.open(crate) as archive:
        names = set(archive.getnames())

        def member(name: str) -> bytes | None:
            if prefix + name not in names:
                return None
            extracted = archive.extractfile(prefix + name)
            return extracted.read() if extracted else None

        manifest_raw = member("Cargo.toml")
        if manifest_raw is None:
            return [f"{crate.name} has no Cargo.toml"]
        packaged = tomllib.loads(manifest_raw.decode())["package"]
        readme_name = packaged.get("readme")
        if not readme_name:
            problems.append("packaged manifest does not name a readme")
        elif member(readme_name) is None:
            problems.append(f"packaged manifest names {readme_name}, which is not in the crate")
        else:
            if member(readme_name) != (root / source.get("readme", "README.md")).read_bytes():
                problems.append(f"packaged {readme_name} differs from the source README")
        if not packaged.get("description"):
            problems.append("packaged manifest has no description")
        elif packaged["description"] != source.get("description"):
            problems.append("packaged description differs from the source Cargo.toml")

        # `cargo package` compiles only the library and binary, so it does not notice when a
        # packaged test embeds a file that is not in the crate.
        files = {name.removeprefix(prefix) for name in names}
        sources = {f: (member(f) or b"").decode() for f in files if f.endswith(".rs")}
        problems += check_embeds(sources, files)
    return problems


def build_crate(root: Path) -> Path:
    args = ["cargo", "package", "--locked", "--no-verify"]
    if os.environ.get("NETSPEED_ALLOW_DIRTY") == "1":
        args.append("--allow-dirty")
    subprocess.run(args, cwd=root, check=True)
    version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
    return root / "target" / "package" / f"netspeed-cli-{version}.crate"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("--binary", default=ROOT / "target" / "debug" / "netspeed-cli")
    parser.add_argument("--crate", help="packaged .crate to inspect (built with cargo when omitted)")
    parser.add_argument("--skip-crate", action="store_true", help="only check the CLI and links")
    args = parser.parse_args(argv)

    readme = (ROOT / "README.md").read_text()
    help_text = subprocess.run(
        [str(args.binary), "--help"], check=True, capture_output=True, text=True
    ).stdout
    problems = check_cli(readme, help_text) + check_links(readme, ROOT)
    if not args.skip_crate:
        crate = Path(args.crate) if args.crate else build_crate(ROOT)
        problems += check_crate(crate, ROOT)

    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if problems:
        return 1
    print("README checks passed" + (" (crate not inspected)" if args.skip_crate else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
