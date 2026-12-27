---
status: accepted
---

# Add an opt-in interactive session next to the one-shot run

Netspeed CLI was designed as a finite test with an inline live display, and full-screen
interaction was rejected as unnecessary for that
([architecture decision](../terminal-ui-verification.md#architecture-decision)). Attracting and
keeping new users is now a goal, and a static report gives them no way to rerun a test or explore
past results. We will add a full-screen interactive session, opened only with `--interactive`,
and keep plain `netspeed-cli` as a one-shot run that prints a report and exits.

## Considered options

- **Only restyle the live display and report.** Cheapest, and still the first step, but it leaves
  history as a static table.
- **Make full-screen the default, with a flag for one-shot runs.** This is easier to discover, but
  it breaks existing scripts and habits.
- **Add an opt-in interactive session (chosen).** Existing behavior is unchanged. The cost is a
  second presentation path to maintain.

## Consequences

- The interactive session uses Ratatui. The one-shot live display keeps its own renderer, which is
  already hardened for slow terminals and clean exits, so two renderers exist on purpose.
- Ratatui 0.30.0 supports the current minimum Rust version, 1.86. Later 0.30 releases need 1.88, so
  upgrading means raising that minimum first.
- One-shot runs still never use the alternate screen, and the existing terminal test for that stays.
- Every test in an interactive session starts with a user action. Nothing repeats on a timer, which
  keeps the "not a network monitoring suite" non-goal in the [roadmap](../../ROADMAP.md) and avoids
  extra load on third-party servers.
