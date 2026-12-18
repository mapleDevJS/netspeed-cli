# SPDX-License-Identifier: MIT
# Copyright (c) 2026 netspeed-cli contributors
"""Tests for scripts/transport_rtt_comparison.py.

All numbers are synthetic and only exercise the arithmetic and the guards. A fake
client stands in for netspeed-cli, so no test touches the network.
"""

import contextlib
import importlib.util
import io
import json
import stat
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("transport_rtt", ROOT / "scripts" / "transport_rtt_comparison.py")
assert SPEC is not None and SPEC.loader is not None
mod = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(mod)


def doc(transport, avg_mbps, ping=150.0, samples=None, reason="duration", methodology="2.0.0"):
    return {
        "status": "ok",
        "version": "0.0.0",
        "methodology_version": methodology,
        "transport": transport,
        "ping": ping,
        "server": {"id": "56712"},
        "download_avg_bps": avg_mbps * 1e6,
        "download_sustained_bps": avg_mbps * 2e6,
        "download_samples": samples if samples is not None else [avg_mbps * 1e6] * 9 + [0],
        "download_termination_reason": reason,
    }


def ok(run, protocol, document):
    return {"run": run, "position": 1, "protocol": protocol, "status": "ok", "metrics": mod.phase_metrics(document, "download")}


class Plan(unittest.TestCase):
    def test_order_alternates(self):
        self.assertEqual(mod.run_order(3), [("http", "raw"), ("raw", "http"), ("http", "raw")])

    def test_command_selects_direction_and_streams(self):
        down = mod.command("cli", "1", "raw", "5s", "download", True)
        self.assertIn("--no-upload", down)
        self.assertIn("--single", down)
        self.assertIn("--no-download", mod.command("cli", "1", "http", "5s", "upload", False))

    def test_run_requires_authorization_and_three_runs(self):
        for argv in (["--server", "1", "--run"], ["--server", "1", "--runs", "2"]):
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                mod.parse_args(argv)

    def test_plan_only_does_not_run_the_client(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = mod.main(["--server", "1", "--cli", "/nonexistent"])
        self.assertEqual(code, 0)
        self.assertIn("NOT RUN", out.getvalue())


class Summary(unittest.TestCase):
    def records(self, http, raw):
        return [ok(i, "http", doc("http", v)) for i, v in enumerate(http, 1)] + [
            ok(i, "raw", doc("raw_tcp", v)) for i, v in enumerate(raw, 1)
        ]

    def test_metrics_and_ratio(self):
        summary = mod.summarize(self.records([500, 520, 540], [160, 165, 170]), "download", 140, 300)
        self.assertAlmostEqual(summary["per_protocol"]["http"]["average_mbps"]["mean"], 520)
        self.assertAlmostEqual(summary["per_protocol"]["raw"]["zero_sample_share"]["mean"], 0.1)
        self.assertAlmostEqual(summary["comparison"]["raw_over_http_average"], 165 / 520)
        self.assertFalse(summary["comparison"]["ranges_overlap"])
        self.assertEqual(summary["caveats"], [])

    def test_overlapping_ranges(self):
        summary = mod.summarize(self.records([100, 120, 140], [130, 135, 150]), "download", 140, 300)
        self.assertTrue(summary["comparison"]["ranges_overlap"])

    def test_caveats(self):
        records = self.records([500, 520], [160, 165, 170])
        records[0]["metrics"]["transport"] = "raw_tcp"
        records.append({"run": 3, "position": 2, "protocol": "http", "status": "failed (exit 1)", "metrics": None})
        records.append(ok(4, "raw", doc("raw_tcp", 170, ping=20.0, reason="max_bytes", methodology="1.0.0")))
        text = " | ".join(mod.summarize(records, "download", 140, 300)["caveats"])
        for expected in ("fewer than the required 3", "failed and are excluded", "transport was raw_tcp",
                         "methodology_version differs", "not matched"):
            self.assertIn(expected, text)

    def test_rtt_outside_window(self):
        records = [ok(i, p, doc(t, 100, ping=20.0)) for i in (1, 2, 3) for p, t in (("http", "http"), ("raw", "raw_tcp"))]
        text = " | ".join(mod.summarize(records, "download", 140, 300)["caveats"])
        self.assertIn("median ping 20 ms is outside 140-300 ms", text)

    def test_no_comparison_without_usable_runs(self):
        summary = mod.summarize([], "download", 140, 300)
        self.assertIsNone(summary["comparison"])
        self.assertIn("NOT COMPUTED", mod.render({"direction": "download"}, [], summary))


class EndToEnd(unittest.TestCase):
    def test_fake_client_run_writes_summary(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            cli = tmp / "fake-cli"
            cli.write_text(
                "#!/bin/sh\n"
                'if [ "$1" = "--version" ]; then echo "netspeed-cli 0.0.0"; exit 0; fi\n'
                'case "$*" in\n'
                f"  *raw*) echo '{json.dumps(doc('raw_tcp', 160))}';;\n"
                f"  *) echo '{json.dumps(doc('http', 520))}';;\n"
                "esac\n"
            )
            cli.chmod(cli.stat().st_mode | stat.S_IXUSR)
            out = tmp / "evidence"
            with contextlib.redirect_stdout(io.StringIO()):
                code = mod.main(["--server", "56712", "--cli", str(cli), "--out", str(out), "--run",
                                 "--authorized-by", "test", "--rtt-note", "natural path"])
            self.assertEqual(code, 0)
            summary = json.loads((out / "summary.json").read_text())
            self.assertEqual(len(summary["records"]), 6)
            self.assertEqual(summary["summary"]["caveats"], [])
            self.assertIn("raw / HTTP average goodput: 0.31", (out / "summary.md").read_text())


if __name__ == "__main__":
    unittest.main()
