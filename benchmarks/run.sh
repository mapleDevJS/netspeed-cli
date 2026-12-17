#!/usr/bin/env bash
#
# Compare netspeed-cli with iperf3 on one controlled link.
#
# Per run it measures, in this order and never concurrently (tools interleaved):
#   1. iperf3 download   (iperf3 -R: server sends, client receives)
#   2. netspeed-cli      (--protocol raw, download then upload, same host)
#   3. iperf3 upload     (client sends, server receives)
#
# Raw data, the environment and a summary are written to
# benchmarks/results/<UTC timestamp>/. See benchmarks/README.md.
#
# Environment (all optional):
#   HOST           server to measure                       (default 127.0.0.1)
#   RUNS           repetitions, at least 3 for a claim     (default 3)
#   DURATION       seconds per phase, 1-120                (default 30)
#   IPERF_PORT     iperf3 server port                      (default 5201)
#   NS_PORT        bench_server port (HTTP + raw TCP)      (default 8080)
#   IPERF_OMIT     iperf3 -O warm-up seconds               (default 0)
#   NS_PROTOCOL    netspeed-cli --protocol: raw | http | auto (default raw).
#                  Use http to quantify the HTTP transport overhead.
#   NS_SINGLE      1 = pass --single to netspeed-cli (one TCP connection per
#                  direction)                              (default 0: its default,
#                  4 streams). Pair it with IPERF_STREAMS so both tools use the
#                  same number of connections.
#   IPERF_STREAMS  iperf3 -P parallel streams              (default 1, iperf3's default)
#   START_SERVERS  1 = start iperf3 -s and bench_server here (default: 1 for a
#                  local HOST, 0 otherwise: start them on HOST yourself)
#   BUILD          0 = skip cargo build                    (default 1)
#   LINK_DESC      free-text link description. Required for a published result.
#   LINK_SPEED_MBPS, NIC, MTU, SHAPING   override auto-detected link details
#   RESULTS_ROOT   output root                             (default benchmarks/results)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HOST="${HOST:-127.0.0.1}"
RUNS="${RUNS:-3}"
DURATION="${DURATION:-30}"
IPERF_PORT="${IPERF_PORT:-5201}"
NS_PORT="${NS_PORT:-8080}"
IPERF_OMIT="${IPERF_OMIT:-0}"
NS_PROTOCOL="${NS_PROTOCOL:-raw}"
NS_SINGLE="${NS_SINGLE:-0}"
IPERF_STREAMS="${IPERF_STREAMS:-1}"
BUILD="${BUILD:-1}"
RESULTS_ROOT="${RESULTS_ROOT:-${ROOT}/benchmarks/results}"

case "${HOST}" in
    127.* | localhost | ::1) is_local=1 ;;
    *) is_local=0 ;;
esac
START_SERVERS="${START_SERVERS:-${is_local}}"

die() {
    echo "run.sh: $*" >&2
    exit 1
}

require() {
    command -v "$1" >/dev/null 2>&1 || die "missing dependency: $1 ($2)"
}

is_int() {
    [[ "$1" =~ ^[0-9]+$ ]]
}

if ! is_int "${RUNS}" || ((RUNS < 1)); then
    die "RUNS must be a positive integer"
fi
if ! is_int "${DURATION}" || ((DURATION < 1 || DURATION > 120)); then
    die "DURATION must be 1-120 seconds (netspeed-cli caps a phase at 120 s)"
fi
if ! is_int "${IPERF_OMIT}"; then
    die "IPERF_OMIT must be a non-negative integer"
fi
if ! is_int "${IPERF_STREAMS}" || ((IPERF_STREAMS < 1)); then
    die "IPERF_STREAMS must be a positive integer"
fi
case "${NS_SINGLE}" in
    0 | 1) ;;
    *) die "NS_SINGLE must be 0 or 1" ;;
esac
if ! is_int "${IPERF_PORT}" || ! is_int "${NS_PORT}"; then
    die "ports must be integers"
fi
case "${NS_PROTOCOL}" in
    raw | http | auto) ;;
    *) die "NS_PROTOCOL must be raw, http or auto" ;;
esac

require iperf3 "install iperf3, for example: apt install iperf3 / brew install iperf3"
require python3 "needed for compare.py and metadata"
if [[ "${BUILD}" == 1 ]]; then
    require cargo "needed to build netspeed-cli"
fi

if ((RUNS < 3)); then
    echo "warning: RUNS=${RUNS}. Fewer than 3 runs is a smoke test, not a result." >&2
fi
if [[ -z "${LINK_DESC:-}" ]]; then
    echo "warning: LINK_DESC is empty. Describe the link (for example 'loopback' or" >&2
    echo "         '1GbE LAN, Cat6, one switch') or the result is not publishable." >&2
fi

if [[ "${BUILD}" == 1 ]]; then
    echo "==> Building netspeed-cli and bench_server (release)"
    (cd "${ROOT}" && cargo build --release --locked --bin netspeed-cli --example bench_server)
fi
NETSPEED="${NETSPEED:-${ROOT}/target/release/netspeed-cli}"
BENCH_SERVER="${BENCH_SERVER:-${ROOT}/target/release/examples/bench_server}"
[[ -x "${NETSPEED}" ]] || die "netspeed-cli binary not found at ${NETSPEED}"

RUN_ID="$(date -u +%Y%m%dT%H%M%SZ)"
OUT="${RESULTS_ROOT}/${RUN_ID}"
mkdir -p "${OUT}"
echo "==> Results: ${OUT}"

pids=()
cleanup() {
    local pid
    # Only stop processes this script started.
    for pid in "${pids[@]:-}"; do
        [[ -n "${pid}" ]] && kill "${pid}" 2>/dev/null || true
    done
}
trap cleanup EXIT INT TERM

wait_for_port() {
    local host="$1" port="$2" i
    for ((i = 0; i < 100; i++)); do
        if (exec 3<>"/dev/tcp/${host}/${port}") 2>/dev/null; then
            return 0
        fi
        sleep 0.1
    done
    return 1
}

if [[ "${START_SERVERS}" == 1 ]]; then
    [[ -x "${BENCH_SERVER}" ]] || die "bench_server not found at ${BENCH_SERVER}"
    echo "==> Starting iperf3 server on :${IPERF_PORT} and bench_server on :${NS_PORT}"
    iperf3 -s -p "${IPERF_PORT}" >"${OUT}/iperf3-server.log" 2>&1 &
    pids+=("$!")
    "${BENCH_SERVER}" "${HOST}:${NS_PORT}" >"${OUT}/bench-server.log" 2>&1 &
    pids+=("$!")
fi
wait_for_port "${HOST}" "${IPERF_PORT}" || die "no iperf3 server answering on ${HOST}:${IPERF_PORT}"
wait_for_port "${HOST}" "${NS_PORT}" || die "no bench_server answering on ${HOST}:${NS_PORT}"

echo "==> Recording environment"
HOST="${HOST}" RUNS="${RUNS}" DURATION="${DURATION}" IPERF_OMIT="${IPERF_OMIT}" \
    IPERF_PORT="${IPERF_PORT}" NS_PORT="${NS_PORT}" START_SERVERS="${START_SERVERS}" \
    NS_PROTOCOL="${NS_PROTOCOL}" NS_SINGLE="${NS_SINGLE}" IPERF_STREAMS="${IPERF_STREAMS}" \
    NETSPEED="${NETSPEED}" ROOT="${ROOT}" python3 - "${OUT}/meta.json" <<'PY'
import json, os, platform, re, subprocess, sys, datetime

def run(*cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""

def first(*values):
    return next((v for v in values if v), "unknown")

host = os.environ["HOST"]
nic = mtu = speed = ""
if sys.platform.startswith("linux"):
    route = run("ip", "route", "get", host)
    match = re.search(r"\bdev (\S+)", route)
    nic = match.group(1) if match else ""
    if nic:
        try:
            mtu = open(f"/sys/class/net/{nic}/mtu").read().strip()
        except OSError:
            pass
        try:
            value = int(open(f"/sys/class/net/{nic}/speed").read().strip())
            speed = str(value) if value > 0 else ""
        except (OSError, ValueError):
            pass
    qdisc = run("tc", "qdisc", "show", "dev", nic) if nic else ""
elif sys.platform == "darwin":
    route = run("route", "-n", "get", host)
    match = re.search(r"interface: (\S+)", route)
    nic = match.group(1) if match else ""
    info = run("ifconfig", nic) if nic else ""
    match = re.search(r"mtu (\d+)", info)
    mtu = match.group(1) if match else ""
    qdisc = ""
else:
    qdisc = ""

cpu = platform.processor()
if sys.platform.startswith("linux"):
    match = re.search(r"model name\s*:\s*(.+)", run("cat", "/proc/cpuinfo"))
    cpu = match.group(1) if match else cpu
elif sys.platform == "darwin":
    cpu = run("sysctl", "-n", "machdep.cpu.brand_string") or cpu

meta = {
    "schema": "netspeed-benchmark-meta/1",
    "started_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "link_description": first(os.environ.get("LINK_DESC")),
    "target_host": host,
    "servers_started_by_script": os.environ["START_SERVERS"] == "1",
    "nic": first(os.environ.get("NIC"), nic),
    "mtu": first(os.environ.get("MTU"), mtu),
    "link_speed_mbps": first(os.environ.get("LINK_SPEED_MBPS"), speed),
    "traffic_shaping": first(os.environ.get("SHAPING"), qdisc or "none recorded"),
    "client_os": f"{platform.system()} {platform.release()} {platform.machine()}",
    "client_cpu": first(cpu),
    "iperf3_version": (run("iperf3", "--version").splitlines() or [""])[0],
    "netspeed_cli_version": run(os.environ["NETSPEED"], "--version"),
    "netspeed_cli_commit": run("git", "-C", os.environ["ROOT"], "rev-parse", "--short", "HEAD"),
    "git_tree_dirty": bool(run("git", "-C", os.environ["ROOT"], "status", "--porcelain")),
    "runs": int(os.environ["RUNS"]),
    "phase_seconds": int(os.environ["DURATION"]),
    "iperf3_omit_seconds": int(os.environ["IPERF_OMIT"]),
    "iperf3_port": int(os.environ["IPERF_PORT"]),
    "bench_server_port": int(os.environ["NS_PORT"]),
    "netspeed_protocol_requested": os.environ["NS_PROTOCOL"],
    "netspeed_single_connection": os.environ["NS_SINGLE"] == "1",
    "iperf3_parallel_streams": int(os.environ["IPERF_STREAMS"]),
    "netspeed_command": f"netspeed-cli --server-url http://{host}:{os.environ['NS_PORT']} "
                        f"--protocol {os.environ['NS_PROTOCOL']} --duration {os.environ['DURATION']}s "
                        + ("--single " if os.environ["NS_SINGLE"] == "1" else "")
                        + "--format json --no-history",
}
with open(sys.argv[1], "w") as handle:
    json.dump(meta, handle, indent=2, sort_keys=True)
    handle.write("\n")
PY

# Run one measured command with stdout/stderr sent to files, and append its UTC start
# and end time, exit code and exact command line to ${OUT}/run.log.
run_logged() {
    local out="$1" err="$2" start end rc=0
    shift 2
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    "$@" >"${out}" 2>"${err}" || rc=$?
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    printf '%s\t%s\texit=%d\t%s\n' "${start}" "${end}" "${rc}" "$*" >>"${OUT}/run.log"
    return "${rc}"
}
printf 'start_utc\tend_utc\texit\tcommand (stdout -> *.json, stderr -> *.err)\n' >"${OUT}/run.log"

ns_single_args=()
if [[ "${NS_SINGLE}" == 1 ]]; then
    ns_single_args=(--single)
fi

failures=0
for ((i = 1; i <= RUNS; i++)); do
    echo "==> Run ${i}/${RUNS}: iperf3 download"
    run_logged "${OUT}/iperf3-download-${i}.json" "${OUT}/iperf3-download-${i}.err" \
        iperf3 -c "${HOST}" -p "${IPERF_PORT}" -t "${DURATION}" -P "${IPERF_STREAMS}" -O "${IPERF_OMIT}" -R -J ||
        { echo "    iperf3 download run ${i} failed (see ${OUT}/iperf3-download-${i}.err)" >&2; failures=$((failures + 1)); }

    echo "==> Run ${i}/${RUNS}: netspeed-cli (--protocol ${NS_PROTOCOL}, ${DURATION}s per direction)"
    run_logged "${OUT}/netspeed-${i}.json" "${OUT}/netspeed-${i}.err" \
        "${NETSPEED}" --server-url "http://${HOST}:${NS_PORT}" --protocol "${NS_PROTOCOL}" \
        --duration "${DURATION}s" ${ns_single_args[@]+"${ns_single_args[@]}"} --format json --no-history --no-live-ui ||
        { echo "    netspeed-cli run ${i} failed (see ${OUT}/netspeed-${i}.err)" >&2; failures=$((failures + 1)); }

    echo "==> Run ${i}/${RUNS}: iperf3 upload"
    run_logged "${OUT}/iperf3-upload-${i}.json" "${OUT}/iperf3-upload-${i}.err" \
        iperf3 -c "${HOST}" -p "${IPERF_PORT}" -t "${DURATION}" -P "${IPERF_STREAMS}" -O "${IPERF_OMIT}" -J ||
        { echo "    iperf3 upload run ${i} failed (see ${OUT}/iperf3-upload-${i}.err)" >&2; failures=$((failures + 1)); }
done

echo "==> Summarizing"
python3 "${ROOT}/benchmarks/compare.py" "${OUT}"

echo "==> Raw data and summary are in ${OUT}"
if ((failures > 0)); then
    echo "run.sh: ${failures} measurement(s) failed; the summary says so. Do not publish without rerunning." >&2
    exit 1
fi
