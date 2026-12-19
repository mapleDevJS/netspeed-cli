# Adoption baseline

Dated distribution counts for netspeed-cli. These are platform counters, not unique installs or users. Downloads, install events and repeat users are different measures and must not be treated as interchangeable.

## Observation

- Captured: 2026-12-19 02:56 UTC
- Follow-up due: 2027-01-18 (30 days after capture)
- Versions in scope: crates.io `netspeed-cli` 0.18.0 (latest), GitHub Releases v0.1.0 through v0.18.0

## Results

| Source | Metric | Value | Definition / window |
|---|---|---|---|
| crates.io | All-time downloads | 272 | Crate total, all versions. Window: since 2026-04-05 (crate created) |
| crates.io | Recent downloads | 69 | crates.io "recent" counter (trailing ~90 days) |
| GitHub Releases | Asset downloads | 209 | Sum of `download_count` across all assets of 28 releases. Window: since 2026-04-04 |
| Homebrew tap | Install counts | Not available | No authorized source for tap install data was used. Not zero; not measured |

GitHub Release totals by version are not broken out here; re-run the commands below to get them.

## Commands

Repeat these to refresh the baseline:

```bash
date -u +%Y-%m-%dT%H:%M:%SZ

# crates.io totals and recent downloads
curl -s "https://crates.io/api/v1/crates/netspeed-cli" -H "User-Agent: netspeed-cli-adoption-baseline" \
  | python3 -c 'import json,sys; c=json.load(sys.stdin)["crate"]; print(c["downloads"], c["recent_downloads"])'

# GitHub Release asset downloads (all pages)
gh api repos/mapleDevJS/netspeed-cli/releases --paginate \
  --jq '.[] | [.tag_name, ([.assets[].download_count] | add // 0)] | @tsv'
```

## Limitations

- crates.io and GitHub counters are cumulative and may include CI, mirrors and automated re-downloads.
- GitHub asset counts include every asset (binaries, checksums, SBOM), so one install can count more than once.
- Neither source identifies unique users or installs.
- Homebrew tap install data is not included. Add it only from an authorized source, labelled with its definition.
