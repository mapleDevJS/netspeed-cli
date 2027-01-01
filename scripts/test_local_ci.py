"""Exercise the pre-push candidate boundary using disposable Git repositories."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest


HOOK = Path(__file__).with_name("pre-push.sh").resolve()


def workflow_job(name, job):
    """The body of one job in a workflow file."""
    workflow = (HOOK.parent.parent / ".github" / "workflows" / name).read_text()
    return re.search(rf"^  {job}:\n(.*?)(?=^ {{0,2}}\S|\Z)", workflow, re.MULTILINE | re.DOTALL).group(1)


class WorkflowTriggerPolicyTests(unittest.TestCase):
    def test_only_release_tags_and_the_light_test_workflow_start_automatically(self):
        workflows = HOOK.parent.parent / ".github" / "workflows"
        for path in workflows.glob("*.yml"):
            with self.subTest(workflow=path.name):
                block = path.read_text().split("\non:\n", 1)[1].split("\n\n", 1)[0]
                triggers = set(re.findall(r"^  ([a-z_]+):", block, re.MULTILINE))
                if path.name == "tests.yml":
                    expected = {"workflow_dispatch", "push", "pull_request"}
                elif path.name == "release.yml":
                    expected = {"workflow_dispatch", "push"}
                else:
                    expected = {"workflow_dispatch"}
                self.assertEqual(triggers, expected)
                if path.name == "release.yml":
                    self.assertIn("    tags:\n      - 'v*'", block)
                    self.assertNotIn("branches:", block)
                if path.name == "tests.yml":
                    self.assertEqual(block.count("branches: [develop, main]"), 2)
                    self.assertNotIn("pull_request_target", block)
                    self.assertNotIn("schedule", block)

    def test_pull_requests_run_every_ubuntu_check_the_local_gate_leaves_out(self):
        """`just ci-local` runs on the developer's own system only, so these must run hosted (#186)."""
        workflow = (HOOK.parent.parent / ".github" / "workflows" / "tests.yml").read_text()
        workflow = workflow.replace(workflow_job("tests.yml", "windows"), "")
        ran = re.findall(r"^\s+(?:run: )?bash scripts/ci-checks\.sh (\w+)$", workflow, re.MULTILINE)
        # `quality` includes lint, documentation, packaging, all script tests and cargo deny.
        self.assertEqual(sorted(ran), ["build", "msrv", "publish", "quality", "socket", "test", "workflows"])

    def test_pull_requests_run_the_tests_on_linux_arm64(self):
        """Linux arm64 is released, and no other automatic check runs the tests on it (#381)."""
        job = workflow_job("tests.yml", "test")
        self.assertIn("    name: Test (${{ matrix.os }})\n", job)
        self.assertIn("    runs-on: ${{ matrix.os }}\n", job)
        self.assertIn("      fail-fast: false\n", job)
        self.assertIn("        os: [ubuntu-latest, ubuntu-24.04-arm]\n", job)
        self.assertNotRegex(job, r"(?m)^\s+(?:- )?(?:if|needs|exclude|continue-on-error):")
        ran = re.findall(r"^\s+run: bash scripts/ci-checks\.sh (\w+)$", job, re.MULTILINE)
        self.assertEqual(ran, ["test", "socket", "build"])


    def test_pushes_to_develop_run_the_tests_on_windows_and_pull_requests_do_not(self):
        """A test that cannot pass on Windows is found on `develop`, not at the release (#367)."""
        job = workflow_job("tests.yml", "windows")
        self.assertIn("    runs-on: windows-latest\n", job)
        self.assertEqual(re.findall(r"^    if: (.+)$", job, re.MULTILINE), [
            "github.event_name == 'workflow_dispatch' || "
            "(github.event_name == 'push' && github.ref == 'refs/heads/develop')"])
        self.assertNotRegex(job, r"(?m)^\s+(?:- )?(?:needs|continue-on-error):")
        # Only the job itself is conditional: no step can be switched off.
        self.assertNotRegex(job, r"(?m)^(?:      - |        )if:")
        self.assertIn('      NETSPEED_NO_FAIL_FAST: "1"\n', job)
        ran = re.findall(r"^\s+run: bash scripts/ci-checks\.sh (\w+)$", job, re.MULTILINE)
        self.assertEqual(ran, ["test"])

    def test_a_newer_push_to_develop_does_not_cancel_an_older_commit(self):
        """Each commit on `develop` keeps its own result (#367)."""
        workflow = (HOOK.parent.parent / ".github" / "workflows" / "tests.yml").read_text()
        self.assertIn(
            "  group: ${{ github.workflow }}-${{ github.event_name == 'push' && "
            "github.ref == 'refs/heads/develop' && github.sha || github.ref }}\n", workflow)

    def test_one_platform_failing_in_ci_does_not_cancel_the_others(self):
        job = workflow_job("ci.yml", "test")
        self.assertIn("      fail-fast: false\n", job)
        self.assertIn("        os: [ubuntu-latest, macos-latest, windows-latest]\n", job)


class HookFixture(unittest.TestCase):
    """A throwaway repository, with a stub `just` that logs the gate the hook runs."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        self.repo = root / "repo"
        self.repo.mkdir()
        bin_dir = root / "bin"
        bin_dir.mkdir()
        self.log = root / "gate.log"
        git_variables = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], text=True).splitlines()
        fixture_env = {key: value for key, value in os.environ.items()
                       if key not in git_variables and not key.startswith("NETSPEED_")}
        self.env = dict(fixture_env, PATH=f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
                        GATE_LOG=str(self.log), GIT_AUTHOR_NAME="CI test",
                        GIT_AUTHOR_EMAIL="ci@example.invalid",
                        GIT_COMMITTER_NAME="CI test",
                        GIT_COMMITTER_EMAIL="ci@example.invalid")
        just = bin_dir / "just"
        just.write_text('#!/bin/sh\n'
                        'if [ "$1" = --version ]; then echo "just ${JUST_STUB_VERSION:-1}"; exit 0; fi\n'
                        'echo "$*" >> "$GATE_LOG"\n'
                        'if [ -n "${GIT_DIR:-}${GIT_WORK_TREE:-}${GIT_INDEX_FILE:-}${GIT_CONFIG_COUNT:-}" ]; then exit 42; fi\n'
                        'if [ "${CHANGE_CANDIDATE:-0}" = 1 ]; then echo changed >> fixture; fi\n'
                        'exit "${GATE_EXIT:-0}"\n')
        just.chmod(0o755)
        self.git("init", "-q")
        (self.repo / "fixture").write_text("first\n")
        self.git("add", "fixture")
        self.git("commit", "-qm", "fixture")
        self.sha = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo,
                                       env=self.env, text=True).strip()

    def hook(self, sha=None):
        update = f"refs/heads/main {sha or self.sha} refs/heads/main {'0' * 40}\n"
        return subprocess.run(["bash", str(HOOK)], cwd=self.repo, env=self.env,
                              input=update, text=True, capture_output=True)

    def commit_file(self, name, text="x\n"):
        target = self.repo / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)
        self.git("add", name)
        self.git("commit", "-qm", f"change {name}")
        return self.git("rev-parse", "HEAD")


class LocalCiHookTests(HookFixture):
    def test_clean_candidate_runs_complete_gate(self):
        result = self.hook()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def install_scope_script(self):
        """Commit scripts/push-scope.sh and treat that commit as origin/develop."""
        script = self.repo / "scripts" / "push-scope.sh"
        script.parent.mkdir()
        shutil.copyfile(HOOK.with_name("push-scope.sh"), script)
        self.git("add", "scripts")
        self.git("commit", "-qm", "add classifier")
        self.git("update-ref", "refs/remotes/origin/develop", self.git("rev-parse", "HEAD"))

    def test_empty_diff_skips_gate(self):
        self.install_scope_script()
        self.git("commit", "-q", "--allow-empty", "-m", "empty merge stand-in")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("nothing new to validate", result.stdout)
        self.assertFalse(self.log.exists())

    def test_docs_only_push_runs_light_gate(self):
        self.install_scope_script()
        (self.repo / "docs").mkdir()
        (self.repo / "docs" / "note.md").write_text("note\n")
        self.git("add", "docs")
        self.git("commit", "-qm", "docs")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "docs-check\n")

    def test_tooling_push_runs_tooling_check(self):
        self.install_scope_script()
        workflow = self.repo / ".github" / "workflows" / "security-scorecard.yml"
        workflow.parent.mkdir(parents=True)
        workflow.write_text("name: x\n")
        self.git("add", ".github")
        self.git("commit", "-qm", "scorecard workflow")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "tooling-check\n")

    def test_code_push_runs_fast_gate_when_classifier_present(self):
        self.install_scope_script()
        (self.repo / "fixture").write_text("changed\n")
        self.git("commit", "-qam", "code")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "qa\n")

    def test_gate_defining_push_runs_complete_gate(self):
        self.install_scope_script()
        self.commit_file("Justfile")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_force_full_gate_overrides_fast_route(self):
        self.install_scope_script()
        self.commit_file("src/lib.rs")
        self.env["NETSPEED_FULL_GATE"] = "1"
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_older_classifier_scope_never_downgrades_unknown_words(self):
        """An unrecognised scope word still runs the complete gate."""
        self.install_scope_script()
        (self.repo / "scripts" / "push-scope.sh").write_text("printf 'mystery\\treason\\n'\n")
        self.git("commit", "-qam", "odd classifier")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_failing_classifier_falls_back_to_complete_gate(self):
        self.install_scope_script()
        (self.repo / "scripts" / "push-scope.sh").write_text("exit 9\n")
        self.git("commit", "-qam", "broken classifier")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_force_full_gate_overrides_empty_diff(self):
        self.install_scope_script()
        self.git("commit", "-q", "--allow-empty", "-m", "empty")
        self.env["NETSPEED_FULL_GATE"] = "1"
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def route(self, result):
        """The single 'pre-push: scope=...' line the hook prints before any check."""
        lines = [line for line in result.stdout.splitlines() if line.startswith("pre-push: scope=")]
        self.assertEqual(len(lines), 1, result.stdout)
        return lines[0]

    def test_every_route_is_announced_with_a_reason_before_checks_run(self):
        self.install_scope_script()
        cases = {
            "empty": (None, "scope=empty (candidate tree equals the push base)", None),
            "docs": ("docs/note.md", "scope=docs (only allowlisted documentation changed)", "docs-check\n"),
            "tooling": ("scripts/test_x.py", "scope=tooling (only documentation and allowlisted", "tooling-check\n"),
            "readme": ("README.md", "scope=fast (changed files outside the docs and tooling allowlists: README.md)", "qa\n"),
            "mixed": ("src/lib.rs", "scope=fast (changed files outside the docs and tooling allowlists: src/lib.rs", "qa\n"),
            "gate": ("Justfile", "scope=full (changed files that define the gate itself: Justfile)", "ci-local\n"),
        }
        for label, (name, expected, ran) in cases.items():
            with self.subTest(route=label):
                self.log.unlink(missing_ok=True)
                if name is None:
                    self.git("commit", "-q", "--allow-empty", "-m", "empty")
                    sha = self.git("rev-parse", "HEAD")
                else:
                    sha = self.commit_file(name)
                # Push the previous commit's state as the remote tip so only this change counts.
                result = self.hook(sha) if name is None else self.hook_against(sha, f"{sha}~1")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(expected, self.route(result))
                self.assertEqual(self.log.read_text() if self.log.exists() else None, ran)

    def hook_against(self, sha, base):
        base_sha = self.git("rev-parse", base)
        update = f"refs/heads/main {sha} refs/heads/main {base_sha}\n"
        return subprocess.run(["bash", str(HOOK)], cwd=self.repo, env=self.env,
                              input=update, text=True, capture_output=True)

    def test_forced_full_gate_says_so(self):
        self.install_scope_script()
        self.git("commit", "-q", "--allow-empty", "-m", "empty")
        self.env["NETSPEED_FULL_GATE"] = "1"
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertIn("scope=full (NETSPEED_FULL_GATE=1 forces the full gate)", self.route(result))

    def test_missing_classifier_is_reported_and_runs_full(self):
        result = self.hook()
        self.assertIn("scope=full (scripts/push-scope.sh is missing", self.route(result))
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_failing_classifier_is_reported_and_runs_full(self):
        self.install_scope_script()
        (self.repo / "scripts" / "push-scope.sh").write_text("exit 9\n")
        self.git("commit", "-qam", "broken classifier")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertIn("scope=full (scripts/push-scope.sh failed", self.route(result))
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_classifier_without_explain_support_never_downgrades(self):
        """A classifier that prints a bare word (the pre-#194 contract) must not pick a light gate."""
        self.install_scope_script()
        (self.repo / "scripts" / "push-scope.sh").write_text("echo docs\n")
        self.git("commit", "-qam", "old-style classifier")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertIn("scope=full", self.route(result))
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_installed_hook_that_differs_from_tracked_copy_warns_but_still_gates(self):
        self.install_scope_script()
        stale = self.repo / "scripts" / "pre-push.sh"
        stale.write_text("# a different tracked version\n")
        self.git("add", "scripts")
        self.git("commit", "-qm", "tracked hook")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("installed hook differs from scripts/pre-push.sh", result.stderr)
        self.assertIn("just hooks-status", result.stderr)
        self.assertTrue(self.log.exists())

    def test_matching_tracked_hook_does_not_warn(self):
        self.install_scope_script()
        shutil.copyfile(HOOK, self.repo / "scripts" / "pre-push.sh")
        self.git("add", "scripts")
        self.git("commit", "-qm", "tracked hook")
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertNotIn("WARNING", result.stderr)

    def test_dirty_candidate_never_runs_gate(self):
        (self.repo / "fixture").write_text("dirty\n")
        self.assertNotEqual(self.hook().returncode, 0)
        self.assertFalse(self.log.exists())

    def test_other_commit_is_rejected(self):
        (self.repo / "fixture").write_text("second\n")
        self.git("commit", "-qam", "second")
        self.assertNotEqual(self.hook(self.sha).returncode, 0)
        self.assertFalse(self.log.exists())

    def test_deletion_needs_no_gate(self):
        self.assertEqual(self.hook("0" * 40).returncode, 0)
        self.assertFalse(self.log.exists())

    def test_failed_gate_blocks_push(self):
        self.env["GATE_EXIT"] = "7"
        self.assertEqual(self.hook().returncode, 7)

    def test_candidate_changed_during_gate_is_rejected(self):
        self.env["CHANGE_CANDIDATE"] = "1"
        self.assertNotEqual(self.hook().returncode, 0)

    def test_hook_clears_repository_environment(self):
        self.env.update(GIT_DIR=str(self.repo / ".git"),
                        GIT_WORK_TREE=str(self.repo),
                        GIT_INDEX_FILE=str(self.repo / ".git" / "index"),
                        GIT_CONFIG_COUNT="0")
        result = self.hook()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def test_actual_push_keeps_fixture_git_context_out_of_gate(self):
        remote = Path(self.temp.name) / "remote.git"
        self.git("init", "--bare", "-q", str(remote))
        hook_path = self.repo / ".git" / "hooks" / "pre-push"
        shutil.copyfile(HOOK, hook_path)
        hook_path.chmod(0o755)
        self.git("push", "--quiet", str(remote), "HEAD:refs/heads/main")
        self.assertEqual(self.log.read_text(), "ci-local\n")
        self.assertEqual(self.git("rev-parse", "HEAD"), self.sha)
        self.assertEqual(self.git("status", "--porcelain"), "")

    def run_act_wrapper(self, checkout):
        script = checkout / "scripts" / "act-local.sh"
        script.parent.mkdir()
        shutil.copyfile(HOOK.with_name("act-local.sh"), script)
        args_file = Path(self.temp.name) / "act-args"
        act = Path(self.env["PATH"].split(os.pathsep)[0]) / "act"
        act.write_text('#!/bin/sh\nprintf "%s\\n" "$DOCKER_HOST" "$@" > "$ACT_ARGS"\n')
        act.chmod(0o755)
        env = dict(self.env, DOCKER_HOST="unix:///selected-context.sock",
                   ACT_ARGS=str(args_file))
        subprocess.run(["bash", str(script), "workflow_dispatch"],
                       env=env, check=True, capture_output=True)
        return args_file.read_text().splitlines()

    def test_normal_clone_uses_selected_host_without_extra_metadata_mount(self):
        args = self.run_act_wrapper(self.repo)
        self.assertEqual(args[0], "unix:///selected-context.sock")
        self.assertNotIn("--container-options", args)

    def test_linked_worktree_mounts_common_metadata_read_only(self):
        checkout = Path(self.temp.name) / "linked"
        self.git("worktree", "add", "--quiet", "--detach", str(checkout), "HEAD")
        args = self.run_act_wrapper(checkout)
        common_dir = (self.repo / ".git").resolve()
        mount = args[args.index("--container-options") + 1]
        self.assertEqual(mount, f'--volume "{common_dir}:{common_dir}:ro"')


class RecordedPassTests(HookFixture):
    """A push skips the gate when `just ci-local` already passed on the same commit (#425)."""

    def setUp(self):
        super().setUp()
        bin_dir = Path(self.env["PATH"].split(os.pathsep)[0])
        # Each stub prints the "version" a test can change through its variable.
        for tool in ("rustc", "cargo", "rustup", "actionlint", "shellcheck"):
            stub = bin_dir / tool
            stub.write_text(f'#!/bin/sh\necho "{tool} $* ${{{tool.upper()}_STUB_VERSION:-1}}"\n')
            stub.chmod(0o755)
        scripts = self.repo / "scripts"
        scripts.mkdir()
        for name in ("gate-record.sh", "bench-compare.sh"):
            shutil.copyfile(HOOK.with_name(name), scripts / name)
        self.git("add", "scripts")
        self.git("commit", "-qm", "gate scripts")
        self.git("checkout", "-qB", "work")
        self.git("update-ref", "refs/heads/main", "HEAD")
        self.sha = self.git("rev-parse", "HEAD")

    def ci_local(self, command="true"):
        """What `just ci-local` runs around its gate."""
        return subprocess.run(["bash", "scripts/gate-record.sh", "run", "sh", "-c", command],
                              cwd=self.repo, env=self.env, text=True, capture_output=True)

    def push(self):
        self.log.unlink(missing_ok=True)
        result = self.hook(self.git("rev-parse", "HEAD"))
        self.assertEqual(result.returncode, 0, result.stderr)
        return result

    def assert_gate_runs(self):
        self.push()
        self.assertEqual(self.log.read_text(), "ci-local\n")

    def assert_gate_skipped(self):
        result = self.push()
        self.assertFalse(self.log.exists(), result.stdout)
        return result

    def record(self):
        return self.repo / ".git" / "netspeed-ci-local-pass"

    def test_push_after_a_pass_on_the_same_commit_skips_the_gate_and_names_the_run(self):
        result = self.ci_local()
        self.assertEqual(result.returncode, 0, result.stderr)
        output = self.assert_gate_skipped().stdout
        self.assertRegex(output, rf"just ci-local passed on {self.sha} at \d{{4}}-\d\d-\d\dT[\d:]+Z")

    def test_new_or_amended_commit_runs_the_gate(self):
        self.ci_local()
        self.commit_file("src/lib.rs")
        self.assert_gate_runs()
        self.ci_local()
        self.git("commit", "-q", "--amend", "-m", "reworded")
        self.assert_gate_runs()

    def test_failed_run_records_nothing_and_drops_an_earlier_pass(self):
        self.ci_local()
        self.assertEqual(self.ci_local("exit 7").returncode, 7)
        self.assert_gate_runs()

    def test_interrupted_run_drops_an_earlier_pass(self):
        self.ci_local()
        self.assertNotEqual(self.ci_local("kill -9 $PPID").returncode, 0)
        self.assert_gate_runs()

    def test_run_with_uncommitted_changes_records_nothing(self):
        for name in ("fixture", "untracked"):
            with self.subTest(change=name):
                (self.repo / name).write_text("dirty\n")
                self.assertEqual(self.ci_local().returncode, 0)
                self.git("checkout", "-q", "--", "fixture")
                (self.repo / "untracked").unlink(missing_ok=True)
                self.assert_gate_runs()

    def test_run_that_leaves_changes_or_moves_head_records_nothing(self):
        for command in ("echo more >> fixture", "git commit -q --allow-empty -m moved"):
            with self.subTest(command=command):
                self.ci_local(command)
                self.git("checkout", "-q", "--", "fixture")
                self.assert_gate_runs()

    def test_changed_tool_runs_the_gate(self):
        for tool in ("RUSTC", "CARGO", "RUSTUP", "ACTIONLINT", "SHELLCHECK", "JUST"):
            with self.subTest(tool=tool):
                self.ci_local()
                self.env[f"{tool}_STUB_VERSION"] = "2"
                self.assert_gate_runs()
                del self.env[f"{tool}_STUB_VERSION"]

    def test_changed_compiler_flags_run_the_gate(self):
        self.ci_local()
        self.env["RUSTFLAGS"] = "-C target-cpu=native"
        self.assert_gate_runs()

    def test_changed_compiler_override_runs_the_gate(self):
        for name in ("RUSTC", "RUSTC_WRAPPER", "CARGO_BUILD_RUSTC", "CARGO_BUILD_RUSTFLAGS",
                     "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS", "CARGO_PROFILE_RELEASE_LTO"):
            with self.subTest(variable=name):
                self.ci_local()
                self.env[name] = "other"
                self.assert_gate_runs()
                del self.env[name]

    def test_forced_benchmark_ignores_the_record(self):
        self.ci_local()
        self.env["NETSPEED_FORCE_BENCH"] = "1"
        self.assert_gate_runs()

    def test_forgetting_drops_the_pass(self):
        self.ci_local()
        subprocess.run(["bash", "scripts/gate-record.sh", "forget"],
                       cwd=self.repo, env=self.env, check=True)
        self.assert_gate_runs()

    def test_every_tool_the_gate_needs_is_part_of_the_record(self):
        """A tool added to the tool check, or a new minimum Rust version, must reach the record."""
        record = HOOK.with_name("gate-record.sh").read_text()
        check = HOOK.with_name("check-local-ci-tools.sh").read_text()
        tools = re.search(r"^for tool in (.+); do$", check, re.MULTILINE).group(1).split()
        for tool in tools:
            with self.subTest(tool=tool):
                self.assertRegex(record, rf"(?m)^    {tool} (-vV|-V|--version|run )")
        msrv = re.search(r"rustup run (\d+\.\d+) ", HOOK.with_name("ci-checks.sh").read_text()).group(1)
        self.assertIn(f"rustup run {msrv} rustc -vV", record)

    def test_changed_benchmark_reference_runs_the_gate(self):
        self.ci_local()
        self.env["NETSPEED_BENCH_REF"] = "HEAD~1"
        self.assert_gate_runs()

    def test_moved_default_benchmark_reference_runs_the_gate(self):
        self.ci_local()
        self.git("update-ref", "refs/heads/main", "HEAD~1")
        self.assert_gate_runs()

    def test_missing_or_unreadable_record_runs_the_gate(self):
        self.assert_gate_runs()
        for damage in ("truncated", "garbage", "directory"):
            with self.subTest(record=damage):
                self.ci_local()
                record = self.record()
                if damage == "truncated":
                    record.write_text(record.read_text().split("\n")[0] + "\n")
                elif damage == "garbage":
                    record.write_bytes(b"\xff\x00")
                else:
                    record.unlink()
                    record.mkdir()
                self.assert_gate_runs()
                if record.is_dir():
                    record.rmdir()

    def test_force_full_gate_ignores_the_record(self):
        self.ci_local()
        self.env["NETSPEED_FULL_GATE"] = "1"
        self.assert_gate_runs()

    def test_linked_worktree_keeps_its_own_record(self):
        self.ci_local()
        linked = Path(self.temp.name) / "linked"
        self.git("worktree", "add", "--quiet", "--detach", str(linked), "HEAD")
        self.repo = linked
        self.assert_gate_runs()

    def test_docs_push_still_checks_the_links_ci_local_leaves_out(self):
        shutil.copyfile(HOOK.with_name("push-scope.sh"), self.repo / "scripts" / "push-scope.sh")
        self.git("add", "scripts")
        self.git("commit", "-qm", "classifier")
        self.git("update-ref", "refs/remotes/origin/develop", "HEAD")
        self.commit_file("docs/note.md")
        self.ci_local()
        self.push()
        self.assertEqual(self.log.read_text(), "doc-links\n")

    def test_ci_local_recipe_records_its_pass(self):
        justfile = (HOOK.parent.parent / "Justfile").read_text()
        recipe = re.search(r"^ci-local:\n((?:\t.*\n)+)", justfile, re.MULTILINE).group(1)
        self.assertEqual(recipe.split("\n")[:-1], [
            # First, so that a failed tool check leaves no earlier pass behind.
            "\tbash scripts/gate-record.sh forget",
            "\tbash scripts/check-local-ci-tools.sh",
            "\tbash scripts/gate-record.sh run just qa-full",
        ])


if __name__ == "__main__":
    unittest.main()
