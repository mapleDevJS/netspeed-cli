# SPDX-License-Identifier: MIT
# Copyright (c) 2026 netspeed-cli contributors
"""Tests for benchmarks/redact_run.py. Synthetic documentation addresses only."""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("redact_run", ROOT / "benchmarks" / "redact_run.py")
assert SPEC is not None and SPEC.loader is not None
redact_run = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(redact_run)


class RedactTests(unittest.TestCase):
    def test_addresses_are_replaced_consistently_and_numbers_survive(self):
        r = redact_run.Redactor([])
        text = '{"url":"http://192.0.2.10:8787","peer":"192.0.2.10","other":"198.51.100.7","v":"0.17.0","x":0.13982825}'
        out = r.redact(text)
        self.assertEqual(out.count("HOST-1"), 2)
        self.assertIn("HOST-2", out)
        self.assertIn('"v":"0.17.0"', out)
        self.assertIn("0.13982825", out)
        self.assertEqual(r.leftovers(out), [])

    def test_ipv6_replaced_but_timestamps_kept(self):
        r = redact_run.Redactor([])
        out = r.redact("2001:db8::1 at 2026-12-18T01:02:03Z and 01:02:03")
        self.assertNotIn("2001:db8", out)
        self.assertIn("2026-12-18T01:02:03Z", out)
        self.assertIn(" 01:02:03", out)

    def test_extras_are_replaced(self):
        r = redact_run.Redactor(["my-laptop"])
        self.assertEqual(r.redact("host my-laptop"), "host REDACTED-1")

    def test_directory_copy_and_refusal_to_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            src, dst = Path(tmp, "src"), Path(tmp, "dst")
            src.mkdir()
            (src / "meta.json").write_text(json.dumps({"target_host": "192.0.2.10"}))
            self.assertEqual(redact_run.main([str(src), str(dst)]), 0)
            self.assertNotIn("192.0.2.10", (dst / "meta.json").read_text())
            self.assertEqual(redact_run.main([str(src), str(dst)]), 2)


if __name__ == "__main__":
    unittest.main()
