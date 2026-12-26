"""Tests for scripts/push-scope.sh and scripts/bench-relevant.sh.

Each test builds a throwaway git repository, so nothing touches this checkout.
"""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
PUSH_SCOPE = SCRIPTS / "push-scope.sh"
BENCH_RELEVANT = SCRIPTS / "bench-relevant.sh"
ZERO_SHA = "0" * 40


class TempRepo:
    """A repo whose first commit stands in for origin/develop and main."""

    def __init__(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.path = Path(self._tmp.name)
        self.git("init", "-q", "-b", "work")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "user.name", "Test")
        self.git("config", "commit.gpgsign", "false")
        self.write("README.md", "base\n")
        self.write("src/main.rs", "fn main() {}\n")
        self.write("docs/guide.md", "guide\n")
        self.write("CHANGELOG.md", "# Changelog\n")
        self.commit("base")
        self.base = self.git("rev-parse", "HEAD")
        # The scripts look for origin/develop, origin/main and a local main.
        self.git("update-ref", "refs/remotes/origin/develop", self.base)
        self.git("update-ref", "refs/remotes/origin/main", self.base)
        self.git("branch", "main", self.base)

    def close(self):
        self._tmp.cleanup()

    def git(self, *args):
        result = subprocess.run(
            ["git", *args], cwd=self.path, check=True, capture_output=True, text=True
        )
        return result.stdout.strip()

    def write(self, name, text):
        target = self.path / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", message)

    def run(self, script, *args, **env):
        merged = {k: v for k, v in os.environ.items() if not k.startswith("NETSPEED_")}
        merged.update(env)
        return subprocess.run(
            ["bash", str(script), *args],
            cwd=self.path,
            capture_output=True,
            text=True,
            env=merged,
        )


class PushScopeTest(unittest.TestCase):
    def setUp(self):
        self.repo = TempRepo()
        self.addCleanup(self.repo.close)

    def scope(self, remote_sha="", **env):
        result = self.repo.run(PUSH_SCOPE, remote_sha, **env)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.strip()

    def test_empty_commit_is_empty(self):
        self.repo.commit("empty merge stand-in")
        self.assertEqual(self.scope(), "empty")

    def test_tree_restored_after_changes_is_empty(self):
        self.repo.write("src/main.rs", "fn main() { 1; }\n")
        self.repo.commit("change")
        self.repo.write("src/main.rs", "fn main() {}\n")
        self.repo.commit("revert")
        self.assertEqual(self.scope(), "empty")

    def test_docs_only_change_is_docs(self):
        self.repo.write("docs/guide.md", "guide v2\n")
        self.repo.write("CHANGELOG.md", "# Changelog\n- entry\n")
        self.repo.write("GLOSSARY.md", "terms\n")
        self.repo.commit("docs")
        self.assertEqual(self.scope(), "docs")

    def test_source_change_is_fast(self):
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.commit("code")
        self.assertEqual(self.scope(), "fast")

    def test_docs_plus_source_is_fast(self):
        self.repo.write("docs/guide.md", "guide v2\n")
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.commit("both")
        self.assertEqual(self.scope(), "fast")

    def test_readme_is_fast(self):
        self.repo.write("README.md", "changed\n")
        self.repo.commit("readme")
        self.assertEqual(self.scope(), "fast")

    def test_nested_docs_path_is_fast(self):
        self.repo.write("docs/sub/deep.md", "x\n")
        self.repo.commit("nested")
        self.assertEqual(self.scope(), "fast")

    def test_release_workflow_change_is_tooling(self):
        self.repo.write(".github/workflows/security-scorecard.yml", "name: x\n")
        self.repo.commit("scorecard workflow")
        self.assertEqual(self.scope(), "tooling")

    def test_tooling_plus_docs_is_tooling(self):
        self.repo.write("scripts/prepare-release.py", "print(1)\n")
        self.repo.write("docs/guide.md", "guide v2\n")
        self.repo.commit("both")
        self.assertEqual(self.scope(), "tooling")

    def test_new_script_test_file_is_tooling(self):
        self.repo.write("scripts/test_something.py", "x = 1\n")
        self.repo.commit("test")
        self.assertEqual(self.scope(), "tooling")

    def test_tooling_plus_source_is_fast(self):
        self.repo.write(".github/dependabot.yml", "version: 2\n")
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.commit("mixed")
        self.assertEqual(self.scope(), "fast")

    def test_gate_defining_file_beside_source_is_full(self):
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.write("Justfile", "x\n")
        self.repo.commit("code and gate")
        self.assertEqual(self.scope(), "full")

    def test_gate_defining_files_are_full(self):
        for name in (
            ".github/workflows/ci.yml",
            "scripts/ci-checks.sh",
            "scripts/pre-push.sh",
            "scripts/push-scope.sh",
            "scripts/act-local.sh",
            "scripts/bench-compare.sh",
            "scripts/install-hooks.sh",
            "scripts/with-test-home.sh",
            ".github/workflows/tests.yml",
            "rust-toolchain.toml",
            "deny.toml",
            "Justfile",
        ):
            with self.subTest(name=name):
                repo = TempRepo()
                self.addCleanup(repo.close)
                repo.write(name, "x\n")
                repo.commit(name)
                result = repo.run(PUSH_SCOPE, "")
                self.assertEqual(result.stdout.strip(), "full")

    def test_force_full_gate_overrides_empty(self):
        self.repo.commit("empty")
        self.assertEqual(self.scope(NETSPEED_FULL_GATE="1"), "full")

    def test_no_base_fails_safe_to_full(self):
        self.repo.git("update-ref", "-d", "refs/remotes/origin/develop")
        self.repo.git("update-ref", "-d", "refs/remotes/origin/main")
        self.repo.commit("empty")
        self.assertEqual(self.scope(), "full")

    def test_all_zero_remote_sha_uses_merge_base(self):
        self.repo.commit("empty")
        self.assertEqual(self.scope(ZERO_SHA), "empty")

    def test_existing_remote_tip_is_the_base(self):
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.commit("code already pushed")
        pushed = self.repo.git("rev-parse", "HEAD")
        self.repo.write("docs/guide.md", "guide v2\n")
        self.repo.commit("docs on top")
        # Against the remote tip only the docs commit is new, even though
        # the merge-base with develop would also include the code change.
        self.assertEqual(self.scope(pushed), "docs")

    def test_unknown_remote_sha_falls_back_to_merge_base(self):
        self.repo.write("src/main.rs", "fn main() { println!(); }\n")
        self.repo.commit("code")
        self.assertEqual(self.scope("1" * 40), "fast")


class PushScopeExplainTest(unittest.TestCase):
    """--explain keeps the scope word first and adds the reason the hook prints."""

    def setUp(self):
        self.repo = TempRepo()
        self.addCleanup(self.repo.close)

    def explain(self, remote_sha="", **env):
        result = self.repo.run(PUSH_SCOPE, "--explain", remote_sha, **env)
        self.assertEqual(result.returncode, 0, result.stderr)
        scope, _, reason = result.stdout.rstrip("\n").partition("\t")
        return scope, reason

    def test_default_output_stays_one_bare_word(self):
        self.repo.commit("empty")
        self.assertEqual(self.repo.run(PUSH_SCOPE, "").stdout, "empty\n")

    def test_empty_diff(self):
        self.repo.commit("empty")
        self.assertEqual(self.explain(), ("empty", "candidate tree equals the push base"))

    def test_allowlisted_docs(self):
        self.repo.write("docs/guide.md", "v2\n")
        self.repo.commit("docs")
        scope, reason = self.explain()
        self.assertEqual(scope, "docs")
        self.assertIn("allowlisted documentation", reason)

    def test_tooling_only(self):
        self.repo.write("scripts/prepare-release.py", "print(1)\n")
        self.repo.commit("tooling")
        scope, reason = self.explain()
        self.assertEqual(scope, "tooling")
        self.assertIn("release/security tooling", reason)

    def test_readme_takes_the_fast_route(self):
        self.repo.write("README.md", "changed\n")
        self.repo.commit("readme")
        scope, reason = self.explain()
        self.assertEqual(scope, "fast")
        self.assertIn("README.md", reason)

    def test_gate_defining_file_names_itself(self):
        self.repo.write("Justfile", "x\n")
        self.repo.commit("gate")
        scope, reason = self.explain()
        self.assertEqual(scope, "full")
        self.assertEqual(reason, "changed files that define the gate itself: Justfile")

    def test_mixed_diff_names_the_files_that_took_the_fast_route(self):
        self.repo.write("docs/guide.md", "v2\n")
        self.repo.write("src/main.rs", "fn main() { 1; }\n")
        self.repo.commit("mixed")
        scope, reason = self.explain()
        self.assertEqual(scope, "fast")
        self.assertIn("src/main.rs", reason)
        self.assertNotIn("docs/guide.md", reason)
        self.assertNotIn("README.md", reason)

    def test_long_list_of_offenders_is_truncated(self):
        for i in range(6):
            self.repo.write(f"src/mod{i}.rs", "x\n")
        self.repo.commit("many")
        _, reason = self.explain()
        self.assertIn("(+3 more)", reason)

    def test_forced_full(self):
        self.repo.commit("empty")
        scope, reason = self.explain(NETSPEED_FULL_GATE="1")
        self.assertEqual(scope, "full")
        self.assertIn("NETSPEED_FULL_GATE=1", reason)

    def test_missing_base_is_full(self):
        self.repo.git("update-ref", "-d", "refs/remotes/origin/develop")
        self.repo.git("update-ref", "-d", "refs/remotes/origin/main")
        self.repo.commit("empty")
        scope, reason = self.explain()
        self.assertEqual(scope, "full")
        self.assertIn("no push base", reason)


class BenchRelevantTest(unittest.TestCase):
    def setUp(self):
        self.repo = TempRepo()
        self.addCleanup(self.repo.close)

    def relevant(self, **env):
        """Return the script's exit status: 0 run, 1 skip, other = error."""
        return self.repo.run(BENCH_RELEVANT, "main", **env).returncode

    def test_identical_tree_is_skipped(self):
        self.repo.commit("empty")
        self.assertEqual(self.relevant(), 1)

    def test_docs_and_script_changes_are_skipped(self):
        self.repo.write("docs/guide.md", "v2\n")
        self.repo.write("scripts/other.sh", "echo hi\n")
        self.repo.commit("non-bench")
        self.assertEqual(self.relevant(), 1)

    def test_source_change_runs(self):
        self.repo.write("src/main.rs", "fn main() { 2; }\n")
        self.repo.commit("code")
        self.assertEqual(self.relevant(), 0)

    def test_manifest_and_lockfile_changes_run(self):
        for name in ("Cargo.toml", "Cargo.lock", "build.rs"):
            with self.subTest(name=name):
                repo = TempRepo()
                self.addCleanup(repo.close)
                repo.write(name, "x\n")
                repo.commit(name)
                self.assertEqual(repo.run(BENCH_RELEVANT, "main").returncode, 0)

    def test_benchmark_script_changes_are_skipped(self):
        self.repo.write("scripts/bench-compare.sh", "echo changed\n")
        self.repo.write("scripts/check-benchmarks.py", "print(1)\n")
        self.repo.commit("benchmark tooling only")
        self.assertEqual(self.relevant(), 1)

    def test_benches_change_runs(self):
        self.repo.write("benches/core_benchmarks.rs", "fn main() {}\n")
        self.repo.commit("bench")
        self.assertEqual(self.relevant(), 0)

    def test_uncommitted_source_change_runs(self):
        self.repo.write("src/main.rs", "fn main() { 3; }\n")
        self.assertEqual(self.relevant(), 0)

    def test_untracked_new_source_file_runs(self):
        self.repo.write("src/new_module.rs", "pub fn f() {}\n")
        self.assertEqual(self.relevant(), 0)

    def test_force_bench_overrides_skip(self):
        self.repo.commit("empty")
        self.assertEqual(self.relevant(NETSPEED_FORCE_BENCH="1"), 0)

    def test_unknown_reference_is_an_error_not_a_skip(self):
        result = self.repo.run(BENCH_RELEVANT, "no-such-ref")
        self.assertNotIn(result.returncode, (0, 1))


if __name__ == "__main__":
    unittest.main()
