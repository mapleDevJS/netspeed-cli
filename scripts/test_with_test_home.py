"""Tests for scripts/with-test-home.sh, which keeps test runs away from the user's files."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("with-test-home.sh").resolve()
CI_CHECKS = SCRIPT.with_name("ci-checks.sh")


@unittest.skipIf(os.name == "nt", "Windows does not locate user files through HOME")
class WithTestHomeTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name) / "real-home"
        self.home.mkdir()

    def run_script(self, command, **env):
        base = {k: v for k, v in os.environ.items() if k not in ("CARGO_HOME", "RUSTUP_HOME")}
        env = {**base, "HOME": str(self.home), "XDG_DATA_HOME": str(self.home / "data"), **env}
        return subprocess.run(["bash", str(SCRIPT), "sh", "-c", command], env=env,
                              capture_output=True, text=True)

    def test_command_gets_an_empty_home_that_is_removed_afterwards(self):
        result = self.run_script('ls -A "$HOME"; echo "home=$HOME data=${XDG_DATA_HOME-unset}"')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertRegex(result.stdout, r"\Ahome=\S+ data=unset\n\Z")
        used = result.stdout.split()[0].removeprefix("home=")
        self.assertNotEqual(used, str(self.home))
        self.assertFalse(Path(used).exists())
        self.assertEqual(list(self.home.iterdir()), [])

    def test_rust_tool_folders_keep_working(self):
        show = 'echo "$CARGO_HOME $RUSTUP_HOME"'
        self.assertEqual(self.run_script(show).stdout.split(),
                         [f"{self.home}/.cargo", f"{self.home}/.rustup"])
        self.assertEqual(self.run_script(show, CARGO_HOME="/c", RUSTUP_HOME="/r").stdout.split(),
                         ["/c", "/r"])

    def test_a_saved_history_file_fails_a_passing_command(self):
        result = self.run_script('mkdir -p "$HOME/a b" && touch "$HOME/a b/history.json"')
        self.assertEqual(result.returncode, 1)
        self.assertIn("a b/history.json", result.stderr)

    def test_other_files_are_allowed(self):
        self.assertEqual(self.run_script('touch "$HOME/config.toml"').returncode, 0)

    def test_the_command_status_is_kept(self):
        self.assertEqual(self.run_script("exit 7").returncode, 7)

    def test_every_test_and_socket_command_uses_it(self):
        stages = CI_CHECKS.read_text().split("  test)\n", 1)[1].split("  lint)\n", 1)[0]
        commands = [line for line in stages.splitlines() if "cargo test" in line]
        self.assertEqual(len(commands), 5)
        for line in commands:
            self.assertIn("bash scripts/with-test-home.sh cargo test", line)


if __name__ == "__main__":
    unittest.main()
