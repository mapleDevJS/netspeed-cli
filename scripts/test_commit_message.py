"""Tests for scripts/check-commit-message.sh, alone and as a real commit-msg hook."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

GUARD = Path(__file__).with_name("check-commit-message.sh").resolve()

REJECTED = (
    "Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>",
    "Co-authored-by: Claude <noreply@anthropic.com>",
    "co-authored-by: Claude Code <someone@example.com>",
    "Co-authored-by: Claude Sonnet 5.6 (1M context) <someone@example.com>",
    "Co-authored-by: Codex <noreply@openai.com>",
    "Co-authored-by: OpenAI Codex <someone@example.com>",
    "Co-authored-by: Copilot <198982749+Copilot@users.noreply.github.com>",
    "Co-authored-by: GitHub Copilot <copilot@github.com>",
    "Co-authored-by: Cursor <cursoragent@cursor.com>",
    "Co-authored-by: Cursor Agent <noreply@cursor.sh>",
    "Co-authored-by: Cursor",
    "Co-authored-by: aider (openai/gpt-5) <aider@aider.chat>",
    "Co-authored-by: gemini-code-assist[bot] <1+gemini-code-assist[bot]@users.noreply.github.com>",
    "  CO-AUTHORED-BY:Codex<someone@example.com>",
)
ACCEPTED = (
    "Co-authored-by: Claude Martin <claude.martin@example.com>",
    "Co-authored-by: Ada Example <ada@example.com>",
    "Co-authored-by: Haider Ali <haider@example.com>",
    "Co-authored-by: Claude Aiken <c.aiken@example.com>",
    "Co-authored-by: Claude Ai <ai@example.com>",
    "Co-authored-by: Jean Dupont <jean.claude75@example.com>",
    "Co-authored-by: Jean Dupont <codex@example.com>",
    "Co-authored-by: Gemini Smith <gemini@example.com>",
    "Co-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
    "Assisted-by: Claude Code",
    "Mention that a Co-authored-by: Codex trailer is rejected.",
)


class CommitMessageGuardTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def check(self, trailer):
        message = self.root / "message"
        message.write_text(f"fix: change\n\nBody.\n\n{trailer}\n", encoding="utf-8")
        return subprocess.run(["bash", str(GUARD), str(message)], capture_output=True, text=True)

    def test_ai_co_author_trailers_are_rejected(self):
        for trailer in REJECTED:
            with self.subTest(trailer=trailer):
                result = self.check(trailer)
                self.assertEqual(result.returncode, 1)
                self.assertIn(trailer, result.stderr)

    def test_people_and_assisted_by_are_accepted(self):
        for trailer in ACCEPTED:
            with self.subTest(trailer=trailer):
                result = self.check(trailer)
                self.assertEqual(result.returncode, 0, result.stderr)

    def repo_with_hook(self):
        """Create an isolated repo with the guard installed; return its path and a git runner."""
        git_variables = subprocess.check_output(
            ["git", "rev-parse", "--local-env-vars"], text=True).splitlines()
        env = {k: v for k, v in os.environ.items() if k not in git_variables}
        env.update(HOME=str(self.root), GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                   GIT_AUTHOR_NAME="Dev", GIT_AUTHOR_EMAIL="dev@example.com",
                   GIT_COMMITTER_NAME="Dev", GIT_COMMITTER_EMAIL="dev@example.com",
                   GIT_EDITOR="true")
        repo = Path(tempfile.mkdtemp(dir=self.root))

        def git(*args):
            return subprocess.run(["git", *args], cwd=repo, env=env, capture_output=True, text=True)

        git("init", "-q", "-b", "main")
        hook = repo / ".git" / "hooks" / "commit-msg"
        hook.parent.mkdir(exist_ok=True)
        shutil.copy(GUARD, hook)
        hook.chmod(0o755)
        return repo, git

    def test_as_an_installed_hook_it_blocks_only_the_ai_trailer(self):
        _, git = self.repo_with_hook()
        blocked = git("commit", "--allow-empty", "-m", "fix: a", "-m", REJECTED[0])
        self.assertNotEqual(blocked.returncode, 0)
        self.assertNotEqual(git("rev-parse", "--verify", "HEAD").returncode, 0)
        allowed = git("commit", "--allow-empty", "-m", "fix: a", "-m", ACCEPTED[0])
        self.assertEqual(allowed.returncode, 0, allowed.stderr)

    def test_verbose_commit_checks_the_message_but_not_the_diff(self):
        for comment_char in ("#", ";"):
            with self.subTest(comment_char=comment_char):
                repo, git = self.repo_with_hook()
                git("config", "core.commentChar", comment_char)
                doc = repo / "doc.md"
                doc.write_text(f"{REJECTED[4]}\n", encoding="utf-8")
                git("add", "doc.md")
                first = git("commit", "-m", "docs: add example")
                self.assertEqual(first.returncode, 0, first.stderr)
                # The trailer is now a context line, which the diff indents by one space.
                # The Latin-1 byte checks that a diff in another encoding does not break the hook.
                with doc.open("ab") as file:
                    file.write(b"caf\xe9\n")
                git("add", "doc.md")
                blocked = git("commit", "-v", "-e", "-m", "fix: a", "-m", REJECTED[0])
                self.assertNotEqual(blocked.returncode, 0)
                self.assertIn(REJECTED[0], blocked.stderr)
                self.assertNotIn(REJECTED[4], blocked.stderr)
                allowed = git("commit", "-v", "-e", "-m", "fix: a")
                self.assertEqual(allowed.returncode, 0, allowed.stderr)


if __name__ == "__main__":
    unittest.main()
