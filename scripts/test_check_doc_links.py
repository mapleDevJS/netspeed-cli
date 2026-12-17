import tempfile
import unittest
from pathlib import Path

from check_doc_links import broken_links


class BrokenLinksTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        (self.root / "exists.md").write_text("x", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def check(self, body: str) -> list[str]:
        doc = self.root / "doc.md"
        doc.write_text(body, encoding="utf-8")
        return broken_links(doc)

    def test_existing_and_fragment_links_pass(self):
        self.assertEqual(self.check("[a](exists.md) [b](exists.md#top)"), [])

    def test_missing_file_is_reported(self):
        self.assertEqual(self.check("[a](missing.md#x)"), ["missing.md#x"])

    def test_external_and_anchor_links_are_skipped(self):
        self.assertEqual(
            self.check("[a](https://example.com/x) [b](#here) [c](mailto:a@b.c)"), []
        )

    def test_fenced_code_is_ignored(self):
        self.assertEqual(self.check("```\n[a](missing.md)\n```\n"), [])


if __name__ == "__main__":
    unittest.main()
