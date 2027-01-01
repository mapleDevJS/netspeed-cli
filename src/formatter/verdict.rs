// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! One plain sentence or two on what a result means, chosen by fixed rules.
//!
//! The rules are described in `docs/METHODOLOGY.md`.

use crate::grades::{self, LetterGrade};
use crate::profiles::UserProfile;
use crate::types::{PhaseState, TestResult};

/// How a grade reads in the sentence. Ordered from best to worst.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Good,
    Fair,
    Poor,
}

impl Level {
    /// Follows the color bands of the grades, with `D` counted as poor.
    #[must_use]
    fn of(grade: LetterGrade) -> Self {
        match grade {
            g if g <= LetterGrade::B => Self::Good,
            g if g <= LetterGrade::CMinus => Self::Fair,
            _ => Self::Poor,
        }
    }

    #[must_use]
    fn speed(self) -> &'static str {
        match self {
            Self::Good => "fast",
            Self::Fair => "moderately fast",
            Self::Poor => "slow",
        }
    }
}

/// The values of the phases that ran. Anything else is `None`.
struct Measured {
    ping: Option<f64>,
    jitter: Option<f64>,
    loss: Option<f64>,
    download: Option<f64>,
    upload: Option<f64>,
    /// Latency added while downloading, then while uploading, in milliseconds.
    added: [Option<f64>; 2],
    /// Whether throughput varied widely during either transfer.
    varied: bool,
}

impl Measured {
    #[must_use]
    fn new(result: &TestResult) -> Self {
        let valid = |value: Option<f64>| value.filter(|v| v.is_finite() && *v >= 0.0);
        let ran = |state: &PhaseState| *state != PhaseState::Skipped;
        let pinged = ran(&result.phases.ping.state);
        let downloaded = ran(&result.phases.download.state);
        let uploaded = ran(&result.phases.upload.state);
        let ping = valid(result.ping).filter(|_| pinged);
        let download = valid(result.download).filter(|_| downloaded);
        let upload = valid(result.upload).filter(|_| uploaded);
        let added = |load: Option<f64>| Some((valid(load)? - ping?).max(0.0));
        let varies = |cv: Option<f64>| {
            valid(cv)
                .is_some_and(|cv| Level::of(grades::grade_stability(cv * 100.0)) == Level::Poor)
        };
        Self {
            ping,
            jitter: valid(result.jitter).filter(|_| pinged),
            loss: valid(result.packet_loss).filter(|loss| pinged && *loss > 0.0 && *loss <= 100.0),
            download,
            upload,
            added: [
                added(result.latency_download).filter(|_| download.is_some()),
                added(result.latency_upload).filter(|_| upload.is_some()),
            ],
            varied: (download.is_some() && varies(result.download_cv))
                || (upload.is_some() && varies(result.upload_cv)),
        }
    }
}

/// What the result means for `profile`, or `None` if nothing was measured.
#[must_use]
pub(crate) fn verdict(result: &TestResult, profile: UserProfile) -> Option<String> {
    let measured = Measured::new(result);
    let level = |bps: Option<f64>, grade: fn(f64, UserProfile) -> LetterGrade| {
        bps.map(|bps| Level::of(grade(bps / 1_000_000.0, profile)))
    };
    let download = level(measured.download, grades::grade_download);
    let upload = level(measured.upload, grades::grade_upload);
    if download.is_none() && upload.is_none() {
        let anything = measured.ping.is_some() || measured.jitter.is_some();
        let text = "too little was measured to sum up this result.".to_string();
        return anything.then(|| opening(result, text));
    }
    let jittery = measured
        .jitter
        .is_some_and(|jitter| Level::of(grades::grade_jitter(jitter, profile)) != Level::Good);
    let unsteady = jittery || measured.loss.is_some() || measured.varied;
    // Without jitter, a run with nothing wrong is not known to be steady.
    let steady = !unsteady && measured.jitter.is_some();

    let mut text = opening(result, headline(download, upload, steady, unsteady));
    if let Some(consequence) = consequence(&measured, profile, jittery, download, upload) {
        text.push(' ');
        text.push_str(&consequence);
    }
    Some(text)
}

/// Starts the text: with the path for a Probe run, else with a capital letter.
#[must_use]
fn opening(result: &TestResult, mut text: String) -> String {
    if result.probe.is_some() {
        return format!("Path to this Probe: {text}");
    }
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

/// The first sentence, in lower case.
#[must_use]
fn headline(
    download: Option<Level>,
    upload: Option<Level>,
    steady: bool,
    unsteady: bool,
) -> String {
    // Two figures, or one direction on its own, follow the steadiness: "steady, with ...".
    let (speed, named) = match (download, upload) {
        (Some(down), Some(up)) if down == up => (down.speed().to_string(), false),
        (Some(down), Some(up)) => (
            format!("{} downloads and {} uploads", down.speed(), up.speed()),
            true,
        ),
        (Some(down), None) => (format!("{} downloads", down.speed()), true),
        (None, Some(up)) => (format!("{} uploads", up.speed()), true),
        (None, None) => (String::new(), false),
    };
    match (steady, unsteady, named) {
        (_, true, true) => format!("unsteady, with {speed}."),
        (_, true, false) => format!("{speed}, but unsteady."),
        (true, false, true) => format!("steady, with {speed}."),
        (true, false, false) => format!("{speed} and steady."),
        (false, false, _) => format!("{speed}."),
    }
}

/// The one thing most worth knowing, in order of how much it is likely to be noticed.
#[must_use]
fn consequence(
    measured: &Measured,
    profile: UserProfile,
    jittery: bool,
    download: Option<Level>,
    upload: Option<Level>,
) -> Option<String> {
    // What lag spoils for this profile.
    let activity = match profile {
        UserProfile::PowerUser => "calls and games",
        UserProfile::Gamer => "games",
        UserProfile::Streamer => "live video",
        UserProfile::RemoteWorker | UserProfile::Casual => "calls",
    };
    if let Some(loss) = measured.loss {
        return Some(format!(
            "{loss:.1}% of latency probes failed, so {activity} may drop out."
        ));
    }
    let rises = measured.added.map(|added| {
        added.is_some_and(|added| Level::of(grades::grade_bufferbloat(added)) != Level::Good)
    });
    let during = match rises {
        [true, true] => Some(("downloads and uploads", "transfer")),
        [true, false] => Some(("downloads", "download")),
        [false, true] => Some(("uploads", "upload")),
        [false, false] => None,
    };
    if let Some((directions, verb)) = during {
        return Some(format!(
            "Latency rises during {directions}, so {activity} may lag while files {verb}."
        ));
    }
    if measured
        .ping
        .is_some_and(|ping| Level::of(grades::grade_ping(ping, profile)) != Level::Good)
    {
        return Some(format!(
            "Latency is high, so {activity} may respond slowly."
        ));
    }
    if jittery {
        return Some(format!("Latency varies, so {activity} may stutter."));
    }
    if download == Some(Level::Poor) {
        let effect = match profile {
            UserProfile::Gamer => "game downloads and updates may take a while",
            UserProfile::Streamer => "the highest video quality may buffer",
            UserProfile::RemoteWorker => "large file downloads may take a while",
            UserProfile::PowerUser | UserProfile::Casual => "large downloads may take a while",
        };
        return Some(format!(
            "Download speed is low for this profile, so {effect}."
        ));
    }
    if upload == Some(Level::Poor) {
        let effect = match profile {
            UserProfile::PowerUser => "large uploads may take a while",
            UserProfile::Gamer => "sharing clips may take a while",
            UserProfile::Streamer => "live streams may drop in quality",
            UserProfile::RemoteWorker => "sharing files and screens may be slow",
            UserProfile::Casual => "sending large files may take a while",
        };
        return Some(format!(
            "Upload speed is low for this profile, so {effect}."
        ));
    }
    measured
        .varied
        .then(|| "Speed varied during the test, so transfer times may vary.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{PhaseResult, ProbeTarget};

    const PROFILES: [UserProfile; 5] = [
        UserProfile::PowerUser,
        UserProfile::Gamer,
        UserProfile::Streamer,
        UserProfile::RemoteWorker,
        UserProfile::Casual,
    ];

    /// Good for every profile.
    fn good() -> TestResult {
        TestResult {
            ping: Some(2.0),
            jitter: Some(0.4),
            packet_loss: Some(0.0),
            download: Some(1_200_000_000.0),
            upload: Some(600_000_000.0),
            latency_download: Some(5.0),
            latency_upload: Some(6.0),
            ..TestResult::default()
        }
    }

    /// Poor speed for every profile, with nothing else wrong.
    fn slow() -> TestResult {
        TestResult {
            download: Some(2_000_000.0),
            upload: Some(1_000_000.0),
            ..good()
        }
    }

    fn check(cases: &[(&str, UserProfile, TestResult, Option<&str>)]) {
        for (name, profile, result, expected) in cases {
            assert_eq!(
                verdict(result, *profile).as_deref(),
                *expected,
                "{name} ({})",
                profile.name()
            );
        }
    }

    fn change(mut result: TestResult, edit: impl FnOnce(&mut TestResult)) -> TestResult {
        edit(&mut result);
        result
    }

    #[test]
    fn a_good_result_is_fast_and_steady_for_every_profile() {
        for profile in PROFILES {
            check(&[("good", profile, good(), Some("Fast and steady."))]);
        }
    }

    #[test]
    fn latency_under_load_names_what_the_profile_may_notice() {
        let upload = change(good(), |r| r.latency_upload = Some(90.0));
        for (profile, activity) in
            PROFILES
                .into_iter()
                .zip(["calls and games", "games", "live video", "calls", "calls"])
        {
            let expected = format!(
                "Fast and steady. Latency rises during uploads, so {activity} may lag while files upload."
            );
            check(&[("upload load", profile, upload.clone(), Some(&expected))]);
        }
        check(&[
            (
                "download load",
                UserProfile::Casual,
                change(good(), |r| r.latency_download = Some(90.0)),
                Some(
                    "Fast and steady. Latency rises during downloads, so calls may lag while files download.",
                ),
            ),
            (
                "both directions",
                UserProfile::Casual,
                change(good(), |r| {
                    r.latency_download = Some(90.0);
                    r.latency_upload = Some(90.0);
                }),
                Some(
                    "Fast and steady. Latency rises during downloads and uploads, so calls may lag while files transfer.",
                ),
            ),
        ]);
    }

    #[test]
    fn poor_speed_names_the_slower_direction_for_every_profile() {
        for (profile, consequence) in PROFILES.into_iter().zip([
            "large downloads may take a while",
            "game downloads and updates may take a while",
            "the highest video quality may buffer",
            "large file downloads may take a while",
            "large downloads may take a while",
        ]) {
            let expected = format!(
                "Slow and steady. Download speed is low for this profile, so {consequence}."
            );
            check(&[("slow", profile, slow(), Some(&expected))]);
        }
        for (profile, consequence) in PROFILES.into_iter().zip([
            "large uploads may take a while",
            "sharing clips may take a while",
            "live streams may drop in quality",
            "sharing files and screens may be slow",
            "sending large files may take a while",
        ]) {
            let expected = format!(
                "Steady, with fast downloads and slow uploads. Upload speed is low for this profile, so {consequence}."
            );
            let result = change(good(), |r| r.upload = Some(1_000_000.0));
            check(&[("slow upload", profile, result, Some(&expected))]);
        }
    }

    #[test]
    fn lost_probes_high_latency_and_variation_are_described() {
        let profile = UserProfile::RemoteWorker;
        check(&[
            (
                "loss outranks load",
                profile,
                change(good(), |r| {
                    r.packet_loss = Some(12.5);
                    r.latency_upload = Some(900.0);
                }),
                Some("Fast, but unsteady. 12.5% of latency probes failed, so calls may drop out."),
            ),
            (
                "high idle latency",
                profile,
                change(good(), |r| {
                    r.ping = Some(200.0);
                    r.latency_download = Some(200.0);
                    r.latency_upload = Some(200.0);
                }),
                Some("Fast and steady. Latency is high, so calls may respond slowly."),
            ),
            (
                "jitter",
                profile,
                change(good(), |r| r.jitter = Some(40.0)),
                Some("Fast, but unsteady. Latency varies, so calls may stutter."),
            ),
            (
                "throughput variation",
                profile,
                change(good(), |r| r.download_cv = Some(0.4)),
                Some(
                    "Fast, but unsteady. Speed varied during the test, so transfer times may vary.",
                ),
            ),
        ]);
    }

    #[test]
    fn skipped_and_missing_measurements_are_never_guessed() {
        let profile = UserProfile::Casual;
        let no_upload = change(good(), |r| r.phases.upload = PhaseResult::skipped("off"));
        check(&[
            (
                "skipped upload",
                profile,
                no_upload,
                Some("Steady, with fast downloads."),
            ),
            (
                "no download",
                profile,
                change(good(), |r| r.download = None),
                Some("Steady, with fast uploads."),
            ),
            (
                "no jitter",
                profile,
                change(good(), |r| r.jitter = None),
                Some("Fast."),
            ),
            (
                "skipped load is ignored",
                profile,
                change(good(), |r| {
                    r.latency_upload = Some(900.0);
                    r.phases.upload = PhaseResult::skipped("off");
                }),
                Some("Steady, with fast downloads."),
            ),
            (
                "no speeds",
                profile,
                change(good(), |r| {
                    r.download = None;
                    r.upload = None;
                }),
                Some("Too little was measured to sum up this result."),
            ),
            (
                "skipped download",
                profile,
                change(good(), |r| {
                    r.latency_download = Some(900.0);
                    r.phases.download = PhaseResult::skipped("off");
                }),
                Some("Steady, with fast uploads."),
            ),
            (
                "skipped ping is ignored",
                profile,
                change(good(), |r| {
                    r.ping = Some(900.0);
                    r.packet_loss = Some(50.0);
                    r.phases.ping = PhaseResult::skipped("off");
                }),
                Some("Fast."),
            ),
            ("nothing", profile, TestResult::default(), None),
            (
                "invalid values",
                profile,
                TestResult {
                    ping: Some(f64::NAN),
                    download: Some(-1.0),
                    ..TestResult::default()
                },
                None,
            ),
        ]);
    }

    #[test]
    fn differing_speeds_name_both_directions() {
        let mixed = |edit: fn(&mut TestResult)| {
            change(good(), |r| {
                r.upload = Some(100_000_000.0);
                edit(r);
            })
        };
        check(&[
            (
                "unsteady",
                UserProfile::PowerUser,
                mixed(|r| r.jitter = Some(40.0)),
                Some(
                    "Unsteady, with fast downloads and moderately fast uploads. Latency varies, so calls and games may stutter.",
                ),
            ),
            (
                "steadiness unknown",
                UserProfile::PowerUser,
                mixed(|r| r.jitter = None),
                Some("Fast downloads and moderately fast uploads."),
            ),
        ]);
    }

    #[test]
    fn lost_probes_are_named_for_every_profile() {
        let lossy = change(good(), |r| r.packet_loss = Some(25.0));
        for (profile, activity) in
            PROFILES
                .into_iter()
                .zip(["calls and games", "games", "live video", "calls", "calls"])
        {
            let expected = format!(
                "Fast, but unsteady. 25.0% of latency probes failed, so {activity} may drop out."
            );
            check(&[("loss", profile, lossy.clone(), Some(&expected))]);
        }
    }

    #[test]
    fn a_probe_run_describes_the_path_to_that_probe() {
        let probe = |result: TestResult| {
            change(result, |r| {
                r.probe = Some(ProbeTarget {
                    url: "http://127.0.0.1:8787".into(),
                    version: "0.18.0".into(),
                    api_version: 1,
                });
            })
        };
        for profile in PROFILES {
            check(&[(
                "probe",
                profile,
                probe(good()),
                Some("Path to this Probe: fast and steady."),
            )]);
        }
        check(&[
            (
                "poor result",
                UserProfile::Casual,
                probe(slow()),
                Some(
                    "Path to this Probe: slow and steady. Download speed is low for this profile, so large downloads may take a while.",
                ),
            ),
            (
                "too little",
                UserProfile::Casual,
                probe(change(good(), |r| {
                    r.download = None;
                    r.upload = None;
                })),
                Some("Path to this Probe: too little was measured to sum up this result."),
            ),
        ]);
    }
}
