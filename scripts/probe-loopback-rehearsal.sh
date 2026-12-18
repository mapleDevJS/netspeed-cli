#!/usr/bin/env bash
# Stage 1 loopback rehearsal for `netspeed-cli --probe-url` and `netspeed-probe` (issue #147).
#
# Runs the real client and Probe release builds together on one Linux machine. After the
# build, every measurement process runs inside a new network namespace whose only
# interface is loopback, and `strace` records every connect/send attempt of the real
# client so "no unrelated DNS or connection" is shown by attempts, not only by a blocked
# network. Synthetic data only; no secrets; no public listener.
#
#   cargo build --locked --release -p netspeed-cli -p netspeed-probe
#   sudo bash scripts/probe-loopback-rehearsal.sh [EVIDENCE_DIR]   # default: probe-evidence
#
# Needs: root (network namespace), strace, python3, curl, iproute2.
# PROBE_REHEARSAL_DEV=1 skips isolation and strace to debug scenario logic on a laptop; it
# is not evidence of anything and always ends with a NOT RUN note.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
ROOT="$PWD"
EVIDENCE="${1:-probe-evidence}"
case "$EVIDENCE" in /*) ;; *) EVIDENCE="$ROOT/$EVIDENCE" ;; esac
DEV="${PROBE_REHEARSAL_DEV:-0}"

if [[ "${PROBE_REHEARSAL_INNER:-0}" != 1 && "$DEV" != 1 ]]; then
  [[ "$(uname -s)" == Linux ]] || { echo "NOT RUN: the isolated rehearsal needs Linux" >&2; exit 2; }
  [[ "$(id -u)" == 0 ]] || { echo "NOT RUN: run as root (sudo) to create the network namespace" >&2; exit 2; }
  for tool in unshare strace python3 curl ip ss; do
    command -v "$tool" >/dev/null || { echo "NOT RUN: $tool is not installed" >&2; exit 2; }
  done
  mkdir -p "$EVIDENCE"
  exec unshare --net env PROBE_REHEARSAL_INNER=1 bash "${BASH_SOURCE[0]}" "$EVIDENCE"
fi

CLI="$ROOT/target/release/netspeed-cli"
PROBE="$ROOT/target/release/netspeed-probe"
[[ -x "$CLI" && -x "$PROBE" ]] || { echo "NOT RUN: build both release binaries first" >&2; exit 2; }
mkdir -p "$EVIDENCE"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/probe-rehearsal.XXXXXX")"
PIDS=()
# shellcheck disable=SC2329  # invoked by the EXIT trap
cleanup() {
  for pid in "${PIDS[@]:-}"; do [[ -n "$pid" ]] && kill "$pid" 2>/dev/null || true; done
  rm -rf "$WORK"
}
trap cleanup EXIT

RESULTS=()
FAILED=0
record() { # NAME STATUS DETAIL
  RESULTS+=("| $1 | $2 | $3 |")
  echo "[$2] $1: $3"
  [[ "$2" == PASS ]] || FAILED=1
}

free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }

# ---- isolation evidence ------------------------------------------------------------
if [[ "$DEV" != 1 ]]; then
  ip link set lo up
  {
    echo "# interfaces"; ip -br addr
    echo "# IPv4 routes (empty means no route off this host)"; ip route
    echo "# IPv6 routes"; ip -6 route
  } > "$EVIDENCE/netns.txt"
  if timeout 5 bash -c 'exec 3<>/dev/tcp/1.1.1.1/443' 2>/dev/null; then
    record "isolation" FAIL "an external connection succeeded inside the namespace"
  else
    record "isolation" PASS "external connect failed; only loopback exists (netns.txt)"
  fi
fi

# ---- helpers ------------------------------------------------------------------------
start_probe() { # NAME [probe args...] -> sets URL, PORT, PROBE_PID
  local name="$1"; shift
  "$PROBE" --listen 127.0.0.1:0 "$@" > "$EVIDENCE/$name.probe.log" 2>&1 &
  PROBE_PID=$!; PIDS+=("$PROBE_PID")
  for _ in $(seq 50); do grep -q "listening on" "$EVIDENCE/$name.probe.log" && break; sleep 0.1; done
  PORT="$(sed -n 's/.*listening on 127\.0\.0\.1:\([0-9]*\) .*/\1/p' "$EVIDENCE/$name.probe.log" | head -1)"
  [[ -n "$PORT" ]] || { echo "probe $name did not start" >&2; cat "$EVIDENCE/$name.probe.log" >&2; exit 1; }
  URL="http://127.0.0.1:$PORT"
}

# Run the real client under strace. Sets RC and ELAPSED; output lands in $EVIDENCE/NAME.*
run_client() { # NAME PREFIX_CMD... -- ARGS...
  local name="$1"; shift
  local prefix=()
  while [[ "$1" != -- ]]; do prefix+=("$1"); shift; done
  shift
  local home="$WORK/home-$name"; mkdir -p "$home"
  local cmd=(env HOME="$home" XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" NO_COLOR=1 \
    "${prefix[@]}" "$CLI" "$@")
  if [[ "$DEV" != 1 ]]; then
    cmd=(strace -f -qq -s 160 -e trace=network -o "$EVIDENCE/$name.strace" -- "${cmd[@]}")
  fi
  local started=$SECONDS
  set +e
  "${cmd[@]}" > "$EVIDENCE/$name.stdout" 2> "$EVIDENCE/$name.stderr"
  RC=$?
  set -e
  ELAPSED=$((SECONDS - started))
  echo "$RC" > "$EVIDENCE/$name.exit"
  cat "$EVIDENCE/$name.stdout" "$EVIDENCE/$name.stderr" > "$EVIDENCE/$name.all"
}

# Assert the attempts of one run only touched $1 (HOST:PORT).
check_network() { # NAME ALLOWED
  if [[ "$DEV" == 1 ]]; then record "$1 network attempts" "NOT RUN" "dev mode: no strace"; return; fi
  if python3 "$ROOT/scripts/probe_network_evidence.py" "$EVIDENCE/$1.strace" --allow "$2" --require-attempt \
       > "$EVIDENCE/$1.network.txt"; then
    record "$1 network attempts" PASS "only $2 (see $1.network.txt)"
  else
    record "$1 network attempts" FAIL "unexpected attempt; see $1.network.txt"
  fi
}

json_check() { # FILE PYTHON_EXPRESSION_USING_d
  python3 - "$1" "$2" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
sys.exit(0 if eval("(" + sys.argv[2] + ")") else 1)
PY
}

expect_failure() { # NAME NEEDLE
  local out="$EVIDENCE/$1.stdout"
  if [[ "$RC" == 69 ]] && json_check "$out" "d['status'] == 'error' and 'download' not in d" \
       && grep -q "$2" "$out" && ! grep -qi "speedtest.net" "$out"; then
    record "$1" PASS "exit 69, clear error ('$2'), no measurement, no fallback (${ELAPSED}s)"
  else
    record "$1" FAIL "exit $RC; see $1.stdout"
  fi
}

# ---- S1: success with default limits -------------------------------------------------
start_probe success
run_client success -- --probe-url "$URL" --format json --no-history --no-live-ui
if [[ "$RC" == 0 ]] && json_check "$EVIDENCE/success.stdout" "
d['status'] == 'ok' and d['probe']['url'] == '$URL' and d['server']['id'] == 'probe'
and d['server']['distance'] is None and d.get('client_location') is None
and d.get('client_ip') is None and d['transport'] == 'http'
and d['ping'] > 0 and d['download'] > 0 and d['upload'] > 0"; then
  record "success (JSON)" PASS "exit 0; ping/download/upload > 0; probe target $URL; no location (success.stdout)"
else
  record "success (JSON)" FAIL "exit $RC; see success.stdout and success.stderr"
fi
check_network success "127.0.0.1:$PORT"

run_client success-human -- --probe-url "$URL" --no-history --no-live-ui
if [[ "$RC" == 0 ]] && grep -q "Netspeed Probe" "$EVIDENCE/success-human.all" \
     && grep -q "127.0.0.1:$PORT" "$EVIDENCE/success-human.all"; then
  record "success (terminal)" PASS "names Netspeed Probe and 127.0.0.1:$PORT"
else
  record "success (terminal)" FAIL "exit $RC; see success-human.*"
fi
check_network success-human "127.0.0.1:$PORT"

{
  echo "# listeners (every one must be loopback)"
  ss -ltnH 2>/dev/null || true
} > "$EVIDENCE/listeners.txt"
if [[ "$DEV" == 1 ]]; then
  record "no public listener" "NOT RUN" "dev mode"
elif awk '$4 !~ /^127\.0\.0\.1:/ {bad = 1} END {exit !bad}' <(ss -ltnH); then
  record "no public listener" FAIL "a non-loopback listener exists (listeners.txt)"
else
  record "no public listener" PASS "all listeners are 127.0.0.1 (listeners.txt)"
fi

# ---- S2: limits ----------------------------------------------------------------------
code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "$URL/random9000x9000.jpg" || true)"
echo "GET /random9000x9000.jpg (162 MB) -> HTTP $code" > "$EVIDENCE/limit-per-request.txt"
if [[ "$code" == 413 ]]; then
  record "limit: per-request bytes" PASS "162 MB request rejected with HTTP 413 (default cap 32 MiB)"
else
  record "limit: per-request bytes" FAIL "expected HTTP 413, got $code"
fi

start_probe total-cap --max-total-bytes 64MiB
run_client total-cap -- --probe-url "$URL" --format json --no-history --no-live-ui
expect_failure total-cap "429"
check_network total-cap "127.0.0.1:$PORT"

# ---- S3: wrong / incompatible endpoint -----------------------------------------------
EMPTY="$WORK/empty"; mkdir -p "$EMPTY"
WRONG_PORT="$(free_port)"
python3 -m http.server "$WRONG_PORT" --bind 127.0.0.1 --directory "$EMPTY" > /dev/null 2>&1 &
PIDS+=("$!"); sleep 1
run_client wrong-endpoint -- --probe-url "http://127.0.0.1:$WRONG_PORT" --format json --no-history --no-live-ui
expect_failure wrong-endpoint "HTTP 404"
check_network wrong-endpoint "127.0.0.1:$WRONG_PORT"

# ---- S4: unavailable Probe -----------------------------------------------------------
DEAD_PORT="$(free_port)"
run_client unavailable -- --probe-url "http://127.0.0.1:$DEAD_PORT" --format json --no-history --no-live-ui
expect_failure unavailable "could not be reached"
check_network unavailable "127.0.0.1:$DEAD_PORT"

# ---- S5: timeout ---------------------------------------------------------------------
SILENT_PORT="$(free_port)"
python3 - "$SILENT_PORT" <<'PY' &
import socket, sys, time
server = socket.socket(); server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", int(sys.argv[1]))); server.listen(1)
held = server.accept()[0]; time.sleep(60)
PY
PIDS+=("$!"); sleep 1
run_client timeout -- --probe-url "http://127.0.0.1:$SILENT_PORT" --format json --no-history --no-live-ui
expect_failure timeout "timed out"
check_network timeout "127.0.0.1:$SILENT_PORT"

# ---- S6: cancellation ----------------------------------------------------------------
start_probe cancel --max-total-bytes 4096GiB
run_client cancel timeout --signal=INT --preserve-status 2 -- --probe-url "$URL" --duration 30s --format json --no-history --no-live-ui
if [[ "$RC" == 130 && ! -s "$EVIDENCE/cancel.stdout" ]] && grep -q "Interrupted" "$EVIDENCE/cancel.stderr"; then
  record "cancellation" PASS "SIGINT mid-measurement: exit 130, nothing on stdout, no partial result (${ELAPSED}s)"
else
  record "cancellation" FAIL "exit $RC; see cancel.*"
fi
check_network cancel "127.0.0.1:$PORT"

# ---- S7: default mode keeps using speedtest.net discovery ----------------------------
run_client default-mode -- --format json --no-history --no-live-ui
if [[ "$RC" != 0 ]] && grep -Eqi "server list|speedtest|network error|dns|resolve|connect" "$EVIDENCE/default-mode.all"; then
  record "default mode preserved" PASS "without --probe-url the client still starts speedtest.net discovery (fails offline here as expected; no live speed test run)"
else
  record "default mode preserved" FAIL "exit $RC; see default-mode.*"
fi
if [[ "$DEV" != 1 ]]; then
  python3 "$ROOT/scripts/probe_network_evidence.py" "$EVIDENCE/default-mode.strace" --report-only \
    > "$EVIDENCE/default-mode.network.txt" || true
fi

# ---- summary -------------------------------------------------------------------------
{
  echo "# Netspeed Probe Stage 1 loopback rehearsal"
  echo
  echo "- Candidate SHA: ${CANDIDATE_SHA:-${GITHUB_SHA:-$(git rev-parse HEAD 2>/dev/null || echo unknown)}}"
  echo "- Workflow run: ${GITHUB_SERVER_URL:-}/${GITHUB_REPOSITORY:-}/actions/runs/${GITHUB_RUN_ID:-local}"
  echo "- Environment: $(uname -srm); ${ImageOS:-unknown image} ${ImageVersion:-}"
  echo "- Client: $("$CLI" --version 2>&1 | head -1); Probe: $("$PROBE" --version 2>&1 | head -1)"
  [[ "$DEV" == 1 ]] && echo "- **DEV MODE: no isolation and no strace. This is NOT evidence.**"
  echo
  echo "| Check | Status | Detail |"
  echo "|---|---|---|"
  printf '%s\n' "${RESULTS[@]}"
} > "$EVIDENCE/summary.md"
cat "$EVIDENCE/summary.md"
if [[ "$DEV" == 1 ]]; then
  echo "NOT RUN: dev mode produces no acceptance evidence" >&2
  exit 3
fi
exit "$FAILED"
