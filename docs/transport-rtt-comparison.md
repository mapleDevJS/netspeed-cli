# Raw TCP vs HTTP at long RTT: comparison procedure

Procedure for [#114](https://github.com/mapleDevJS/netspeed-cli/issues/114): does `--protocol raw`
download throughput fall behind HTTP at a long round-trip time (roughly 140–300 ms)? This is an
investigation. A gap, if any, is a finding to explain before any fix is proposed.

The v0.13.0 numbers in the issue are historical. Raw blocks grew from 1 MiB to 4 MiB (#139, #140),
connection setup moved outside the measurement window (#148) and the sustained estimator changed
(#205). Do not reuse the old 1 MiB ceiling or the old sustained figures as current results.

## Authorization

The script prints a plan and exits unless you pass `--run --authorized-by <reference>`. A live
comparison sends test traffic to a third-party server, so run it only with the maintainer's explicit
approval for that server, and record the reference (issue comment URL). If the original server
(56712, NipBr Telecom, São José dos Campos) is unavailable, use an approved equivalent or report the
comparison as NOT RUN.

## Run

```bash
cargo build --release
python3 scripts/transport_rtt_comparison.py --server 56712                       # plan only
python3 scripts/transport_rtt_comparison.py --server 56712 --run \
  --authorized-by <issue-comment-url> --rtt-note "natural path, ~140 ms" \
  --out transport-rtt-evidence
```

Conditions the script holds fixed for both protocols: one pinned server, one direction (default
download; `--direction upload` for upload), `--duration 5s` (removes the 256 MiB cap so both windows
match), the same stream count (`--single` for one stream), and at least three runs per protocol with
the protocol that goes first alternating every run. The default evidence directory is git-ignored. Review it before attaching anything: it
contains the server and timestamps.

## What to record

`summary.md` and `summary.json` carry the exact commit and uncommitted-file count, client version,
RTT note, per-run ping, average and sustained goodput, share of zero-throughput samples, how each
phase ended, and the min–max spread per protocol. Compare **average goodput** first, as the issue
asks. Sustained is reported for context and depends on `methodology_version`; the script flags runs
that mix versions. It also flags failed or unusable runs, a transport that differs from the
requested one, a median ping outside 140–300 ms (`--min-rtt`/`--max-rtt`) and a phase that ended by
something other than `duration`.

## Reading the result

- Ranges overlap or the ratio is near 1: no repeatable gap. Report that and stop.
- Ranges do not overlap in every direction-and-order combination: the gap is repeatable. Then
  separate transport, server and path effects, for example by running both protocols against a
  server whose RTT is emulated locally, before proposing a change. This script does not do that.
- The HTTP 307 on upload to server 57968 is a different problem. Treat it separately only if it
  recurs, and do not enable redirect following under this issue.

Report the result as PASS, FAIL or NOT RUN with the evidence directory, and mention the
methodology version ([METHODOLOGY.md](METHODOLOGY.md#comparing-runs) lists the conditions for
comparable runs).
