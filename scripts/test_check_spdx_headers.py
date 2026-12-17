import subprocess
import tempfile
import unittest
from pathlib import Path

import check_spdx_headers as spdx


def git(root, *args):
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


class SpdxHeaderTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        git(self.root, "init", "-q")

    def tearDown(self):
        self.temp.cleanup()

    def add(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        git(self.root, "add", name)
        return path

    def test_flags_only_files_without_the_header(self):
        good = self.add("src/good.rs", spdx.HEADER + "fn main() {}\n")
        bad = self.add("src/bad.rs", "fn main() {}\n")
        self.add("notes.txt", "not rust\n")
        files = spdx.tracked_rust_files(self.root)
        self.assertEqual(sorted(p.name for p in files), ["bad.rs", "good.rs"])
        self.assertEqual(spdx.missing_header(files), [bad])
        self.assertNotIn(good, spdx.missing_header(files))

    def test_header_must_be_first(self):
        path = self.add("src/late.rs", "//! docs\n" + spdx.HEADER)
        self.assertEqual(spdx.missing_header([path]), [path])


class RepositoryHeaderTests(unittest.TestCase):
    def test_every_tracked_rust_file_has_the_header(self):
        root = Path(spdx.__file__).resolve().parent.parent
        missing = spdx.missing_header(spdx.tracked_rust_files(root))
        self.assertEqual(missing, [], "run: python3 scripts/check_spdx_headers.py --fix")


if __name__ == "__main__":
    unittest.main()
