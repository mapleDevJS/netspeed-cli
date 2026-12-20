# Show HN draft (#260): not posted

Status: draft for maintainer review. Do not post until the maintainer approves the copy, destination and timing.

## Title

Show HN: Netspeed CLI, a speed test that measures a path you control

## Maker comment

I built Netspeed CLI to measure internet speed without an Ookla endpoint. It has a small self-hosted probe for measuring the path between two machines you control, such as a homelab server and a client on the same network. It's experimental and not published as a release yet, so you build it from source.

You can try it with the first-run guide: [link to docs/PROBE_FIRST_RUN.md at the verified commit]. The probe listens on loopback by default. It has no authentication, so keep it on a private network.

What it doesn't do: it isn't a capacity benchmark, and it doesn't claim to measure your ISP connection. Controlled real-network figures are tracked in #247. I'll link them once they're in.

I'd like feedback on the first-run experience, especially where the guide or output is unclear.

## Gaps to resolve before posting

- The Probe isn't published, so "runnable repo" means building from source. HN readers may not do that, so the post must say so plainly.
- #260 requires three unassisted first-run completions or the documented exception. The exception is approved on #259, but no unassisted completion has happened yet. Expect questions about this.
- Checked: Hacker News search (Algolia) returns 0 stories for `netspeed-cli` and 0 for the repo URL, so no prior Show HN is indexed. Recheck right before posting.
- No real-network performance figures exist yet, so the post makes no performance claims.
