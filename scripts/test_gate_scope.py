"""Tests for scripts/push-scope.sh, scripts/bench-relevant.sh and scripts/bench-compare.sh.

Each test builds a throwaway git repository, so nothing touches this checkout.
"""

import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
PUSH_SCOPE = SCRIPTS / "push-scope.sh"
BENCH_RELEVANT = SCRIPTS / "bench-relevant.sh"
ZERO_SHA = "0" * 40
MANIFEST = """\
[package]
name = "demo"
version = "0.1.0"
include = ["/src/**/*.rs"]

[dependencies]
serde = "1"

[profile.release]
debug = 1
"""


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
        self.write("Cargo.toml", MANIFEST)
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

    def squash_release_to_main(self):
        """Advance develop, squash it onto origin/main, and check out that main.

        The squash commit is not in develop, so the merge-base of a branch cut
        from main with origin/develop is still the previous release.
        """
        self.write("src/main.rs", "fn main() { /* released */ }\n")
        self.write("Justfile", "released\n")
        self.commit("feature on develop")
        self.write("CHANGELOG.md", "# Changelog\n- released\n")
        self.commit("release prep on develop")
        self.git("update-ref", "refs/remotes/origin/develop", "HEAD")
        tree = self.git("rev-parse", "HEAD^{tree}")
        squash = self.git("commit-tree", tree, "-p", self.base, "-m", "release (squash)")
        self.git("update-ref", "refs/remotes/origin/main", squash)
        self.git("reset", "-q", "--hard", squash)
        return squash

    def sync_longer_main_into_develop(self):
        """Merge a main that is three commits ahead into a develop that is one ahead."""
        fork = self.git("rev-parse", "refs/remotes/origin/develop")
        self.git("reset", "-q", "--hard", fork)
        for name in ("src/main.rs", "Justfile", "CHANGELOG.md"):
            self.write(name, "changed on main\n")
            self.commit(f"{name} on main")
        main = self.git("rev-parse", "HEAD")
        self.git("update-ref", "refs/remotes/origin/main", main)
        self.git("reset", "-q", "--hard", fork)
        self.write("docs/guide.md", "changed on develop\n")
        self.commit("docs on develop")
        self.git("update-ref", "refs/remotes/origin/develop", "HEAD")
        self.git("merge", "-q", "--no-ff", "-m", "sync main", main)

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

    def test_scripts_no_local_gate_runs_are_tooling(self):
        # The local gates only lint and unit-test them (#186).
        for name in ("act-local.sh", "install-actionlint.sh"):
            self.repo.write(f"scripts/{name}", "x\n")
        self.repo.commit("runner scripts")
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
            "scripts/bench-compare.sh",
            "scripts/gate-record.sh",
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

    def test_main_with_more_commits_merged_into_develop_uses_develop(self):
        self.repo.sync_longer_main_into_develop()
        # What is new to develop includes the Justfile, although main is fewer commits away.
        self.assertEqual(self.scope(), "full")

    def test_tag_named_like_the_remote_branch_is_not_the_base(self):
        self.repo.write("Justfile", "x\n")
        self.repo.commit("gate")
        for name in ("origin/develop", "origin/main"):
            self.repo.git("tag", name)
        self.assertEqual(self.scope(), "full")

    def test_docs_change_on_a_branch_from_main_is_docs(self):
        self.repo.squash_release_to_main()
        self.repo.write("CHANGELOG.md", "# Changelog\n- fixed\n")
        self.repo.commit("docs")
        self.assertEqual(self.scope(), "docs")

    def test_source_change_on_a_branch_from_main_is_fast(self):
        self.repo.squash_release_to_main()
        self.repo.write("src/main.rs", "fn main() { /* hotfix */ }\n")
        self.repo.commit("hotfix")
        self.assertEqual(self.scope(), "fast")

    def test_gate_defining_file_on_a_branch_from_main_is_full(self):
        self.repo.squash_release_to_main()
        self.repo.write("scripts/push-scope.sh", "x\n")
        self.repo.commit("gate")
        result = self.repo.run(PUSH_SCOPE, "--explain", "")
        # Only the branch's own file: the Justfile changed in the release before it.
        self.assertEqual(
            result.stdout, "full\tchanged files that define the gate itself: scripts/push-scope.sh\n"
        )

    def test_branch_from_develop_ignores_the_squash_on_main(self):
        self.repo.squash_release_to_main()
        self.repo.git("reset", "-q", "--hard", "refs/remotes/origin/develop")
        self.repo.write("docs/guide.md", "guide v2\n")
        self.repo.commit("docs")
        # The release changed the Justfile, so the merge-base with main would give full.
        self.assertEqual(self.scope(), "docs")

    def test_merge_of_main_into_develop_is_empty(self):
        squash = self.repo.squash_release_to_main()
        self.repo.git("reset", "-q", "--hard", "refs/remotes/origin/develop")
        self.repo.git("merge", "-q", "--no-ff", "-m", "sync main", squash)
        self.assertEqual(self.scope(), "empty")

    def test_equally_close_bases_keep_develop(self):
        # The merge is two commits from either tip. Only the choice of develop hides the Justfile.
        self.repo.write("Justfile", "on develop\n")
        self.repo.commit("develop")
        develop = self.repo.git("rev-parse", "HEAD")
        self.repo.git("update-ref", "refs/remotes/origin/develop", develop)
        self.repo.git("reset", "-q", "--hard", self.repo.base)
        self.repo.write("docs/guide.md", "on main\n")
        self.repo.commit("main")
        self.repo.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.repo.git("merge", "-q", "-m", "merge both", develop)
        self.assertEqual(self.scope(), "docs")

    def test_one_missing_base_uses_the_other(self):
        for missing in ("develop", "main"):
            with self.subTest(missing=missing):
                repo = TempRepo()
                self.addCleanup(repo.close)
                repo.git("update-ref", "-d", f"refs/remotes/origin/{missing}")
                repo.write("docs/guide.md", "guide v2\n")
                repo.commit("docs")
                self.assertEqual(repo.run(PUSH_SCOPE, "").stdout, "docs\n")


# Scripts that the gate runs, but whose changes do not need the full gate. Give the reason for each.
NOT_GATE_DEFINING = {
    "scripts/check-generated-docs.sh": "a push that changes it gets `just qa`, which runs all of it",
}


def scripts_the_gate_runs(root=SCRIPTS.parent):
    """Follow script names and `just` recipes from ci-checks.sh, `just ci-local` and the pre-push hook.

    This reads the text, so a script that is only named in a message counts too, and a name put
    together at run time is not found.
    """
    recipes = {
        name: f"{dependencies}\n{body}"
        for name, dependencies, body in re.findall(
            r"^@?([\w-]+)(?!.*:=).*?:(.*)\n((?:[ \t]+.*\n|\n)*)", (root / "Justfile").read_text(), re.M
        )
    }
    found, seen = set(), set()
    todo = ["scripts/ci-checks.sh", "scripts/pre-push.sh", "ci-local"]
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        if name in recipes:
            text = recipes[name]
            todo += [word for word in re.findall(r"[\w-]+", text.split("\n", 1)[0]) if word in recipes]
        else:
            found.add(name)
            text = (root / name).read_text()
        lines = [line for line in text.splitlines() if not line.lstrip().startswith("#")]
        for line in lines:
            for script in re.findall(r"[\w.-]+\.sh\b", line):
                todo += [f"{folder}/{script}" for folder in ("scripts", "benchmarks")
                         if (root / folder / script).is_file()]
            # Messages recommend recipes that the gate does not run, such as `just install-hooks`.
            commands = re.sub(r"""\becho ("[^"]*"|'[^']*')""", "", line)
            todo += [recipe for recipe in re.findall(r"\bjust ([\w-]+)", commands) if recipe in recipes]
    return found


class GateScriptsTakeTheFullGateTest(unittest.TestCase):
    """`gate_re` in push-scope.sh is a hand-written list; a new gate script must not be missed (#378)."""

    def scripts_run_by(self, justfile, ci_checks="exit 0\n"):
        """Scan a stand-in checkout that also has scripts/new.sh, and leave out the entry points."""
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "scripts").mkdir()
            (root / "Justfile").write_text(justfile)
            for name, text in (("ci-checks.sh", ci_checks), ("pre-push.sh", "just ci-local\n"), ("new.sh", "exit 0\n")):
                (root / "scripts" / name).write_text(text)
            return scripts_the_gate_runs(root) - {"scripts/ci-checks.sh", "scripts/pre-push.sh"}

    def test_scripts_are_found_through_every_form_of_recipe(self):
        body = "\tbash scripts/new.sh\n"
        for justfile in (
            f"ci-local:\n{body}",
            f'ci-local mode="":\n{body}',
            f"ci-local:\n\tjust new\n\nnew:\n{body}",
            f'ci-local:\n\tjust new\n\nnew mode="":\n{body}',
            f"ci-local:\n\t@just new\n\n@new:\n{body}",
            f"ci-local: new\n\nnew:\n{body}",
            f'ci-local: (new "x")\n\nnew mode:\n{body}',
        ):
            with self.subTest(justfile=justfile):
                self.assertEqual(self.scripts_run_by(justfile), {"scripts/new.sh"})

    def test_a_recipe_that_a_message_recommends_is_not_run(self):
        new = "\n\nnew:\n\tbash scripts/new.sh\n"
        self.assertEqual(self.scripts_run_by(f'ci-local:\n\t@echo "Next: just new"{new}'), set())
        failure = "true || { echo 'Try: just new'; exit 1; }\n"
        self.assertEqual(self.scripts_run_by(f"ci-local:\n\ttrue{new}", failure), set())

    def test_scripts_are_found_through_every_entry_point(self):
        self.assertLessEqual({
            "scripts/with-test-home.sh",  # ci-checks.sh
            "scripts/bench-relevant.sh",  # ci-checks.sh -> bench-compare.sh
            "scripts/check-local-ci-tools.sh",  # just ci-local
            "scripts/push-scope.sh",  # pre-push hook
        }, scripts_the_gate_runs())

    def test_every_script_the_gate_runs_is_gate_defining_or_a_named_exception(self):
        not_full = set()
        for name in sorted(scripts_the_gate_runs()):
            repo = TempRepo()
            self.addCleanup(repo.close)
            repo.write(name, "x\n")
            repo.commit(name)
            if repo.run(PUSH_SCOPE, "").stdout.strip() != "full":
                not_full.add(name)
        self.assertEqual(
            not_full, set(NOT_GATE_DEFINING),
            "Add the script to gate_re in scripts/push-scope.sh and to the list in CONTRIBUTING.md, "
            "or to NOT_GATE_DEFINING with a reason. Remove exceptions that no longer apply.",
        )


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

    def test_lockfile_and_build_script_changes_run(self):
        for name in ("Cargo.lock", "build.rs"):
            with self.subTest(name=name):
                repo = TempRepo()
                self.addCleanup(repo.close)
                repo.write(name, "x\n")
                repo.commit(name)
                self.assertEqual(repo.run(BENCH_RELEVANT, "main").returncode, 0)

    def test_packaging_only_manifest_changes_are_skipped(self):
        include = 'include = ["/src/**/*.rs"]\n'
        for name, text in {
            "include edited": MANIFEST.replace(include, 'include = ["/src/**/*.rs", "/README.md"]\n'),
            "include removed": MANIFEST.replace(include, ""),
            "exclude added": MANIFEST.replace(include, include + 'exclude = ["/docs"]\n'),
            "comment and layout": "# A note\n\n" + MANIFEST,
        }.items():
            with self.subTest(name=name):
                self.repo.write("Cargo.toml", text)
                self.assertEqual(self.relevant(), 1)

    def test_other_manifest_changes_run(self):
        for name, text in {
            "dependency": MANIFEST.replace('serde = "1"', 'serde = "1.0.200"'),
            "new dependency": MANIFEST.replace('serde = "1"', 'serde = "1"\nurl = "2"'),
            "profile": MANIFEST + "lto = true\n",
            # Python treats 1 and True as equal; Cargo does not.
            "profile value type": MANIFEST.replace("debug = 1", "debug = true"),
            "version": MANIFEST.replace("0.1.0", "0.2.0"),
            "include outside [package]": MANIFEST + '[package.metadata.x]\ninclude = ["a"]\n',
            "packaging and dependency": MANIFEST.replace("/src/**/*.rs", "/src/*.rs").replace(
                'serde = "1"', 'serde = "2"'
            ),
        }.items():
            with self.subTest(name=name):
                self.repo.write("Cargo.toml", text)
                self.assertEqual(self.relevant(), 0)

    def test_manifest_that_cannot_be_compared_runs(self):
        with self.subTest("candidate does not parse"):
            self.repo.write("Cargo.toml", "not toml\n")
            self.assertEqual(self.relevant(), 0)
        with self.subTest("candidate is missing"):
            (self.repo.path / "Cargo.toml").unlink()
            self.assertEqual(self.relevant(), 0)
        for name, text in {"does not parse": "not toml\n", "is missing": None}.items():
            with self.subTest(f"reference {name}"):
                repo = TempRepo()
                self.addCleanup(repo.close)
                if text is None:
                    repo.git("rm", "-q", "Cargo.toml")
                else:
                    repo.write("Cargo.toml", text)
                repo.commit("broken reference")
                repo.git("branch", "-f", "main", "HEAD")
                repo.write("Cargo.toml", MANIFEST)
                repo.commit("candidate")
                self.assertEqual(repo.run(BENCH_RELEVANT, "main").returncode, 0)

    def test_failed_manifest_comparison_is_an_error_not_a_skip(self):
        # A python3 without tomllib exits 1 here, which must not read as "skip".
        self.repo.write("bin/python3", "#!/bin/sh\nexit 1\n")
        (self.repo.path / "bin/python3").chmod(0o755)
        path = f"{self.repo.path / 'bin'}{os.pathsep}{os.environ['PATH']}"
        self.assertNotIn(self.relevant(PATH=path), (0, 1))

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


class BenchCompareReferenceTest(unittest.TestCase):
    """Which commit bench-compare.sh compares with, and whether it then builds anything.

    The real scripts run from inside the repository; cargo and check-benchmarks.py are stand-ins.
    `main` is one source change behind `origin/develop`, as it is between releases.
    """

    def setUp(self):
        self.repo = TempRepo()
        self.addCleanup(self.repo.close)
        for name in ("bench-compare.sh", "bench-relevant.sh"):
            self.repo.write(f"scripts/{name}", (SCRIPTS / name).read_text(encoding="utf-8"))
        self.repo.write("scripts/check-benchmarks.py", "")
        self.repo.write(".gitignore", "/target\n/bin\n/cargo.log\n")
        self.repo.write("bin/cargo", '#!/bin/sh\necho "$@" >>cargo.log\n')
        (self.repo.path / "bin/cargo").chmod(0o755)
        self.repo.write("src/main.rs", "fn main() { /* develop */ }\n")
        self.repo.commit("develop is ahead of main")
        self.main = self.repo.base
        self.develop = self.repo.git("rev-parse", "HEAD")
        self.repo.git("update-ref", "refs/remotes/origin/develop", self.develop)

    def run_script(self, *args, **env):
        """Return (completed process, whether the benchmarks ran)."""
        log = self.repo.path / "cargo.log"
        log.unlink(missing_ok=True)
        env["PATH"] = f"{self.repo.path / 'bin'}{os.pathsep}{os.environ['PATH']}"
        result = self.repo.run(self.repo.path / "scripts/bench-compare.sh", *args, **env)
        return result, log.exists()

    def compare(self, *args, **env):
        """Return (output, whether the benchmarks ran) of a successful run."""
        result, ran = self.run_script(*args, **env)
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout, ran

    def docs_commit(self):
        self.repo.write("docs/guide.md", "v2\n")
        self.repo.commit("docs")

    def test_branch_without_relevant_changes_skips_and_names_the_merge_base(self):
        packaging = MANIFEST.replace('"/src/**/*.rs"', '"/src/**/*.rs", "/README.md"')
        self.docs_commit()
        self.repo.write("Cargo.toml", packaging)
        self.repo.commit("packaging")
        output, ran = self.compare()
        self.assertFalse(ran)
        self.assertIn("skipped", output)
        self.assertIn(self.develop, output)
        self.assertIn("merge-base with origin/develop", output)

    def test_branch_with_a_relevant_change_runs_against_the_merge_base(self):
        for name, text in {
            "src/main.rs": "fn main() { 1; }\n",
            "benches/core_benchmarks.rs": "fn main() {}\n",
            "Cargo.lock": "version = 4\n",
            "Cargo.toml": MANIFEST.replace('serde = "1"', 'serde = "2"'),
        }.items():
            with self.subTest(name=name):
                self.repo.git("reset", "-q", "--hard", self.develop)
                self.repo.write(name, text)
                self.repo.commit(name)
                output, ran = self.compare()
                self.assertTrue(ran)
                self.assertIn(self.develop, output)

    def test_changes_made_on_develop_after_the_branch_point_are_ignored(self):
        self.docs_commit()
        branch = self.repo.git("rev-parse", "HEAD")
        self.repo.git("reset", "-q", "--hard", self.develop)
        self.repo.write("src/main.rs", "fn main() { /* later */ }\n")
        self.repo.commit("develop moved on")
        self.repo.git("update-ref", "refs/remotes/origin/develop", "HEAD")
        self.repo.git("reset", "-q", "--hard", branch)
        output, ran = self.compare()
        self.assertFalse(ran)
        self.assertIn(self.develop, output)

    def test_branch_from_main_compares_with_its_own_base(self):
        squash = self.repo.squash_release_to_main()
        self.docs_commit()
        output, ran = self.compare()
        self.assertFalse(ran)
        self.assertIn(squash, output)
        self.assertIn("merge-base with origin/main", output)

    def test_main_with_more_commits_merged_into_develop_uses_develop(self):
        self.repo.sync_longer_main_into_develop()
        output, ran = self.compare()
        self.assertTrue(ran)
        self.assertIn(self.repo.git("rev-parse", "refs/remotes/origin/develop"), output)

    def test_main_itself_is_not_compared_with_itself(self):
        self.repo.squash_release_to_main()
        output, ran = self.compare()
        self.assertTrue(ran)
        self.assertIn(self.main, output)
        self.assertIn("merge-base with origin/develop", output)

    def test_missing_origin_main_keeps_the_merge_base_with_develop(self):
        self.docs_commit()
        self.repo.git("update-ref", "-d", "refs/remotes/origin/main")
        output, ran = self.compare()
        self.assertFalse(ran)
        self.assertIn(self.develop, output)

    def test_develop_itself_compares_with_main(self):
        output, ran = self.compare()
        self.assertTrue(ran)
        self.assertIn(self.main, output)
        self.assertIn("already in origin/develop", output)

    def test_missing_origin_develop_compares_with_main(self):
        self.docs_commit()
        self.repo.git("update-ref", "-d", "refs/remotes/origin/develop")
        output, ran = self.compare()
        self.assertTrue(ran)
        self.assertIn(self.main, output)
        self.assertIn("origin/develop is missing", output)

    def test_unrelated_origin_develop_compares_with_main(self):
        self.docs_commit()
        tree = self.repo.git("rev-parse", "HEAD^{tree}")
        unrelated = self.repo.git("commit-tree", tree, "-m", "unrelated root")
        self.repo.git("update-ref", "refs/remotes/origin/develop", unrelated)
        output, ran = self.compare()
        self.assertTrue(ran)
        self.assertIn(self.main, output)
        self.assertIn("no merge-base with origin/develop", output)

    def test_explicit_reference_overrides_the_merge_base(self):
        self.docs_commit()
        for name, args, env in (
            ("argument", ["main"], {}),
            ("NETSPEED_BENCH_REF", [], {"NETSPEED_BENCH_REF": "main"}),
            # `just bench-compare` without a reference passes an empty argument.
            ("NETSPEED_BENCH_REF", [""], {"NETSPEED_BENCH_REF": "main"}),
            ("argument", ["main"], {"NETSPEED_BENCH_REF": "origin/develop"}),
        ):
            with self.subTest(args=args, env=env):
                output, ran = self.compare(*args, **env)
                self.assertTrue(ran)
                self.assertIn(self.main, output)
                self.assertIn(name, output)

    def test_explicit_reference_overrides_the_main_fallback(self):
        output, ran = self.compare(NETSPEED_BENCH_REF="HEAD")
        self.assertFalse(ran)
        self.assertIn(self.develop, output)
        self.repo.git("update-ref", "-d", "refs/remotes/origin/develop")
        output, ran = self.compare("HEAD")
        self.assertFalse(ran)
        self.assertIn(self.develop, output)

    def test_unknown_explicit_reference_fails(self):
        result, ran = self.run_script(NETSPEED_BENCH_REF="no-such-ref")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(ran)
        self.assertNotIn("skipped", result.stdout)

    def test_forced_run_on_an_unchanged_branch_uses_the_merge_base(self):
        self.docs_commit()
        output, ran = self.compare(NETSPEED_FORCE_BENCH="1")
        self.assertTrue(ran)
        self.assertIn(self.develop, output)


if __name__ == "__main__":
    unittest.main()
