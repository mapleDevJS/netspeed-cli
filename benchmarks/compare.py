#!/usr/bin/env python3
"""Summarize one benchmark run directory: netspeed-cli versus iperf3.

Reads the raw files written by ``run.sh``::

    iperf3-download-<n>.json   iperf3 -R (server sends, client receives)
    iperf3-upload-<n>.json     iperf3 (client sends, server receives)
    netspeed-<n>.json          netspeed-cli --format json (download and upload)
    meta.json                  environment description

and writes ``summary.json`` and ``summary.md`` next to them. Standard library
only. It never invents numbers: a direction with no data is reported as such.
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path
from typing import Any

SCHEMA = "netspeed-benchmark-summary/1"

# netspeed-cli below this fraction of iperf3 is called out as underperforming.
UNDERPERFORM_RATIO = 0.95

DIRECTIONS = ("download", "upload")


def mbps(bps: float | None) -> float | None:
    return None if bps is None else bps / 1_000_000.0


def iperf3_bps(document: dict[str, Any]) -> float | None:
    """Receiver-side goodput of an iperf3 TCP run, in bits per second.

    The receiver's figure is the one comparable with what netspeed-cli counts
    (bytes that arrived), for both directions.
    """
    end = document.get("end") or {}
    for key in ("sum_received", "sum"):
        summary = end.get(key)
        if isinstance(summary, dict) and summary.get("bits_per_second"):
            return float(summary["bits_per_second"])
    return None


def netspeed_values(document: dict[str, Any], direction: str) -> dict[str, Any]:
    prefix = direction
    return {
        "sustained_bps": document.get(f"{prefix}_sustained_bps"),
        "median_bps": document.get(f"{prefix}_median_bps"),
        "average_bps": document.get(f"{prefix}_avg_bps"),
        "peak_bps": document.get(f"{prefix}_peak"),
        "sample_count": document.get(f"{prefix}_sample_count"),
        "confidence": document.get(f"{prefix}_confidence"),
        "termination_reason": document.get(f"{prefix}_termination_reason"),
        "transport": document.get("transport"),
    }


def stats(values: list[float]) -> dict[str, Any] | None:
    """Median and spread of a list of bps values; ``None`` when empty."""
    if not values:
        return None
    median = statistics.median(values)
    low, high = min(values), max(values)
    return {
        "runs": len(values),
        "median_bps": median,
        "min_bps": low,
        "max_bps": high,
        # (max - min) / median: how much the runs disagreed with each other.
        "spread_pct": 0.0 if median == 0 else (high - low) / median * 100.0,
        "values_bps": values,
    }


def load_json(path: Path) -> dict[str, Any] | None:
    try:
        document = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError):
        return None
    return document if isinstance(document, dict) else None


def collect(run_dir: Path) -> dict[str, Any]:
    iperf: dict[str, list[float]] = {d: [] for d in DIRECTIONS}
    iperf_failed: dict[str, int] = {d: 0 for d in DIRECTIONS}
    for direction in DIRECTIONS:
        for path in sorted(run_dir.glob(f"iperf3-{direction}-*.json")):
            value = iperf3_bps(load_json(path) or {})
            if value is None:
                iperf_failed[direction] += 1
            else:
                iperf[direction].append(value)

    metrics = ("sustained_bps", "median_bps", "average_bps")
    netspeed: dict[str, dict[str, list[float]]] = {
        d: {m: [] for m in metrics} for d in DIRECTIONS
    }
    notes: dict[str, dict[str, list[Any]]] = {
        d: {"confidence": [], "termination_reason": [], "transport": []} for d in DIRECTIONS
    }
    netspeed_failed = 0
    for path in sorted(run_dir.glob("netspeed-*.json")):
        document = load_json(path)
        if document is None or document.get("status") != "ok":
            netspeed_failed += 1
            continue
        for direction in DIRECTIONS:
            values = netspeed_values(document, direction)
            if values["sustained_bps"] is None:
                continue
            for metric in metrics:
                if values[metric] is not None:
                    netspeed[direction][metric].append(float(values[metric]))
            for key in notes[direction]:
                notes[direction][key].append(values[key])

    return {
        "iperf": iperf,
        "iperf_failed": iperf_failed,
        "netspeed": netspeed,
        "notes": notes,
        "netspeed_failed": netspeed_failed,
    }


def summarize(run_dir: Path) -> dict[str, Any]:
    data = collect(run_dir)
    meta = load_json(run_dir / "meta.json") or {}
    directions: dict[str, Any] = {}
    findings: list[str] = []

    for direction in DIRECTIONS:
        iperf = stats(data["iperf"][direction])
        netspeed = {
            metric: stats(values) for metric, values in data["netspeed"][direction].items()
        }
        sustained = netspeed["sustained_bps"]
        ratio = None
        if iperf and sustained and iperf["median_bps"] > 0:
            ratio = sustained["median_bps"] / iperf["median_bps"]

        confidence = data["notes"][direction]["confidence"]
        reasons = sorted({str(r) for r in data["notes"][direction]["termination_reason"]})
        transports = sorted({str(t) for t in data["notes"][direction]["transport"]})
        directions[direction] = {
            "iperf3": iperf,
            "netspeed": netspeed,
            "netspeed_sustained_vs_iperf3": ratio,
            "netspeed_confidence": confidence,
            "netspeed_termination_reasons": reasons,
            "netspeed_transports": transports,
        }

        if ratio is None:
            findings.append(f"{direction}: no comparable data (iperf3 or netspeed-cli runs missing).")
        elif ratio < UNDERPERFORM_RATIO:
            findings.append(
                f"{direction}: netspeed-cli sustained is {ratio * 100:.1f}% of iperf3 "
                f"(below {UNDERPERFORM_RATIO * 100:.0f}%): netspeed-cli UNDERPERFORMS here."
            )
        elif ratio > 1.0 + (1.0 - UNDERPERFORM_RATIO):
            findings.append(
                f"{direction}: netspeed-cli sustained is {ratio * 100:.1f}% of iperf3. "
                "Higher than iperf3 is suspicious: the sustained value trims low samples "
                "and takes a high percentile, so it can read above the plain average. "
                "Compare the average and median before drawing conclusions."
            )
        else:
            findings.append(
                f"{direction}: netspeed-cli sustained is {ratio * 100:.1f}% of iperf3 (within tolerance)."
            )
        if "low" in confidence:
            findings.append(
                f"{direction}: {confidence.count('low')} of {len(confidence)} netspeed-cli runs "
                "had low confidence (too few samples, or the byte cap ended the phase)."
            )
        if "max_bytes" in reasons:
            findings.append(
                f"{direction}: at least one netspeed-cli run ended on the byte cap (max_bytes); "
                "use --duration or --unlimited-bytes for a fair comparison."
            )

    for direction in DIRECTIONS:
        if data["iperf_failed"][direction]:
            findings.append(
                f"{direction}: {data['iperf_failed'][direction]} iperf3 run(s) had no usable result."
            )
    if data["netspeed_failed"]:
        findings.append(f"{data['netspeed_failed']} netspeed-cli run(s) failed or were unreadable.")

    return {
        "schema": SCHEMA,
        "run_directory": run_dir.name,
        "meta": meta,
        "underperform_threshold": UNDERPERFORM_RATIO,
        "directions": directions,
        "findings": findings,
    }


def fmt(bps: float | None) -> str:
    value = mbps(bps)
    return "n/a" if value is None else f"{value:,.1f}"


def render_markdown(summary: dict[str, Any]) -> str:
    meta = summary["meta"]
    lines = [f"# Benchmark summary: {summary['run_directory']}", ""]
    if meta:
        lines += ["## Environment", ""]
        for key in sorted(meta):
            lines.append(f"- **{key}**: {meta[key]}")
        lines.append("")

    lines += [
        "## Throughput (Mbit/s)",
        "",
        "Median of runs; spread is (max - min) / median.",
        "",
        "| Direction | Tool / metric | Runs | Median | Min | Max | Spread |",
        "|---|---|---|---|---|---|---|",
    ]
    for direction in DIRECTIONS:
        block = summary["directions"][direction]
        rows = [("iperf3", block["iperf3"])]
        rows += [
            (f"netspeed-cli {name}", block["netspeed"][key])
            for name, key in (
                ("sustained", "sustained_bps"),
                ("median", "median_bps"),
                ("average", "average_bps"),
            )
        ]
        for label, entry in rows:
            if entry is None:
                lines.append(f"| {direction} | {label} | 0 | n/a | n/a | n/a | n/a |")
                continue
            lines.append(
                f"| {direction} | {label} | {entry['runs']} | {fmt(entry['median_bps'])} | "
                f"{fmt(entry['min_bps'])} | {fmt(entry['max_bps'])} | {entry['spread_pct']:.1f}% |"
            )

    lines += ["", "## netspeed-cli sustained vs iperf3", "", "| Direction | Ratio | Transport | Ended because | Confidence |", "|---|---|---|---|---|"]
    for direction in DIRECTIONS:
        block = summary["directions"][direction]
        ratio = block["netspeed_sustained_vs_iperf3"]
        confidence = block["netspeed_confidence"]
        lines.append(
            f"| {direction} | {'n/a' if ratio is None else f'{ratio * 100:.1f}%'} | "
            f"{', '.join(block['netspeed_transports']) or 'n/a'} | "
            f"{', '.join(block['netspeed_termination_reasons']) or 'n/a'} | "
            f"{confidence.count('high')} high / {confidence.count('low')} low |"
        )

    lines += ["", "## Findings", ""]
    lines += [f"- {finding}" for finding in summary["findings"]] or ["- none"]
    lines.append("")
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: compare.py <run-directory>", file=sys.stderr)
        return 2
    run_dir = Path(argv[1])
    if not run_dir.is_dir():
        print(f"compare.py: not a directory: {run_dir}", file=sys.stderr)
        return 2
    summary = summarize(run_dir)
    (run_dir / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")
    markdown = render_markdown(summary)
    (run_dir / "summary.md").write_text(markdown)
    print(markdown)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
