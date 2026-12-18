## Description

Brief description of changes made.

Refs #(issue)

<!-- Use `Closes #N` only for a PR into main: GitHub closes issues only when the
change reaches the default branch. For PRs into develop, use `Refs #N`; shipped
issues are closed after the release with scripts/close_shipped_issues.py
(see CONTRIBUTING.md, Issues). -->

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

The hosted Ubuntu test and GitHub-managed CodeQL checks are separate from the
local gate. Link only checks that actually ran on the candidate commit; missing
evidence is unverified. AI attribution is not a review or an approval.

## Screenshots (if applicable)

Add screenshots to help explain your changes.
