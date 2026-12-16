import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

GUARD = Path(__file__).with_name("check-commit-identity.sh").resolve()
GOOD = {
    "GIT_AUTHOR_NAME": "Dev",
    "GIT_AUTHOR_EMAIL": "dev@example.com",
    "GIT_COMMITTER_NAME": "Dev",
    "GIT_COMMITTER_EMAIL": "dev@example.com",
}


class CommitIdentityGuardTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.repo = root / "repo"
        self.repo.mkdir()
        git_variables = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], text=True).splitlines()
        self.base_env = {k: v for k, v in os.environ.items() if k not in git_variables}
        self.base_env.update(HOME=str(root), GIT_CONFIG_NOSYSTEM="1",
                             GIT_CONFIG_GLOBAL=os.devnull)
        self.run_git("init", "-q", "-b", "main", env=GOOD)
        self.write("seed", "seed\n")
        self.run_git("add", "seed", env=GOOD)
        self.run_git("commit", "-qm", "seed", env=GOOD)
        hooks = self.repo / ".git" / "hooks"
        for name in ("pre-commit", "pre-merge-commit"):
            shutil.copy(GUARD, hooks / name)
            (hooks / name).chmod(0o755)

    def write(self, name, text):
        (self.repo / name).write_text(text)

    def run_git(self, *args, env):
        return subprocess.run(["git", *args], cwd=self.repo, text=True,
                              capture_output=True, env=dict(self.base_env, **env))

    def commit(self, name="file", **overrides):
        self.write(name, os.urandom(4).hex())
        self.run_git("add", name, env=GOOD)
        return self.run_git("commit", "-qm", "change", env=dict(GOOD, **overrides))

    def test_real_identity_commits(self):
        self.assertEqual(self.commit().returncode, 0)

    def test_invalid_author_is_rejected(self):
        result = self.commit(GIT_AUTHOR_EMAIL="test@example.invalid")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("AUTHOR email <test@example.invalid>", result.stderr)

    def test_invalid_committer_is_rejected_case_insensitively(self):
        result = self.commit(GIT_COMMITTER_EMAIL="CI@Example.INVALID")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("COMMITTER", result.stderr)

    def test_invalid_identity_merge_is_rejected(self):
        self.run_git("checkout", "-qb", "side", env=GOOD)
        self.commit("side-file")
        self.run_git("checkout", "-q", "main", env=GOOD)
        self.commit("main-file")
        merge = self.run_git("merge", "--no-ff", "-m", "merge", "side",
                             env=dict(GOOD, GIT_COMMITTER_EMAIL="test@example.invalid"))
        self.assertNotEqual(merge.returncode, 0)
        self.assertIn("COMMITTER", merge.stderr)
        self.run_git("merge", "--abort", env=GOOD)
        good = self.run_git("merge", "--no-ff", "-m", "merge", "side", env=GOOD)
        self.assertEqual(good.returncode, 0, good.stderr)


if __name__ == "__main__":
    unittest.main()
