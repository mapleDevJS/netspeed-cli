#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 netspeed-cli contributors
"""Matched raw-TCP vs HTTP comparison at a long RTT (issue #114).

Without --run this only prints the plan and exits 0; nothing touches the network.
With --run it measures one pinned server, one direction, alternating the protocol
that goes first, and writes the raw JSON of every run plus summary.md/summary.json.
The summary reports the evidence; it does not decide whether a gap is a defect.
See docs/transport-rtt-comparison.md for the procedure and the authorization rule.
"""

import argparse
import json
import statistics
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PROTOCOLS = ("http", "raw")
EXPECTED_TRANSPORT = {"http": "http", "raw": "raw_tcp"}
MIN_RUNS = 3


def run_order(runs):
    """Alternate which protocol goes first so order effects do not favour one side."""
    return [PROTOCOLS if i % 2 == 0 else PROTOCOLS[::-1] for i in range(runs)]


def command(cli, server, protocol, duration, direction, single):
    args = [str(cli), "--server", server, "--protocol", protocol, "--duration", duration, "--format", "json"]
    args.append("--no-upload" if direction == "download" else "--no-download")
    if single:
        args.append("--single")
    return args


def phase_metrics(document, direction):
    """Pull one run's comparable numbers out of a netspeed-cli JSON result."""
    samples = document.get(f"{direction}_samples") or []
    average = document.get(f"{direction}_avg_bps")
    sustained = document.get(f"{direction}_sustained_bps")
    return {
        "transport": document.get("transport"),
        "methodology_version": document.get("methodology_version"),
        "version": document.get("version"),
        "ping_ms": document.get("ping"),
        "average_mbps": average / 1e6 if average else None,
        "sustained_mbps": sustained / 1e6 if sustained else None,
        "samples": len(samples),
        "zero_sample_share": (sum(1 for s in samples if s == 0) / len(samples)) if samples else None,
        "termination": document.get(f"{direction}_termination_reason"),
        "server_id": (document.get("server") or {}).get("id"),
    }


def spread(values):
    values = [v for v in values if v is not None]
    if not values:
        return None
    return {"mean": statistics.fmean(values), "min": min(values), "max": max(values), "n": len(values)}


def summarize(records, direction, min_rtt, max_rtt):
    """Aggregate ok runs per protocol and list conditions that make the comparison unsound."""
    caveats = []
    per_protocol = {}
    for protocol in PROTOCOLS:
        ok = [r for r in records if r["protocol"] == protocol and r["status"] == "ok"]
        failed = [r for r in records if r["protocol"] == protocol and r["status"] != "ok"]
        if failed:
            caveats.append(f"{protocol}: {len(failed)} run(s) failed and are excluded")
        if len(ok) < MIN_RUNS:
            caveats.append(f"{protocol}: {len(ok)} usable run(s), fewer than the required {MIN_RUNS}")
        for run in ok:
            if run["metrics"]["transport"] != EXPECTED_TRANSPORT[protocol]:
                caveats.append(f"{protocol} run {run['run']}: transport was {run['metrics']['transport']}")
        per_protocol[protocol] = {
            "runs": len(ok),
            "ping_ms": spread([r["metrics"]["ping_ms"] for r in ok]),
            "average_mbps": spread([r["metrics"]["average_mbps"] for r in ok]),
            "sustained_mbps": spread([r["metrics"]["sustained_mbps"] for r in ok]),
            "zero_sample_share": spread([r["metrics"]["zero_sample_share"] for r in ok]),
            "terminations": sorted({str(r["metrics"]["termination"]) for r in ok}),
        }
    ok_all = [r for r in records if r["status"] == "ok"]
    for key, label in (("methodology_version", "methodology_version"), ("version", "crate version"), ("server_id", "server id")):
        seen = sorted({str(r["metrics"][key]) for r in ok_all})
        if len(seen) > 1:
            caveats.append(f"{label} differs between runs: {', '.join(seen)}")
    pings = [r["metrics"]["ping_ms"] for r in ok_all if r["metrics"]["ping_ms"] is not None]
    if pings and not (min_rtt <= statistics.median(pings) <= max_rtt):
        caveats.append(f"median ping {statistics.median(pings):.0f} ms is outside {min_rtt:.0f}-{max_rtt:.0f} ms")
    if any(t != "duration" for p in per_protocol.values() for t in p["terminations"]):
        caveats.append("a phase did not end by duration, so the windows are not matched")

    comparison = None
    http, raw = per_protocol["http"]["average_mbps"], per_protocol["raw"]["average_mbps"]
    if http and raw:
        comparison = {
            "raw_over_http_average": raw["mean"] / http["mean"] if http["mean"] else None,
            "ranges_overlap": raw["max"] >= http["min"] and http["max"] >= raw["min"],
        }
    return {"direction": direction, "per_protocol": per_protocol, "comparison": comparison, "caveats": caveats}


def fmt(stat, digits=1, scale=1.0):
    if not stat:
        return "n/a"
    return f"{stat['mean'] * scale:.{digits}f} ({stat['min'] * scale:.{digits}f}-{stat['max'] * scale:.{digits}f})"


def render(meta, records, summary):
    lines = [
        f"# Raw TCP vs HTTP at long RTT ({meta['direction']})",
        "",
        "| Field | Value |",
        "|---|---|",
    ]
    lines += [f"| {key} | {value} |" for key, value in meta.items()]
    lines += ["", "## Runs", "", "| Run | Order | Protocol | Status | Ping ms | Average Mbit/s | Sustained Mbit/s | Zero samples | Ended by |", "|---|---|---|---|---|---|---|---|---|"]
    for r in records:
        m = r["metrics"] or {}
        zero = m.get("zero_sample_share")
        lines.append(
            "| {run} | {pos} | {protocol} | {status} | {ping} | {avg} | {sus} | {zero} | {end} |".format(
                run=r["run"], pos=r["position"], protocol=r["protocol"], status=r["status"],
                ping="n/a" if m.get("ping_ms") is None else f"{m['ping_ms']:.0f}",
                avg="n/a" if m.get("average_mbps") is None else f"{m['average_mbps']:.1f}",
                sus="n/a" if m.get("sustained_mbps") is None else f"{m['sustained_mbps']:.1f}",
                zero="n/a" if zero is None else f"{zero:.0%}",
                end=m.get("termination") or "n/a",
            )
        )
    lines += ["", "## Per protocol, mean (min-max)", "", "| Protocol | Runs | Ping ms | Average Mbit/s | Sustained Mbit/s | Zero samples |", "|---|---|---|---|---|---|"]
    for protocol, p in summary["per_protocol"].items():
        lines.append(
            f"| {protocol} | {p['runs']} | {fmt(p['ping_ms'], 0)} | {fmt(p['average_mbps'])} | {fmt(p['sustained_mbps'])} | {fmt(p['zero_sample_share'], 0, 100)} % |"
        )
    comparison = summary["comparison"]
    lines += ["", "## Comparison", ""]
    if comparison and comparison["raw_over_http_average"] is not None:
        lines.append(f"- raw / HTTP average goodput: {comparison['raw_over_http_average']:.2f}")
        lines.append(f"- run ranges overlap: {'yes' if comparison['ranges_overlap'] else 'no'}")
    else:
        lines.append("- NOT COMPUTED: a protocol has no usable runs")
    lines += ["", "## Caveats", ""]
    lines += [f"- {c}" for c in summary["caveats"]] or ["- none detected by the script"]
    lines.append("")
    return "\n".join(lines)


def git_state():
    def git(*args):
        return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False).stdout.strip()

    return git("rev-parse", "HEAD"), len(git("status", "--porcelain").splitlines())


def parse_args(argv):
    parser = argparse.ArgumentParser(description=(__doc__ or "").split("\n")[0])
    parser.add_argument("--server", required=True, help="speedtest.net server id, pinned for both protocols")
    parser.add_argument("--direction", choices=("download", "upload"), default="download")
    parser.add_argument("--runs", type=int, default=MIN_RUNS, help=f"runs per protocol (at least {MIN_RUNS})")
    parser.add_argument("--duration", default="5s", help="fixed phase duration; removes the byte cap so windows match")
    parser.add_argument("--single", action="store_true", help="one stream instead of the default stream count")
    parser.add_argument("--cli", type=Path, default=ROOT / "target" / "release" / "netspeed-cli")
    parser.add_argument("--out", type=Path, default=ROOT / "transport-rtt-evidence")
    parser.add_argument("--rtt-note", default="", help="how the RTT was obtained (natural path, emulator and its setting)")
    parser.add_argument("--min-rtt", type=float, default=140.0)
    parser.add_argument("--max-rtt", type=float, default=300.0)
    parser.add_argument("--run", action="store_true", help="really measure; without it, print the plan only")
    parser.add_argument("--authorized-by", default="", help="who or what authorized the live run (issue or comment URL)")
    args = parser.parse_args(argv)
    if args.runs < MIN_RUNS:
        parser.error(f"--runs must be at least {MIN_RUNS}")
    if args.run and not args.authorized_by:
        parser.error("--run needs --authorized-by: a live comparison must be authorized first")
    return args


def main(argv=None):
    args = parse_args(argv if argv is not None else sys.argv[1:])
    order = run_order(args.runs)
    if not args.run:
        print("NOT RUN: plan only, no network traffic. Add --run --authorized-by <ref> to measure.")
        for i, protocols in enumerate(order, 1):
            for protocol in protocols:
                print(f"run {i}: {' '.join(command(args.cli, args.server, protocol, args.duration, args.direction, args.single))}")
        return 0
    if not args.cli.is_file():
        print(f"NOT RUN: {args.cli} not found; build with cargo build --release", file=sys.stderr)
        return 2

    args.out.mkdir(parents=True, exist_ok=True)
    sha, dirty = git_state()
    version = subprocess.run([str(args.cli), "--version"], capture_output=True, text=True, check=False).stdout.strip()
    records = []
    for i, protocols in enumerate(order, 1):
        for position, protocol in enumerate(protocols, 1):
            argv_run = command(args.cli, args.server, protocol, args.duration, args.direction, args.single)
            proc = subprocess.run(argv_run, capture_output=True, text=True, check=False)
            name = f"run{i}-{position}-{protocol}"
            (args.out / f"{name}.json").write_text(proc.stdout)
            (args.out / f"{name}.err").write_text(proc.stderr)
            record = {"run": i, "position": position, "protocol": protocol, "status": "ok", "metrics": None}
            try:
                if proc.returncode != 0:
                    raise ValueError(f"exit {proc.returncode}")
                record["metrics"] = phase_metrics(json.loads(proc.stdout), args.direction)
            except ValueError as error:
                record["status"] = f"failed ({error})"
            records.append(record)
            print(f"[{record['status']}] {name}")

    meta = {
        "date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "direction": args.direction,
        "server": args.server,
        "git": f"{sha} ({dirty} uncommitted)",
        "client": version,
        "phase duration": args.duration,
        "streams": "single" if args.single else "default",
        "rtt note": args.rtt_note or "not recorded",
        "authorized by": args.authorized_by,
    }
    summary = summarize(records, args.direction, args.min_rtt, args.max_rtt)
    (args.out / "summary.json").write_text(json.dumps({"meta": meta, "records": records, "summary": summary}, indent=2))
    (args.out / "summary.md").write_text(render(meta, records, summary))
    print(f"wrote {args.out / 'summary.md'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
