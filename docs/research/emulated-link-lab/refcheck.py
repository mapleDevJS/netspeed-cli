#!/usr/bin/env python3
"""Compare the references with the configured link. Reads reference-only runs; no tool under test."""
import glob, gzip, json, os, statistics as st, sys

CARRY = 1448 / 1514  # TCP payload share of an Ethernet frame at MTU 1500 with timestamps


def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(p * len(v)))]


for d in sorted(glob.glob(sys.argv[1] + "/*")):
    link = os.path.basename(d)
    for f in sorted(glob.glob(d + "/i*.json.gz")):
        r = json.load(gzip.open(f)); c, R = r["config"], r["reference"]
        ok = [x for x in r["irtt"] if x[1] is not None and 0 <= x[0] <= r["seconds"]]
        rt = [x[1] for x in ok]
        n = sum(1 for x in r["irtt"] if 0 <= x[0] <= r["seconds"])
        line = f"{link:10} {r['tool']:10} rtt cfg {c['rtt']:>3} med {st.median(rt):7.2f} p5 {pct(rt, .05):7.2f} p95 {pct(rt, .95):7.2f} lost {100 * (n - len(ok)) / max(n, 1):4.1f}%"
        if r["tool"] != "idle":
            k = r["tool"].split("-")[1]
            b = R[k + "_bytes_per_bin"]
            a = next(i for i, v in enumerate(b) if v)
            w = b[a + 200:a + 550]  # 2.0 s to 5.5 s of the transfer
            mbps = sum(w) * 8 / (len(w) * .01) / 1e6
            e = r["report"]["end"]["sum_received"]["bytes"]
            line += f" | {k:4} {mbps:8.2f} Mbit/s = {100 * mbps / (c[k] * CARRY):6.2f}% of max; bytes vs iperf3 {100 * (sum(b) / e - 1):+.2f}%"
        print(line + f" | capdrop {sum(r['capture_dropped'])}")
