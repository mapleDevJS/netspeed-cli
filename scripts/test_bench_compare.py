"""Tests for benchmarks/compare.py.

The fixtures below are synthetic, hand-written numbers used only to exercise the
arithmetic. They are never published as benchmark results.
"""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("bench_compare", ROOT / "benchmarks" / "compare.py")
assert SPEC is not None and SPEC.loader is not None, "benchmarks/compare.py must be importable"
compare = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(compare)


def write_json(path: Path, document: dict) -> None:
    path.write_text(json.dumps(document))


def iperf_doc(bps: float) -> dict:
    return {"end": {"sum_received": {"bits_per_second": bps}, "sum_sent": {"bits_per_second": bps * 1.01}}}


def netspeed_doc(download: float, upload: float, **overrides) -> dict:
    document = {
        "status": "ok",
        "transport": "raw_tcp",
        "download_sustained_bps": download,
        "download_median_bps": download * 0.98,
        "download_avg_bps": download * 0.97,
        "download_peak": download * 1.1,
        "download_sample_count": 600,
        "download_confidence": "high",
        "download_termination_reason": "duration",
        "upload_sustained_bps": upload,
        "upload_median_bps": upload * 0.98,
        "upload_avg_bps": upload * 0.97,
        "upload_peak": upload * 1.1,
        "upload_sample_count": 600,
        "upload_confidence": "high",
        "upload_termination_reason": "duration",
    }
    document.update(overrides)
    return document


class IperfParsing(unittest.TestCase):
    def test_uses_receiver_side_goodput(self):
        self.assertEqual(compare.iperf3_bps(iperf_doc(900e6)), 900e6)

    def test_missing_or_malformed_returns_none(self):
        self.assertIsNone(compare.iperf3_bps({}))
        self.assertIsNone(compare.iperf3_bps({"end": {}}))
        self.assertIsNone(compare.iperf3_bps({"end": {"sum_received": {}}}))


class Stats(unittest.TestCase):
    def test_median_and_spread(self):
        result = compare.stats([90.0, 100.0, 110.0])
        self.assertEqual(result["median_bps"], 100.0)
        self.assertAlmostEqual(result["spread_pct"], 20.0)
        self.assertEqual(result["runs"], 3)

    def test_empty_is_none_not_zero(self):
        self.assertIsNone(compare.stats([]))


class Summaries(unittest.TestCase):
    def make_run(self, iperf_down, iperf_up, netspeed_runs):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        run = Path(directory.name)
        for i, value in enumerate(iperf_down, 1):
            write_json(run / f"iperf3-download-{i}.json", iperf_doc(value))
        for i, value in enumerate(iperf_up, 1):
            write_json(run / f"iperf3-upload-{i}.json", iperf_doc(value))
        for i, doc in enumerate(netspeed_runs, 1):
            write_json(run / f"netspeed-{i}.json", doc)
        write_json(run / "meta.json", {"link": "synthetic test link"})
        return run

    def test_matching_results_are_within_tolerance(self):
        run = self.make_run([900e6] * 3, [880e6] * 3, [netspeed_doc(895e6, 878e6)] * 3)
        summary = compare.summarize(run)
        down = summary["directions"]["download"]
        self.assertAlmostEqual(down["netspeed_sustained_vs_iperf3"], 895 / 900)
        self.assertTrue(any("within tolerance" in f for f in summary["findings"]))
        self.assertFalse(any("UNDERPERFORMS" in f for f in summary["findings"]))

    def test_underperformance_is_stated_plainly(self):
        run = self.make_run([9_000e6] * 3, [9_000e6] * 3, [netspeed_doc(4_000e6, 8_900e6)] * 3)
        findings = compare.summarize(run)["findings"]
        self.assertTrue(any("download" in f and "UNDERPERFORMS" in f for f in findings), findings)
        self.assertFalse(any("upload" in f and "UNDERPERFORMS" in f for f in findings))

    def test_byte_cap_and_low_confidence_are_flagged(self):
        capped = netspeed_doc(
            400e6,
            400e6,
            download_confidence="low",
            download_termination_reason="max_bytes",
            download_sample_count=1,
        )
        run = self.make_run([5_000e6] * 3, [5_000e6] * 3, [capped] * 3)
        findings = " ".join(compare.summarize(run)["findings"])
        self.assertIn("max_bytes", findings)
        self.assertIn("low confidence", findings)

    def test_result_above_iperf3_is_flagged_not_celebrated(self):
        run = self.make_run([500e6] * 3, [500e6] * 3, [netspeed_doc(600e6, 500e6)] * 3)
        findings = " ".join(compare.summarize(run)["findings"])
        self.assertIn("suspicious", findings)

    def test_missing_data_is_reported_never_invented(self):
        run = self.make_run([], [], [])
        summary = compare.summarize(run)
        self.assertIsNone(summary["directions"]["download"]["iperf3"])
        self.assertIsNone(summary["directions"]["download"]["netspeed_sustained_vs_iperf3"])
        self.assertTrue(any("no comparable data" in f for f in summary["findings"]))

    def test_failed_netspeed_run_is_counted_and_excluded(self):
        run = self.make_run([900e6], [900e6], [netspeed_doc(900e6, 900e6), {"status": "error"}])
        summary = compare.summarize(run)
        self.assertEqual(summary["directions"]["download"]["netspeed"]["sustained_bps"]["runs"], 1)
        self.assertTrue(any("failed or were unreadable" in f for f in summary["findings"]))

    def test_unreadable_json_does_not_crash(self):
        run = self.make_run([900e6], [900e6], [netspeed_doc(900e6, 900e6)])
        (run / "netspeed-9.json").write_text("not json")
        (run / "iperf3-download-9.json").write_text("{")
        summary = compare.summarize(run)
        self.assertEqual(summary["directions"]["download"]["iperf3"]["runs"], 1)

    def test_markdown_and_main_write_both_files(self):
        run = self.make_run([900e6] * 3, [900e6] * 3, [netspeed_doc(890e6, 890e6)] * 3)
        self.assertEqual(compare.main(["compare.py", str(run)]), 0)
        summary = json.loads((run / "summary.json").read_text())
        self.assertEqual(summary["schema"], compare.SCHEMA)
        markdown = (run / "summary.md").read_text()
        self.assertIn("| download | iperf3 | 3 |", markdown)
        self.assertIn("synthetic test link", markdown)

    def test_main_rejects_bad_arguments(self):
        self.assertEqual(compare.main(["compare.py"]), 2)
        self.assertEqual(compare.main(["compare.py", "/nonexistent/run"]), 2)


if __name__ == "__main__":
    unittest.main()
