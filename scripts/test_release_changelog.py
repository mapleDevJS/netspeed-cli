"""Exercise the release changelog guard without creating a tag or publishing."""
import importlib.util
from pathlib import Path
import unittest

SPEC = importlib.util.spec_from_file_location(
    "validate_release", Path(__file__).with_name("validate-release.py")
)
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)


class ReleaseChangelogTest(unittest.TestCase):
    def test_exact_latest_release_passes(self):
        release.validate_changelog("## [Unreleased]\n## [1.2.3] - 2026-12-17\n## [1.2.2]", "1.2.3")

    def test_missing_old_or_duplicate_release_fails(self):
        for changelog in ("## [Unreleased]", "## [1.2.4]\n## [1.2.3]", "## [1.2.3]\n## [1.2.3]"):
            with self.subTest(changelog=changelog), self.assertRaisesRegex(ValueError, "latest release"):
                release.validate_changelog(changelog, "1.2.3")
