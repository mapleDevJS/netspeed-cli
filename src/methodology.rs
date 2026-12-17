// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Measurement methodology version.
//!
//! `docs/METHODOLOGY.md` defines how every metric is measured and how grades
//! are derived. [`METHODOLOGY_VERSION`] is the single source of truth for the
//! `methodology_version` field in JSON, JSONL and CSV output, the human-readable
//! footer, and shared reports.
//!
//! Versioning follows semantic versioning and is independent of the crate
//! version:
//!
//! - **major**: a metric definition changed in a way that makes results from
//!   different versions non-comparable (for example a different sustained
//!   throughput percentile or trimming rule).
//! - **minor**: a metric or reported field was added without changing existing
//!   definitions.
//! - **patch**: wording or documentation corrections only.
//!
//! Bump it whenever `docs/METHODOLOGY.md` changes a definition, and record the
//! change in both that document's history table and `CHANGELOG.md`.

/// Current measurement methodology version.
pub const METHODOLOGY_VERSION: &str = "2.0.0";

/// Methodology version of results that carry no recorded version.
///
/// Results saved by releases up to 0.13.0 predate the field; they were produced
/// with the definitions that became methodology 1.0.0. This stays `1.0.0` when
/// [`METHODOLOGY_VERSION`] moves on, so an old result is never relabelled with a
/// definition it was not computed under.
pub(crate) const UNVERSIONED_METHODOLOGY_VERSION: &str = "1.0.0";

/// Canonical location of the methodology document.
pub const METHODOLOGY_URL: &str =
    "https://github.com/mapleDevJS/netspeed-cli/blob/main/docs/METHODOLOGY.md";

/// Methodology documentation at the tag matching the package version.
pub const RELEASE_METHODOLOGY_URL: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/blob/v",
    env!("CARGO_PKG_VERSION"),
    "/docs/METHODOLOGY.md"
);

/// Methodology version assumed for results persisted before it was recorded.
pub(crate) fn default_methodology_version() -> String {
    UNVERSIONED_METHODOLOGY_VERSION.to_string()
}

/// Text printed by `--methodology`.
#[must_use]
pub fn describe() -> String {
    format!(
        "netspeed-cli measurement methodology v{METHODOLOGY_VERSION}\n\
         Document: {RELEASE_METHODOLOGY_URL}\n\
         Development builds: use docs/METHODOLOGY.md from the exact checkout\n\
         Every JSON, JSONL and CSV result carries this version as `methodology_version`."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_valid_semver_triplet() {
        let parts: Vec<&str> = METHODOLOGY_VERSION.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()));
    }

    #[test]
    fn describe_mentions_version_and_url() {
        let text = describe();
        assert!(text.contains(METHODOLOGY_VERSION));
        assert!(text.contains(RELEASE_METHODOLOGY_URL));
    }

    #[test]
    fn unversioned_results_keep_the_pre_versioning_definition() {
        assert_eq!(default_methodology_version(), "1.0.0");
        assert_ne!(default_methodology_version(), METHODOLOGY_VERSION);
    }
}
