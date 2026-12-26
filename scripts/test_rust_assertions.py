"""Reject Rust assertions that no result can fail."""
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ALWAYS_TRUE = re.compile(
    r"\b([\w.]+)\.is_(ok|some)\(\)\s*\|\|\s*\1\.is_(err|none)\(\)"
    r"|\b([\w.]+)\.is_(err|none)\(\)\s*\|\|\s*\4\.is_(ok|some)\(\)"
)


class RustAssertionTests(unittest.TestCase):
    def test_pattern(self):
        for text in ("r.is_ok() || r.is_err()", "r.is_err()\n || r.is_ok()", "x.y.is_none() || x.y.is_some()"):
            self.assertRegex(text, ALWAYS_TRUE)
        for text in ("a.is_ok() || b.is_err()", "r.is_ok() && r.is_err()", "r.is_ok()"):
            self.assertNotRegex(text, ALWAYS_TRUE)

    def test_no_always_true_assertions(self):
        files = subprocess.run(
            ["git", "ls-files", "*.rs"], cwd=ROOT, check=True, capture_output=True, text=True
        ).stdout.split()
        self.assertTrue(files)
        found = []
        for name in files:
            text = (ROOT / name).read_text()
            for match in ALWAYS_TRUE.finditer(text):
                found.append(f"{name}:{text.count(chr(10), 0, match.start()) + 1}: {match.group(0)}")
        self.assertEqual(found, [], "assert the expected outcome instead")


if __name__ == "__main__":
    unittest.main()
