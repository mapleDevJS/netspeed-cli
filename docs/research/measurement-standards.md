# Published standards for measuring latency, throughput and loss

Research note, sources read on 2026-12-30. It reports what each source says. It does
not recommend a method for netspeed-cli; those choices belong to the maintainer. The
current method is in [METHODOLOGY.md](../METHODOLOGY.md).

Text in quotation marks is copied from the source. Points marked **Inference** or
**Arithmetic** are this note's own, not a source's.

## Short answer

- **No single standard covers a consumer speed test.** The IETF standards define what
  delay, loss and capacity *are*, mostly for IP or UDP packets. They leave most counts and
  summary statistics open. Specific settings come from an unfinished draft, regulators and
  vendors.
- **Idle latency:** the RFCs define median, minimum and percentiles and pick none.
  Published tests use the median, the minimum, a trimmed mean or an interquartile mean. None of
  the sources read recommends a plain mean alone. No source gives a required probe count, but
  RFC 10084 calls about 10 samples "clearly insufficient for statistical confidence".
- **Jitter:** two families exist and cannot be converted into each other. RFC 5481 prefers
  the one measured from the minimum delay when a single number is reported. Consumer tests
  mostly report the other: the mean difference between consecutive probes.
- **Latency under load:** the main disagreement is the tail. The IETF draft discards the
  worst 5% and averages the rest, and says in its own text that this may be the wrong way
  round.
- **Throughput:** 10 seconds is the common length. There is no agreement on the number of
  connections (1, 8, up to 16) or the estimator (mean, maximum second, 90th percentile).
- **Packet loss:** a loss is a test packet that does not arrive within a stated waiting
  time. A failed HTTP request does not meet that definition, because TCP retransmits.
- **Uncertainty:** the measurement RFCs read here give no formula for a confidence interval
  on correlated samples. General statistics references do, and they say the ordinary formula is
  invalid in that case.

## Idle latency

### Number of probes and spacing

- RFC 2330 prefers random (Poisson) spacing: "we in general prefer that samples of Internet
  measurements are gathered using Poisson sampling" ([§11.1.1][r2330-11]). Fixed spacing can
  fall into step with periodic network behaviour, or cause it.
- RFC 3432 allows fixed spacing if the start time is random: T0 "MUST be selected at random"
  ([§3][r3432-3]). RFC 7312 recommends cutting off very long random gaps where a link changes
  state when idle ([§4.6][r7312-46]).
- RFC 6703 sets no count. It asks that the sample size be reported, since even that "imparts
  a notion of the confidence in the result" ([§8.2][r6703-82]).
- RFC 10084 also sets no minimum, but says distributions from few samples "(e.g., 10) are
  clearly insufficient for statistical confidence despite being technically valid"
  ([§3.1.1][r10084-311]).
- BEREC asks for "as many measurement packets as is feasible in the time allowed", without
  sending so fast that the result suffers ([§3.2][berec]).
- In practice, Cloudflare's client defaults to one block of 20 probes plus blocks of 2 between
  transfers ([config][cf-config]). The FCC programme sends about 2,000 UDP packets an hour in the
  background, and separately 5 ICMP packets per test ([p. 29–30][fcc]). Ookla says only "one or
  more pings" ([guide][ookla]).

### Warm-up

- BEREC warns that the first measurement "may be high and therefore unrepresentative" because
  of route discovery, DNS or TLS setup ([§3.2][berec]). It does not say to discard it.
- RFC 9097, for capacity tests, requires methods to be able "to provide a short preamble
  transmission to activate on-demand communications access and to discard the preamble"
  ([§8.3][r9097-83]).
- The other sources give no warm-up rule for idle probes.

### Which statistic

| Source | Statistic for idle or baseline delay |
|---|---|
| RFC 2681 / 7679 | Percentile, median, minimum; offered "mostly" as illustrations ([2681 §4][r2681-4], [7679 §5][r7679-5]) |
| RFC 6703 | "both the mean delay and the median delay" ([§3.1][r6703-31]); minimum, maximum and 95th percentile also "have value" ([§5.2][r6703-52]) |
| RFC 6349 | "the minimum measured value SHOULD be used as the baseline RTT" ([§3.2.1][r6349-321]) |
| BEREC | Median, with timed-out probes excluded ([§3.2][berec]) |
| Ookla | Two metrics: "Minimum Latency" (lowest ping) and "Primary Server Latency" (interquartile mean) ([guide][ookla]) |
| Cloudflare | Median ([config][cf-config]) |
| FCC | Mean of the lowest 99% of results, plus minimum, maximum and standard deviation ([p. 29][fcc]) |

These answer different questions. RFC 6349 uses the minimum because it "will most closely
estimate the real inherent RTT". Ookla calls its minimum the "best case" and its interquartile
mean the "typical responsiveness".

**Lost probes.** RFC 2681 treats a lost probe as infinitely slow when computing a median or
percentile ([§4.1–4.2][r2681-4]), so loss pushes the result up. RFC 6703 and BEREC
exclude lost probes and report loss separately.

**Median and percentile rules.** RFC 2330 defines a percentile as the smallest sample that
reaches the given share, and for an even count averages the two middle samples to get the
median ([§11.3][r2330-113]). It also warns that "any percentile difference finer than 1/N is
below the resolution of the sample". Hyndman and Fan compared the definitions used in software
and recommend the median-unbiased one ([abstract][hf]), which R calls type 8. R's default is
type 7 ([R manual][r-quantile]). **Inference:** Cloudflare's interpolation is type 7, and RFC
2330's percentile is type 1, so three rules are in use. The differences matter most for small
samples.

## Jitter

| Name | Definition | Intended use |
|---|---|---|
| IPDV (RFC 3393, 5481) | Delay minus the previous packet's delay; signed | Short-term change; copes better with clock skew and path changes |
| PDV (RFC 5481) | Delay minus the *minimum* delay in the interval; never negative | Queue occupancy, playback-buffer size, single-number reports |
| RTP interarrival jitter (RFC 3550) | Running average of absolute consecutive differences, gain 1/16 | Comparing reports for a media stream over time |
| Mean absolute consecutive difference | Average of the absolute IPDV values | Used by Ookla and Cloudflare |

- RFC 3393 calls the word "jitter" itself "deprecated" ([§4.5][r3393-45]).
- RFC 5481 says that for a single number PDV "is preferred", because an upper percentile of it
  has a physical meaning. For IPDV, "no universal summary statistic that relates to a physical
  quantity has emerged" ([§7.1.4][r5481-714]). It suggests the 99.9th percentile or range for
  buffer sizing ([§7.1.2][r5481-712]).
- On absolute consecutive differences, RFC 5481 notes a cost: one late packet produces two
  large values ([§6.5][r5481-65]).
- RFC 3550 says its value "is not intended to be taken quantitatively", only compared across
  reports ([§6.4.4][r3550-644]). RFC 5481 finds "no clear relationship" between it and PDV
  ([§6.6][r5481-66]).
- The RFC forms are defined on one-way delay. **Inference:** applied to round trips they mix
  both directions and the server's response time.
- The FCC programme uses PDV with the 99th percentile ([p. 29][fcc]). Ookla says jitter is
  "Also called Packet Delay Variation (PDV)" but describes the average *consecutive* difference
  ([guide][ookla]), which RFC 5481 would class with IPDV.
- BEREC notes that with few delay measurements, their deviation "is of limited value"
  ([§3.2, note 12][berec]).

## Latency under load

### How load is applied

- **IETF responsiveness draft** ([draft-09][rpm]): start with 1 connection, add 1 every 5
  seconds up to 16, until goodput is stable. Only then judge responsiveness, again until
  stable (§5.2, §5.4). Stable means the last 4 moving averages vary by less than 5%. The draft notes
  that Apple's tool loads upload and download at the same time; a tool should also offer
  separate directions, for diagnosis (§5.1.2).
- **FCC**: probes run during the normal 10-second transfers of 8 connections
  ([p. 30][fcc]).
- **Ookla**: measured when bandwidth "is fully saturated by another flow" ([guide][ookla]).
- **Cloudflare**: probes run during its ordinary file transfers. It says the test "doesn't
  try to saturate your connection" ([blog][cf-blog]), and it keeps only probes from transfers that
  lasted at least 250 ms ([config][cf-config]).

### How many probes, and how

- **Draft**: up to 100 pairs of probes a second, limited to 5% of capacity. Half open a
  new connection ("foreign") and half travel inside the loaded connections ("self"), because
  the two model different user actions (§5.3).
- **FCC**: one UDP packet every 100 ms, with a 3-second timeout.
- **Cloudflare**: one request at a time, with 400 ms between them, keeping the latest 20
  ([config][cf-config], [code][cf-parallel]).
- **Inference:** a sender on a fixed clock keeps probing while earlier probes are delayed. A
  sender that waits for each reply sends fewer probes exactly when delay is high, so slow
  periods are under-represented. This follows from RFC 2330's requirement for unbiased sampling;
  no source read here states it about speed tests.

### Which statistic

| Source | Loaded-latency statistic |
|---|---|
| Responsiveness draft | Mean after removing the slowest 5%, shown as round trips per minute (§5.3.1, §10) |
| FCC | Mean, minimum and 99th percentile |
| Ookla | Interquartile mean |
| Cloudflare | Median |
| BEREC | Median ("Irrespective of when" it is taken) |
| RFC 6349 | Mean of one RTT reading per second, as a percentage increase over the minimum baseline ([§4.3][r6349-43]) |

The draft questions its own choice. Section 10 says a BITAG report finds the 95th, 98th or
99th percentile indicative of video calls, "which is more or less the opposite of the current
Responsiveness Test". RFC 10084 lists the 90th, 98th and 99th as important for certain
applications, but says percentiles "must be selected arbitrarily, based on the best available
knowledge and the intended use case" ([§5.6][r10084-56]).

Two draft details are unclear. The probe limit is "per second" in Table 1 but "per ID" (per
5-second interval) in §5.3. The trim setting says 95% is "to be trimmed", but §10 shows 95% is
*kept*.

## Throughput

| Source | Connections | Length | Start-up excluded? | Estimator |
|---|---|---|---|---|
| RFC 3148 | 1 | Long-term | No; slow start is part of the behaviour | Unique data sent ÷ elapsed time |
| RFC 6349 | From window size and path | Over 30 s | Aims at TCP's steady state; no trimming rule | Achieved vs ideal transfer time |
| RFC 9097 (UDP) | 1 flow by default | 10 s | Short preamble discarded | **Maximum** 1-second interval that meets a loss or delay limit |
| M-Lab ndt7 | 1, always | Up to 10 s | No exclusion described | Average goodput |
| FCC / SamKnows | 8 | 10 s | Yes, until 3 chunks agree within 10% | Average |
| BEREC | Several, set by path | Preset, no figure given | Optional ("might exclude") | Average over all connections |
| Cloudflare | 1 request at a time by default | Preset file sizes, not time | Requests under 10 ms ignored | **90th percentile** of requests |
| Ookla, current guide | Scaled dynamically, several servers | Not stated | Says it overcomes slow start; no method | Not stated |

Sources: [3148 §1][r3148-1], [6349 §5][r6349-5], [9097 §4, §6.3, §8][r9097-4], [ndt7][ndt7],
[FCC p. 28][fcc], [BEREC §3.1][berec], [Cloudflare config][cf-config], [Ookla][ookla].

- **Excluding start-up is a choice, not a rule.** RFC 6703 says measurements "may choose to
  include or exclude Slow-Start", but that "user experience includes the Slow-Start for all new
  TCP connections" ([§7.3][r6703-73]).
- **One or many connections measure different things.** RFC 3148 defines capacity for a
  *single* connection. BEREC and the FCC use several to fill the line. BEREC adds that a much
  lower single-connection result "could potentially reveal an issue worth investigating"
  ([§3.1.5][berec]).
- **Fixed-size transfers have a side effect.** With a fixed block, "a path with faster BTC is
  measured for less time than a path with slower BTC" ([RFC 6703 §7.3][r6703-73]). This applies
  to any byte cap.
- **Short tests can catch a burst.** RFC 9097 warns that if the test burst is no longer than a
  shaper's burst allowance, "the line rate might be measured" instead of the limit
  ([§8.3][r9097-83]). Where a path has two repeatable speeds, both are to be reported
  ([§6.6][r9097-66]).
- **RFC 8337 rejects the approach.** It says self-made congestion makes results from TCP-style
  tests "useless as metrics because they have no predictive value" for other conditions or paths
  ([§1][r8337-1]). It proposes pass/fail tests against a target rate.
- **Reporting.** RFC 6703 asks for the method, duration, connections, congestion control and
  highest measurable rate ([§7.4][r6703-74]).
- **Trimming samples.** No source read here uses the median of a trimmed band. The nearest is a
  2012 Ookla article: drop the two fastest HTTP samples and the bottom quarter, average the rest
  ([article][ookla-2012]). The current guide does not repeat it.

## Packet loss

### What may be called packet loss

- One-way: a packet is lost if the destination "did not receive that packet (within the loss
  threshold waiting time, Tmax)" ([RFC 7680 §2.4][r7680-24]).
- Round trip: the sender did not get the reflected packet back in time. The cause may be the
  outward path, the return path, or a responder that did not answer ([RFC 6673 §4.3][r6673-43]).
- BEREC is explicit about TCP: a lost packet is "automatically and transparently
  retransmitted", so without access to detailed TCP statistics "it's not possible to use this
  transport protocol to measure the packet loss" ([§3.3][berec]).
- ndt7 can report retransmitted bytes from the server's kernel, and says that as an estimate of
  loss the figure "is really bad" ([appendix][ndt7]).
- Cloudflare measures loss with UDP messages through a relay server, sent without
  retransmission. Its library leaves this off by default ([README][cf-readme]).

### Round trip or one way

A round-trip ratio cannot be split by direction. RFC 6673 says loss on the outward path makes
"an attempt to assess the reverse path performance invalid" ([§7][r6673-7]). One-way loss
needs a cooperating far end.

### Waiting time

There is no agreed value, but RFC 2681 says the threshold "MUST be reported"
([§2.8.2][r2681-282]). RFC 6703 calculates about 51 seconds to separate loss from extreme delay
([§4.1.1][r6703-41]). The FCC uses 3 seconds. Cloudflare's library waits 5 seconds by default.
RFC 7680 accepts that for many applications "there may be no harm in treating a large delay as
packet loss" ([§2.5][r7680-25]).

### How many packets

BEREC: "The number of packets limits the measurement resolution", so report the count with the
ratio. For 0.1% loss, "significantly" more than 1,000 packets are needed ([§3.3][berec]). RFC
8337 gives a stopping rule, the sequential probability ratio test ([§7.2][r8337-72]).

**Arithmetic**, assuming independent losses:

| Packets sent | Smallest step | If none are lost, true loss could still be up to (95%, one-sided) |
|---:|---:|---:|
| 8 | 12.5% | 31% |
| 100 | 1% | 3.0% |
| 300 | 0.33% | 1.0% |
| 1,000 | 0.1% | 0.30% |
| 3,000 | 0.033% | 0.10% |

The last column is `1 − 0.05^(1/n)`. With RFC 8337's rule and 5% error rates, telling 0.1% loss
from 0.4% takes about 980 packets when none are lost.

Losses are often not independent. RFC 2330 says queue drops are "usually *deterministic*"
([§12][r2330-12]), and RFC 3357 defines separate measures for bursts of loss
([§1][r3357-1]). **Inference:** treat the table as a lower bound on the packets needed.

## Uncertainty when samples are not independent

**What the measurement RFCs offer.** RFC 2330 asks methods to "quantify the amounts of
uncertainty/error" ([§6.3][r2330-63]). The 95% figure in RFC 2681 is not an interval for the
network's latency: it "refers to the calibration of the instrument"
([§2.7.4][r2681-274]). For throughput, RFC 6703 suggests the range, the max/min ratio and a time plot
rather than an interval ([§6.6.1][r6703-661]). RFC 10084 asks implementers to consider
"statistical confidence intervals for percentile estimates" but gives no method. A
text search of the RFCs listed below for autocorrelation, independence and confidence found no
interval formula for correlated samples.

**What the draft offers instead.** A stability label: Low if fewer than 4 intervals ran, Medium
if they ran but did not settle, High if they settled within 5% (§5.4.1). This describes
steadiness, not statistical error.

**What statistics references say.**

- NIST: if the randomness assumption fails, "The calculated uncertainties for commonly used
  statistics become meaningless" ([§1.2.5.1][nist-rand]). The first check it describes is the
  correlation between neighbouring samples, at lag 1 ([§1.3.5.12][nist-ac]).
- The variance of a mean of correlated samples must include the covariances between them
  (Geyer, [Eq. 1.6][geyer]). **Arithmetic:** in a simple model with neighbour correlation 0.5, the
  variance is 3 times the usual figure, so the interval is about 1.7 times wider.
- **Batch means** is one standard remedy: average consecutive blocks, then compute the
  interval from the block averages. Geyer suggests 20–30 blocks, each long enough that the
  averages are no longer correlated ([§1.10.1][geyer]). His setting is simulation output, so
  applying it here assumes the measured rate is steady during the window.
- For loss ratios, NIST prefers a corrected interval to the usual `p ± z·√(p(1−p)/n)`, whose
  lower limit can be negative ([§7.2.4.1][nist-prop]). Both assume independent packets.

**Inference:** in a run of a few seconds there may be too few independent blocks for any of
these. Repeating whole runs avoids the problem within a run. RFC 6349 recommends testing "at
different times of the day" ([§3.3][r6349-33]), though not for this reason.

## Open disagreements

1. **Typical, best or worst latency?** Median or interquartile mean, minimum, or a high
   percentile.
2. **Does loss count as very high latency?** RFC 2681 says yes for percentiles; RFC 6703 and
   BEREC exclude it.
3. **Which jitter?** RFC 5481 prefers delay above the minimum. Ookla and Cloudflare use
   consecutive differences, and Ookla uses the RFC's name for the other form.
4. **Trim the slow tail under load, or report it?** Unsettled inside the IETF draft itself.
5. **New connection or loaded connection for probes?** The draft uses both; others use one.
6. **One connection or many?** Single-connection capacity versus filling the line.
7. **Average, best second or 90th percentile for speed?** Each gives a different number for the
   same run.
8. **Is start-up part of the result?** The FCC excludes it; ndt7 describes no exclusion; RFC 6703
   allows both.
9. **How long to wait before calling a packet lost?** From 3 to about 51 seconds.

## Sources and status

RFC status is from the RFC Editor's records; draft status is from the IETF Datatracker.

| Source | Status |
|---|---|
| RFC 2330, IPPM framework (1998) | Informational; updated by 7312, 8468, 9198 |
| RFC 2681, round-trip delay (1999) | Proposed Standard |
| RFC 7679, one-way delay; RFC 7680, one-way loss (2016) | Internet Standard; replace 2679 and 2680 |
| RFC 3148, bulk transfer capacity (2001) | Informational |
| RFC 3357, loss patterns (2002) | Informational |
| RFC 3393, delay variation (2002) | Proposed Standard |
| RFC 3432, periodic streams (2002) | Proposed Standard |
| RFC 3550, RTP (2003) | Internet Standard; updated several times |
| RFC 5481, delay variation applicability (2009) | Informational |
| RFC 6349, TCP throughput testing (2011) | Informational; written for managed business networks |
| RFC 6673, round-trip loss (2012) | Proposed Standard |
| RFC 6703, reporting metrics (2012) | Informational |
| RFC 7312, sampling framework update (2014) | Informational |
| RFC 8337, model-based metrics (2018) | **Experimental** |
| RFC 9097, one-way IP capacity (2021) | Proposed Standard; UDP only |
| RFC 9946, UDP Speed Test Protocol (April 2026) | Proposed Standard; the protocol for RFC 9097 |
| RFC 10084, Quality of Outcome (November 2026) | Informational |
| draft-ietf-ippm-responsiveness-09 (July 2026) | **Working group draft**, aimed at Proposed Standard; expires 7 January 2027; not yet sent to the IESG |
| M-Lab ndt7 spec v0.11.0 | Project specification |
| BEREC BoR (22) 72 (June 2022) | EU regulators' guidance; read from the Czech regulator's copy |
| FCC Measuring Broadband America, 13th technical appendix | Regulator's description of its test |
| Ookla methodology guide (updated 15 October 2025) | Vendor description |
| Cloudflare blog, README and source code | Vendor description and code; defaults can change |
| NIST/SEMATECH handbook; Geyer (2011); Hyndman and Fan (1996) | Statistics references |

### Not opened or not confirmed

- **Hyndman and Fan's full paper.** Only the author's abstract page and R's manual were read.
- **ITU-T Y.1540.** The ITU page lists the 2019 edition as in force; its text was not read.
- **BITAG's latency report.** Quoted only through the draft and RFC 10084.
- **Ookla's current help site.** It redirected to a host that could not be reached. The current
  guide does not give a ping count, test length, connection count or speed estimator, so
  those remain unknown.
- **What speed.cloudflare.com itself runs.** The settings here are the open-source library's
  defaults; the website may override them.
- **M-Lab's MSAK design document**, a multi-connection successor test, was not read.

[r2330-63]: https://www.rfc-editor.org/rfc/rfc2330.html#section-6.3
[r2330-11]: https://www.rfc-editor.org/rfc/rfc2330.html#section-11.1.1
[r2330-113]: https://www.rfc-editor.org/rfc/rfc2330.html#section-11.3
[r2330-12]: https://www.rfc-editor.org/rfc/rfc2330.html#section-12
[r2681-274]: https://www.rfc-editor.org/rfc/rfc2681.html#section-2.7.4
[r2681-282]: https://www.rfc-editor.org/rfc/rfc2681.html#section-2.8.2
[r2681-4]: https://www.rfc-editor.org/rfc/rfc2681.html#section-4
[r3148-1]: https://www.rfc-editor.org/rfc/rfc3148.html#section-1
[r3357-1]: https://www.rfc-editor.org/rfc/rfc3357.html#section-1
[r3393-45]: https://www.rfc-editor.org/rfc/rfc3393.html#section-4.5
[r3432-3]: https://www.rfc-editor.org/rfc/rfc3432.html#section-3
[r3550-644]: https://www.rfc-editor.org/rfc/rfc3550.html#section-6.4.4
[r5481-65]: https://www.rfc-editor.org/rfc/rfc5481.html#section-6.5
[r5481-66]: https://www.rfc-editor.org/rfc/rfc5481.html#section-6.6
[r5481-712]: https://www.rfc-editor.org/rfc/rfc5481.html#section-7.1.2
[r5481-714]: https://www.rfc-editor.org/rfc/rfc5481.html#section-7.1.4
[r6349-321]: https://www.rfc-editor.org/rfc/rfc6349.html#section-3.2.1
[r6349-33]: https://www.rfc-editor.org/rfc/rfc6349.html#section-3.3
[r6349-43]: https://www.rfc-editor.org/rfc/rfc6349.html#section-4.3
[r6349-5]: https://www.rfc-editor.org/rfc/rfc6349.html#section-5
[r6673-43]: https://www.rfc-editor.org/rfc/rfc6673.html#section-4.3
[r6673-7]: https://www.rfc-editor.org/rfc/rfc6673.html#section-7
[r6703-31]: https://www.rfc-editor.org/rfc/rfc6703.html#section-3.1
[r6703-41]: https://www.rfc-editor.org/rfc/rfc6703.html#section-4.1.1
[r6703-52]: https://www.rfc-editor.org/rfc/rfc6703.html#section-5.2
[r6703-661]: https://www.rfc-editor.org/rfc/rfc6703.html#section-6.6.1
[r6703-73]: https://www.rfc-editor.org/rfc/rfc6703.html#section-7.3
[r6703-74]: https://www.rfc-editor.org/rfc/rfc6703.html#section-7.4
[r6703-82]: https://www.rfc-editor.org/rfc/rfc6703.html#section-8.2
[r7312-46]: https://www.rfc-editor.org/rfc/rfc7312.html#section-4.6
[r7679-5]: https://www.rfc-editor.org/rfc/rfc7679.html#section-5
[r7680-24]: https://www.rfc-editor.org/rfc/rfc7680.html#section-2.4
[r7680-25]: https://www.rfc-editor.org/rfc/rfc7680.html#section-2.5
[r8337-1]: https://www.rfc-editor.org/rfc/rfc8337.html#section-1
[r8337-72]: https://www.rfc-editor.org/rfc/rfc8337.html#section-7.2
[r9097-4]: https://www.rfc-editor.org/rfc/rfc9097.html#section-4
[r9097-66]: https://www.rfc-editor.org/rfc/rfc9097.html#section-6.6
[r9097-83]: https://www.rfc-editor.org/rfc/rfc9097.html#section-8.3
[r10084-311]: https://www.rfc-editor.org/rfc/rfc10084.html#section-3.1.1
[r10084-56]: https://www.rfc-editor.org/rfc/rfc10084.html#section-5.6
[rpm]: https://datatracker.ietf.org/doc/html/draft-ietf-ippm-responsiveness-09
[ndt7]: https://github.com/m-lab/ndt-server/blob/1b0cc910109e0c111991b7770be77a90ae6497c7/spec/ndt7-protocol.md
[berec]: https://ctu.gov.cz/sites/default/files/obsah/ctu-new/mezinarodni-organizace/bor_22-72_nn_regulatory_assessment_methodology.pdf
[fcc]: https://data.fcc.gov/download/measuring-broadband-america/2023/Technical-Appendix-fixed-2023.pdf
[ookla]: https://www.ookla.com/resources/guides/speedtest-methodology
[ookla-2012]: https://speedtest.zendesk.com/hc/en-us/articles/203845400-How-does-the-test-itself-work-How-is-the-result-calculated
[cf-blog]: https://blog.cloudflare.com/how-does-cloudflares-speed-test-really-work/
[cf-readme]: https://github.com/cloudflare/speedtest/blob/4f50f362411df68203da1a6baf2aead507b88b24/README.md#packetloss
[cf-config]: https://github.com/cloudflare/speedtest/blob/4f50f362411df68203da1a6baf2aead507b88b24/src/config/defaultConfig.ts
[cf-parallel]: https://github.com/cloudflare/speedtest/blob/4f50f362411df68203da1a6baf2aead507b88b24/src/engines/BandwidthEngine/ParallelLatency.ts
[hf]: https://robjhyndman.com/publications/quantiles/
[r-quantile]: https://stat.ethz.ch/R-manual/R-devel/library/stats/html/quantile.html
[nist-rand]: https://www.itl.nist.gov/div898/handbook/eda/section2/eda251.htm
[nist-ac]: https://www.itl.nist.gov/div898/handbook/eda/section3/eda35c.htm
[nist-prop]: https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm
[geyer]: https://www.mcmchandbook.net/HandbookChapter1.pdf
