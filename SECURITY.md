# Security Policy

## Supported Versions

Security fixes are provided for the [latest stable Netspeed CLI release](https://github.com/mapleDevJS/netspeed-cli/releases/latest).
Older releases are not maintained separately. If you are affected, check
whether upgrading resolves the problem before assuming you are still exposed.

## Reporting a Vulnerability

Use [GitHub's private vulnerability report](https://github.com/mapleDevJS/netspeed-cli/security/advisories/new).
If that form is unavailable to you, [email the maintainer](mailto:alexey.ivanov.js@gmail.com) instead.
Please do not use public Issues, Discussions, or PRs for the initial report or
for follow-ups. Reply in the same private thread if you need to follow up.

A useful initial report includes:

- The Netspeed CLI version, operating system, and how you installed it.
- The affected component, what you observed, and the possible impact.
- Any relevant, redacted evidence you already have. Do not send secrets,
  private configuration, precise locations, or unredacted benchmark output.

Do not test third-party Speedtest servers or infrastructure you do not control
or lack permission to test. The maintainer will review the report when available
and can coordinate next steps and disclosure with you privately. This project
does not promise a fixed response time.

For ordinary bugs, use [Issues](https://github.com/mapleDevJS/netspeed-cli/issues).
For harassment or other community conduct concerns, see the
[Code of Conduct](CODE_OF_CONDUCT.md#report-a-concern-privately).

## Security Practices

Netspeed CLI uses GitHub-managed CodeQL for static code scanning. The project
also checks Rust dependencies against known advisories and provides a
[manual Security Audit workflow](.github/workflows/security-audit.yml).
These checks are not a guarantee that all vulnerabilities will be found.

Normal network discovery and measurements can contact Speedtest.net and
selected servers, which may be operated by third parties and see your
network address. See the [README privacy notes](README.md#privacy) before
sharing a result or including diagnostic output in a report.
