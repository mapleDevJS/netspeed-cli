## Description

Brief description of changes made.

Fixes #(issue)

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
- [ ] I have added my changes to the CHANGELOG under the "Unreleased" section

## Testing

Describe the tests you ran to verify your changes:

```bash
# Example: cargo test
# Example: cargo clippy -- -D warnings
```

## Verification record

- Candidate commit SHA:
- `just ci-local` result:
- Manual platform workflow, if needed (run link and matching head SHA):
- Native/platform checks: PASS / FAIL / NOT RUN (include evidence or reason):
- Accessibility or participant checks, if applicable: PASS / FAIL / NOT RUN:

Repository YAML workflows are manual-only for pull requests; GitHub default
CodeQL may run separately. Local hooks are bypassable, and missing verification
evidence is unverified, not an implicit pass.

## Screenshots (if applicable)

Add screenshots to help explain your changes.
