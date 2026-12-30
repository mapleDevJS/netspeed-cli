// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! `CLI flags > config file > built-in defaults`, checked through the real binary.
//!
//! Every run uses `--dry-run` or fails during setup, so nothing here uses the network.
//! Unix only: on Windows the config directory cannot be redirected with an environment variable.
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Cli {
    home: tempfile::TempDir,
}

impl Cli {
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_netspeed-cli"));
        command
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path().join("config"))
            .env("XDG_DATA_HOME", self.home.path().join("data"))
            .env("NO_COLOR", "1");
        command
    }

    /// An isolated home whose config file holds `toml`.
    fn with_config(toml: &str) -> Self {
        let cli = Self {
            home: tempfile::tempdir().unwrap(),
        };
        let path = cli.config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, toml).unwrap();
        cli
    }

    fn config_path(&self) -> PathBuf {
        let shown = text(&self.run(&["--show-config-path"]));
        let path = PathBuf::from(shown.trim().split_once(": ").unwrap().1);
        assert!(path.starts_with(self.home.path()), "not isolated: {path:?}");
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }

    fn dry_run(&self, args: &[&str]) -> String {
        let output = self.run(&[&["--dry-run"], args].concat());
        assert!(output.status.success(), "{}", text(&output));
        text(&output)
    }
}

impl Drop for Cli {
    /// Give access back, so that the temporary home can be deleted.
    fn drop(&mut self) {
        let _ = Command::new("chmod")
            .args(["-R", "u+rwX"])
            .arg(self.home.path())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn explicit_timeout_equal_to_the_default_beats_the_file() {
    let cli = Cli::with_config("timeout = 60\n");
    assert!(cli.dry_run(&[]).contains("Timeout: 60s"));
    assert!(cli.dry_run(&["--timeout", "10"]).contains("Timeout: 10s"));
}

#[test]
fn file_protocol_applies_and_an_explicit_flag_beats_it() {
    // `--source` is refused for raw, which makes the resolved protocol observable.
    let cli = Cli::with_config("protocol = \"raw\"\n");
    let refused = cli.run(&["--dry-run", "--source", "127.0.0.1"]);
    assert_eq!(refused.status.code(), Some(65), "{}", text(&refused));
    assert!(text(&refused).contains("--source is only supported with --protocol http"));

    cli.dry_run(&["--source", "127.0.0.1", "--protocol", "http"]);
}

#[test]
fn documented_format_and_quiet_keys_apply() {
    let cli = Cli::with_config("format = \"json\"\nquiet = true\n");
    let shown = cli.dry_run(&[]);
    assert!(shown.contains("Format: JSON"), "{shown}");
    assert!(shown.contains("Quiet: enabled"), "{shown}");

    let overridden = cli.dry_run(&["--format", "compact", "--quiet=false"]);
    assert!(overridden.contains("Format: Compact"), "{overridden}");
    assert!(!overridden.contains("Quiet: enabled"), "{overridden}");
}

#[test]
fn legacy_format_key_works_with_a_visible_warning_and_loses_to_format() {
    let legacy = Cli::with_config("json = true\n").dry_run(&[]);
    assert!(legacy.contains("Format: JSON"), "{legacy}");
    assert!(legacy.contains("'json' option is deprecated"), "{legacy}");

    let both = Cli::with_config("json = true\nformat = \"csv\"\n").dry_run(&[]);
    assert!(both.contains("Format: CSV"), "{both}");
}

#[test]
fn an_invalid_value_affects_only_its_own_key() {
    let cli = Cli::with_config("protocol = \"bogus\"\nformat = \"xml\"\ntimeout = 60\n");
    let shown = cli.dry_run(&[]);
    assert!(shown.contains("Timeout: 60s"), "{shown}");
    assert!(shown.contains("invalid protocol 'bogus'"), "{shown}");
    assert!(shown.contains("invalid format 'xml'"), "{shown}");
}

#[test]
fn strict_mode_fails_on_any_invalid_value() {
    for line in [
        "protocol = \"bogus\"",
        "format = \"xml\"",
        "timeout = 500",
        "timeout = \"soon\"",
        "tls_version = \"1.9\"",
        "theme = \"neon\"",
    ] {
        let output = Cli::with_config(&format!("strict = true\n{line}\n")).run(&["--dry-run"]);
        assert_eq!(output.status.code(), Some(65), "{line}: {}", text(&output));
    }
}

/// Makes the config file at a path unreadable.
type Spoil<'a> = &'a dyn Fn(&Path);

/// Ways a config file can be there without being readable, applied to a file that sets a
/// protection. Root ignores permissions, so a case whose file stays readable is left out.
fn unreadable_configs() -> Vec<(&'static str, Cli)> {
    let mode = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let link_to_nothing = |path: &Path| symlink(path.with_extension("missing"), path).unwrap();
    let cases: [(&'static str, Spoil); 5] = [
        ("no read permission", &|file| mode(file, 0o000)),
        ("a directory", &|file| {
            std::fs::remove_file(file).unwrap();
            std::fs::create_dir(file).unwrap();
        }),
        ("a broken link", &|file| {
            std::fs::remove_file(file).unwrap();
            link_to_nothing(file);
        }),
        ("no access to the folder", &|file| {
            mode(file.parent().unwrap(), 0o000);
        }),
        ("a folder that is a broken link", &|file| {
            std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
            link_to_nothing(file.parent().unwrap());
        }),
    ];
    cases
        .into_iter()
        .filter_map(|(name, spoil)| {
            let cli = Cli::with_config("pin_certs = true\n");
            let file = cli.config_path();
            spoil(&file);
            std::fs::read(&file).is_err().then_some((name, cli))
        })
        .collect()
}

#[test]
fn a_config_file_that_cannot_be_read_always_stops_the_run() {
    for (case, cli) in unreadable_configs() {
        for args in [&["--dry-run"][..], &["--dry-run", "--strict-config"]] {
            let output = cli.run(args);
            let shown = text(&output);
            assert_eq!(output.status.code(), Some(65), "{case} {args:?}: {shown}");
            assert!(
                shown.contains("Failed to read config file"),
                "{case}: {shown}"
            );
            assert!(shown.contains("config.toml"), "{case}: {shown}");
            assert_eq!(
                shown.contains("broken symbolic link"),
                case.contains("broken link"),
                "{case}: {shown}"
            );
            assert!(!shown.contains("Configuration valid"), "{case}: {shown}");
        }
    }
}

#[test]
fn a_missing_config_file_is_not_a_problem() {
    let cli = Cli::with_config("");
    let file = cli.config_path();
    std::fs::remove_file(&file).unwrap();
    for args in [&["--dry-run"][..], &["--dry-run", "--strict-config"]] {
        let output = cli.run(args);
        let shown = text(&output);
        assert!(output.status.success(), "{shown}");
        assert!(!shown.contains("config"), "{shown}");
    }
}

#[test]
fn the_path_and_saved_results_are_shown_when_the_config_file_cannot_be_read() {
    for (case, cli) in unreadable_configs() {
        for (flag, expected) in [
            ("--show-config-path", "config.toml"),
            // Nothing is saved here. On macOS, saved results share the config folder, so they cannot
            // be shown either while that folder has no access.
            ("--history", "No test history found"),
        ] {
            let output = cli.run(&[flag]);
            let shown = text(&output);
            assert!(output.status.success(), "{case} {flag}: {shown}");
            assert!(shown.contains(expected), "{case} {flag}: {shown}");
        }
    }
}

#[test]
fn an_unparsable_file_without_a_tls_setting_fails_only_in_strict_mode() {
    let cli = Cli::with_config("this is not toml\n");
    assert!(cli.dry_run(&[]).contains("Failed to parse config"));
    let strict = cli.run(&["--dry-run", "--strict-config"]);
    assert_eq!(strict.status.code(), Some(65), "{}", text(&strict));
}

#[test]
fn an_unparsable_file_that_mentions_a_tls_setting_always_stops_the_run() {
    for toml in [
        // The TLS value itself is the syntax error.
        "pin_certs = True\n",
        "tls_version = 1.3.0\n",
        // The TLS setting is fine, but the file is lost to an error elsewhere.
        "strict = false\npin_certs = true\ntheme = dark\n",
    ] {
        let output = Cli::with_config(toml).run(&["--dry-run"]);
        let shown = text(&output);
        assert_eq!(output.status.code(), Some(65), "{toml}: {shown}");
        assert!(shown.contains("Failed to parse config"), "{toml}: {shown}");
        assert!(!shown.contains("Configuration valid"), "{toml}: {shown}");
    }

    // A commented-out setting asks for nothing.
    let commented = Cli::with_config("  # pin_certs = true\nthis is not toml\n").dry_run(&[]);
    assert!(commented.contains("Failed to parse config"), "{commented}");
}

#[test]
fn the_config_path_is_shown_even_when_the_file_stops_a_run() {
    for toml in ["pin_certs = \"yes\"\n", "strict = true\ntimeout = 500\n"] {
        let cli = Cli::with_config(toml);
        assert_eq!(cli.run(&["--dry-run"]).status.code(), Some(65), "{toml}");

        let output = cli.run(&["--show-config-path"]);
        let shown = text(&output);
        assert!(output.status.success(), "{toml}: {shown}");
        assert!(shown.contains("config.toml"), "{toml}: {shown}");
        assert!(!shown.contains("Error"), "{toml}: {shown}");
    }
}

#[test]
fn saved_results_are_shown_even_when_the_file_stops_a_run() {
    for (toml, key) in [
        ("pin_certs = \"yes\"\n", "pin_certs"),
        ("strict = true\ntimeout = 500\n", "timeout"),
        // Accepted by the config module, but the HTTP client could not load it.
        ("ca_cert = \"/missing.pem\"\ntimeout = 500\n", "timeout"),
    ] {
        let output = Cli::with_config(toml).run(&["--history"]);
        let shown = text(&output);
        assert!(output.status.success(), "{toml}: {shown}");
        assert!(shown.contains("No test history found"), "{toml}: {shown}");
        // The problem is still reported.
        assert!(shown.contains(key), "{toml}: {shown}");
    }
}

#[test]
fn an_unknown_key_warns_and_never_fails() {
    let shown = Cli::with_config("strict = true\nfromat = \"json\"\n").dry_run(&[]);
    assert!(shown.contains("fromat"), "{shown}");
}

#[test]
fn failures_use_the_json_error_format_selected_by_the_file() {
    // Refused during setup, before any request.
    let args = ["--source", "127.0.0.1", "--protocol", "raw"];
    let cli = Cli::with_config("format = \"json\"\n");
    assert!(text(&cli.run(&args)).contains("\"exit_code\""));

    let human = cli.run(&[&args[..], &["--format", "detailed"]].concat());
    assert!(!text(&human).contains("\"exit_code\""), "{}", text(&human));
}

#[test]
fn the_readme_sample_is_accepted_without_complaint() {
    let readme = include_str!("../README.md");
    let sample = readme.split_once("### Example `config.toml`").unwrap().1;
    let sample = sample.split_once("```toml\n").unwrap().1;
    let sample = sample.split_once("```").unwrap().0;
    // The sample's certificate path is a placeholder.
    let sample: String = sample
        .lines()
        .filter(|line| !line.starts_with("ca_cert"))
        .map(|line| format!("{line}\n"))
        .collect();
    let shown = Cli::with_config(&sample).dry_run(&[]);
    assert!(!shown.contains("Warning"), "{shown}");
    assert!(!shown.contains("Error"), "{shown}");
}

#[test]
fn an_invalid_tls_setting_always_stops_the_run() {
    for (line, key) in [
        ("tls_version = \"1.9\"", "tls_version"),
        ("tls_version = 1.3", "tls_version"),
        ("pin_certs = \"yes\"", "pin_certs"),
    ] {
        // Not even an explicit `strict = false` continues without the protection asked for.
        let output = Cli::with_config(&format!("strict = false\n{line}\n")).run(&["--dry-run"]);
        let shown = text(&output);
        assert_eq!(output.status.code(), Some(65), "{line}: {shown}");
        assert!(shown.contains(key), "{line}: {shown}");
        assert!(!shown.contains("Configuration valid"), "{line}: {shown}");
    }

    let valid = Cli::with_config("tls_version = \"1.3\"\npin_certs = true\n").dry_run(&[]);
    assert!(valid.contains("TLS version: 1.3"), "{valid}");
}
