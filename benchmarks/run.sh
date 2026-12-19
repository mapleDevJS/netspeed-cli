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
#   NS_TARGET      what netspeed-cli measures: bench (bench_server via --server-url,
#                  the default) or probe (a running netspeed-probe via --probe-url,
#                  issue #247). probe needs a distinct, non-loopback HOST, forces
#                  --protocol http, never starts servers for netspeed-cli, and records
#                  the Probe identity and emitted methodology_version in meta.json.
#   NS_PROTOCOL    netspeed-cli --protocol: raw | http | auto (default raw; http when
#                  NS_TARGET=probe). Use http to quantify the HTTP transport overhead.
#   PROBE_PORT     netspeed-probe port, NS_TARGET=probe only    (default 8787)
#   PROBE_ARGS     the netspeed-probe flags used on the Probe host (free text, recorded
#                  in meta.json; the script cannot see them). Record --max-total-bytes.
#   NS_UNLIMITED_BYTES  1 = pass --unlimited-bytes true so the phase ends on --duration
#                  and not on the 256 MiB client cap       (default 0)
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
NS_TARGET="${NS_TARGET:-bench}"
case "${NS_TARGET}" in
    bench) NS_PROTOCOL="${NS_PROTOCOL:-raw}" ;;
    probe) NS_PROTOCOL="${NS_PROTOCOL:-http}" ;;
esac
PROBE_PORT="${PROBE_PORT:-8787}"
PROBE_ARGS="${PROBE_ARGS:-}"
NS_UNLIMITED_BYTES="${NS_UNLIMITED_BYTES:-0}"
NS_SINGLE="${NS_SINGLE:-0}"
IPERF_STREAMS="${IPERF_STREAMS:-1}"
BUILD="${BUILD:-1}"
RESULTS_ROOT="${RESULTS_ROOT:-${ROOT}/benchmarks/results}"

case "${HOST}" in
    127.* | localhost | ::1) is_local=1 ;;
    *) is_local=0 ;;
esac
START_SERVERS="${START_SERVERS:-${is_local}}"
if [[ "${NS_TARGET}" == probe ]]; then
    START_SERVERS=0 # the Probe and iperf3 run on the other host, started by the operator
fi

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
case "${NS_TARGET}" in
    bench) ;;
    probe)
        [[ "${NS_PROTOCOL}" == http ]] || die "NS_TARGET=probe requires NS_PROTOCOL=http"
        [[ "${is_local}" == 0 ]] || die "NS_TARGET=probe needs a distinct, non-loopback HOST (issue #247)"
        is_int "${PROBE_PORT}" || die "PROBE_PORT must be an integer"
        ;;
    *) die "NS_TARGET must be bench or probe" ;;
esac
case "${NS_UNLIMITED_BYTES}" in
    0 | 1) ;;
    *) die "NS_UNLIMITED_BYTES must be 0 or 1" ;;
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
if [[ "${NS_TARGET}" == probe ]]; then
    wait_for_port "${HOST}" "${PROBE_PORT}" || die "no netspeed-probe answering on ${HOST}:${PROBE_PORT}"
else
    wait_for_port "${HOST}" "${NS_PORT}" || die "no bench_server answering on ${HOST}:${NS_PORT}"
fi

echo "==> Recording environment"
HOST="${HOST}" RUNS="${RUNS}" DURATION="${DURATION}" IPERF_OMIT="${IPERF_OMIT}" \
    IPERF_PORT="${IPERF_PORT}" NS_PORT="${NS_PORT}" START_SERVERS="${START_SERVERS}" \
    NS_PROTOCOL="${NS_PROTOCOL}" NS_TARGET="${NS_TARGET}" PROBE_PORT="${PROBE_PORT}" \
    PROBE_ARGS="${PROBE_ARGS}" NS_UNLIMITED_BYTES="${NS_UNLIMITED_BYTES}" NS_SINGLE="${NS_SINGLE}" IPERF_STREAMS="${IPERF_STREAMS}" \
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
    "netspeed_target": os.environ["NS_TARGET"],
    "probe_port": int(os.environ["PROBE_PORT"]),
    "probe_args": os.environ["PROBE_ARGS"] or "not recorded",
    "netspeed_unlimited_bytes": os.environ["NS_UNLIMITED_BYTES"] == "1",
    "netspeed_protocol_requested": os.environ["NS_PROTOCOL"],
    "netspeed_single_connection": os.environ["NS_SINGLE"] == "1",
    "iperf3_parallel_streams": int(os.environ["IPERF_STREAMS"]),
    "netspeed_command": ("netspeed-cli --probe-url http://" + f"{host}:{os.environ['PROBE_PORT']}"
                         if os.environ["NS_TARGET"] == "probe"
                         else f"netspeed-cli --server-url http://{host}:{os.environ['NS_PORT']} "
                              f"--protocol {os.environ['NS_PROTOCOL']}")
                        + f" --duration {os.environ['DURATION']}s "
                        + ("--single " if os.environ["NS_SINGLE"] == "1" else "")
                        + ("--unlimited-bytes true " if os.environ["NS_UNLIMITED_BYTES"] == "1" else "")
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
    ns_single_args+=(--single)
fi
if [[ "${NS_UNLIMITED_BYTES}" == 1 ]]; then
    ns_single_args+=(--unlimited-bytes true)
fi
if [[ "${NS_TARGET}" == probe ]]; then
    ns_target_args=(--probe-url "http://${HOST}:${PROBE_PORT}")
else
    ns_target_args=(--server-url "http://${HOST}:${NS_PORT}" --protocol "${NS_PROTOCOL}")
fi

failures=0
for ((i = 1; i <= RUNS; i++)); do
    echo "==> Run ${i}/${RUNS}: iperf3 download"
    run_logged "${OUT}/iperf3-download-${i}.json" "${OUT}/iperf3-download-${i}.err" \
        iperf3 -c "${HOST}" -p "${IPERF_PORT}" -t "${DURATION}" -P "${IPERF_STREAMS}" -O "${IPERF_OMIT}" -R -J ||
        { echo "    iperf3 download run ${i} failed (see ${OUT}/iperf3-download-${i}.err)" >&2; failures=$((failures + 1)); }

    echo "==> Run ${i}/${RUNS}: netspeed-cli (--protocol ${NS_PROTOCOL}, ${DURATION}s per direction)"
    run_logged "${OUT}/netspeed-${i}.json" "${OUT}/netspeed-${i}.err" \
        "${NETSPEED}" "${ns_target_args[@]}" \
        --duration "${DURATION}s" ${ns_single_args[@]+"${ns_single_args[@]}"} --format json --no-history --no-live-ui ||
        { echo "    netspeed-cli run ${i} failed (see ${OUT}/netspeed-${i}.err)" >&2; failures=$((failures + 1)); }

    echo "==> Run ${i}/${RUNS}: iperf3 upload"
    run_logged "${OUT}/iperf3-upload-${i}.json" "${OUT}/iperf3-upload-${i}.err" \
        iperf3 -c "${HOST}" -p "${IPERF_PORT}" -t "${DURATION}" -P "${IPERF_STREAMS}" -O "${IPERF_OMIT}" -J ||
        { echo "    iperf3 upload run ${i} failed (see ${OUT}/iperf3-upload-${i}.err)" >&2; failures=$((failures + 1)); }
done

if [[ "${NS_TARGET}" == probe ]]; then
    echo "==> Recording emitted methodology_version and Probe identity"
    python3 - "${OUT}" <<'PY'
import glob, json, sys
out = sys.argv[1]
versions, probes = set(), set()
for path in sorted(glob.glob(f"{out}/netspeed-*.json")):
    try:
        doc = json.load(open(path))
    except (OSError, ValueError):
        continue
    if doc.get("methodology_version"):
        versions.add(doc["methodology_version"])
    probe = doc.get("probe") or {}
    if probe:
        probes.add((probe.get("version"), probe.get("api_version")))
meta_path = f"{out}/meta.json"
meta = json.load(open(meta_path))
meta["methodology_versions_emitted"] = sorted(versions) or ["none emitted"]
meta["probe_versions_seen"] = [{"version": v, "api_version": a} for v, a in sorted(probes, key=str)]
with open(meta_path, "w") as handle:
    json.dump(meta, handle, indent=2, sort_keys=True)
    handle.write("\n")
PY
fi

echo "==> Summarizing"
python3 "${ROOT}/benchmarks/compare.py" "${OUT}"

echo "==> Raw data and summary are in ${OUT}"
if ((failures > 0)); then
    echo "run.sh: ${failures} measurement(s) failed; the summary says so. Do not publish without rerunning." >&2
    exit 1
fi
