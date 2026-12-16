#!/usr/bin/env python3
"""Delayed-handshake check: develop vs fix, raw TCP, via a delaying proxy.

The proxy holds the first server->client bytes of every connection (the HELLO)
by D ms. Each build is compared with itself at D=0, so proxy speed cancels out.
"""
import asyncio, json, os, statistics, subprocess, sys, threading, time

DEV = "~/netspeed-cli/target/release/netspeed-cli"
FIX = "~/netspeed-cli-rawclock/target/release/netspeed-cli"
BENCH = "~/netspeed-cli-rawclock/target/release/examples/bench_server"
BACK, FRONT = 8081, 9090
DELAYS_MS = [0, 150, 400]
REPS = 5
OUT = sys.argv[1]

delay_s = 0.0


async def pipe(r, w, first_delay):
    first = True
    try:
        while True:
            data = await r.read(256 * 1024)
            if not data:
                break
            if first and first_delay:
                await asyncio.sleep(delay_s)
            first = False
            w.write(data)
            await w.drain()
    except (ConnectionError, asyncio.CancelledError):
        pass
    finally:
        try:
            w.close()
        except Exception:
            pass


async def handle(cr, cw):
    try:
        br, bw = await asyncio.open_connection("127.0.0.1", BACK)
    except OSError:
        cw.close()
        return
    await asyncio.gather(pipe(cr, bw, False), pipe(br, cw, True))


def run_proxy():
    loop = asyncio.new_event_loop()
    asyncio.set_event_loop(loop)
    server = loop.run_until_complete(asyncio.start_server(handle, "127.0.0.1", FRONT))
    loop.run_forever()


def one(binary):
    cmd = [binary, "--server-url", f"http://127.0.0.1:{FRONT}", "--protocol", "raw",
           "--duration", "5s", "--single", "--format", "json", "--no-history"]
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    j = json.loads(p.stdout)
    return {
        "dl_avg": j["download_avg_bps"], "ul_avg": j["upload_avg_bps"],
        "dl_sus": j.get("download_sustained_bps"), "ul_sus": j.get("upload_sustained_bps"),
        "dl_n": j.get("download_sample_count"), "ul_n": j.get("upload_sample_count"),
        "dl_reason": j.get("download_termination_reason"), "ul_reason": j.get("upload_termination_reason"),
        "transport": j["transport"],
    }


def main():
    global delay_s
    srv = subprocess.Popen([BENCH, f"127.0.0.1:{BACK}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    threading.Thread(target=run_proxy, daemon=True).start()
    time.sleep(1)
    rows = []
    try:
        for d in DELAYS_MS:
            delay_s = d / 1000
            for rep in range(REPS):
                order = [("dev", DEV), ("fix", FIX)] if rep % 2 == 0 else [("fix", FIX), ("dev", DEV)]
                for name, b in order:
                    r = one(b)
                    r.update(build=name, delay_ms=d, rep=rep)
                    rows.append(r)
                    print(name, d, rep, round(r["dl_avg"] / 1e6), round(r["ul_avg"] / 1e6), r["dl_reason"], flush=True)
    finally:
        srv.terminate()
        json.dump(rows, open(OUT, "w"), indent=1)

    print("\nMedian average Mbit/s, ratio to the same build at D=0")
    for key in ("dl_avg", "ul_avg"):
        print(key)
        base = {}
        for name in ("dev", "fix"):
            base[name] = statistics.median(r[key] for r in rows if r["build"] == name and r["delay_ms"] == 0)
        for d in DELAYS_MS:
            line = f"  D={d:>3} ms"
            for name in ("dev", "fix"):
                v = [r[key] for r in rows if r["build"] == name and r["delay_ms"] == d]
                m = statistics.median(v)
                line += f" | {name}: {m / 1e6:8.0f} ({m / base[name]:.3f}; {min(v) / base[name]:.3f}-{max(v) / base[name]:.3f})"
            print(line)


main()
