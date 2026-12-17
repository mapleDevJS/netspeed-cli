# Branch Protection Setup — SEC-04 Runbook

## Context
Branch protection prevents force-pushes, requires CI to pass, and enforces code review.

## Steps (GitHub UI)

### 1. Enable for `main` branch

1. Go to: `https://github.com/mapleDevJS/netspeed-cli/settings/branches`
2. Click **"Add rule"** for branch: `main` (or `master`)
3. Enable these settings:
   - ✅ **Require a pull request before merging**
     - Required approvals: `1`
     - ✅ Require approvals
     - ✅ Dismiss stale pull request approvals when new commits are pushed
   - ✅ **Require status checks to pass before merging**
     - ✅ Require branches to be up to date before merging
     - Required status checks: `CI` (or `quick-checks`, `build`, `test`)
   - ✅ **Require conversation resolution before merging**
   - ✅ **Restrict who can push to matching branches** (optional — only admins)
   - ✅ **Do not allow bypassing the above settings**
   - ✅ **Require linear history** (prevents merge commits — use rebase/squash)
   - ✅ **Restrict pushes that create new branches** (optional)
4. Click **"Save changes"**

### 2. Enable for `staging` branch

Repeat step 1 for branch `staging` with the same settings.

### 3. Enable for `develop` branch

Repeat step 1 for branch `develop` with the same settings.

## Verification

After enabling, test the rules:

```bash
# Should fail — direct push to main blocked
git checkout main
echo "test" >> README.md
git commit -am "test: direct push"
git push origin main  # Should be rejected by GitHub

# Should succeed — via PR
git checkout -b test/pr-flow
echo "test" >> README.md
git commit -am "test: PR flow"
git push origin test/pr-flow
# Create PR: test/pr-flow → main
# Wait for CI to pass, then merge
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
- Direct pushes to `main`, `staging`, `develop` are blocked
- All changes must go through PRs with passing CI
- No force-pushes allowed
- Linear git history (no merge bubbles)
