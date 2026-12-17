# Roadmap

Status: **draft proposed on 2026-12-17; the maintainer confirms or edits it.** This is the
direction for the next 12 months (to December 2027), not a commitment: priorities move with
security findings and with what users report. Progress is tracked in the linked issues.

## Next 12 months

**Supply chain and release integrity**
- Sign release artifacts and version tags ([#174](https://github.com/mapleDevJS/netspeed-cli/issues/174)).
- Make release builds repeatable and verify it ([#175](https://github.com/mapleDevJS/netspeed-cli/issues/175)).
- Keep `cargo audit` and `cargo deny` clean and dependencies current.

**Security hardening**
- Prefer encrypted transport for measurement traffic where servers support it
  ([#176](https://github.com/mapleDevJS/netspeed-cli/issues/176)).
- Keep production code free of `unsafe` except the audited terminal and environment calls, and
  run them under Miri or a sanitizer ([#178](https://github.com/mapleDevJS/netspeed-cli/issues/178)).
  Build hardening is described in [docs/security-audit.md](docs/security-audit.md).

**Quality**
- Run the test suite automatically on pushes and pull requests
  ([#173](https://github.com/mapleDevJS/netspeed-cli/issues/173)).
- Raise the coverage gate and measure branch coverage
  ([#182](https://github.com/mapleDevJS/netspeed-cli/issues/182)).
- Keep results comparable with speedtest.net and record any methodology change in
  [CHANGELOG.md](CHANGELOG.md) and [docs/METHODOLOGY.md](docs/METHODOLOGY.md).
- Keep the local pre-push gate fast ([#164](https://github.com/mapleDevJS/netspeed-cli/issues/164)).

**Project health**
- Find a second maintainer for access continuity and independent review
  ([#179](https://github.com/mapleDevJS/netspeed-cli/issues/179)).
- Prepare CLI output for localization, at lower priority
  ([#180](https://github.com/mapleDevJS/netspeed-cli/issues/180)).

## Non-goals

- **No telemetry, analytics or crash reporting.** See the Privacy section of the [README](README.md#privacy).
- **No hosted result service run by the project.** Result sharing stays opt-in against a
  server you configure ([docs/SHARE_SERVER.md](docs/SHARE_SERVER.md)).
- **Not a network monitoring suite.** No daemon, packet capture, traceroute or continuous
  monitoring; netspeed-cli runs a test and exits.
- **No relaxing of the release gate** to ship faster: speed-ups must keep the same checks.

Suggestions are welcome as issues; see [CONTRIBUTING.md](CONTRIBUTING.md).
