"""Prove the README gate rejects stale examples and a missing or mismatched packaged README."""
import io
from pathlib import Path
import tarfile
import tempfile
import unittest

import check_readme as gate

HELP = """Usage: netspeed-cli [OPTIONS]

Options:
      --single [<SINGLE>]
          Use a single connection
          [possible values: true, false]

      --format <FORMAT>
          Output format

          Possible values:
          - json: Machine-readable JSON output
          - csv:  CSV format

      --timeout <TIMEOUT>
          HTTP timeout in seconds (default: 10)

          [default: 10]

      --restrict-tls-domains [<PIN_CERTS>]
          Restrict TLS domains

          [alias: --pin-certs]
          [possible values: true, false]

  -h, --help
          Print help

  -V, --version
          Print version

━━━━━━━━━━
Examples:
"""

README = """# Tool

```bash
netspeed-cli --format json
```

See [Methodology](docs/M.md#units).

## Options

| Option | Description |
|---|---|
| `--single` | One connection |
| `--format TYPE` | Output: `json`, `csv` |
| `--timeout SEC` | Timeout (default: 10, range: 1-300) |
| `--restrict-tls-domains` (`--pin-certs` alias) | Restrict |

## Other
"""

MANIFEST = '[package]\nname = "tool"\nversion = "1.0.0"\ndescription = "Speed tool"\nreadme = "README.md"\n'


def crate(directory: Path, readme: str | None = README, manifest: str = MANIFEST) -> Path:
    path = directory / "tool-1.0.0.crate"
    with tarfile.open(path, "w:gz") as archive:
        for name, text in (("Cargo.toml", manifest), ("README.md", readme)):
            if text is not None:
                data = text.encode()
                info = tarfile.TarInfo(f"tool-1.0.0/{name}")
                info.size = len(data)
                archive.addfile(info, io.BytesIO(data))
    return path


class CliClaims(unittest.TestCase):
    def test_matching_readme_passes(self):
        self.assertEqual(gate.check_cli(README, HELP), [])

    def test_stale_checked_example_is_rejected(self):
        stale = README.replace("netspeed-cli --format json", "netspeed-cli --xml-feed")
        problems = gate.check_cli(stale, HELP)
        self.assertTrue(any("--xml-feed" in p and "example" in p for p in problems), problems)

    def test_documented_flag_removed_from_help_is_rejected(self):
        problems = gate.check_cli(README, HELP.replace("--single", "--solo"))
        self.assertTrue(any("--single" in p for p in problems), problems)

    def test_undocumented_flag_is_rejected(self):
        problems = gate.check_cli(README.replace("| `--single` | One connection |\n", ""), HELP)
        self.assertTrue(any("--single" in p and "does not list" in p for p in problems), problems)

    def test_value_list_and_default_drift_is_rejected(self):
        problems = gate.check_cli(README.replace("`json`, `csv`", "`json`, `xml`"), HELP)
        self.assertTrue(any("--format values differ" in p for p in problems), problems)
        problems = gate.check_cli(README.replace("default: 10", "default: 30"), HELP)
        self.assertTrue(any("--timeout default differs" in p for p in problems), problems)


class Links(unittest.TestCase):
    def test_missing_file_and_anchor_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "docs").mkdir()
            (root / "docs" / "M.md").write_text("# Title\n\n## Units\n")
            self.assertEqual(gate.check_links(README, root), [])
            (root / "docs" / "M.md").write_text("# Title\n")
            self.assertTrue(any("anchor" in p for p in gate.check_links(README, root)))
            (root / "docs" / "M.md").unlink()
            self.assertTrue(any("missing path" in p for p in gate.check_links(README, root)))


class PackagedCrate(unittest.TestCase):
    def check(self, **kwargs):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "src"
            root.mkdir()
            (root / "README.md").write_text(README)
            (root / "Cargo.toml").write_text(MANIFEST)
            return gate.check_crate(crate(Path(tmp), **kwargs), root)

    def test_matching_crate_passes(self):
        self.assertEqual(self.check(), [])

    def test_missing_packaged_readme_is_rejected(self):
        self.assertTrue(any("not in the crate" in p for p in self.check(readme=None)))

    def test_mismatched_packaged_readme_is_rejected(self):
        problems = self.check(readme=README.replace("--format json", "--xml-feed"))
        self.assertTrue(any("differs from the source README" in p for p in problems), problems)

    def test_manifest_without_readme_or_with_other_description_is_rejected(self):
        no_readme = MANIFEST.replace('readme = "README.md"\n', "")
        self.assertTrue(any("does not name a readme" in p for p in self.check(manifest=no_readme)))
        other = MANIFEST.replace("Speed tool", "Something else")
        self.assertTrue(any("description differs" in p for p in self.check(manifest=other)))

    def test_missing_crate_is_rejected(self):
        self.assertTrue(gate.check_crate(Path("/nonexistent/tool-1.0.0.crate"), Path(".")))


if __name__ == "__main__":
    unittest.main()
