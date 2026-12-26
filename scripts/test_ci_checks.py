"""Tests for scripts/ci-checks.sh, run in a throwaway repository with stub tools."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent


@unittest.skipIf(os.name == "nt", "the stub tools are shell scripts")
class PackagingTargetDirTests(unittest.TestCase):
    """Packaging must not compile its unpacked copy into the shared build (#315)."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.log = root / "cargo.log"
        self.repo = root / "repo"
        scripts = self.repo / "scripts"
        scripts.mkdir(parents=True)
        for name in ("ci-checks.sh", "stage-timer.sh"):
            shutil.copy(SCRIPTS / name, scripts / name)
        (scripts / "check-generated-docs.sh").write_text("exit 0\n")
        bin_dir = root / "bin"
        bin_dir.mkdir()
        for name, body in (
            ("cargo", 'echo "${CARGO_TARGET_DIR-shared} $*" >> "$CARGO_LOG"\n'),
            ("python3", "exit 0\n"),
        ):
            stub = bin_dir / name
            stub.write_text(f"#!/bin/sh\n{body}")
            stub.chmod(0o755)
        dropped = ("GIT_", "NETSPEED_", "CARGO_TARGET_DIR")
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(dropped)}
        self.env.update(PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}", CARGO_LOG=str(self.log))
        subprocess.run(["git", "init", "-q", str(self.repo)], env=self.env, check=True)

    def packaging_calls(self, stage, **env):
        """Return (target dir, command) for each packaging command the stage runs."""
        result = subprocess.run(["bash", "scripts/ci-checks.sh", stage], cwd=self.repo,
                                env={**self.env, **env}, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        calls = [line.split(" ", 1) for line in self.log.read_text().splitlines()]
        return [(target, command) for target, command in calls
                if command.startswith(("package", "publish"))]

    def test_quality_packages_in_its_own_target_dir(self):
        self.assertEqual(self.packaging_calls("quality"), [
            ("target/package-check", "package --locked"),
            ("target/package-check", "package -p netspeed-probe --locked"),
        ])

    def test_publish_dry_run_uses_its_own_target_dir(self):
        self.assertEqual(self.packaging_calls("publish"), [
            ("target/package-check", "publish --dry-run --locked"),
        ])

    def test_a_custom_target_dir_is_not_shared_either(self):
        self.assertEqual(self.packaging_calls("publish", CARGO_TARGET_DIR="/custom"), [
            ("/custom/package-check", "publish --dry-run --locked"),
        ])


if __name__ == "__main__":
    unittest.main()
