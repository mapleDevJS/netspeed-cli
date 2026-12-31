"""Tests for scripts/ci-checks.sh, run in a throwaway repository with stub tools."""
import os
import shutil
import subprocess
import sys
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


GIB_IN_KIB = 1024 * 1024


class StubGateTestCase(unittest.TestCase):
    """A throwaway repository where every tool only logs its call."""

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.stages = self.root / "stages.log"
        self.df_log = self.root / "df.log"
        self.repo = self.root / "repo"
        scripts = self.repo / "scripts"
        scripts.mkdir(parents=True)
        for name in ("ci-checks.sh", "stage-timer.sh"):
            shutil.copy(SCRIPTS / name, scripts / name)
        (scripts / "with-test-home.sh").write_text('exec "$@"\n')
        for name in ("check-generated-docs.sh", "bench-compare.sh"):
            (scripts / name).write_text(f'echo "{name}" >> "$STAGE_LOG"\n')
        bin_dir = self.root / "bin"
        bin_dir.mkdir()
        # Finding the target directory is part of the check, so `cargo metadata` is not a stage.
        stubs = {
            "cargo": 'if [ "$1" = metadata ]; then\n'
                     '  [ -n "${STUB_TARGET_DIR:-}" ] || exit 101\n'
                     '  printf \'{"target_directory":"%s"}\' "$STUB_TARGET_DIR"; exit 0\nfi\n',
            "python3": f'if [ "$1" = -c ]; then exec "{sys.executable}" "$@"; fi\n',
            "actionlint": "", "shellcheck": "", "rustup": "",
        }
        for name, body in stubs.items():
            stubs[name] = f'{body}echo "{name} $*" >> "$STAGE_LOG"\n'
        stubs["df"] = (
            'for last; do :; done\necho "$last" >> "$DF_LOG"\n'
            '[ -n "${STUB_FREE_KIB:-}" ] || { echo "df: cannot read" >&2; exit 1; }\n'
            'echo "Filesystem 1024-blocks Used Available Capacity Mounted on"\n'
            'echo "${STUB_FILESYSTEM:-/dev/disk1} ${STUB_TOTAL_KIB:-999999999} 1 $STUB_FREE_KIB 85% ${STUB_MOUNT:-/}"\n'
        )
        for name, body in stubs.items():
            (bin_dir / name).write_text(f"#!/bin/sh\n{body}")
            (bin_dir / name).chmod(0o755)
        dropped = ("GIT_", "NETSPEED_", "CARGO_TARGET_DIR")
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(dropped)}
        self.env.update(PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
                        STAGE_LOG=str(self.stages), DF_LOG=str(self.df_log))
        subprocess.run(["git", "init", "-q", str(self.repo)], env=self.env, check=True)

    def gate(self, gate, free_gib=None, **env):
        if free_gib is not None:
            env["STUB_FREE_KIB"] = str(int(free_gib * GIB_IN_KIB))
        return subprocess.run(["bash", "scripts/ci-checks.sh", gate], cwd=self.repo,
                              env={**self.env, **env}, capture_output=True, text=True)

    def assert_no_stage_ran(self):
        self.assertFalse(self.stages.exists(), self.stages.exists() and self.stages.read_text())


@unittest.skipIf(os.name == "nt", "the stub tools are shell scripts")
class ShellcheckCoverageTests(StubGateTestCase):
    """A new script is shellchecked without being added to a list (#378)."""

    def test_every_script_in_both_folders_is_checked(self):
        for name in ("scripts/added-later.sh", "benchmarks/added-later.sh"):
            (self.repo / name).parent.mkdir(exist_ok=True)
            (self.repo / name).write_text("exit 0\n")
        result = self.gate("workflows")
        self.assertEqual(result.returncode, 0, result.stderr)
        calls = [line.split() for line in self.stages.read_text().splitlines() if line.startswith("shellcheck ")]
        self.assertEqual([sorted(call[1:]) for call in calls], [[
            "benchmarks/added-later.sh",
            "scripts/added-later.sh",
            "scripts/bench-compare.sh",
            "scripts/check-generated-docs.sh",
            "scripts/ci-checks.sh",
            "scripts/stage-timer.sh",
            "scripts/with-test-home.sh",
        ]])


@unittest.skipIf(os.name == "nt", "the stub tools are shell scripts")
class DiskSpaceTests(StubGateTestCase):
    """The multi-stage gates stop before their first stage when the disk is too full (#347)."""

    def test_too_little_space_stops_before_any_stage(self):
        for gate in ("qa", "full"):
            with self.subTest(gate=gate):
                result = self.gate(gate, free_gib=1.5)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertRegex(result.stderr, r"1\.5 GiB available")
                self.assertRegex(result.stderr, r"\d+ GiB needed")
                self.assertIn("cargo clean", result.stderr)
                self.assert_no_stage_ran()

    def test_enough_space_runs_every_stage_without_a_message(self):
        for gate, last_stage in (("qa", "cargo test --locked --doc"), ("full", "bench-compare.sh")):
            with self.subTest(gate=gate):
                self.stages.unlink(missing_ok=True)
                result = self.gate(gate, free_gib=5000)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(self.stages.read_text().splitlines()[-1], last_stage)
                self.assertNotIn("disk space", result.stderr)

    def test_the_full_gate_needs_more_space_than_qa(self):
        for gate, needed in (("qa", 6), ("full", 10)):
            with self.subTest(gate=gate):
                self.stages.unlink(missing_ok=True)
                result = self.gate(gate, free_gib=needed - 0.1)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn(f"{needed} GiB needed", result.stderr)
                self.assert_no_stage_ran()
                self.assertEqual(self.gate(gate, free_gib=needed).returncode, 0)

    def test_the_override_replaces_the_threshold_of_every_gate(self):
        for gate in ("qa", "full"):
            with self.subTest(gate=gate, override="lower"):
                self.stages.unlink(missing_ok=True)
                result = self.gate(gate, free_gib=1.5, NETSPEED_MIN_FREE_GIB="1")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("actionlint", self.stages.read_text())
                self.assertNotIn("Not enough disk space", result.stderr)
            with self.subTest(gate=gate, override="higher"):
                self.stages.unlink()
                result = self.gate(gate, free_gib=5000, NETSPEED_MIN_FREE_GIB="6000")
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("6000 GiB needed", result.stderr)
                self.assert_no_stage_ran()

    def test_an_override_that_is_not_a_whole_number_is_an_error(self):
        for value in ("5.5", "10GB", "-1", "x[$(touch pwned)]"):
            with self.subTest(value=value):
                result = self.gate("qa", free_gib=5000, NETSPEED_MIN_FREE_GIB=value)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn("NETSPEED_MIN_FREE_GIB", result.stderr)
                self.assert_no_stage_ran()

    def test_an_override_with_a_leading_zero_is_decimal(self):
        self.assertIn("8 GiB needed", self.gate("qa", 1, NETSPEED_MIN_FREE_GIB="08").stderr)

    def test_unreadable_free_space_warns_once_and_continues(self):
        for gate in ("qa", "full"):
            with self.subTest(gate=gate):
                self.stages.unlink(missing_ok=True)
                result = self.gate(gate)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(result.stderr.count("could not read the free disk space"), 1)
                self.assertIn("actionlint", self.stages.read_text())

    def test_unexpected_df_output_counts_as_unreadable(self):
        result = self.gate("qa", STUB_FREE_KIB="unknown")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("could not read the free disk space", result.stderr)

    def test_a_file_system_without_a_size_counts_as_unreadable(self):
        # What macOS prints for an automount point: "map auto_home 0 0 0 100% /System/Volumes/Data/home".
        result = self.gate("qa", free_gib=0, STUB_TOTAL_KIB="0", STUB_FILESYSTEM="map auto_home")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("could not read the free disk space", result.stderr)

    def test_names_with_spaces_and_numbers_are_read_correctly(self):
        for env in ({"STUB_FILESYSTEM": "//nas/My 90% Share 7 7 7"}, {"STUB_MOUNT": "/Volumes/Old 7 90% full"}):
            with self.subTest(**env):
                self.assertIn("1.5 GiB available", self.gate("qa", free_gib=1.5, **env).stderr)

    def test_the_available_space_is_never_rounded_up_to_the_space_needed(self):
        self.assertIn("5.9 GiB available, 6 GiB needed", self.gate("qa", free_gib=5.98).stderr)

    def test_checks_the_volume_of_the_target_directory(self):
        custom = self.root / "other volume"
        custom.mkdir()
        for name, env, expected in (
            ("default", {}, self.repo),
            ("environment", {"CARGO_TARGET_DIR": str(custom)}, custom),
            ("not created yet", {"CARGO_TARGET_DIR": str(custom / "a/b")}, custom),
            ("leading dash", {"CARGO_TARGET_DIR": "-x/y"}, self.repo),
            ("relative", {"CARGO_TARGET_DIR": "../other volume/a"}, custom),
            ("Cargo configuration", {"STUB_TARGET_DIR": str(custom / "from-config")}, custom),
        ):
            with self.subTest(name):
                self.df_log.unlink(missing_ok=True)
                self.gate("qa", free_gib=1, **env)
                checked = self.df_log.read_text().splitlines()
                self.assertEqual([(self.repo / path).resolve() for path in checked], [expected])

    def test_a_full_volume_is_not_mistaken_for_an_unreadable_one(self):
        result = self.gate("qa", free_gib=0)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("0.0 GiB available, 6 GiB needed", result.stderr)
        self.assert_no_stage_ran()

    def test_single_stage_commands_do_not_check(self):
        for stage in ("test", "socket", "lint", "quality", "workflows", "msrv", "build", "coverage", "publish"):
            with self.subTest(stage=stage):
                result = self.gate(stage, free_gib=0)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertFalse(self.df_log.exists())


@unittest.skipIf(os.name == "nt", "the stub tools are shell scripts")
class NoFailFastTests(StubGateTestCase):
    """The hosted Windows run has to show every failure at once (#367)."""

    def failing_test_stage(self, **env):
        """Run `test` with a cargo whose every test run fails, and return the cargo calls."""
        (self.root / "bin" / "cargo").write_text('#!/bin/sh\necho "cargo $*" >> "$STAGE_LOG"\nexit 101\n')
        result = self.gate("test", **env)
        self.assertEqual(result.returncode, 101, result.stderr)
        return self.stages.read_text().splitlines()

    def test_every_test_binary_of_both_crates_runs_after_a_failure(self):
        self.assertEqual(self.failing_test_stage(NETSPEED_NO_FAIL_FAST="1"), [
            "cargo test --locked --verbose --no-fail-fast",
            "cargo test --locked -p netspeed-probe --verbose --no-fail-fast",
        ])

    def test_a_failure_in_one_crate_fails_the_stage(self):
        for failing, pattern in (("netspeed-cli", '*netspeed-probe*) exit 0 ;; *) exit 101'),
                                 ("netspeed-probe", '*netspeed-probe*) exit 101 ;; *) exit 0')):
            with self.subTest(failing=failing):
                (self.root / "bin" / "cargo").write_text(f'#!/bin/sh\ncase "$*" in {pattern} ;; esac\n')
                result = self.gate("test", NETSPEED_NO_FAIL_FAST="1")
                self.assertEqual(result.returncode, 101, result.stderr)

    def test_without_the_setting_the_first_failure_stops_the_stage(self):
        self.assertEqual(self.failing_test_stage(), ["cargo test --locked --verbose"])


if __name__ == "__main__":
    unittest.main()
