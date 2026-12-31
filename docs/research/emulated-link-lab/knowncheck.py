#!/usr/bin/env python3
"""The byte counter must match transfers of known size exactly."""
import glob, gzip, json, sys

bad = 0
for f in sorted(glob.glob(sys.argv[1] + "/*/known-*.gz")):
    r = json.load(gzip.open(f)); R, q = r["reference"], r["report"]
    d = sum(R["down_bytes_per_bin"]) - q["down"] - q["head"]
    u = sum(R["up_bytes_per_bin"]) - q["up"] - q["request"]
    bad += bool(d or u)
    print(f"{r['link']:10} {r['tool']:10} expected down {q['down'] + q['head']:>9} up {q['up'] + q['request']:>8}  difference {d} / {u}")
print("mismatches:", bad)
