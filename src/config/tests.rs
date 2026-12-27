// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
use super::*;
use crate::cli::Args;
use clap::Parser;

// ==================== Resolved from real flags/TOML (replaces ConfigSource tests) ====================
//
// Deleted from this file: the "ConfigSource Tests" section (`test_config_source_from_args_list_flag`,
// `_quiet_flag`, `_minimal_flag`, `_bytes_flag`, `_json_flag`, `_csv_flag`, `_simple_flag`,
// `_csv_header_flag`, `_csv_delimiter`, `test_config_source_strict_config`) — each asserted only that
// `ConfigSource` copied a CLI flag onto itself, never that the flag reached the final `Config`.
//
// Also deleted from the "Config Creation Tests" section:
// - `test_config_from_source_with_none_file` duplicated `precedence_defaults_apply_when_nothing_is_set`.
// - `test_config_from_source_strict_mode` duplicated the `--strict-config` behavior already covered by
//   `resolve_rejects_invalid_values_only_in_strict_mode`.
// - `test_config_from_args_timeout_from_file` / `_timeout_cli_overrides_file` duplicated
//   `precedence_flag_equal_to_the_default_beats_the_file`.
// - `test_config_from_source_with_file_profile`, `test_config_from_args_strict_from_file` and
//   `test_config_from_args_custom_user_agent` each checked one of profile/strict/custom_user_agent
//   read from the file in isolation; consolidated below into
//   `resolve_reads_profile_strict_and_user_agent_from_the_file`, which checks all three through
//   `resolve` in one pass.

#[test]
fn resolve_sets_output_flags_from_cli() {
    let (config, _) = resolve(
        &[
            "--list",
            "--quiet",
            "--minimal",
            "--bytes",
            "--csv-header",
            "--csv-delimiter",
            ";",
            "--single",
            "--source",
            "0.0.0.0",
        ],
        "",
    );
    assert!(config.list());
    assert!(config.quiet());
    assert!(config.minimal());
    assert!(config.bytes());
    assert!(config.csv_header());
    assert_eq!(config.csv_delimiter(), ';');
    assert!(config.single());
    assert_eq!(config.source(), Some("0.0.0.0"));
}

#[test]
fn resolve_reads_profile_strict_and_user_agent_from_the_file() {
    let (config, validation) = resolve(
        &[],
        r#"
            profile = "streamer"
            strict = true
            custom_user_agent = "MyAgent/1.0"
        "#,
    );
    assert_eq!(config.profile(), Some("streamer"));
    assert!(config.strict());
    assert_eq!(config.custom_user_agent(), Some("MyAgent/1.0"));
    assert!(validation.valid && validation.warnings.is_empty());
}

#[test]
fn resolve_accepts_a_valid_profile_without_warning() {
    let (config, validation) = resolve(&["--profile", "gamer"], "");
    assert!(config.profile().is_some());
    assert!(validation.valid);
    assert!(validation.warnings.is_empty());
}

#[test]
fn resolve_profile_from_cli_overrides_the_file() {
    let (config, _) = resolve(&["--profile", "gamer"], "profile = \"streamer\"");
    assert_eq!(config.profile(), Some("gamer"));
}

// ==================== Merge behavior, resolved from real flags/TOML ====================
//
// Deleted: the "OutputConfig::from_source Tests" (`test_output_config_from_source_theme_not_given`,
// `_theme_cli_override`, `_theme_invalid_file_theme`, `_csv_delimiter_default`, `_csv_delimiter_cli_override`,
// `_profile_merge`, `_profile_from_file`, `_format`), "TestSelection::from_source Tests"
// (`test_test_selection_from_source_all_fields`, `_file_fallback`, `_both_none`), and
// "NetworkConfig::from_source Tests" (`test_network_config_from_source_all_fields`,
// `_timeout_file_fallback`, `_pin_certs_file_fallback`) sections. Each called the `OutputConfig` /
// `TestSelection` / `NetworkConfig` `from_source` constructor directly with a hand-built
// `OutputSource`/`TestSource`/`NetworkSource` and a bespoke `merge_bool` closure — testing the
// `ConfigSource` bridge's own plumbing rather than observable `resolve()` behavior. The same
// CLI > file > default precedence is proven generically by `merge_bool_test` (`test_tls_config_bool_merge`)
// and `test_tls_config_string_merge_cli_takes_precedence`, and per-field by the theme/csv_delimiter/
// timeout cases in `precedence_flag_equal_to_the_default_beats_the_file` and
// `invalid_file_values_fall_back_one_by_one`. `test_network_config_from_source_ca_cert_file_fallback`
// is kept below, rewritten against `resolve`, since ca_cert file-fallback wasn't covered elsewhere.

#[test]
fn resolve_ca_cert_falls_back_to_the_file_and_the_cli_overrides_it() {
    // `--ca-cert` validates that the file exists, so the file-based value (which isn't
    // validated the same way) and the CLI override both need real paths on disk.
    let dir = tempfile::tempdir().unwrap();
    let file_cert = dir.path().join("file-cert.pem");
    let cli_cert = dir.path().join("cli-cert.pem");
    std::fs::write(&file_cert, "").unwrap();
    std::fs::write(&cli_cert, "").unwrap();
    let file_cert = file_cert.to_str().unwrap();
    let cli_cert = cli_cert.to_str().unwrap();

    let (config, _) = resolve(&[], &format!("ca_cert = \"{file_cert}\""));
    assert_eq!(config.ca_cert(), Some(file_cert));

    let (config, _) = resolve(
        &["--ca-cert", cli_cert],
        &format!("ca_cert = \"{file_cert}\""),
    );
    assert_eq!(config.ca_cert(), Some(cli_cert));
}

// ==================== ValidationResult Tests ====================

#[test]
fn test_validation_result_multiple_warnings() {
    let result = ValidationResult::ok()
        .with_warning("warning 1")
        .with_warning("warning 2")
        .with_warning("warning 3");
    assert!(result.valid);
    assert_eq!(result.warnings.len(), 3);
    assert!(result.errors.is_empty());
}

#[test]
fn test_validation_result_multiple_errors() {
    let result = ValidationResult::error("error 1").with_error("error 2");
    assert!(!result.valid);
    assert_eq!(result.errors.len(), 2);
}

#[test]
fn test_validation_result_with_warning_then_error() {
    let result = ValidationResult::ok()
        .with_warning("just a warning")
        .with_error("actual error");
    assert!(!result.valid);
    assert!(!result.warnings.is_empty());
    assert!(!result.errors.is_empty());
}

#[test]
fn test_validation_result_merge_valid_results() {
    let a = ValidationResult::ok().with_warning("warn-a");
    let b = ValidationResult::ok().with_warning("warn-b");
    let merged = a.merge(b);
    assert!(merged.valid);
    assert_eq!(merged.warnings.len(), 2);
    assert!(merged.errors.is_empty());
}

#[test]
fn test_validation_result_merge_with_invalid() {
    let a = ValidationResult::ok();
    let b = ValidationResult::error("bad");
    let merged = a.merge(b);
    assert!(!merged.valid);
    assert!(merged.errors.contains(&"bad".to_string()));
}

#[test]
fn test_validation_result_merge_accumulates_all() {
    let a = ValidationResult::error("err-a").with_warning("warn-a");
    let b = ValidationResult::error("err-b").with_warning("warn-b");
    let merged = a.merge(b);
    assert!(!merged.valid);
    assert_eq!(merged.errors.len(), 2);
    assert_eq!(merged.warnings.len(), 2);
}

#[test]
fn test_validation_result_merge_empty() {
    let a = ValidationResult::ok();
    let merged = a.merge(ValidationResult::ok());
    assert!(merged.valid);
    assert!(merged.errors.is_empty());
    assert!(merged.warnings.is_empty());
}

#[test]
fn test_validation_result_valid_then_invalid() {
    // Merging valid into invalid should still be invalid
    let a = ValidationResult::error("original error");
    let b = ValidationResult::ok();
    let merged = a.merge(b);
    assert!(!merged.valid);
    assert_eq!(merged.errors.len(), 1);
}

// ==================== validate_config Tests ====================

#[test]
fn test_validate_config_all_valid() {
    let file_config = File {
        profile: Some("power-user".to_string()),
        theme: Some("dark".to_string()),
        csv_delimiter: Some(','),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid);
    assert!(result.errors.is_empty());
    assert!(result.warnings.is_empty());
}

#[test]
fn test_validate_config_multiple_warnings() {
    let file_config = File {
        simple: Some(true),
        csv: Some(true),
        json: Some(true),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid); // Warnings don't invalidate
    assert!(result.warnings.len() >= 3); // All deprecated
}

#[test]
fn test_validate_config_invalid_timeout_zero() {
    let file_config = File {
        timeout: Some(0),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid); // Timeout is not validated by validate_config
}

#[test]
fn test_validate_config_invalid_timeout_too_large() {
    let file_config = File {
        timeout: Some(500),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid); // Timeout validation happens in load_config_file
}

// ==================== load_config_file Tests ====================

#[test]
fn test_load_config_file_invalid_toml() {
    // Test with invalid TOML content - temporarily create a test config
    // This tests the error handling path
    let temp_dir = tempfile::TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    std::fs::write(&config_path, "invalid toml { =").unwrap();

    // Monkey-patch get_config_path_internal for this test
    let content = std::fs::read_to_string(&config_path).unwrap();
    let result: Result<File, _> = toml::from_str(&content);
    assert!(result.is_err());
}

#[test]
fn test_load_config_file_timeout_zero() {
    // Timeout 0 is invalid - should be set to None
    let temp_dir = tempfile::TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    std::fs::write(&config_path, "timeout = 0").unwrap();

    let content = std::fs::read_to_string(&config_path).unwrap();
    let mut config: File = toml::from_str(&content).unwrap();
    assert_eq!(config.timeout, Some(0));

    // Validate timeout
    if let Some(timeout) = config.timeout {
        if timeout == 0 || timeout > 300 {
            config.timeout = None;
        }
    }
    assert_eq!(config.timeout, None);
}

#[test]
fn test_load_config_file_timeout_too_large() {
    // Timeout > 300 is invalid
    let temp_dir = tempfile::TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    std::fs::write(&config_path, "timeout = 500").unwrap();

    let content = std::fs::read_to_string(&config_path).unwrap();
    let mut config: File = toml::from_str(&content).unwrap();
    assert_eq!(config.timeout, Some(500));

    // Validate timeout
    if let Some(timeout) = config.timeout {
        if timeout == 0 || timeout > 300 {
            config.timeout = None;
        }
    }
    assert_eq!(config.timeout, None);
}

#[test]
fn test_load_config_file_valid_timeout() {
    // Valid timeout should be preserved
    let temp_dir = tempfile::TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config.toml");
    std::fs::write(&config_path, "timeout = 60").unwrap();

    let content = std::fs::read_to_string(&config_path).unwrap();
    let mut config: File = toml::from_str(&content).unwrap();
    assert_eq!(config.timeout, Some(60));

    // Validate timeout - should stay as 60
    if let Some(timeout) = config.timeout {
        if timeout == 0 || timeout > 300 {
            config.timeout = None;
        }
    }
    assert_eq!(config.timeout, Some(60));
}

// ==================== get_config_path_internal Tests ====================

#[test]
fn test_get_config_path_internal_returns_path() {
    let path = get_config_path_internal();
    // Should return a valid path on most systems
    if let Some(p) = path {
        assert!(p.ends_with("config.toml"));
    }
    // On some systems, ProjectDirs might not be available
}

// Deleted: "Config::from_args_with_file Tests" section
// (`test_config_from_args_with_file_valid_profile`, `_invalid_profile_warning`,
// `_preserves_config`, `_all_formats`) — all called `Config::from_args_with_file(&source, ...)`
// directly with a hand-built `ConfigSource`. The valid-profile case is now
// `resolve_accepts_a_valid_profile_without_warning` above; the invalid-profile case is already
// covered by `resolve_reports_an_unknown_profile_flag_once`; `_preserves_config` duplicated the
// timeout precedence already in `precedence_flag_equal_to_the_default_beats_the_file`; and
// `_all_formats` duplicated `every_format_flag_value_is_accepted_in_the_file` plus the `Format`
// enum's own tests below.

// ==================== Format Display Tests ====================

#[test]
fn test_format_debug() {
    let fmt = Format::Json;
    let debug_str = format!("{fmt:?}");
    assert!(debug_str.contains("Json"));
}

#[test]
fn test_format_clone() {
    let fmt = Format::Detailed;
    let cloned = fmt;
    assert_eq!(fmt, cloned);
}

#[test]
fn test_format_copy() {
    let fmt = Format::Dashboard;
    let copied = fmt; // Copy, not clone
    assert_eq!(fmt, copied);
}

// ==================== Config Debug/Clone Tests ====================

#[test]
fn test_config_debug() {
    let config = Config::default();
    let debug_str = format!("{config:?}");
    assert!(debug_str.contains("Config"));
}

#[test]
fn test_validation_result_debug() {
    let result = ValidationResult::ok();
    let debug_str = format!("{result:?}");
    assert!(debug_str.contains("ValidationResult"));
}

#[test]
fn test_file_config_debug() {
    let file = File::default();
    let debug_str = format!("{file:?}");
    assert!(debug_str.contains("File"));
}

#[test]
fn test_file_config_clone() {
    let file = File {
        timeout: Some(45),
        profile: Some("test".to_string()),
        ..Default::default()
    };
    let cloned = file.clone();
    assert_eq!(file.timeout, cloned.timeout);
    assert_eq!(file.profile, cloned.profile);
}

// ==================== File Config Deserialization Edge Cases ====================

#[test]
fn test_file_config_all_fields() {
    let toml_content = r#"
            no_download = true
            no_upload = false
            single = true
            bytes = true
            simple = false
            csv = false
            csv_delimiter = '|'
            csv_header = true
            json = false
            timeout = 120
            profile = "gamer"
            theme = "light"
            custom_user_agent = "TestAgent/1.0"
            strict = true
            ca_cert = "/path/to/cert.pem"
            tls_version = "1.3"
            pin_certs = true
        "#;
    let config: File = toml::from_str(toml_content).unwrap();
    assert_eq!(config.no_download, Some(true));
    assert_eq!(config.timeout, Some(120));
    assert_eq!(config.profile, Some("gamer".to_string()));
    assert_eq!(config.theme, Some("light".to_string()));
    assert_eq!(config.custom_user_agent, Some("TestAgent/1.0".to_string()));
    assert_eq!(config.strict, Some(true));
    assert_eq!(config.ca_cert, Some("/path/to/cert.pem".to_string()));
    assert_eq!(config.tls_version, Some("1.3".to_string()));
    assert_eq!(config.pin_certs, Some(true));
}

#[test]
fn test_file_config_empty_toml() {
    let toml_content = "";
    let config: File = toml::from_str(toml_content).unwrap();
    assert!(config.no_download.is_none());
    assert!(config.timeout.is_none());
    assert!(config.profile.is_none());
}

#[test]
fn test_file_config_whitespace_only() {
    let toml_content = "   ";
    let config: File = toml::from_str(toml_content).unwrap();
    assert!(config.no_download.is_none());
}

// ==================== ca_cert_path Tests ====================

#[test]
fn test_ca_cert_path_some() {
    let config = Config {
        network: NetworkConfig {
            ca_cert: Some("/path/to/cert".to_string()),
            ..Default::default()
        },
        ..Default::default()
    };
    let path = config.ca_cert_path();
    assert!(path.is_some());
    assert_eq!(path.unwrap(), std::path::PathBuf::from("/path/to/cert"));
}

#[test]
fn test_ca_cert_path_none() {
    let config = Config::default();
    let path = config.ca_cert_path();
    assert!(path.is_none());
}

// Deleted: "Default Constructors Tests"' `test_output_source_debug`, `test_test_source_debug`,
// `test_network_source_debug`, `test_server_source_debug`, `test_config_source_default` — pure
// `Debug`/`Default` checks on the `ConfigSource` bridge types, with no observable `Config` behavior.

#[test]
fn test_config_default() {
    let config = Config::default();
    // Verify all sub-structs are default
    assert!(!config.output.bytes);
    assert!(!config.test.no_download);
    assert_eq!(config.network.timeout, 10);
    assert!(config.servers.server_ids.is_empty());
    assert!(!config.strict);
}

// ==================== Deprecated Flags Tests ====================

#[test]
#[allow(deprecated)]
fn test_deprecated_simple_flag() {
    let args = Args::parse_from(["netspeed-cli", "--simple"]);
    assert_eq!(args.simple, Some(true));
    let config = Config::from_args(&args);
    assert!(config.simple());
}

#[test]
#[allow(deprecated)]
fn test_deprecated_json_flag() {
    let args = Args::parse_from(["netspeed-cli", "--json"]);
    assert_eq!(args.json, Some(true));
    let config = Config::from_args(&args);
    assert!(config.json());
}

#[test]
#[allow(deprecated)]
fn test_deprecated_csv_flag() {
    let args = Args::parse_from(["netspeed-cli", "--csv"]);
    assert_eq!(args.csv, Some(true));
    let config = Config::from_args(&args);
    assert!(config.csv());
}

// ==================== Server Selection Tests ====================

#[test]
fn test_server_selection_clone_preserves_data() {
    let selection = ServerSelection {
        server_ids: vec!["a".to_string(), "b".to_string()],
        exclude_ids: vec!["c".to_string()],
    };
    let cloned = selection.clone();
    assert_eq!(selection.server_ids, cloned.server_ids);
    assert_eq!(selection.exclude_ids, cloned.exclude_ids);
}

#[test]
fn test_config_server_ids_empty() {
    let args = Args::parse_from(["netspeed-cli"]);
    let config = Config::from_args(&args);
    assert!(config.server_ids().is_empty());
}

#[test]
fn test_config_exclude_ids_empty() {
    let args = Args::parse_from(["netspeed-cli"]);
    let config = Config::from_args(&args);
    assert!(config.exclude_ids().is_empty());
}

// ==================== Original tests (keeping for compatibility) ====================

#[test]
fn test_config_from_args_defaults() {
    let args = Args::parse_from(["netspeed-cli"]);
    let config = Config::from_args(&args);

    assert!(!config.test.no_download);
    assert!(!config.test.no_upload);
    assert!(!config.test.single);
    assert!(!config.output.bytes);
    assert!(!config.output.simple);
    assert!(!config.output.csv);
    assert!(!config.output.json);
    assert!(!config.output.list);
    assert!(!config.output.quiet);
    assert_eq!(config.network.timeout, 10);
    assert_eq!(config.output.csv_delimiter, ',');
    assert!(!config.output.csv_header);
    assert!(config.servers.server_ids.is_empty());
    assert!(config.servers.exclude_ids.is_empty());
}

#[test]
fn test_config_from_args_no_download() {
    let args = Args::parse_from(["netspeed-cli", "--no-download"]);
    let config = Config::from_args(&args);
    assert!(config.test.no_download);
    assert!(!config.test.no_upload);
}

#[test]
fn test_config_file_deserialization() {
    let toml_content = r"
            no_download = true
            no_upload = false
            single = true
            bytes = true
            simple = false
            csv = false
            csv_delimiter = ';'
            csv_header = true
            json = true
            timeout = 30
        ";

    let config: File = toml::from_str(toml_content).unwrap();
    assert_eq!(config.no_download, Some(true));
    assert_eq!(config.no_upload, Some(false));
    assert_eq!(config.single, Some(true));
    assert_eq!(config.bytes, Some(true));
    assert_eq!(config.simple, Some(false));
    assert_eq!(config.csv, Some(false));
    assert_eq!(config.csv_delimiter, Some(';'));
    assert_eq!(config.csv_header, Some(true));
    assert_eq!(config.json, Some(true));
    assert_eq!(config.timeout, Some(30));
}

#[test]
fn test_config_file_partial() {
    let toml_content = r"
            no_download = true
            timeout = 20
        ";

    let config: File = toml::from_str(toml_content).unwrap();
    assert_eq!(config.no_download, Some(true));
    assert!(config.no_upload.is_none());
    assert!(config.single.is_none());
    assert_eq!(config.timeout, Some(20));
    assert!(config.csv_delimiter.is_none());
}

#[test]
fn test_config_from_args_overrides_file() {
    // Test that CLI flags override file config when explicitly set
    let args = Args::parse_from(["netspeed-cli", "--no-download"]);
    let config = Config::from_args(&args);
    assert!(config.test.no_download);
}

#[test]
fn test_config_merge_bool_file_true_cli_false() {
    // When CLI omits the flag, the config file value should be used.
    let toml_content = r"
            no_download = true
        ";
    let file_config: File = toml::from_str(toml_content).unwrap();

    // CLI args omit the flag, so clap yields None for Option<bool>.
    let args = Args::parse_from(["netspeed-cli"]);
    let file_config_loaded = Some(file_config);

    // Manual merge check
    let cli_val = args.no_download; // None
    let file_val = file_config_loaded.and_then(|c| c.no_download); // Some(true)
    let merged = cli_val.or(file_val).unwrap_or(false);
    assert!(merged);
}

#[test]
fn test_validate_config_valid_profile() {
    let file_config = File {
        profile: Some("gamer".to_string()),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid);
    assert!(result.errors.is_empty());
}

#[test]
fn test_validate_config_empty_is_valid() {
    // Default case: no config file
    let file_config = File::default();
    let result = validate_config(&file_config);
    assert!(result.valid);
    assert!(result.errors.is_empty());
    assert!(result.warnings.is_empty());
}

#[test]
fn test_validate_config_invalid_profile() {
    let file_config = File {
        profile: Some("invalid_profile".to_string()),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(!result.valid);
    assert!(!result.errors.is_empty());
    assert!(result.errors[0].contains("invalid_profile"));
}

#[test]
fn test_validate_config_invalid_theme() {
    let file_config = File {
        theme: Some("neon".to_string()),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(!result.valid);
    assert!(!result.errors.is_empty());
    assert!(result.errors[0].contains("neon"));
}

#[test]
fn test_validate_config_invalid_csv_delimiter() {
    let file_config = File {
        csv_delimiter: Some('X'),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(!result.valid);
    assert!(!result.errors.is_empty());
}

#[test]
fn test_validate_config_deprecated_simple() {
    let file_config = File {
        simple: Some(true),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(result.valid);
    assert!(!result.warnings.is_empty());
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.contains("simple") && w.contains("deprecated"))
    );
}

#[test]
fn test_validate_config_multiple_issues() {
    let file_config = File {
        profile: Some("bad".to_string()),
        theme: Some("ugly".to_string()),
        csv_delimiter: Some('@'),
        ..Default::default()
    };
    let result = validate_config(&file_config);
    assert!(!result.valid);
    assert!(result.errors.len() >= 3); // profile, theme, delimiter
}

// ==================== TLS Configuration Tests ====================

#[test]
fn test_tls_config_defaults() {
    // When no CLI flags or config file, TLS options should be None/false
    let args = Args::parse_from(["netspeed-cli"]);
    let config = Config::from_args(&args);
    assert!(config.network.ca_cert.is_none());
    assert!(config.network.tls_version.is_none());
    assert!(!config.network.pin_certs);
}

#[test]
fn test_tls_config_file_deserialization() {
    // Test that TLS options deserialize correctly from TOML
    let toml_content = r#"
            ca_cert = "/custom/ca.pem"
            tls_version = "1.2"
            pin_certs = true
        "#;

    let file_config: File = toml::from_str(toml_content).unwrap();
    assert_eq!(file_config.ca_cert, Some("/custom/ca.pem".to_string()));
    assert_eq!(file_config.tls_version, Some("1.2".to_string()));
    assert_eq!(file_config.pin_certs, Some(true));
}

#[test]
fn test_tls_config_file_partial() {
    // Test partial TLS config from file
    let toml_content = r#"
            ca_cert = "/my/ca.pem"
        "#;

    let file_config: File = toml::from_str(toml_content).unwrap();
    assert_eq!(file_config.ca_cert, Some("/my/ca.pem".to_string()));
    assert!(file_config.tls_version.is_none());
    assert!(file_config.pin_certs.is_none());
}

#[test]
fn test_tls_config_cli_ca_cert() {
    // Test that --ca-cert CLI flag is parsed correctly
    // Use tempfile for guaranteed unique file with automatic cleanup
    let temp_file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(temp_file.path(), "fake cert content").unwrap();
    let args = Args::parse_from([
        "netspeed-cli",
        "--ca-cert",
        temp_file.path().to_str().unwrap(),
    ]);
    assert_eq!(
        args.ca_cert,
        Some(temp_file.path().to_string_lossy().to_string())
    );
    // tempfile auto-cleans on drop
}

#[test]
fn test_tls_config_cli_tls_version() {
    // Test that --tls-version CLI flag is parsed correctly
    let args = Args::parse_from(["netspeed-cli", "--tls-version", "1.3"]);
    assert_eq!(args.tls_version, Some("1.3".to_string()));
}

#[test]
fn test_tls_config_cli_pin_certs() {
    // The legacy spelling remains a supported alias.
    let args = Args::parse_from(["netspeed-cli", "--pin-certs"]);
    assert_eq!(args.pin_certs, Some(true));
}

#[test]
fn test_tls_config_cli_restrict_tls_domains() {
    let args = Args::parse_from(["netspeed-cli", "--restrict-tls-domains"]);
    assert_eq!(args.pin_certs, Some(true));
}

#[test]
fn test_tls_config_cli_pin_certs_false() {
    // Test that --pin-certs=false disables pinning
    let args = Args::parse_from(["netspeed-cli", "--pin-certs=false"]);
    assert_eq!(args.pin_certs, Some(false));
}

#[test]
fn test_tls_config_all_cli_options() {
    // Test all TLS options via CLI
    // Use tempfile for guaranteed unique file with automatic cleanup
    let temp_file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(temp_file.path(), "fake cert content").unwrap();
    let args = Args::parse_from([
        "netspeed-cli",
        "--ca-cert",
        temp_file.path().to_str().unwrap(),
        "--tls-version",
        "1.2",
        "--pin-certs",
    ]);

    assert_eq!(
        args.ca_cert,
        Some(temp_file.path().to_string_lossy().to_string())
    );
    assert_eq!(args.tls_version, Some("1.2".to_string()));
    assert_eq!(args.pin_certs, Some(true));
    // tempfile auto-cleans on drop
}

#[test]
fn test_tls_config_string_merge_cli_takes_precedence() {
    // For string options (ca_cert, tls_version), CLI should take precedence
    // This is tested by verifying the merge logic:
    // ca_cert: args.ca_cert.clone().or(file_config.ca_cert.clone())

    // When CLI provides ca_cert, it should be used
    let cli_val = Some("/cli/ca.pem".to_string());
    let file_val = Some("/file/ca.pem".to_string());
    let merged = cli_val.or(file_val.clone());
    assert_eq!(merged, Some("/cli/ca.pem".to_string()));

    // When CLI is None, file value should be used
    let cli_val_none: Option<String> = None;
    let merged = cli_val_none.or(file_val.clone());
    assert_eq!(merged, Some("/file/ca.pem".to_string()));

    // When both are None, result should be None
    let merged = Option::<String>::None.or(None);
    assert!(merged.is_none());
}

#[test]
fn test_tls_config_bool_merge() {
    // Test boolean merge logic for pin_certs
    // merge_bool: cli.or(file).unwrap_or(false)
    // CLI takes precedence when explicitly set, file used only when CLI is None

    // CLI true, file false -> true (CLI takes precedence)
    assert!(merge_bool_test(Some(true), Some(false)));

    // CLI false, file true -> false (CLI takes precedence even when false)
    assert!(!merge_bool_test(Some(false), Some(true)));

    // CLI true, file None -> true
    assert!(merge_bool_test(Some(true), None));

    // CLI false, file None -> false
    assert!(!merge_bool_test(Some(false), None));

    // CLI None, file true -> true (fall back to file)
    assert!(merge_bool_test(None, Some(true)));

    // CLI None, file false -> false (fall back to file)
    assert!(!merge_bool_test(None, Some(false)));

    // CLI None, file None -> false (default)
    assert!(!merge_bool_test(None::<bool>, None));
}

// Helper function to test merge_bool logic
fn merge_bool_test(cli: Option<bool>, file: Option<bool>) -> bool {
    cli.or(file).unwrap_or(false)
}

// ==================== Format Tests ====================

#[test]
fn test_format_from_cli_type_all_variants() {
    use crate::cli::OutputFormatType;
    assert_eq!(Format::from_cli_type(OutputFormatType::Json), Format::Json);
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Jsonl),
        Format::Jsonl
    );
    assert_eq!(Format::from_cli_type(OutputFormatType::Csv), Format::Csv);
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Minimal),
        Format::Minimal
    );
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Simple),
        Format::Simple
    );
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Compact),
        Format::Compact
    );
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Detailed),
        Format::Detailed
    );
    assert_eq!(
        Format::from_cli_type(OutputFormatType::Dashboard),
        Format::Dashboard
    );
}

#[test]
fn test_format_is_machine_readable() {
    assert!(Format::Json.is_machine_readable());
    assert!(Format::Jsonl.is_machine_readable());
    assert!(Format::Csv.is_machine_readable());
    assert!(!Format::Minimal.is_machine_readable());
    assert!(!Format::Simple.is_machine_readable());
    assert!(!Format::Compact.is_machine_readable());
    assert!(!Format::Detailed.is_machine_readable());
    assert!(!Format::Dashboard.is_machine_readable());
}

#[test]
fn test_format_is_non_verbose() {
    // Non-verbose: everything except Detailed
    assert!(Format::Simple.is_non_verbose());
    assert!(Format::Minimal.is_non_verbose());
    assert!(Format::Compact.is_non_verbose());
    assert!(Format::Json.is_non_verbose());
    assert!(Format::Jsonl.is_non_verbose());
    assert!(Format::Csv.is_non_verbose());
    assert!(Format::Dashboard.is_non_verbose());
    // Detailed is the only verbose format
    assert!(!Format::Detailed.is_non_verbose());
}

#[test]
fn test_format_label() {
    assert_eq!(Format::Json.label(), "JSON");
    assert_eq!(Format::Jsonl.label(), "JSONL");
    assert_eq!(Format::Csv.label(), "CSV");
    assert_eq!(Format::Minimal.label(), "Minimal");
    assert_eq!(Format::Simple.label(), "Simple");
    assert_eq!(Format::Compact.label(), "Compact");
    assert_eq!(Format::Detailed.label(), "Detailed");
    assert_eq!(Format::Dashboard.label(), "Dashboard");
}

#[test]
fn test_format_display() {
    assert_eq!(format!("{}", Format::Json), "JSON");
    assert_eq!(format!("{}", Format::Detailed), "Detailed");
}

#[test]
fn test_format_equality() {
    assert_eq!(Format::Json, Format::Json);
    assert_ne!(Format::Json, Format::Csv);
}

// Deleted: the second "ConfigSource Tests" section (`test_config_source_from_args_defaults`,
// `_all_set`, `test_config_source_format_conversion`, `test_config_source_preserves_option_bools`,
// `test_config_source_default_composes_sub_sources`) and the "OutputSource Tests", "TestSource
// Tests", "NetworkSource Tests", "ServerSource Tests" sections — all constructed or read a
// `ConfigSource`/sub-type directly. Each only proved that a CLI flag was copied onto the bridge
// struct, or that the struct's own defaults/clone/custom-construction worked, not that `resolve()`
// produces the right `Config`. The real CLI-flag -> `Config` behavior they exercised (bytes,
// no-download/no-upload/single, timeout, source, profile, theme, format, bool round-tripping via
// `--flag=false`) is already covered through `resolve()` by `resolve_sets_output_flags_from_cli`,
// the "Precedence: real flags + TOML" suite, and the TLS/termination-policy tests below; the
// server/exclude id case is rewritten below in the ServerSelection section.

// ==================== OutputConfig Tests ====================

#[test]
fn test_output_config_default() {
    let config = OutputConfig::default();
    assert!(!config.bytes);
    assert!(!config.simple);
    assert!(!config.csv);
    assert_eq!(config.csv_delimiter, ',');
    assert!(!config.csv_header);
    assert!(!config.json);
    assert!(!config.list);
    assert!(!config.quiet);
    assert!(config.profile.is_none());
    assert_eq!(config.theme, Theme::Dark);
    assert!(!config.minimal);
    assert!(config.format.is_none());
}

#[test]
fn test_output_config_clone() {
    let config = OutputConfig::default();
    let cloned = config.clone();
    assert_eq!(config.bytes, cloned.bytes);
    assert_eq!(config.csv_delimiter, cloned.csv_delimiter);
    assert_eq!(config.theme, cloned.theme);
}

#[test]
fn test_output_config_debug() {
    let config = OutputConfig::default();
    let debug_str = format!("{config:?}");
    assert!(debug_str.contains("OutputConfig"));
}

#[test]
fn test_output_config_custom_theme() {
    let custom = OutputConfig {
        theme: Theme::Light,
        ..Default::default()
    };
    assert_eq!(custom.theme, Theme::Light);
}

#[test]
fn test_output_config_csv_settings() {
    let custom = OutputConfig {
        csv: true,
        csv_delimiter: ';',
        csv_header: true,
        ..Default::default()
    };
    assert!(custom.csv);
    assert_eq!(custom.csv_delimiter, ';');
    assert!(custom.csv_header);
}

#[test]
fn test_test_selection_defaults() {
    let config = TestSelection::default();
    assert!(!config.no_download);
    assert!(!config.no_upload);
    assert!(!config.single);
}

#[test]
fn test_test_selection_skip_tests() {
    let custom = TestSelection {
        no_download: true,
        no_upload: true,
        single: true,
    };
    assert!(custom.no_download);
    assert!(custom.no_upload);
    assert!(custom.single);
}

#[test]
fn test_output_config_profile() {
    let with_profile = OutputConfig {
        profile: Some("gamer".to_string()),
        ..Default::default()
    };
    assert_eq!(with_profile.profile, Some("gamer".to_string()));
}

// ==================== NetworkConfig Tests ====================

#[test]
fn test_network_config_default() {
    let config = NetworkConfig::default();
    assert!(config.source.is_none());
    assert_eq!(config.timeout, 10);
    assert!(config.ca_cert.is_none());
    assert!(config.tls_version.is_none());
    assert!(!config.pin_certs);
}

#[test]
fn test_network_config_clone() {
    let config = NetworkConfig::default();
    let cloned = config.clone();
    assert_eq!(config.timeout, cloned.timeout);
    assert_eq!(config.pin_certs, cloned.pin_certs);
}

#[test]
fn test_network_config_debug() {
    let config = NetworkConfig::default();
    let debug_str = format!("{config:?}");
    assert!(debug_str.contains("NetworkConfig"));
}

#[test]
fn test_network_config_custom_timeout() {
    let custom = NetworkConfig {
        timeout: 60,
        ..Default::default()
    };
    assert_eq!(custom.timeout, 60);
}

#[test]
fn test_network_config_source_ip() {
    let with_source = NetworkConfig {
        source: Some("192.168.1.100".to_string()),
        ..Default::default()
    };
    assert_eq!(with_source.source, Some("192.168.1.100".to_string()));
}

#[test]
fn test_network_config_tls_settings() {
    let custom = NetworkConfig {
        ca_cert: Some("/path/to/ca.pem".to_string()),
        tls_version: Some("1.2".to_string()),
        pin_certs: true,
        ..Default::default()
    };
    assert_eq!(custom.ca_cert, Some("/path/to/ca.pem".to_string()));
    assert_eq!(custom.tls_version, Some("1.2".to_string()));
    assert!(custom.pin_certs);
}

#[test]
fn test_network_config_tls_1_3() {
    let custom = NetworkConfig {
        tls_version: Some("1.3".to_string()),
        pin_certs: true,
        ..Default::default()
    };
    assert_eq!(custom.tls_version, Some("1.3".to_string()));
    assert!(custom.pin_certs);
}

// ==================== ServerSelection Tests ====================

#[test]
fn test_server_selection_default() {
    let selection = ServerSelection::default();
    assert!(selection.server_ids.is_empty());
    assert!(selection.exclude_ids.is_empty());
}

#[test]
fn test_server_selection_clone() {
    let selection = ServerSelection::default();
    let cloned = selection.clone();
    assert!(cloned.server_ids.is_empty());
    assert!(cloned.exclude_ids.is_empty());
}

#[test]
fn test_server_selection_debug() {
    let selection = ServerSelection::default();
    let debug_str = format!("{selection:?}");
    assert!(debug_str.contains("ServerSelection"));
}

#[test]
fn test_server_selection_specific_ids() {
    let selection = ServerSelection {
        server_ids: vec!["1234".to_string(), "5678".to_string()],
        exclude_ids: Vec::new(),
    };
    assert_eq!(selection.server_ids.len(), 2);
    assert!(selection.exclude_ids.is_empty());
}

#[test]
fn test_server_selection_exclude() {
    let selection = ServerSelection {
        server_ids: Vec::new(),
        exclude_ids: vec!["9999".to_string()],
    };
    assert!(selection.server_ids.is_empty());
    assert_eq!(selection.exclude_ids.len(), 1);
    assert_eq!(selection.exclude_ids[0], "9999");
}

#[test]
fn test_server_selection_both() {
    let selection = ServerSelection {
        server_ids: vec!["1234".to_string()],
        exclude_ids: vec!["5678".to_string()],
    };
    assert_eq!(selection.server_ids.len(), 1);
    assert_eq!(selection.exclude_ids.len(), 1);
}

// Deleted: `test_server_selection_from_source_empty`, `_with_servers`, `_with_excludes` — all
// called `ServerSelection::from_source(&source.servers)` directly on a hand-built `ConfigSource`.
// Rewritten below against `resolve()`, exercising the repeated `--server`/`--exclude` flags
// through the real CLI parser and the public `server_ids()`/`exclude_ids()` getters.

#[test]
fn resolve_collects_repeated_server_and_exclude_flags() {
    let (config, _) = resolve(&[], "");
    assert!(config.server_ids().is_empty());
    assert!(config.exclude_ids().is_empty());

    let (config, _) = resolve(&["--server", "1234", "--server", "5678"], "");
    assert_eq!(config.server_ids(), ["1234", "5678"]);

    let (config, _) = resolve(&["--exclude", "9999", "--exclude", "8888"], "");
    assert_eq!(config.exclude_ids(), ["9999", "8888"]);
}

// ==================== Config Getters Tests ====================

#[test]
fn test_config_getters_match_direct_access() {
    let config = Config::default();

    // Test execution getters
    assert_eq!(config.no_download(), config.test.no_download);
    assert_eq!(config.no_upload(), config.test.no_upload);
    assert_eq!(config.single(), config.test.single);

    // Output getters
    assert_eq!(config.bytes(), config.output.bytes);
    assert_eq!(config.simple(), config.output.simple);
    assert_eq!(config.csv(), config.output.csv);
    assert_eq!(config.json(), config.output.json);
    assert_eq!(config.quiet(), config.output.quiet);
    assert_eq!(config.list(), config.output.list);
    assert_eq!(config.minimal(), config.output.minimal);
    assert_eq!(config.theme(), config.output.theme);
    assert_eq!(config.csv_delimiter(), config.output.csv_delimiter);
    assert_eq!(config.csv_header(), config.output.csv_header);
    assert_eq!(config.profile(), config.output.profile.as_deref());
    assert_eq!(config.format(), config.output.format);

    // Network getters
    assert_eq!(config.timeout(), config.network.timeout);
    assert_eq!(config.source(), config.network.source.as_deref());
    assert_eq!(config.ca_cert(), config.network.ca_cert.as_deref());
    assert_eq!(config.tls_version(), config.network.tls_version.as_deref());
    assert_eq!(config.pin_certs(), config.network.pin_certs);

    // Server getters
    assert_eq!(config.server_ids(), &config.servers.server_ids[..]);
    assert_eq!(config.exclude_ids(), &config.servers.exclude_ids[..]);

    // Top-level getters
    assert_eq!(
        config.custom_user_agent(),
        config.custom_user_agent.as_deref()
    );
    assert_eq!(config.strict(), config.strict);
}

#[test]
fn test_config_getter_returns_for_option_fields() {
    // Test that Option getters return correct values
    let config = Config {
        output: OutputConfig {
            profile: Some("gamer".to_string()),
            ..Default::default()
        },
        test: TestSelection {
            no_download: false,
            no_upload: false,
            single: false,
        },
        network: NetworkConfig {
            source: Some("192.168.1.1".to_string()),
            ca_cert: Some("/path/to/cert".to_string()),
            tls_version: Some("1.3".to_string()),
            ..Default::default()
        },
        servers: ServerSelection {
            server_ids: vec!["1234".to_string()],
            exclude_ids: vec!["5678".to_string()],
        },
        share: crate::config::ShareConfig::default(),
        custom_user_agent: Some("CustomAgent/1.0".to_string()),
        strict: true,
    };

    // Option getters should return Some(&str)
    assert_eq!(config.profile(), Some("gamer"));
    assert_eq!(config.source(), Some("192.168.1.1"));
    assert_eq!(config.ca_cert(), Some("/path/to/cert"));
    assert_eq!(config.tls_version(), Some("1.3"));
    assert_eq!(config.custom_user_agent(), Some("CustomAgent/1.0"));

    // Slice getters should return &["String"]
    assert_eq!(config.server_ids(), ["1234"]);
    assert_eq!(config.exclude_ids(), ["5678"]);

    // Boolean getters
    assert!(!config.pin_certs()); // Default is false, we didn't enable it
    assert!(config.strict());
}

#[test]
fn test_config_getters_none_for_unset_options() {
    let config = Config::default();

    assert_eq!(config.profile(), None);
    assert_eq!(config.source(), None);
    assert_eq!(config.ca_cert(), None);
    assert_eq!(config.tls_version(), None);
    assert_eq!(config.custom_user_agent(), None);
    assert!(config.server_ids().is_empty());
    assert!(config.exclude_ids().is_empty());
}

// ==================== should_save_history Tests ====================

#[test]
fn test_should_save_history_default_format() {
    let config = Config::default();
    // Default format is None (Detailed) → should save history
    assert!(config.should_save_history());
}

#[test]
fn test_should_save_history_json_format() {
    let mut config = Config::default();
    config.output.format = Some(Format::Json);
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_jsonl_format() {
    let mut config = Config::default();
    config.output.format = Some(Format::Jsonl);
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_csv_format() {
    let mut config = Config::default();
    config.output.format = Some(Format::Csv);
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_non_machine_readable_formats() {
    // Non-machine-readable formats should still save history
    for fmt in [
        Format::Minimal,
        Format::Simple,
        Format::Compact,
        Format::Detailed,
        Format::Dashboard,
    ] {
        let mut config = Config::default();
        config.output.format = Some(fmt);
        assert!(
            config.should_save_history(),
            "format {:?} should save history",
            fmt
        );
    }
}

#[test]
fn test_should_save_history_legacy_json_flag() {
    let mut config = Config::default();
    config.output.json = true;
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_legacy_csv_flag() {
    let mut config = Config::default();
    config.output.csv = true;
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_both_format_and_legacy() {
    // Even if both are set, machine-readable wins
    let mut config = Config::default();
    config.output.format = Some(Format::Detailed); // human-readable
    config.output.json = true; // machine-readable
    assert!(!config.should_save_history());
}

#[test]
fn test_should_save_history_verbose_detailed() {
    // Detailed format is not machine-readable, should save
    let mut config = Config::default();
    config.output.format = Some(Format::Detailed);
    assert!(config.should_save_history());
}

// Deleted: "validate_and_report Tests" (`test_validate_and_report_with_file_config`,
// `_invalid_profile`, `_invalid_file_config`) — each built a `ConfigSource` directly and called
// `Config::from_source`/`validate_and_report` on it. `resolve()` calls `validate_and_report`
// internally, so its behavior is already exercised by every `resolve()`-based test in this file;
// these three cases specifically duplicate `precedence_defaults_apply_when_nothing_is_set` (valid,
// no warnings), `resolve_reports_an_unknown_profile_flag_once` (invalid CLI profile -> one
// warning, still valid), and `test_validate_config_invalid_profile` (invalid file profile -> error).

// ==================== Config Defaults Tests ====================

#[test]
fn test_config_default_composes_sub_structs() {
    let config = Config::default();

    // Verify sub-struct defaults are composed correctly
    assert!(!config.output.bytes); // bytes defaults to false
    let _ = config.output;
    let _ = config.test;
    let _ = config.network;
    let _ = config.servers;

    // Direct field access still works
    assert!(!config.test.no_download);
    assert_eq!(config.network.timeout, 10);
    assert!(config.servers.server_ids.is_empty());
}

#[test]
fn test_config_clone_preserves_all_fields() {
    let config = Config {
        output: OutputConfig {
            bytes: true,
            theme: Theme::Light,
            profile: Some("test".to_string()),
            ..Default::default()
        },
        test: TestSelection {
            no_download: true,
            no_upload: false,
            single: true,
        },
        network: NetworkConfig {
            timeout: 30,
            source: Some("127.0.0.1".to_string()),
            pin_certs: true,
            ..Default::default()
        },
        servers: ServerSelection {
            server_ids: vec!["abc".to_string()],
            exclude_ids: vec!["xyz".to_string()],
        },
        share: crate::config::ShareConfig::default(),
        custom_user_agent: Some("TestAgent".to_string()),
        strict: true,
    };

    let cloned = config.clone();

    // Verify all fields are preserved
    assert!(cloned.output.bytes);
    assert_eq!(cloned.output.theme, Theme::Light);
    assert_eq!(cloned.output.profile, Some("test".to_string()));
    assert!(cloned.test.no_download);
    assert!(!cloned.test.no_upload);
    assert!(cloned.test.single);
    assert_eq!(cloned.network.timeout, 30);
    assert_eq!(cloned.network.source, Some("127.0.0.1".to_string()));
    assert!(cloned.network.pin_certs);
    assert_eq!(cloned.servers.server_ids, vec!["abc".to_string()]);
    assert_eq!(cloned.servers.exclude_ids, vec!["xyz".to_string()]);
    assert_eq!(cloned.custom_user_agent, Some("TestAgent".to_string()));
    assert!(cloned.strict);
}

#[test]
fn test_file_parses_protocol_and_duration() {
    let toml_str = r#"
protocol = "raw"
duration = "30s"
unlimited_bytes = true
"#;
    let file: File = toml::from_str(toml_str).unwrap();
    assert_eq!(file.protocol, Some(crate::cli::TransportType::Raw));
    assert_eq!(file.duration, Some(std::time::Duration::from_secs(30)));
    assert_eq!(file.unlimited_bytes, Some(true));
}

#[test]
fn test_file_parses_tcp_protocol_alias() {
    let file: File = toml::from_str("protocol = \"tcp\"\n").unwrap();
    assert_eq!(file.protocol, Some(crate::cli::TransportType::Raw));
}

#[test]
fn test_file_protocol_invalid_value_fails() {
    let result: Result<File, _> = toml::from_str("protocol = \"carrier-pigeon\"\n");
    assert!(result.is_err());
}

#[test]
fn resolve_termination_policy_precedence() {
    // Duration wins over unlimited; default is the 256 MiB cap.
    let (config, _) = resolve(&["--duration", "10s", "--unlimited-bytes"], "");
    assert_eq!(
        config.termination_policy(),
        crate::transport::TerminationPolicy::Duration(std::time::Duration::from_secs(10))
    );

    let (config, _) = resolve(&["--unlimited-bytes"], "");
    assert_eq!(
        config.termination_policy(),
        crate::transport::TerminationPolicy::Unlimited
    );

    let (config, _) = resolve(&[], "");
    assert_eq!(
        config.termination_policy(),
        crate::transport::TerminationPolicy::MaxBytes(crate::transport::DEFAULT_MEASUREMENT_BYTES)
    );
}

// ==================== Precedence: real flags + TOML ====================
//
// These go through `resolve` only, so they hold whatever the types in between look like.

fn resolve(flags: &[&str], toml: &str) -> (Config, ValidationResult) {
    match resolve_file(flags, toml) {
        Ok(resolved) => (resolved.config, resolved.report),
        Err(rejected) => (rejected.config, rejected.report),
    }
}

/// Run the entry point the CLI uses, on a file at a temporary path.
fn resolve_file(flags: &[&str], toml: &str) -> Result<Resolved, Box<Rejected>> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, toml).unwrap();
    super::resolve(&parse(flags), &ConfigFile::At(path))
}

fn parse(flags: &[&str]) -> Args {
    Args::parse_from([&["netspeed-cli"], flags].concat())
}

#[test]
fn resolve_without_a_file_uses_flags_and_defaults() {
    let resolved = super::resolve(&parse(&["--timeout=30"]), &ConfigFile::Ignored).unwrap();
    assert_eq!(resolved.config.timeout(), 30);
    assert_eq!(resolved.config.format(), None);
    assert!(resolved.report.valid && resolved.report.warnings.is_empty());
}

#[test]
fn resolve_reports_a_given_file_that_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let file = ConfigFile::At(dir.path().join("missing.toml"));

    let resolved = super::resolve(&parse(&[]), &file).unwrap();
    assert!(resolved.report.errors[0].contains("missing.toml"));
    assert!(super::resolve(&parse(&["--strict-config"]), &file).is_err());
}

#[test]
fn resolve_rejects_invalid_values_only_in_strict_mode() {
    let toml = "timeout = 500\nformat = \"json\"";
    let resolved = resolve_file(&[], toml).unwrap();
    assert_eq!(resolved.config.timeout(), 10);
    assert_eq!(resolved.report.errors.len(), 1);

    let rejected = resolve_file(&["--strict-config"], toml).unwrap_err();
    assert_eq!(
        rejected.error.to_string(),
        "Configuration validation failed"
    );
    assert_eq!(rejected.report.errors, resolved.report.errors);
    // The caller presents the error in the format the run would have used.
    assert_eq!(rejected.config.format(), Some(Format::Json));
}

#[test]
fn resolve_always_rejects_an_invalid_tls_setting() {
    for toml in [
        "tls_version = \"1.9\"",
        "strict = false\npin_certs = \"yes\"",
    ] {
        let rejected = resolve_file(&[], toml).unwrap_err();
        assert!(rejected.error.to_string().contains("Invalid TLS setting"));
        assert_eq!(rejected.report.errors.len(), 1, "{toml}");
    }
}

/// Why the entry point refuses these flags.
fn refusal(flags: &[&str], toml: &str) -> String {
    let rejected = resolve_file(flags, toml).expect_err("the settings must be refused");
    assert!(crate::bin_errors::is_config_error(&rejected.error));
    rejected.error.to_string()
}

#[test]
fn resolve_accepts_a_source_address_only_with_http() {
    let source = "--source=127.0.0.1";
    let message = "--source is only supported with --protocol http; the raw TCP transport cannot bind a source address";
    assert_eq!(refusal(&[source, "--protocol=raw"], ""), message);
    assert_eq!(refusal(&[source, "--protocol=auto"], ""), message);
    assert_eq!(refusal(&[source], "protocol = \"raw\""), message);

    assert!(resolve_file(&[source], "").is_ok());
    assert!(resolve_file(&[source, "--protocol=http"], "protocol = \"raw\"").is_ok());
}

#[test]
fn resolve_accepts_a_probe_url_only_with_http() {
    let probe = "--probe-url=http://127.0.0.1:8787";
    let message = "--probe-url is only supported with --protocol http (the default)";
    assert_eq!(refusal(&[probe, "--protocol=raw"], ""), message);
    assert_eq!(refusal(&[probe, "--protocol=auto"], ""), message);
    assert_eq!(refusal(&[probe], "protocol = \"raw\""), message);

    assert!(resolve_file(&[probe], "").is_ok());
}

#[test]
fn resolve_refuses_an_invalid_server_url() {
    assert_eq!(
        refusal(&["--server-url=ftp://host.example"], ""),
        "Invalid --server-url 'ftp://host.example': expected an http or https URL with a host"
    );
    assert!(resolve_file(&["--server-url=http://127.0.0.1:8080"], "").is_ok());
}

#[test]
fn resolve_refuses_an_invalid_probe_url() {
    assert_eq!(
        refusal(&["--probe-url=http://127.0.0.1:8787/upload.php"], ""),
        "Invalid --probe-url 'http://127.0.0.1:8787/upload.php': use the Probe address only, without a path, query or fragment"
    );
}

#[test]
fn resolve_keeps_the_messages_and_format_when_a_rule_refuses_the_settings() {
    let toml = "timeout = 500\nformat = \"json\"\nprotocol = \"raw\"";
    let rejected = resolve_file(&["--source=127.0.0.1"], toml).unwrap_err();
    assert_eq!(rejected.report.errors.len(), 1);
    assert_eq!(rejected.config.format(), Some(Format::Json));
}

#[test]
fn resolve_warns_when_a_custom_ca_is_combined_with_the_domain_restriction() {
    let (ca, restrict) = ("ca_cert = \"/ca.pem\"", "pin_certs = true");
    let resolved = resolve_file(&["--strict-config"], &format!("{ca}\n{restrict}")).unwrap();
    assert_eq!(
        resolved.report.warnings,
        [
            "Both --ca-cert and --restrict-tls-domains (--pin-certs alias) are set. Custom CA verification will be used before the speedtest.net domain restriction."
        ]
    );
    for alone in [ca, restrict] {
        let resolved = resolve_file(&[], alone).unwrap();
        assert!(resolved.report.warnings.is_empty(), "{alone}");
    }
}

#[test]
fn resolve_warns_about_an_unknown_tls_version_given_by_rust_code() {
    // The flag parser and the config file both refuse such a value earlier.
    let args = Args {
        tls_version: Some("99.0".into()),
        ..Args::default()
    };
    let resolved = super::resolve(&args, &ConfigFile::Ignored).unwrap();
    assert_eq!(
        resolved.report.warnings,
        ["Unknown TLS version '99.0', using defaults"]
    );
}

#[test]
fn resolve_reports_an_unknown_profile_flag_once() {
    let resolved = resolve_file(&["--profile=nobody"], "").unwrap();
    assert_eq!(resolved.report.warnings.len(), 1);
}

#[test]
fn resolve_applies_no_emoji_from_the_file_unless_the_flag_turns_it_off() {
    let hides_emoji =
        |flags: &[&str], toml| resolve_file(flags, toml).unwrap().config.output.no_emoji;
    assert!(!hides_emoji(&[], ""));
    assert!(hides_emoji(&["--no-emoji"], ""));
    assert!(hides_emoji(&[], "no_emoji = true"));
    assert!(!hides_emoji(&["--no-emoji=false"], "no_emoji = true"));
}

#[test]
fn precedence_flag_equal_to_the_default_beats_the_file() {
    let toml = r#"
        timeout = 60
        theme = "light"
        csv_delimiter = ";"
        protocol = "raw"
        format = "json"
        quiet = true
    "#;

    let (file_only, report) = resolve(&[], toml);
    assert_eq!(file_only.timeout(), 60);
    assert_eq!(file_only.theme(), Theme::Light);
    assert_eq!(file_only.csv_delimiter(), ';');
    assert_eq!(file_only.protocol(), crate::cli::TransportType::Raw);
    assert_eq!(file_only.format(), Some(Format::Json));
    assert!(file_only.quiet());
    assert!(report.errors.is_empty() && report.warnings.is_empty());

    let (flags, _) = resolve(
        &[
            "--timeout=10",
            "--theme=dark",
            "--csv-delimiter=,",
            "--protocol=http",
            "--format=detailed",
            "--quiet=false",
        ],
        toml,
    );
    assert_eq!(flags.timeout(), 10);
    assert_eq!(flags.theme(), Theme::Dark);
    assert_eq!(flags.csv_delimiter(), ',');
    assert_eq!(flags.protocol(), crate::cli::TransportType::Http);
    assert_eq!(flags.format(), Some(Format::Detailed));
    assert!(!flags.quiet());
}

#[test]
fn precedence_defaults_apply_when_nothing_is_set() {
    let (config, report) = resolve(&[], "");
    assert_eq!(config.timeout(), 10);
    assert_eq!(config.theme(), Theme::Dark);
    assert_eq!(config.csv_delimiter(), ',');
    assert_eq!(config.protocol(), crate::cli::TransportType::Http);
    assert_eq!(config.format(), None);
    assert!(!config.quiet());
    assert!(report.valid && report.warnings.is_empty());
}

#[test]
fn precedence_legacy_file_keys_give_way_to_any_chosen_format() {
    assert_eq!(
        resolve(&[], "simple = true").0.format(),
        Some(Format::Simple)
    );
    // History is skipped for JSON, so a stale `json = true` must not leak through.
    for (flags, toml) in [
        (&["--format=detailed"][..], "json = true"),
        (&[][..], "json = true\nformat = \"detailed\""),
    ] {
        let (config, _) = resolve(flags, toml);
        assert_eq!(config.format(), Some(Format::Detailed));
        assert!(config.should_save_history());
    }
}

#[test]
fn invalid_file_values_fall_back_one_by_one() {
    let (config, report) = resolve(
        &[],
        r#"
            timeout = 0
            theme = "neon"
            csv_delimiter = "X"
            tls_version = "1.9"
            protocol = "bogus"
            format = "xml"
            quiet = "yes"
            bytes = true
        "#,
    );
    assert_eq!(config.timeout(), 10);
    assert_eq!(config.theme(), Theme::Dark);
    assert_eq!(config.csv_delimiter(), ',');
    assert_eq!(config.tls_version(), None);
    assert_eq!(config.protocol(), crate::cli::TransportType::Http);
    assert_eq!(config.format(), None);
    assert!(!config.quiet());
    assert!(config.bytes(), "a valid key next to invalid ones is kept");
    assert_eq!(report.errors.len(), 7, "{:?}", report.errors);
}

#[test]
fn every_format_flag_value_is_accepted_in_the_file() {
    use clap::ValueEnum as _;
    for value in crate::cli::OutputFormatType::value_variants() {
        let name = value.to_possible_value().unwrap().get_name().to_string();
        let (config, report) = resolve(&[], &format!("format = \"{name}\""));
        assert_eq!(config.format(), Some(Format::from_cli_type(*value)));
        assert!(report.valid);
    }
}

#[test]
fn no_emoji_is_read_from_the_file_and_the_flag_can_turn_it_off() {
    assert_eq!(
        parse_config_file("no_emoji = true").file.no_emoji,
        Some(true)
    );
    let flag = |arg| Args::parse_from(["netspeed-cli", arg]).no_emoji;
    assert_eq!(flag("--no-emoji"), Some(true));
    assert_eq!(flag("--no-emoji=false"), Some(false));
}

#[test]
fn known_keys_are_never_reported_as_unknown() {
    // Every key `File` has, with a value of the right type.
    let toml = r#"
        no_history = true
        no_download = true
        no_upload = true
        single = true
        bytes = true
        simple = false
        csv = false
        csv_delimiter = ";"
        csv_header = true
        json = false
        format = "simple"
        quiet = true
        no_emoji = true
        timeout = 20
        profile = "gamer"
        theme = "light"
        custom_user_agent = "ua"
        strict = true
        ca_cert = "/ca.pem"
        tls_version = "1.3"
        pin_certs = true
        protocol = "auto"
        duration = "30s"
        unlimited_bytes = true
        share_endpoint = "https://share.example"
        share_sign_key = "/key.pem"
        share_anonymize = true
    "#;
    let loaded = parse_config_file(toml);
    assert!(loaded.report.valid, "{:?}", loaded.report.errors);
    assert!(
        loaded.report.warnings.is_empty(),
        "{:?}",
        loaded.report.warnings
    );

    let typo = parse_config_file("fromat = \"json\"");
    assert!(typo.report.valid);
    assert!(typo.report.warnings[0].contains("'fromat'"));
}
