#!/usr/bin/env bash
# Stage 2 two-machine rehearsal client for `netspeed-cli --probe-url` (issue #147).
#
# Run this on the CLIENT machine. The Probe runs on a different machine on the same trusted
# private network and is started, stopped and restarted by the operator when prompted.
# Synthetic data only; no secrets; no public listener.
#
#   # on the Probe host (private LAN address, never a public one):
#   ./target/release/netspeed-probe --listen <PROBE_LAN_IP>:8787 --allow-non-loopback
#
#   # on the client:
#   bash scripts/probe-lan-rehearsal.sh http://<PROBE_LAN_IP>:8787 [EVIDENCE_DIR]
#
# Optional no-fallback capture (needs sudo, tcpdump): PROBE_CAPTURE_IFACE=en0 sudo -E bash ...
# Without it the "no other destination" row is reported NOT RUN, never PASS.
set -euo pipefail
umask 077
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
URL="${1:?usage: probe-lan-rehearsal.sh http://PROBE_LAN_IP:PORT [EVIDENCE_DIR]}"
EVIDENCE="${2:-probe-lan-evidence}"
case "$EVIDENCE" in /*) ;; *) EVIDENCE="$ROOT/$EVIDENCE" ;; esac
CLI="$ROOT/target/release/netspeed-cli"
[[ -x "$CLI" ]] || { echo "NOT RUN: build the release client first" >&2; exit 2; }
for tool in curl python3 shasum; do
  command -v "$tool" >/dev/null || { echo "NOT RUN: $tool is not installed" >&2; exit 2; }
done
HOSTPORT="${URL#http://}"
HOSTPORT="${HOSTPORT%%/*}"
PROBE_HOST="${HOSTPORT%%:*}"
mkdir -p "$EVIDENCE"
RESULTS=()
FAILED=0
CAPTURE_PID=""
record() { # NAME STATUS DETAIL
  RESULTS+=("| $1 | $2 | $3 |")
  echo "[$2] $1: $3"
  [[ "$2" == PASS || "$2" == "NOT RUN" ]] || FAILED=1
}
pause() { printf '\n>>> %s\n    Press Enter when done. ' "$1"; read -r _ </dev/tty; }
# shellcheck disable=SC2329  # invoked by the EXIT trap
cleanup() {
  [[ -n "$CAPTURE_PID" ]] && kill "$CAPTURE_PID" 2>/dev/null || true
  # The raw capture holds every packet on the interface, from every application.
  [[ -n "${RAW_DIR:-}" ]] && rm -rf "$RAW_DIR"
}
trap cleanup EXIT

measure() { # LABEL -> sets RC, writes $EVIDENCE/LABEL.json
  set +e
  "$CLI" --probe-url "$URL" --format json >"$EVIDENCE/$1.json" 2>"$EVIDENCE/$1.err"
  RC=$?
  set -e
}
# field FILE DOTTED.PATH [DIVISOR]: print a JSON value, optionally divided and rounded to 2 places.
field() {
  python3 -c '
import json, sys
value = json.load(open(sys.argv[1]))
for key in sys.argv[2].split("."):
    value = value[key]
print(round(value / float(sys.argv[3]), 2) if len(sys.argv) > 3 else value)
' "$EVIDENCE/$1.json" "$2" ${3:+"$3"}
}

# ---- environment -------------------------------------------------------------------
IFACE="$(route -n get "$PROBE_HOST" 2>/dev/null | awk "/interface:/{print \$2}" || true)"
{
  echo "date: $(date -u +%FT%TZ)"
  echo "client host: $(hostname) ($(uname -sm))"
  echo "client interface: ${IFACE:-unknown} $(ipconfig getifaddr "${IFACE:-en0}" 2>/dev/null || true)"
  echo "probe url: $URL"
  echo "git: $(git rev-parse HEAD) $(git status --porcelain | wc -l | tr -d ' ') uncommitted"
  echo "client sha256: $(shasum -a 256 "$CLI" | cut -d' ' -f1)"
  echo "client version: $("$CLI" --version)"
} | tee "$EVIDENCE/environment.txt"

case "$PROBE_HOST" in
  127.*|localhost) record "distinct host" FAIL "probe host $PROBE_HOST is loopback" ;;
  *) record "distinct host" PASS "client $(hostname) -> probe $PROBE_HOST via ${IFACE:-?}" ;;
esac

if [[ -n "${PROBE_CAPTURE_IFACE:-}" && "$(id -u)" == 0 ]]; then
  # pktap tags every packet with the sending process, so the check below can look at
  # netspeed-cli only and ignore every other application on the machine.
  RAW_DIR="$(mktemp -d "${TMPDIR:-/tmp}/probe-lan-raw.XXXXXX")"
  tcpdump -n -i "pktap,$PROBE_CAPTURE_IFACE" -k NP -w "$RAW_DIR/capture.pcapng" 2>/dev/null &
  CAPTURE_PID=$!
  sleep 1
fi

# ---- 1. identity and measurement ---------------------------------------------------
curl -s --max-time 5 --noproxy '*' "$URL/netspeed-probe/v1/identity" >"$EVIDENCE/identity.json" || true
echo "identity: $(cat "$EVIDENCE/identity.json")"
measure success-1
if [[ $RC == 0 ]] && [[ "$(field success-1 server.id)" == probe ]]; then
  record "measurement" PASS "ping $(field success-1 ping 1) ms; download $(field success-1 download 1000000) Mbit/s; upload $(field success-1 upload 1000000) Mbit/s; target $(field success-1 probe.url)"
else
  record "measurement" FAIL "exit $RC: $(head -c 200 "$EVIDENCE/success-1.err")"
fi

# ---- 2. stopped ---------------------------------------------------------------------
pause "STOP the Probe on $PROBE_HOST (Ctrl-C there)."
measure stopped
if [[ $RC == 69 ]]; then
  record "probe stopped" PASS "exit 69, no measurement: $(head -c 160 "$EVIDENCE/stopped.json" | tr -d '\n')"
else
  record "probe stopped" FAIL "expected exit 69, got $RC"
fi

# ---- 3. restarted -------------------------------------------------------------------
pause "START the Probe again on $PROBE_HOST with the same command."
measure restarted
if [[ $RC == 0 ]]; then
  record "probe restarted" PASS "download $(field restarted download 1000000) Mbit/s; upload $(field restarted upload 1000000) Mbit/s"
else
  record "probe restarted" FAIL "exit $RC"
fi

# ---- 4. wrong endpoint (a non-Probe HTTP server on this client) ----------------------
WORK="$(mktemp -d "${TMPDIR:-/tmp}/probe-lan.XXXXXX")"
python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$WORK" >"$WORK/log" 2>&1 &
WRONG_PID=$!
WRONG_PORT=""
for _ in 1 2 3 4 5 6 7 8 9 10; do
  WRONG_PORT="$(sed -n 's/.*port \([0-9][0-9]*\).*/\1/p' "$WORK/log" | head -1)"
  [[ -n "$WRONG_PORT" ]] && break
  sleep 0.5
done
[[ -n "$WRONG_PORT" ]] || { echo "NOT RUN: could not start the stand-in HTTP server" >&2; exit 2; }
set +e
"$CLI" --probe-url "http://127.0.0.1:$WRONG_PORT" --format json >"$EVIDENCE/wrong.json" 2>"$EVIDENCE/wrong.err"
RC=$?
set -e
kill "$WRONG_PID" 2>/dev/null || true
rm -rf "$WORK"
if [[ $RC == 69 ]]; then record "wrong endpoint" PASS "non-Probe HTTP server on 127.0.0.1:$WRONG_PORT: exit 69, $(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["error"]["message"][:110])' "$EVIDENCE/wrong.json")"; else record "wrong endpoint" FAIL "expected exit 69, got $RC"; fi

# ---- 5. bounded traffic and no other destination -----------------------------------
LIMIT="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["limits"]["max_total_bytes"])' "$EVIDENCE/identity.json" 2>/dev/null || echo "")"
if [[ -n "$LIMIT" ]]; then
  record "bounded traffic" PASS "Probe advertises max_total_bytes=$LIMIT; client terminated by $(field success-1 termination_reason)"
else
  record "bounded traffic" FAIL "no limits in identity"
fi

if [[ -n "$CAPTURE_PID" ]]; then
  sleep 1; kill "$CAPTURE_PID" 2>/dev/null || true; CAPTURE_PID=""
  sleep 1
  # Stream the text dump into the analyzer; only the per-address counts reach the evidence.
  set +e
  tcpdump -n -k NP -r "$RAW_DIR/capture.pcapng" 2>/dev/null | python3 -c '
import re, sys
seen = {}
for line in sys.stdin:
    if "proc netspeed-cl" not in line:
        continue
    match = re.search(r"\s(\S+) > (\S+?):", line)
    if not match:
        continue
    for endpoint in match.groups():
        host = endpoint.rsplit(".", 1)[0] if re.search(r"\.\d+$", endpoint) else endpoint
        seen[host] = seen.get(host, 0) + 1
for host, count in sorted(seen.items()):
    print(host, count)
' >"$EVIDENCE/destinations.txt"
  set -e
  cat "$EVIDENCE/destinations.txt"
  CLIENT_IP="$(ipconfig getifaddr "${IFACE:-en1}" 2>/dev/null || true)"
  OTHER="$(awk '{print $1}' "$EVIDENCE/destinations.txt" | rg -vx "$PROBE_HOST|$CLIENT_IP" || true)"
  if [[ ! -s "$EVIDENCE/destinations.txt" ]]; then
    record "no other destination" FAIL "capture saw no netspeed-cli packets (process tagging failed)"
  elif [[ -z "$OTHER" ]]; then
    record "no other destination" PASS "all netspeed-cli packets on $PROBE_CAPTURE_IFACE were between $CLIENT_IP and $PROBE_HOST"
  else
    record "no other destination" FAIL "netspeed-cli also used: $(tr '\n' ' ' <<<"$OTHER")"
  fi
  rm -rf "$RAW_DIR"; RAW_DIR=""
else
  record "no other destination" "NOT RUN" "no packet capture (set PROBE_CAPTURE_IFACE and run with sudo)"
fi

{
  echo "| Check | Result | Detail |"
  echo "|---|---|---|"
  printf '%s\n' "${RESULTS[@]}"
} | tee "$EVIDENCE/summary.md"
# Under sudo the evidence is created by root; hand it back to the person who ran sudo.
if [[ "$(id -u)" == 0 && -n "${SUDO_USER:-}" ]]; then chown -R "$SUDO_USER" "$EVIDENCE"; fi
exit "$FAILED"
