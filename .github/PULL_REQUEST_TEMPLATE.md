## Description

Brief description of changes made.

## Issue link and resolution

Refs #<issue-number>

<!-- Replace the placeholder with the same-repository issue number, or say "No issue"
if none applies. For fully scoped work, verify the link in Development; a branch
created from the issue with the intended base can link the new PR.
For partial work, umbrella issues, or pending release acceptance, use only a text
reference (Refs), or link a fully scoped child. Refs does not neutralize a separate
Development link when the PR reaches the default branch. Use Refs on develop.
Only in a PR targeting main that fully satisfies the issue, replace Refs with a
standalone closing keyword and the issue number. Never use closing keywords in
commit messages for partial work. Do not close an issue just because one PR merged. -->

## Type of Change

- [ ] Bug fix (non-breaking change which fixes an issue)
- [ ] New feature (non-breaking change which adds functionality)
- [ ] Breaking change (fix or feature that would cause existing functionality to not work as expected)
- [ ] Documentation update
- [ ] Performance improvement
- [ ] Code refactoring

## Checklist

- [ ] I have read and agree to the CLA in [CLA.md](../blob/HEAD/CLA.md). (A reminder only; the CLA Assistant bot is the authoritative gate.)
- [ ] I have read the [CONTRIBUTING](CONTRIBUTING.md) document
- [ ] My code follows the project's style guidelines (cargo fmt, clippy clean)
- [ ] I have added tests that prove my fix is effective or that my feature works
- [ ] New and existing unit tests pass locally with my changes
- [ ] I have updated the documentation (README, Cargo `description`, `--help`, CHANGELOG) for any user-visible change, or explained below why none is needed
- [ ] User-visible changes are recorded in CHANGELOG under **Unreleased**, or the PR explains why no entry is needed.

## Documentation impact

List the docs changed in this PR, or explain why the affected behavior does not change them. Check the README and CLI help for flags/defaults/examples; methodology, worked examples and output schemas for measurement semantics or units; and platform/deployment docs where relevant. CI catches mechanical drift, not all misleading prose.

- [ ] Commit credits reflect the actual contributors or automation; substantial AI assistance is noted below.

## Testing

Describe the tests you ran to verify your changes:

```bash
# Example: cargo test
# Example: cargo clippy -- -D warnings
```

## Verification record

- AI assistance (if substantial, name the tool and what it helped produce):
- Candidate commit SHA:
- `just ci-local` result:
- Manual platform workflow, if needed (run link and matching head SHA):
- Native/platform checks: PASS / FAIL / NOT RUN (include evidence or reason):
- Accessibility or participant checks, if applicable: PASS / FAIL / NOT RUN:

The hosted Ubuntu checks (`Tests` workflow) and GitHub-managed CodeQL checks are separate from the
local gate. Link only checks that actually ran on the candidate commit; missing
evidence is unverified. AI attribution is not a review or an approval.

## Screenshots (if applicable)

Add screenshots to help explain your changes.
