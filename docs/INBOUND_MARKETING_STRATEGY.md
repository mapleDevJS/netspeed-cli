# Netspeed CLI — Inbound marketing strategy v0.1
Draft for maintainer and independent Claude Code review · 2026-12-25

## 1. Objective and positioning
Acquire engaged users organically, without cold outreach, paid advertising, fabricated engagement or new product telemetry. Validate whether a small technical team would pay for help diagnosing recurring network problems. The free CLI remains free. Do not assume demand, product-market fit or an existing managed service.

Positioning hypothesis: "Measure a network path you control, understand what the result means, and retain reproducible evidence." Lead with a user problem and an actionable result, not claims of greater accuracy or a generic speed-test clone.

Primary acquisition audience: homelab operators and technical developers with two endpoints they control. Commercial audience to validate separately: small MSPs and IT teams troubleshooting wired/Wi-Fi, remote-site or recurring busy-hour network problems. Do not assume the two audiences convert at the same rate.

## 2. Evidence and constraints
Stable v0.18.0; experimental private HTTP Probe, built separately from source, no authentication/TLS, not exposed publicly. The default Speedtest.net mode is distinct from an owned Probe path. Use methodology 2.0.0 and published benchmark limitations. The Wi-Fi experiment used one link, three runs, one stream; do not claim equivalence to iperf3, Ookla or Blip, or a regulator-grade ISP test.
- #259/#264: first-run pilot is the current gate; #260 Show HN remains gated.
- #240: storefront onboarding and release-linked references.
- #253: honest technical benchmark post.
- #252: managed-probe commercial design, owner-owned; no implementation.
- #289–291: exploratory diagnostics and history work, not launch promises.
- ROADMAP currently rules out project-operated hosted result service, telemetry and continuous monitoring. Any future managed offering is a separate owner decision. No change to ROADMAP, public listener, billing, license or default behaviour is proposed here.

## 3. Inbound funnel
Discovery → landing page or repository → one clear install path → first successful run → repeated use → optional expression of interest in a future diagnostic service.
A single compact landing page (existing GitHub README initially; standalone static site only if the first funnel is understood):
- Headline, 30-second truthful terminal demo, exact-tag install and first-run docs, privacy and limitations, one primary CTA "Try Netspeed CLI".
- Separate default test and private Probe guidance; never imply the Probe is installed by the CLI package.
- Link methodology, raw benchmarks and troubleshooting; no unproven performance promises.
- Secondary voluntary CTA: "Interested in help diagnosing a recurring network problem?" Use an approved minimal contact method; no automatic signup, payment or promise. Collect only problem, environment category and optional contact with consent. No IPs, raw results, credentials or tracking by default.
- If no standalone site is approved, improve existing README via #240 first. No domain purchase, deployment, tracking script or external service without approval.

## 4. Content and distribution experiments
1. High-intent evergreen guide: "How to test the connection between two machines on your private network." Include reproducible setup, what numbers mean, common errors, limits and exact version links.
2. "What our speed test measured vs iperf3, and where it lost." Reuse #253. Show the actual Wi-Fi evidence and uncertainty; add wired evidence only when verified (#280).
3. "How to distinguish a slow Wi-Fi link from a slow upstream path." Explain controlled wired baseline vs symptom window; diagnostic conclusions remain hypotheses. Do not imply the proposed gateway/P95 features exist.
4. One short release/demo update per meaningful stable release, using the existing Ko-fi workflow. Repurpose the technical guide into GitHub Discussions/DEV or relevant community posts only when those rules allow and the exact copy/channel/timing is approved. No repetitive cross-posts, unsolicited DMs, votes, star exchanges or paid placements.
5. Show HN only after #259/#260's readiness conditions are actually met. Use a runnable tagged demo and honest evidence. No launch before permission.

## 5. 30-day experiment (proposed, not forecast)
Week 1: verify official release/install docs, #259 owner rehearsal and one unassisted setup attempt if approved; draft landing page and sample diagnostic report. Baseline is docs/ADOPTION.md dated Dec 19: 272 all-time crate downloads, 69 recent; 209 GitHub asset downloads (not unique users or installs); Homebrew unmeasured. Recheck before launch.
Week 2: publish approved evergreen guide; make the first-run CTA and link structure obvious. Invite no one without approval. Track friction from voluntary feedback.
Week 3: publish approved benchmark post or Show HN if gate passes; otherwise improve the guide rather than manufacture a launch. Use one approved channel per experiment.
Week 4: compare distribution-counter changes, unassisted completions, voluntary repeat-use reports, qualified interest and actual payment willingness. Report unknowns; no inference of retention or attribution solely from downloads, stars, or impressions.

Suggested validation thresholds (hypotheses, not promises): retain #259's three unassisted completions and one genuine repeat as readiness evidence; aim for at least one voluntary qualified commercial inquiry and one willingness-to-pay conversation. If none, don't build a service; revise positioning/guide and run another bounded content experiment. If a real buyer asks, offer a scoped fixed-price diagnostic pilot with owner-approved quote; price is a test, not a published tariff. Only consider subscriptions or regional managed endpoints after repeat demand, security model and economics are established.

## 6. Measurement and guardrails
Weekly manual scorecard: source/date; content shipped; crate downloads and asset download deltas; voluntary first-run successes/repeats, qualified interest, actual revenue (if any), unresolved friction. Missing means unknown. No unique-user claims or CLI telemetry. No new website analytics without a separate privacy decision. Costs target C$0 for validation, no paid tools or ads without approved budget.
Protect the integrity of the free tool. For paid diagnostics use explicitly authorized endpoints, sanitized customer-approved evidence; do not include non-commercial Ookla results in paid artifacts. Do not promise public Probe, security or availability guarantees. External posts and client communications require explicit owner approval.

## 7. Independent review brief (Claude Code)
Read this draft and current repository docs, verify all factual claims against exact stable tag and live queue. Act as a skeptical product and growth strategist, not an implementer. Score out of 100 with evidence: audience/problem clarity (20), differentiation and funnel (20), distribution and content (20), conversion/commercial validation (20), feasibility/privacy/evidence (20). Identify contradictions, unsupported assumptions, overlap with issues, cheapest actionable tests and stop conditions. Compare with the current competitive landscape using primary sources. Recommend a revised v0.2 with a realistic 30-day plan, not more features by default. No code, PR, repository edits, publication, spend, outreach or queue changes during the review.