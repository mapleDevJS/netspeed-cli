"""Tests for scripts/check-local-ci-tools.sh with stand-in tools."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("check-local-ci-tools.sh").resolve()


class LocalCiToolsTests(unittest.TestCase):
    def check(self, llvm_cov_version):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            tools = root / "tools"
            tools.mkdir()
            profdata = root / "lib/rustlib/test-host/bin/llvm-profdata"
            profdata.parent.mkdir(parents=True)
            scripts = dict.fromkeys(("just", "actionlint", "shellcheck"), "exit 0")  # No docker or act: the gate does not use them (#186).
            scripts["cargo"] = f'[ "$1" = llvm-cov ] && echo "cargo-llvm-cov {llvm_cov_version}"; exit 0'
            scripts["rustup"] = (
                f'case "$*" in *sysroot*) echo "{root}" ;; *-vV*) echo "host: test-host" ;; esac'
            )
            scripts["python3"] = f'exec "{sys.executable}" "$@"'
            for path, body in [(tools / name, body) for name, body in scripts.items()] + [(profdata, "exit 0")]:
                path.write_text(f"#!/bin/sh\n{body}\n")
                path.chmod(0o755)
            env = {**os.environ, "PATH": f"{tools}:/usr/bin:/bin"}
            return subprocess.run(["bash", str(SCRIPT)], env=env, capture_output=True, text=True)

    def test_accepts_known_good_and_newer_coverage_tools(self):
        for version in ("0.9.4", "0.10.0", "1.0.0"):
            with self.subTest(version=version):
                result = self.check(version)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_coverage_tools_that_miss_test_binaries(self):
        for version in ("0.8.5", "0.9.3"):
            with self.subTest(version=version):
                result = self.check(version)
                self.assertEqual(result.returncode, 1)
                self.assertIn(f"found {version}", result.stderr)
                self.assertIn("cargo install cargo-llvm-cov --locked", result.stderr)


if __name__ == "__main__":
    unittest.main()
