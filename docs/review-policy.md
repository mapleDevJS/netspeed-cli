# Review Policy

Status: **no independent human reviewer is available.** The owner confirmed on 2026-12-17
that there is no second person to review changes. This document records that fact,
the compensating controls used instead, and when to revisit. Nothing here changes
repository settings.

## What this does and does not claim

- **Not claimed:** independent review. `main` and `develop` have one human maintainer, so
  every PR is authored and merged by the same person. Recent PRs
  ([#150](https://github.com/mapleDevJS/netspeed-cli/pull/150),
  [#155](https://github.com/mapleDevJS/netspeed-cli/pull/155),
  [#159](https://github.com/mapleDevJS/netspeed-cli/pull/159),
  [#160](https://github.com/mapleDevJS/netspeed-cli/pull/160)) carry only `claude[bot]`
  comments and no approvals.
- **Claimed:** sensitive changes get an automated review and the automated checks below
  before merge, and the result is written on the PR.
- An automated review (Codex, Claude or similar) is **supplementary**. It is never recorded
  as independent approval, and no approval is made by an account the author controls.
  Scorecard's Code-Review check will keep reflecting this.

## Changes that get the compensating review

Before merging into `main` or `develop`, a change touching any of these gets the
[compensating controls](#compensating-controls):

| Area | Paths |
|---|---|
| Network, TLS and data handling | `src/` code that opens connections, parses server responses, handles TLS, or writes history/config files |
| Supply chain and build | `Cargo.toml`, `Cargo.lock`, `deny.toml`, `build.rs`, `.cargo/` |
| CI, release and publishing | `.github/`, `Justfile`, `scripts/`, `.githooks/`, `RELEASE.md`, `HOMEBREW_PUBLISHING.md` |
| Security policy | `SECURITY.md`, this file, `docs/branch-protection-setup.md`, `CLA.md` |
| Release PRs | `develop` → `main`, version PRs, formula PRs |

Documentation-only edits outside the security-policy row, typo fixes, test-only changes
and changelog entries need only `just ci-local` and the hosted `Tests` workflow.

## Compensating controls

1. `just ci-local` passes on the exact candidate commit (already required; recorded in the PR
   verification record), and so does the hosted `Tests` workflow on the PR head. `just ci-local`
   covers only the machine it runs on, so the hosted run is the Ubuntu evidence.
2. CodeQL default setup passes on the PR (see [static-analysis.md](static-analysis.md)).
3. An automated review runs on the PR head commit, using a tool and prompt that are not
   the ones that wrote the change when practical. The PR description records the tool,
   the reviewed SHA, and each finding as *fixed* or *declined with a reason*.
4. For dependency or CI-action bumps, `cargo deny check` and a look at the upstream
   changelog or diff. Dependabot is the author here, so the maintainer's own reading
   is the only human review.

Findings are triaged by the maintainer; an automated tool cannot waive its own finding.

## Emergency exception

When a fix cannot wait (an actively exploited vulnerability, a release that harms users, a
leaked credential), the maintainer may merge after `just ci-local` alone, writing
`Emergency merge: <reason>` in the PR. The automated review then runs on the merged
commit within **7 days**, and any finding is fixed in a normal PR. `just ci-local` gives no
Ubuntu evidence on another system, so check the hosted `Tests` run too once it finishes. Convenience and
deadlines are not emergencies.

## Repository ruleset

**Recommendation: do not require approvals now.** GitHub never lets an author approve
their own PR, so a required-approval rule with one maintainer can only be met by
bypassing it. Every sensitive PR would use the bypass, which adds friction and trains the
habit of bypassing without adding review. Keep the current settings: PRs into `main`,
no force pushes, linear history on `main`, and `license/cla` on `develop` (see
[branch-protection-setup.md](branch-protection-setup.md)).

Not applied; kept ready for when a second human exists:

| Setting | Value |
|---|---|
| Required approvals | 1, with **Require approval of the most recent reviewable push** |
| Dismiss stale approvals | on |
| Code owners | on, `CODEOWNERS` covering the paths in the table above, with the second person listed |
| Bypass list | owner, "pull request" mode only |

Rollback: Settings → Rules → Rulesets → set *Enforcement status* to Disabled, or delete the
ruleset. Nothing in the repository or its history changes.

**Revisit when** a person with a separate GitHub account agrees to review sensitive-path PRs
and is given Triage or Write access. That grant is the owner's decision. Until then this
document and the ruleset stay as they are.

## Scorecard

Code-Review will stay low while PRs have no human approver other than the author. That is
the accurate result. Do not rewrite history, backdate approvals or add a second account
the owner controls to change it. After a second reviewer exists and approves a
representative PR, run `Security Scorecard` (or
`scorecard --repo=github.com/mapleDevJS/netspeed-cli --checks=Code-Review`), then record
before and after values and the date, and note separately that earlier history still
counts against the score.

Baseline, 2026-12-17 ([run 49986224068](https://github.com/mapleDevJS/netspeed-cli/actions/runs/49986224068)): **Code-Review 0**, "0 of 27 approved
changesets". Compare against that.

## Issue #156 status

| Acceptance item | Status |
|---|---|
| Documented review path and emergency exception | Done (this file) |
| Smallest ruleset, with rollback, shown to the owner | Done; owner chose not to apply it |
| Representative PR approved by someone other than the author | **Not met**, no reviewer available |
| Fresh Scorecard Code-Review comparison | Baseline recorded (0 of 27 approved changesets, 2026-12-17). **Not met:** nothing has changed to compare |

The issue should stay open or be closed as *deferred* with that reason, not as fixed.
