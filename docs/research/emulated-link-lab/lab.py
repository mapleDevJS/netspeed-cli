#!/usr/bin/env python3
"""Throwaway emulated-link lab (#387). Runs as root inside a disposable Linux VM.

One lane = four network namespaces with no route out of the VM:

    client c -- router a == bottleneck == router b -- server s

Upload:   a's egress to b holds rate limit + queue; b's egress to s holds delay + loss.
Download: b's egress to a holds rate limit + queue; a's egress to c holds delay + loss.
All namespaces share one clock, so captures at both ends can be compared directly.
"""
import argparse, gzip, json, os, re, shutil, signal, struct, subprocess, sys, threading, time

HOME = "/home/lima.guest/src"
NS = f"{HOME}/netspeed/target/release/netspeed-cli"
BENCH = f"{HOME}/netspeed/target/release/examples/bench_server"
PROBE = f"{HOME}/netspeed/target/release/netspeed-probe"
BLIP = f"{HOME}/blip/target/release/blip"

# down/up Mbit/s, round-trip ms, loss % in EACH direction, delay variation ms (round trip, +/-)
LINKS = {
    "slow":       dict(down=25, up=5, rtt=40),
    "cable":      dict(down=100, up=20, rtt=20),
    "fibre":      dict(down=500, up=500, rtt=10),
    "gigabit":    dict(down=1000, up=1000, rtt=10),
    "distant":    dict(down=100, up=20, rtt=100),
    "bloated":    dict(down=100, up=20, rtt=20, fifo_ms=250),
    "lossy":      dict(down=50, up=10, rtt=40, loss=1),
    "unsteady":   dict(down=100, up=20, rtt=20, vary=5),
    "very-lossy": dict(down=50, up=25, rtt=20, loss=4),
    "changing":   dict(down=100, up=20, rtt=20, then=(40, 8)),
    "multigig":   dict(down=2500, up=2500, rtt=20, offload=True),
}
CURL = '{"down":%{size_download},"head":%{size_header},"up":%{size_upload},"request":%{size_request}}'
CHANGE_AFTER = 3.0  # seconds of transfer before "changing" slows down


def sh(cmd, check=True):
    r = subprocess.run(cmd, shell=True, capture_output=True, text=True)
    if check and r.returncode:
        raise RuntimeError(f"{cmd}\n{r.stderr}")
    return r.stdout


class Lane:
    def __init__(self, n, link):
        self.n, self.link, self.cfg = n, link, LINKS[link]
        self.c, self.a, self.b, self.s = (f"{x}{n}" for x in "cabs")
        self.server = f"10.{n}.3.2"
        self.procs = []

    def x(self, ns, cmd, **k):
        return sh(f"ip netns exec {ns} {cmd}", **k)

    def up(self):
        self.down()
        n = self.n
        for ns in (self.c, self.a, self.b, self.s):
            sh(f"ip netns add {ns}")
            self.x(ns, "ip link set lo up")
        for (l, li, lip, r, ri, rip) in (
            (self.c, "eth0", f"10.{n}.1.2", self.a, "toc", f"10.{n}.1.1"),
            (self.a, "tob", f"10.{n}.2.1", self.b, "toa", f"10.{n}.2.2"),
            (self.b, "tos", f"10.{n}.3.1", self.s, "eth0", f"10.{n}.3.2")):
            sh(f"ip -n {l} link add {li} type veth peer name {ri} netns {r}")
            for ns, i, ip in ((l, li, lip), (r, ri, rip)):
                self.x(ns, f"ip addr add {ip}/24 dev {i}")
                self.x(ns, f"ip link set {i} up")
                if not self.cfg.get("offload"):
                    self.x(ns, f"ethtool -K {i} tso off gso off gro off")
        self.x(self.c, f"ip route add default via 10.{n}.1.1")
        self.x(self.s, f"ip route add default via 10.{n}.3.1")
        self.x(self.a, f"ip route add 10.{n}.3.0/24 via 10.{n}.2.2")
        self.x(self.b, f"ip route add 10.{n}.1.0/24 via 10.{n}.2.1")
        for ns in (self.a, self.b):
            self.x(ns, "sysctl -qw net.ipv4.ip_forward=1")
        self.shape(self.a, "tob", self.cfg["up"])
        self.shape(self.b, "toa", self.cfg["down"])
        self.delay(self.b, "tos")
        self.delay(self.a, "toc")

    def shape(self, ns, dev, mbit):
        burst = max(1600, int(mbit * 1e6 / 8 * 0.001))  # 1 ms worth, at least one packet
        self.x(ns, f"tc qdisc add dev {dev} root handle 1: htb default 1")
        self.x(ns, f"tc class add dev {dev} parent 1: classid 1:1 htb rate {mbit}mbit ceil {mbit}mbit "
                   f"burst {burst} cburst {burst} quantum 1514")
        if "fifo_ms" in self.cfg:
            leaf = f"bfifo limit {int(mbit * 1e6 / 8 * self.cfg['fifo_ms'] / 1000)}"
        else:
            leaf = "fq_codel"
        self.x(ns, f"tc qdisc add dev {dev} parent 1:1 handle 10: {leaf}")

    def rate(self, ns, dev, mbit):
        burst = max(1600, int(mbit * 1e6 / 8 * 0.001))
        self.x(ns, f"tc class change dev {dev} parent 1: classid 1:1 htb rate {mbit}mbit ceil {mbit}mbit "
                   f"burst {burst} cburst {burst} quantum 1514")

    def delay(self, ns, dev):
        c = self.cfg
        q = f"netem limit 200000 delay {c['rtt'] / 2}ms"
        if "vary" in c:  # "rate" makes netem keep packet order while the delay varies
            q += f" {c['vary'] / 2}ms rate 10gbit"
        if "loss" in c:
            q += f" loss random {c['loss']}%"
        self.x(ns, f"tc qdisc add dev {dev} root handle 1: {q}")

    def spawn(self, ns, args, out=subprocess.DEVNULL, err=subprocess.DEVNULL, env=None):
        p = subprocess.Popen(["ip", "netns", "exec", ns, *args], stdout=out, stderr=err, env=env)
        self.procs.append(p)
        return p

    def servers(self):
        s = self.server
        os.makedirs(f"/tmp/lab{self.n}/blip-s", exist_ok=True)
        self.spawn(self.s, ["iperf3", "-s"])
        self.spawn(self.s, ["irtt", "server", "-b", s, "-i", "5ms"])
        self.spawn(self.s, [BENCH, f"{s}:8080"])
        self.spawn(self.s, [PROBE, "--listen", f"{s}:8787", "--allow-non-loopback", "--max-total-bytes", "100000GiB"])
        self.spawn(self.s, [BLIP, "--serve", "--cli", "--json", "--bind", f"{s}:5210", "--no-auth"],
                   env={**os.environ, "BLIP_HOME": f"/tmp/lab{self.n}/blip-s", "HOME": f"/tmp/lab{self.n}"})
        time.sleep(1)
        for p in self.procs:
            if p.poll() is not None:
                raise RuntimeError(f"server exited early: {p.args}")

    def down(self):
        for p in self.procs:
            if p.poll() is None:
                p.terminate()
        for p in self.procs:
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()
        self.procs = []
        for ns in (self.c, self.a, self.b, self.s):
            sh(f"ip netns del {ns}", check=False)

    def qstats(self):
        return {k: json.loads(self.x(ns, f"tc -s -j qdisc show dev {d}"))
                for k, ns, d in (("up_queue", self.a, "tob"), ("down_queue", self.b, "toa"),
                                 ("up_delay", self.b, "tos"), ("down_delay", self.a, "toc"))}

    def tx_bytes(self, ns, dev):
        return int(self.x(ns, f"cat /sys/class/net/{dev}/statistics/tx_bytes"))


def commands(lane, tool):
    s = lane.server
    ns = [NS, "--format", "json", "--no-history", "--no-live-ui"]
    return {
        "ns-http": ns + ["--server-url", f"http://{s}:8080"],
        "ns-raw": ns + ["--server-url", f"http://{s}:8080", "--protocol", "raw"],
        "ns-probe": ns + ["--probe-url", f"http://{s}:8787"],
        "ns-long": ns + ["--server-url", f"http://{s}:8080", "--duration", "20s"],
        "blip": [BLIP, "--cli", "--json", "--no-save", "--no-update-check",
                 "--server", f"http://{s}:5210", "--server-kind", "blip"],
        "iperf-down": ["iperf3", "-c", s, "-P", "4", "-t", "6", "-J", "-R"],
        "iperf-up": ["iperf3", "-c", s, "-P", "4", "-t", "6", "-J"],
        "idle": ["sleep", "4"],
        # Transfers of an exactly known size, to prove the byte counter.
        "known-down": ["curl", "-s", "-o", "/dev/null", "-w", CURL, f"http://{s}:8080/random2236x2236.jpg"],
        "known-up": ["curl", "-s", "-o", "/dev/null", "-w", CURL, "-H", "Expect:", "--data-binary", "@/tmp/known.bin",
                     f"http://{s}:8080/upload.php"],
    }[tool]


def parse(path):
    """Yield (time, proto, src, dst, sport, dport, seq, payload_len, payload_head, icmp)."""
    data = open(path, "rb").read()
    magic = struct.unpack_from("<I", data)[0]
    div = 1e9 if magic == 0xA1B23C4D else 1e6
    off, end = 24, len(data)
    rec, tcp = struct.Struct("<IIII"), struct.Struct("!HHII")
    while off + 16 <= end:
        sec, sub, cap, _ = rec.unpack_from(data, off)
        p = off + 16
        off = p + cap
        if off > end or data[p + 12:p + 14] != b"\x08\x00":
            continue
        ip = p + 14
        ihl = (data[ip] & 15) * 4
        total = (data[ip + 2] << 8) | data[ip + 3]
        proto, src, dst = data[ip + 9], data[ip + 12:ip + 16], data[ip + 16:ip + 20]
        t, h = sec + sub / div, ip + ihl
        if dst[0] != 10:  # nothing may address a host outside the lab
            yield t, 0, src, dst, 0, 0, 0, total, b"", 0
            continue
        if proto == 6:
            sport, dport, seq, ack = tcp.unpack_from(data, h)
            thl = (data[h + 12] >> 4) * 4
            n = total - ihl - thl
            yield t, 6, src, dst, sport, dport, seq, n, data[h + thl:off] if n else b"", (data[h + 13], ack)
        elif proto == 1:
            yield t, 1, src, dst, 0, 0, (data[h + 4:h + 8]), total, data[h:h + 1], 0


class Unique:
    """Counts each payload byte once, so retransmissions never inflate the reference."""
    def __init__(self):
        self.base = None; self.top = 0; self.holes = []

    def add(self, seq, n):
        if self.base is None:
            self.base = seq
        d = (seq - self.base) & 0xFFFFFFFF
        d += (self.top - d + 0x80000000) & ~0xFFFFFFFF  # unwrap near the highest byte seen
        e = d + n
        new = 0
        if d < self.top and self.holes:
            keep = []
            for hs, he in self.holes:
                lo, hi = max(hs, d), min(he, self.top, e)
                if lo < hi:
                    new += hi - lo
                    if hs < lo: keep.append((hs, lo))
                    if hi < he: keep.append((hi, he))
                else:
                    keep.append((hs, he))
            self.holes = keep
        if e > self.top:
            if d > self.top:
                self.holes.append((self.top, d))
            new += e - max(self.top, d)
            self.top = e
        return new


BIN = 0.01


def reduce(cpath, spath, server, t0):
    srv = bytes(int(v) for v in server.split("."))
    bins = {"down": {}, "up": {}}
    flows, probes, waiting, ping_out, ping_in, ping_srv = {}, [], {}, {}, {}, set()
    acked = {}
    packets, outside = {"client": 0, "server": 0}, []
    for side, path in (("client", cpath), ("server", spath)):
        want = "down" if side == "client" else "up"
        for t, proto, src, dst, sp, dp, seq, n, head, flags in parse(path):
            packets[side] += 1
            if not proto:
                outside.append([side, ".".join(map(str, dst))])
                continue
            down = src == srv
            if proto == 1:
                if side == "client":
                    (ping_in if down else ping_out).setdefault(seq.hex(), t)
                elif not down:
                    ping_srv.add(seq.hex())
                continue
            key = (dp, sp) if down else (sp, dp)  # (client port, server port)
            f = flows.get(key)
            if f is None:
                f = flows[key] = dict(first=t, last=t, down=0, up=0, acked=0, u={"down": Unique(), "up": Unique()})
            f["last"] = max(f["last"], t)
            if side == "client" and n:
                if not down and head[:4] in (b"GET ", b"POST", b"HEAD", b"UPLO", b"DOWN", b"PING"):
                    if key in waiting:  # resent after a loss: keep the first send time
                        waiting[key][2] += 1
                    else:
                        waiting[key] = [t, head[:40].decode("latin1").split("\r")[0].split("\n")[0], 0]
                elif down and key in waiting:
                    ts, req, resent = waiting.pop(key)
                    probes.append([round(ts - t0, 6), round((t - ts) * 1000, 4), key[0], req, resent])
            if side == "client":  # upload bytes as the client's own TCP stack sees them confirmed
                if not down and flags[0] & 2:
                    f["isn"] = seq
                elif down and flags[0] & 16 and "isn" in f:
                    got = (flags[1] - f["isn"] - 1) & 0xFFFFFFFF
                    more = got - f["acked"]
                    if 0 < more < 1 << 31:
                        f["acked"] = got
                        b = int((t - t0) / BIN)
                        acked[b] = acked.get(b, 0) + more
            if (down and want == "down") or (not down and want == "up"):
                if flags[0] & 2:  # SYN takes one sequence number
                    f["u"][want].base = (seq + 1) & 0xFFFFFFFF
                elif n:
                    new = f["u"][want].add(seq, n)
                    if new:
                        f[want] += new
                        b = int((t - t0) / BIN)
                        bins[want][b] = bins[want].get(b, 0) + new
    top = max([0] + [k for d in (*bins.values(), acked) for k in d]) + 1
    return dict(
        bin_ms=10,
        down_bytes_per_bin=[bins["down"].get(i, 0) for i in range(top)],
        up_bytes_per_bin=[bins["up"].get(i, 0) for i in range(top)],
        up_acked_bytes_per_bin=[acked.get(i, 0) for i in range(top)],
        flows=[dict(client_port=k[0], server_port=k[1], first=round(f["first"] - t0, 4),
                    last=round(f["last"] - t0, 4), down=f["down"], up=f["up"]) for k, f in flows.items()],
        wire_requests=probes,  # [sent_s, ms to first response byte on the wire, client port, request, resends]
        pings=[[round(t - t0, 6), i in ping_srv,
                round((ping_in[i] - t) * 1000, 4) if i in ping_in else None] for i, t in ping_out.items()],
        packets=packets, outside=outside)


def watch_change(lane, stop, log, t0):
    d, u = lane.cfg["down"], lane.cfg["up"]
    ds, us = lane.cfg["then"]
    dirs = {"down": (lane.b, "toa", ds, 1_500_000), "up": (lane.a, "tob", us, 300_000)}
    last = {k: lane.tx_bytes(v[0], v[1]) for k, v in dirs.items()}
    due, done = {}, set()
    while not stop.wait(0.1):
        now = time.time()
        for k, (ns, dev, slow, _) in dirs.items():
            b = lane.tx_bytes(ns, dev)
            fast = {"down": d, "up": u}[k] * 1e6 / 8 * 0.1
            if k not in due and b - last[k] > 0.3 * fast:
                due[k] = now + CHANGE_AFTER
            last[k] = b
            if k in due and k not in done and now >= due[k]:
                lane.rate(ns, dev, slow)
                done.add(k)
                log.append([k, round(time.time() - t0, 3), slow])


def run(lane, tool, outpath):
    tmp = f"/dev/shm/lab{lane.n}"
    shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp)
    if "then" in lane.cfg:
        lane.rate(lane.b, "toa", lane.cfg["down"]); lane.rate(lane.a, "tob", lane.cfg["up"])
    before = lane.qstats()
    caps = [subprocess.Popen(["ip", "netns", "exec", ns, "tcpdump", "-i", "eth0", "-n", "-s", "128", "-B", "65536",
                              "--time-stamp-precision=nano", "-w", f"{tmp}/{side}.pcap", "tcp or icmp or (ip and not dst net 10.0.0.0/8)"],
                             stderr=open(f"{tmp}/{side}.err", "w"))
            for side, ns in (("c", lane.c), ("s", lane.s))]
    interval = "50ms" if lane.link == "slow" else "20ms"
    irtt = subprocess.Popen(["ip", "netns", "exec", lane.c, "irtt", "client", "-i", interval, "-d", "5m", "-Q",
                             "-o", f"{tmp}/irtt.json", lane.server], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(2.5)  # idle reference before the tool starts
    env = {**os.environ, "HOME": f"/tmp/lab{lane.n}/home", "BLIP_HOME": f"/tmp/lab{lane.n}/blip-c",
           "BLIP_NO_UPDATE_CHECK": "1", "NO_COLOR": "1"}
    os.makedirs(env["HOME"], exist_ok=True)
    t0, changes, stop = time.time(), [], threading.Event()
    if "then" in lane.cfg:
        th = threading.Thread(target=watch_change, args=(lane, stop, changes, t0)); th.start()
    cmd = commands(lane, tool)
    try:
        r = subprocess.run(["ip", "netns", "exec", lane.c, *cmd], capture_output=True, text=True, timeout=150, env=env)
        rc, out, err = r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired as e:
        rc, out, err = "timeout", (e.stdout or b"").decode(), (e.stderr or b"").decode()
    t1 = time.time()
    stop.set()
    if "then" in lane.cfg:
        th.join()
    time.sleep(1.5)  # tcpdump receives packets in batches up to 1 s late; stopping sooner loses the tail
    irtt.send_signal(signal.SIGINT)
    try:
        irtt.wait(10)
    except subprocess.TimeoutExpired:
        irtt.kill()
    for p in caps:
        p.send_signal(signal.SIGINT)
    for p in caps:
        p.wait(20)
    after = lane.qstats()
    lost = [int(m) for side in "cs"
            for m in re.findall(r"(\d+) packets? dropped by kernel", open(f"{tmp}/{side}.err").read())]
    try:
        report = json.loads(out)
    except ValueError:
        report = None
    try:
        rt = json.load(open(f"{tmp}/irtt.json"))["round_trips"]
        ref = []
        for p in rt:
            sent = p["timestamps"]["client"]["send"]["wall"] / 1e9 - t0
            d = p["delay"].get("rtt") if p["lost"] == "false" else None
            ref.append([round(sent, 4), round(d / 1e6, 4) if d else None, p["lost"]])
    except (OSError, KeyError, ValueError) as e:
        ref = {"error": repr(e)}
    res = dict(link=lane.link, config=lane.cfg, tool=tool, command=cmd, started=t0, seconds=round(t1 - t0, 3),
               exit=rc, stderr=err[-4000:], report=report, stdout=None if report else out[-4000:],
               irtt_interval=interval, irtt=ref, rate_changes=changes, capture_dropped=lost,
               reference=reduce(f"{tmp}/c.pcap", f"{tmp}/s.pcap", lane.server, t0),
               qdisc_before=before, qdisc_after=after)
    os.makedirs(os.path.dirname(outpath), exist_ok=True)
    with gzip.open(outpath + ".part", "wt") as h:
        json.dump(res, h, separators=(",", ":"))
    os.replace(outpath + ".part", outpath)
    shutil.rmtree(tmp, ignore_errors=True)
    return res


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--lane", type=int, required=True)
    a.add_argument("--links", required=True)
    a.add_argument("--tools", required=True)
    a.add_argument("--rounds", type=int, default=1)
    a.add_argument("--first", type=int, default=1)
    a.add_argument("--out", required=True)
    a.add_argument("--cpus", required=True, help="comma-separated CPUs used only by this lane")
    o = a.parse_args()
    cpus = [int(c) for c in o.cpus.split(",")]
    os.sched_setaffinity(0, cpus)  # inherited by every server, client and capture
    # An idle CPU in this VM wakes about 4.6 ms late, which would add false latency. A
    # lowest-priority busy loop keeps this lane's CPUs awake and yields to any real work.
    awake = [subprocess.Popen(["chrt", "-i", "0", "taskset", "-c", str(c), "sh", "-c", "while :; do :; done"])
             for c in cpus]
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    import random
    try:
        measure(o, random)
    finally:
        for p in awake:
            p.kill()


def measure(o, random):
    for link in o.links.split(","):
        lane = Lane(o.lane, link)
        try:
            lane.up(); lane.servers()
            for i in range(o.first, o.first + o.rounds):
                tools = o.tools.split(",")
                random.Random(f"{link}-{i}").shuffle(tools)  # recorded, repeatable order
                for tool in tools:
                    w = time.time()
                    path = f"{o.out}/{link}/{tool}-{i:02d}.json.gz"
                    if os.path.exists(path):  # resume after an interruption
                        continue
                    r = run(lane, tool, path)
                    print(f"{link} {tool} {i} exit={r['exit']} tool={r['seconds']:.1f}s total={time.time() - w:.1f}s "
                          f"json={r['report'] is not None} dropped={r['capture_dropped']} outside={len(r['reference']['outside'])}", flush=True)
        finally:
            lane.down()


if __name__ == "__main__":
    main()
