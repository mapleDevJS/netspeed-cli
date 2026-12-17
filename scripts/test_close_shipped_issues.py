import subprocess
import tempfile
import unittest
from pathlib import Path

import close_shipped_issues as cs


class ParseTests(unittest.TestCase):
    def test_closing_keywords_are_found_in_any_case_and_list_form(self):
        text = "Closes #12\n\nfixes: #7, #8\nResolved #9 and RESOLVES #10"
        self.assertEqual(cs.issues_in(text), [7, 8, 9, 10, 12])

    def test_refs_and_plain_mentions_do_not_close(self):
        self.assertEqual(cs.issues_in("Refs #3\nSee #4\nrelated to #5"), [])

    def test_other_repositories_are_ignored(self):
        self.assertEqual(cs.issues_in("Closes other/repo#9\nCloses #2"), [2])

    def test_duplicates_collapse(self):
        self.assertEqual(cs.issues_in("Closes #1\nFixes #1"), [1])


class GitRangeTests(unittest.TestCase):
    def test_only_commits_after_the_tag_are_read(self):
        with tempfile.TemporaryDirectory() as tmp:
            def git(*args):
                subprocess.run(["git", *args], cwd=tmp, check=True, capture_output=True)
            git("init", "-q")
            git("config", "user.email", "t@example.com")
            git("config", "user.name", "t")
            git("config", "commit.gpgsign", "false")
            Path(tmp, "a").write_text("1")
            git("add", "a")
            git("commit", "-qm", "old\n\nCloses #1")
            git("tag", "v1")
            Path(tmp, "a").write_text("2")
            git("commit", "-qam", "new\n\nCloses #2\nRefs #3")
            messages = cs.commit_messages("v1", "HEAD", cwd=tmp)
            self.assertEqual(cs.issues_in(messages), [2])


if __name__ == "__main__":
    unittest.main()
