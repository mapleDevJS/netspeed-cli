#!/usr/bin/env bash
#
# OPTIONAL, NON-COMMERCIAL RESEARCH USE ONLY.
#
# Runs the official Ookla Speedtest CLI (`speedtest`) so a result can be put next
# to a netspeed-cli run on the same link. The Ookla CLI is licensed by Ookla under
# its own EULA and terms of use, which restrict commercial use and redistribution.
# You are responsible for reading and following them.
#
#   * Do not bundle, publish or ship this output as part of a commercial product,
#     package, release artifact or marketing material.
#   * Output goes to benchmarks/results/ookla/, which is git-ignored and excluded
#     from `cargo package`. Do not force-add it.
#   * Ookla measures the Internet path to an Ookla-chosen server, not a link you
#     control. It is NOT directly comparable with the loopback or LAN iperf3 run;
#     compare netspeed-cli and Ookla against a real server only, on the same WAN
#     link and at about the same time.
#   * Nothing here establishes that netspeed-cli matches Ookla.
#
# Required:  OOKLA_RESEARCH=1  (an explicit acknowledgement of the above)
# Optional:  RUNS (default 3), SERVER_ID (pin one speedtest.net server),
#            RESULTS_ROOT, NETSPEED (path to the netspeed-cli binary)
#
# This script contacts speedtest.net servers and sends your public IP to Ookla.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUNS="${RUNS:-3}"
RESULTS_ROOT="${RESULTS_ROOT:-${ROOT}/benchmarks/results}"
NETSPEED="${NETSPEED:-${ROOT}/target/release/netspeed-cli}"

die() {
    echo "ookla.sh: $*" >&2
    exit 1
}

if [[ "${OOKLA_RESEARCH:-0}" != 1 ]]; then
    cat >&2 <<'EOF'
ookla.sh is disabled by default.

The Ookla Speedtest CLI is licensed for non-commercial use only. Read its EULA, then
re-run with OOKLA_RESEARCH=1 to confirm this is non-commercial research and that the
output will not be bundled into any commercial artifact.
EOF
    exit 2
fi

command -v speedtest >/dev/null 2>&1 || die "the official Ookla 'speedtest' binary is not installed"
# Capture first: `grep -q` in a pipeline can SIGPIPE the writer under pipefail.
version_text="$(speedtest --version 2>&1 || true)"
version_lower="$(printf '%s' "${version_text}" | tr '[:upper:]' '[:lower:]')"
if [[ "${version_lower}" != *ookla* ]]; then
    die "'speedtest' on PATH is not the official Ookla CLI (the open-source speedtest-cli is a different tool)"
fi
[[ -x "${NETSPEED}" ]] || die "netspeed-cli binary not found at ${NETSPEED}; build it with cargo build --release"
if [[ ! "${RUNS}" =~ ^[0-9]+$ ]] || ((RUNS < 1)); then
    die "RUNS must be a positive integer"
fi

OUT="${RESULTS_ROOT}/ookla/$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "${OUT}"
cat >"${OUT}/NOTICE.txt" <<'EOF'
NON-COMMERCIAL RESEARCH USE ONLY.
Contains output of the Ookla Speedtest CLI, which is subject to Ookla's EULA.
Do not include this directory in any commercial artifact, package or release.
Ookla results are measured against an Internet server and are not comparable with
loopback or LAN iperf3 results.
EOF

server_args=()
netspeed_server_args=()
if [[ -n "${SERVER_ID:-}" ]]; then
    server_args=(--server-id "${SERVER_ID}")
    netspeed_server_args=(--server "${SERVER_ID}")
fi

for ((i = 1; i <= RUNS; i++)); do
    echo "==> Run ${i}/${RUNS}: Ookla speedtest"
    speedtest --accept-license --accept-gdpr --format=json "${server_args[@]}" \
        >"${OUT}/ookla-${i}.json" 2>"${OUT}/ookla-${i}.err" ||
        echo "    Ookla run ${i} failed (see ${OUT}/ookla-${i}.err)" >&2

    echo "==> Run ${i}/${RUNS}: netspeed-cli (HTTP, default policy)"
    "${NETSPEED}" "${netspeed_server_args[@]}" --format json --no-history --no-live-ui \
        >"${OUT}/netspeed-${i}.json" 2>"${OUT}/netspeed-${i}.err" ||
        echo "    netspeed-cli run ${i} failed (see ${OUT}/netspeed-${i}.err)" >&2
done

echo "==> Raw data in ${OUT} (non-commercial research use only; see NOTICE.txt)"
