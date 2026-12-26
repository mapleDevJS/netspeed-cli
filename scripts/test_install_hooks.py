"""Tests for scripts/install-hooks.sh using disposable clones; the real checkout is never touched."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

INSTALLER = Path(__file__).with_name("install-hooks.sh").resolve()
OLD_PRE_PUSH = "#!/usr/bin/env bash\n# Installed by `just install-hooks`.\njust ci-local\n"
NEW_PRE_PUSH = "#!/usr/bin/env bash\n# Installed by `just install-hooks`.\necho scope-aware\n"
IDENTITY = "#!/usr/bin/env bash\necho identity\n"
MESSAGE = "#!/usr/bin/env bash\necho message\n"


class InstallHooksTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        # Git reports real paths, and the macOS temporary directory is behind a symlink.
        self.repo = Path(self.temp.name).resolve() / "repo"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "work")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "user.name", "Test")
        self.git("config", "commit.gpgsign", "false")
        (self.repo / "scripts").mkdir()
        self.write("scripts/pre-push.sh", OLD_PRE_PUSH)
        self.write("scripts/check-commit-identity.sh", IDENTITY)
        self.write("scripts/check-commit-message.sh", MESSAGE)
        self.commit("old hook")
        self.write("scripts/pre-push.sh", NEW_PRE_PUSH)
        self.commit("scope-aware hook")
        self.hooks = self.repo / ".githooks"

    def git(self, *args, cwd=None, **env):
        return subprocess.run(["git", *args], cwd=cwd or self.repo, check=True, env={**os.environ, **env},
                              capture_output=True, text=True).stdout.strip()

    def linked_worktree(self, *options, commit="HEAD"):
        path = self.repo.parent / "linked"
        self.git("worktree", "add", "-q", *options, str(path), commit)
        return path

    def write(self, name, text, mode=None):
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        if mode:
            path.chmod(mode)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)

    def run_installer(self, *args, cwd=None, **env):
        merged = {k: v for k, v in os.environ.items() if not k.startswith(("NETSPEED_", "GIT_"))}
        merged.update(env)
        return subprocess.run(["bash", str(INSTALLER), *args], cwd=cwd or self.repo,
                              capture_output=True, text=True, env=merged)

    def install_all_current(self):
        self.assertEqual(self.run_installer().returncode, 0)

    def snapshot(self):
        files = {str(p.relative_to(self.repo)): (p.read_bytes(), p.stat().st_mode)
                 for p in sorted(self.hooks.glob("*"))} if self.hooks.exists() else {}
        return files, self.git("config", "--get-all", "core.hooksPath") if self.has_hooks_path() else None

    def has_hooks_path(self):
        return subprocess.run(["git", "config", "--get", "core.hooksPath"], cwd=self.repo,
                              capture_output=True).returncode == 0

    def test_fresh_install_then_check_passes(self):
        result = self.run_installer()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.hooks / "pre-push").read_text(), NEW_PRE_PUSH)
        self.assertTrue(os.access(self.hooks / "pre-push", os.X_OK))
        self.assertEqual((self.hooks / "commit-msg").read_text(), MESSAGE)
        self.assertEqual(self.git("config", "core.hooksPath"), str(self.hooks))
        self.assertEqual(self.run_installer("--check").returncode, 0)

    def test_missing_hooks_fail_the_check_without_changing_anything(self):
        before = self.snapshot()
        result = self.run_installer("--check")
        self.assertEqual(result.returncode, 1)
        self.assertIn("MISSING", result.stdout)
        self.assertIn("just install-hooks", result.stdout)
        self.assertEqual(self.snapshot(), before)

    def test_older_tracked_hook_is_detected_and_upgraded(self):
        self.hooks.mkdir()
        (self.hooks / "pre-push").write_text(OLD_PRE_PUSH)
        (self.hooks / "pre-push").chmod(0o755)
        self.git("config", "core.hooksPath", ".githooks")
        before = self.snapshot()
        check = self.run_installer("--check")
        self.assertEqual(check.returncode, 1)
        self.assertRegex(check.stdout, r"pre-push\s+STALE \(an older tracked version\)")
        self.assertEqual(self.snapshot(), before, "--check must not mutate")
        installed = self.run_installer()
        self.assertEqual(installed.returncode, 0, installed.stderr)
        self.assertIn("pre-push upgraded", installed.stdout)
        self.assertEqual((self.hooks / "pre-push").read_text(), NEW_PRE_PUSH)
        self.assertEqual(self.run_installer("--check").returncode, 0)

    def test_second_install_is_idempotent(self):
        self.install_all_current()
        before = self.snapshot()
        mtimes = {p.name: p.stat().st_mtime_ns for p in self.hooks.glob("*")}
        again = self.run_installer()
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertIn("pre-push unchanged", again.stdout)
        self.assertEqual(self.snapshot(), before)
        self.assertEqual({p.name: p.stat().st_mtime_ns for p in self.hooks.glob("*")}, mtimes)

    def test_matching_but_not_executable_hook_is_repaired(self):
        self.install_all_current()
        (self.hooks / "pre-push").chmod(0o644)
        self.assertEqual(self.run_installer("--check").returncode, 1)
        self.assertEqual(self.run_installer().returncode, 0)
        self.assertTrue(os.access(self.hooks / "pre-push", os.X_OK))

    def test_custom_hook_is_protected(self):
        self.install_all_current()
        (self.hooks / "pre-push").write_text("#!/bin/sh\necho mine\n")
        before = self.snapshot()
        check = self.run_installer("--check")
        self.assertEqual(check.returncode, 1)
        self.assertRegex(check.stdout, r"pre-push\s+CUSTOM")
        refused = self.run_installer()
        self.assertEqual(refused.returncode, 1)
        self.assertIn("NETSPEED_HOOKS_FORCE=1", refused.stderr)
        self.assertEqual(self.snapshot(), before)

    def test_refusal_is_all_or_nothing(self):
        self.hooks.mkdir()
        (self.hooks / "pre-commit").write_text("#!/bin/sh\necho mine\n")
        self.assertEqual(self.run_installer().returncode, 1)
        self.assertFalse((self.hooks / "pre-push").exists())
        self.assertFalse(self.has_hooks_path())

    def test_force_moves_custom_hook_aside(self):
        self.install_all_current()
        (self.hooks / "pre-push").write_text("#!/bin/sh\necho mine\n")
        result = self.run_installer(NETSPEED_HOOKS_FORCE="1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.hooks / "pre-push").read_text(), NEW_PRE_PUSH)
        backups = list(self.hooks.glob("pre-push.custom-*"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_text(), "#!/bin/sh\necho mine\n")

    def test_foreign_hooks_path_is_protected(self):
        self.git("config", "core.hooksPath", "tools/hooks")
        refused = self.run_installer()
        self.assertEqual(refused.returncode, 1)
        self.assertEqual(self.git("config", "core.hooksPath"), "tools/hooks")
        self.assertFalse(self.hooks.exists())
        self.assertEqual(self.run_installer("--check").returncode, 1)

    def test_check_flags_unset_hooks_path_even_with_current_files(self):
        self.install_all_current()
        self.git("config", "--unset", "core.hooksPath")
        check = self.run_installer("--check")
        self.assertEqual(check.returncode, 1)
        self.assertIn("core.hooksPath is unset", check.stdout)

    def test_commit_and_push_from_a_linked_worktree_run_the_hooks(self):
        log = self.repo.parent / "hooks.log"
        for name in ("pre-push", "check-commit-identity", "check-commit-message"):
            self.write(f"scripts/{name}.sh", f'#!/usr/bin/env bash\necho {name} >> "{log}"\n')
        self.commit("logging hooks")
        self.install_all_current()
        remote = self.repo.parent / "remote.git"
        self.git("init", "-q", "--bare", str(remote))
        linked = self.linked_worktree("-b", "topic")

        self.git("commit", "-q", "--allow-empty", "-m", "from a worktree", cwd=linked)
        self.assertEqual(log.read_text().split(), ["check-commit-identity", "check-commit-message"])
        self.git("push", "-q", str(remote), "topic", cwd=linked)
        self.assertEqual(log.read_text().split()[-1], "pre-push")
        self.assertEqual(self.run_installer("--check", cwd=linked).returncode, 0)

    def test_install_from_a_linked_worktree_survives_its_removal(self):
        linked = self.linked_worktree("-b", "topic")
        self.assertEqual(self.run_installer(cwd=linked).returncode, 0)
        self.assertFalse((linked / ".githooks").exists())
        self.git("worktree", "remove", str(linked))
        self.assertEqual(self.run_installer("--check").returncode, 0)

    def test_relative_hooks_path_is_reported_and_upgraded(self):
        self.install_all_current()
        self.git("config", "core.hooksPath", ".githooks")
        linked = self.linked_worktree("-b", "topic")
        for checkout in (self.repo, linked):
            check = self.run_installer("--check", cwd=checkout)
            self.assertEqual(check.returncode, 1)
            self.assertIn("linked worktrees run no hooks", check.stdout)
            self.assertIn("just install-hooks", check.stdout)
        self.assertEqual(self.run_installer().returncode, 0)
        self.assertEqual(self.git("config", "core.hooksPath"), str(self.hooks))

    def test_moved_checkout_is_reported_and_repaired(self):
        self.install_all_current()
        moved = self.repo.rename(self.repo.parent / "moved")
        check = self.run_installer("--check", cwd=moved)
        self.assertEqual(check.returncode, 1)
        self.assertIn("does not exist", check.stdout)
        self.assertEqual(self.run_installer(cwd=moved).returncode, 0)
        self.assertEqual(self.git("config", "core.hooksPath", cwd=moved), str(moved / ".githooks"))

    def test_older_worktree_accepts_and_keeps_a_newer_installed_hook(self):
        self.install_all_current()
        self.git("branch", "develop")
        linked = self.linked_worktree("--detach", commit="HEAD~1")
        before = self.snapshot()
        check = self.run_installer("--check", cwd=linked)
        self.assertRegex(check.stdout, r"pre-push\s+newer than this checkout")
        self.assertEqual(check.returncode, 0, check.stdout)
        self.assertEqual(self.run_installer(cwd=linked).returncode, 0)
        self.assertEqual(self.snapshot(), before)

    def test_newer_hook_that_is_not_executable_is_reported_and_kept(self):
        self.install_all_current()
        self.git("branch", "develop")
        linked = self.linked_worktree("--detach", commit="HEAD~1")
        (self.hooks / "pre-push").chmod(0o644)
        check = self.run_installer("--check", cwd=linked)
        self.assertEqual(check.returncode, 1, check.stdout)
        self.assertIn("not executable", check.stdout)
        self.assertEqual(self.run_installer(cwd=linked).returncode, 0)
        self.assertTrue(os.access(self.hooks / "pre-push", os.X_OK))
        self.assertEqual((self.hooks / "pre-push").read_text(), NEW_PRE_PUSH)

    def test_hook_from_an_unmerged_branch_is_reported_and_replaced(self):
        self.install_all_current()
        self.git("branch", "develop")
        linked = self.linked_worktree("-b", "experiment")
        (linked / "scripts/pre-push.sh").write_text("#!/usr/bin/env bash\nexit 0\n")
        self.git("commit", "-q", "--no-verify", "-am", "disable the gate", cwd=linked)
        self.assertEqual(self.run_installer(cwd=linked).returncode, 0)
        check = self.run_installer("--check")
        self.assertEqual(check.returncode, 1, check.stdout)
        self.assertRegex(check.stdout, r"pre-push\s+STALE \(a version from another branch\)")
        self.assertEqual(self.run_installer().returncode, 0)
        self.assertEqual((self.hooks / "pre-push").read_text(), NEW_PRE_PUSH)

    def test_worktrees_of_a_bare_repository_share_the_hooks(self):
        bare = self.repo.parent / "bare.git"
        self.git("clone", "-q", "--bare", str(self.repo), str(bare))
        first, second = self.repo.parent / "first", self.repo.parent / "second"
        for path in (first, second):
            self.git("worktree", "add", "-q", "--detach", str(path), cwd=bare)
        self.assertEqual(self.run_installer(cwd=first).returncode, 0)
        self.git("worktree", "remove", str(first), cwd=bare)
        check = self.run_installer("--check", cwd=second)
        self.assertEqual(check.returncode, 0, check.stdout)

    def test_another_spelling_of_the_hooks_path_is_accepted(self):
        self.install_all_current()
        alias = self.repo.parent / "alias"
        alias.symlink_to(self.repo)
        self.git("config", "core.hooksPath", str(alias / ".githooks"))
        check = self.run_installer("--check")
        self.assertEqual(check.returncode, 0, check.stdout)

    def test_unknown_argument_is_a_usage_error(self):
        self.assertEqual(self.run_installer("--bogus").returncode, 2)


if __name__ == "__main__":
    unittest.main()
