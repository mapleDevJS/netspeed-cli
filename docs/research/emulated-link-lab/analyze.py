#!/usr/bin/env python3
"""Compare each tool's report with the references recorded in the same run.

usage: analyze.py RESULTS_DIR [--csv FILE]   (standard library only)
"""
import csv, glob, gzip, json, os, statistics as st, sys

CARRY = 1448 / 1514
PASSFAIL = ["slow", "cable", "fibre", "gigabit", "distant", "bloated", "lossy", "unsteady"]
OBSERVE = ["very-lossy", "changing", "multigig"]


def jitter(v):
    return st.fmean(abs(b - a) for a, b in zip(v, v[1:])) if len(v) > 1 else None


def phases(r):
    """Start and end of each transfer, in seconds from tool start, from the receiver's packets."""
    out = {}
    for k in ("down", "up"):
        b = r["reference"][k + "_bytes_per_bin"]
        limit = max(4000, r["config"][k] * 1e6 / 8 * 0.1 * 0.05)  # 5% of the link in 100 ms
        busy = [i for i in range(0, len(b) - 9) if sum(b[i:i + 10]) > limit]
        if not busy:
            return None
        first = next(i for i in range(busy[0], len(b)) if b[i])
        last = max(i for i in range(busy[-1], min(busy[-1] + 10, len(b))) if b[i])
        back = r["config"]["rtt"] / 1000 * (1 if k == "down" else .5)  # request sent before bytes arrive
        out[k] = (first / 100 - back, last / 100 + .01)
    return out


def rate(r, k, a, b):
    v = r["reference"][k + "_bytes_per_bin"]
    i, j = max(0, round(a * 100)), min(len(v), round(b * 100))
    return sum(v[i:j]) * 8 / (b - a)


def rows(r):
    q, ph, tool = r["report"], phases(r), r["tool"]
    base = dict(link=r["link"], tool=tool, round=r["round"])
    def row(metric, value, ref, unit="ms"):
        e = None if value is None or ref is None else value - ref
        return dict(base, metric=metric, reported=value, reference=ref, unit=unit,
                    error=100 * e / ref if unit == "%" and e is not None and ref else e)
    if r["exit"] != 0 or not q or not ph:
        return [dict(base, metric="RUN", reported=None, reference=None, unit="", error=None)]
    irtt = [(t, v) for t, v, _ in r["irtt"] if v is not None]
    idle = [v for t, v in irtt if t < min(ph["down"][0], ph["up"][0]) - .05]
    out, blip = [], tool == "blip"
    stat = st.median if blip else st.fmean
    ping = q["ping_ms"] if blip else q.get("ping")
    out.append(row("idle", ping, stat(idle)))
    out.append(row("jitter", q["jitter_ms"] if blip else q.get("jitter"), jitter(idle)))
    for k, name in (("down", "download"), ("up", "upload")):
        a, z = ph[k]
        if blip:
            tm = q["timings"]  # its steady window ends when the timed phase ends, before the queue drains
            w = (a + tm[k + "_elapsed_s"] - tm[k + "_steady_secs"], a + tm[k + "_elapsed_s"])
            head, lat = q[name + "_mbps"] * 1e6, q[k + "_latency_ms"]
            out.append(row(k + "_volume", q[k + "_mb"] * 1e6, sum(r["reference"][k + "_bytes_per_bin"]), "%"))
        else:
            secs = 20 if tool.startswith("ns-long") else 5
            w = (a + 1, min(a + 1 + secs, z))  # fast links reach the 256 MiB cap before the time is up
            head, lat = q.get(name + "_sustained_bps"), q.get("latency_" + name)
            out.append(row(k + "_average", q.get(name), rate(r, k, *w), "%"))
        out.append(row(k + "_speed", head, rate(r, k, *w), "%"))
        if not r["config"].get("loss") and "then" not in r["config"]:
            out.append(row(k + "_capacity", head, r["config"][k] * 1e6 * CARRY, "%"))
            out.append(row(k + "_link_filled", rate(r, k, *w), r["config"][k] * 1e6 * CARRY, "%"))
        span = w if blip else (a, z)
        ref = [v for t, v in irtt if span[0] <= t <= span[1]]
        if ref:
            out.append(row(k + "_loaded", lat, stat(ref)))
            if lat is not None:
                out.append(row(k + "_added", max(0, lat - ping), max(0, stat(ref) - stat(idle))))
    if blip and q.get("packet_loss_pct") is not None and r["reference"]["pings"]:
        p = r["reference"]["pings"]
        out.append(row("loss", q["packet_loss_pct"], 100 * sum(x[2] is None for x in p) / len(p), "points"))
    return out


def limit(metric, ref, link):
    """Agreed limits from #388, as (low, high)."""
    if metric.endswith(("_volume", "_average")): return -5, 1
    if metric.endswith("_speed"): return -3, 3
    if metric.endswith("_capacity"): return (-10 if link == "distant" else -5), 2
    if metric == "idle": m = max(1, .05 * ref)
    elif metric == "jitter": m = max(1, .10 * ref)
    elif metric.endswith(("_loaded", "_added")): m = max(3, .10 * ref)
    else: return None
    return -m, m


def main():
    data = []
    for f in sorted(glob.glob(sys.argv[1] + "/*/*.json*")):
        name = os.path.basename(f)
        if not name.startswith(("ns-", "blip")):
            continue
        r = json.load(gzip.open(f) if f.endswith(".gz") else open(f))
        r["round"] = int(name.split(".")[0].rsplit("-", 1)[1])
        data += rows(r)
    if "--csv" in sys.argv:
        with open(sys.argv[sys.argv.index("--csv") + 1], "w", newline="") as h:
            w = csv.DictWriter(h, ["link", "tool", "round", "metric", "reported", "reference", "unit", "error"])
            w.writeheader(); w.writerows(data)
    cells = {}
    for d in data:
        cells.setdefault((d["tool"], d["metric"], d["link"]), []).append(d)
    links = [l for l in PASSFAIL + OBSERVE if any(k[2] == l for k in cells)]
    for tool in ("ns-http", "ns-raw", "ns-probe", "ns-long", "ns-long-t60", "blip"):
        ms = sorted({k[1] for k in cells if k[0] == tool})
        if not ms: continue
        print(f"\n### {tool}: median signed error, then runs within twice the limit; * = check not met")
        print("metric".ljust(18) + "".join(l.rjust(16) for l in links))
        for m in ms:
            line = m.ljust(18)
            for l in links:
                c = cells.get((tool, m, l), [])
                e = [d["error"] for d in c if d["error"] is not None]
                if not e:
                    line += ("missing" if c else "-").rjust(16); continue
                med, lim = st.median(e), limit(m, st.median(d["reference"] for d in c if d["reference"] is not None), l)
                if lim:
                    within = sum(2 * lim[0] <= x <= 2 * lim[1] for x in e)
                    ok = lim[0] <= med <= lim[1] and within >= .9 * len(c)
                    line += f"{med:+.1f} {within}/{len(c)}{' ' if ok else '*'}".rjust(16)
                else:
                    line += f"{med:+.1f} n={len(c)} ".rjust(16)
            print(line)


main()
