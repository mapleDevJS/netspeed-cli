# Branch Protection Setup — SEC-04 Runbook

## Context

Branch protection blocks force-pushes and deletions of the long-lived branches and
decides which checks a pull request must pass. The project has one maintainer, so
required approvals stay at 0; [review-policy.md](review-policy.md) explains why and
holds the ruleset to apply once a second reviewer exists.

Only two long-lived branches exist: `main` (releases) and `develop` (integration).
There is no `staging` branch.

## Current settings (read from the GitHub API on 2026-12-17)

| Setting | `main` | `develop` |
|---|---|---|
| Pull request required | Yes, 0 approvals, stale approvals dismissed | Yes, 0 approvals |
| Required status checks | None | `license/cla` |
| Require branch up to date | Yes | No |
| Conversation resolution | Required | Not required |
| Linear history | Required | Not required |
| Applies to admins | Yes | No |
| Force-push and deletion | Blocked | Blocked |

## Check names you can require

Only checks that run on every pull request can be required. `ci.yml`, CodeQL's
manual workflow and the other `workflow_dispatch` workflows do not, so requiring
`CI` would block every merge.

| Check | Comes from | Runs on |
|---|---|---|
| `Test (ubuntu-latest)`, `Test (ubuntu-24.04-arm)`, `Quality (ubuntu-latest)` | `.github/workflows/tests.yml` | Pushes and PRs to `develop` and `main` |
| `Test (windows-latest)`: do not require it | `.github/workflows/tests.yml` | Pushes to `develop` and manual dispatch; skipped on PRs |
| `license/cla` | CLA Assistant app | Every PR |
| `Analyze (rust)`, `Analyze (actions)`, `Analyze (python)`, `Analyze (ruby)` | CodeQL default setup | Every PR |

## Suggested changes (owner decision, not applied)

1. Add `Test (ubuntu-latest)` and `Quality (ubuntu-latest)` as required checks on `main` and `develop`,
   so a failing run blocks the merge instead of only showing red. `Test (ubuntu-24.04-arm)` can be
   required the same way; until it is, a failure on arm64 does not block the merge.
2. Add `license/cla` as a required check on `main` too, as step 4 of the CLA section
   below already says.
3. Turn on **Automatically delete head branches** (Settings → General) so merged
   release and feature branches do not pile up.

To apply 1 and 2 in the GitHub UI: Settings → Branches → edit the rule for the branch →
**Require status checks to pass before merging** → search for the check name → Save.
To undo, remove the check from the list.

## Verification

```bash
# Should fail: direct push to main is blocked
git checkout main
echo "test" >> README.md
git commit -am "test: direct push"
git push origin main  # rejected by GitHub

# Should succeed: through a PR
git checkout -b test/pr-flow
echo "test" >> README.md
git commit -am "test: PR flow"
git push origin test/pr-flow
# Open a PR into develop, wait for the required checks, then close it unmerged
```

## CLA Assistant (owner-only setup)

The project requires a signed [CLA](../CLA.md) before a PR is merged, collected by the
hosted [CLA Assistant](https://cla-assistant.io) GitHub App. It adds no workflow YAML,
so the workflow policy in CONTRIBUTING.md is unchanged. Do this once, before merging any
external PR and before tagging v0.14.0:

1. Sign in at cla-assistant.io with the repository owner account and link
   `mapleDevJS/netspeed-cli`.
2. Point it at the agreement text in `CLA.md` (a gist or file URL it accepts) and
   require a signature from every contributor.
3. Add the maintainer account and bots (`dependabot[bot]`, `github-actions[bot]`) to
   its allowlist so they are not prompted.
4. Under branch protection for `main` and `develop`, add the `license/cla` status
   check as **required**.

### Verifying the bot

1. From an account that is not on the allowlist, fork the repository and open a
   trivial PR (for example a typo fix) against `develop`.
2. Confirm the bot comments with the signing instructions and the `license/cla` status
   is pending, blocking the merge.
3. Sign as that account and confirm the status turns green and a second PR from the
   same account is not prompted again.
4. Close the test PR without merging.

## Expected Result

- Direct pushes to `main` and `develop` are blocked.
- Every change reaches them through a PR that passes the required checks.
- No force-pushes or deletions of either branch.
- `main` keeps a linear history.
