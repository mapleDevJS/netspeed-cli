// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Config validation types and functions.
//!
//! [`ValidationResult`] uses a builder pattern — start with [`ValidationResult::ok()`]
//! then chain [`with_error`](ValidationResult::with_error) /
//! [`with_warning`](ValidationResult::with_warning) calls.

use directories::ProjectDirs;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::File;

/// Validation result with error details.
///
/// # Example
///
/// ```
/// use netspeed_cli::config::ValidationResult;
///
/// let result = ValidationResult::ok()
///     .with_warning("deprecated option")
///     .with_error("invalid profile");
///
/// assert!(!result.valid);
/// assert_eq!(result.errors.len(), 1);
/// assert_eq!(result.warnings.len(), 1);
/// ```
#[derive(Debug, Clone)]
pub struct ValidationResult {
    /// Whether validation passed (no errors). Warnings do not affect this.
    pub valid: bool,
    /// Error messages (any error sets [`valid`](ValidationResult::valid) to `false`).
    pub errors: Vec<String>,
    /// Warning messages (do not affect [`valid`](ValidationResult::valid)).
    pub warnings: Vec<String>,
}

impl ValidationResult {
    /// Create a successful validation result.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::ValidationResult;
    ///
    /// let result = ValidationResult::ok();
    /// assert!(result.valid);
    /// assert!(result.errors.is_empty());
    /// assert!(result.warnings.is_empty());
    /// ```
    #[must_use]
    pub fn ok() -> Self {
        Self {
            valid: true,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Add a warning to the result.
    ///
    /// Warnings do **not** change [`valid`](ValidationResult::valid).
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::ValidationResult;
    ///
    /// let result = ValidationResult::ok().with_warning("'simple' is deprecated");
    /// assert!(result.valid);
    /// assert_eq!(result.warnings.len(), 1);
    /// assert!(result.warnings[0].contains("deprecated"));
    /// ```
    #[must_use]
    pub fn with_warning(mut self, warning: impl Into<String>) -> Self {
        self.warnings.push(warning.into());
        self
    }

    /// Create a validation failure.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::ValidationResult;
    ///
    /// let result = ValidationResult::error("invalid profile 'foo'");
    /// assert!(!result.valid);
    /// assert_eq!(result.errors.len(), 1);
    /// assert!(result.errors[0].contains("foo"));
    /// assert!(result.warnings.is_empty());
    /// ```
    #[must_use]
    pub fn error(msg: impl Into<String>) -> Self {
        Self {
            valid: false,
            errors: vec![msg.into()],
            warnings: Vec::new(),
        }
    }

    /// Add an error to the result, flipping [`valid`](ValidationResult::valid) to `false`.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::ValidationResult;
    ///
    /// let result = ValidationResult::ok().with_error("bad theme");
    /// assert!(!result.valid);
    /// assert_eq!(result.errors.len(), 1);
    /// ```
    #[must_use]
    pub fn with_error(mut self, error: impl Into<String>) -> Self {
        self.errors.push(error.into());
        self.valid = false;
        self
    }

    /// Merge another validation result into this one.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::config::ValidationResult;
    ///
    /// let a = ValidationResult::ok().with_warning("warn-a");
    /// let b = ValidationResult::error("bad profile");
    /// let merged = a.merge(b);
    /// assert!(!merged.valid);
    /// assert_eq!(merged.errors.len(), 1);
    /// assert_eq!(merged.warnings.len(), 1);
    /// ```
    #[must_use]
    pub fn merge(mut self, other: ValidationResult) -> Self {
        if !other.valid {
            self.valid = false;
        }
        self.errors.extend(other.errors);
        self.warnings.extend(other.warnings);
        self
    }
}

/// Validate CSV delimiter character.
pub(super) fn validate_csv_delimiter_config(delimiter: char) -> Result<(), String> {
    if !",;|\t".contains(delimiter) {
        return Err(format!(
            "Invalid CSV delimiter '{}'. Must be one of: comma, semicolon, pipe, or tab",
            delimiter
        ));
    }
    Ok(())
}

/// Validate a minimum TLS version from the config file.
pub(super) fn validate_tls_version_config(version: &str) -> Result<(), String> {
    if matches!(version, "1.2" | "1.3") {
        return Ok(());
    }
    Err(format!(
        "Invalid TLS version '{version}'. Must be 1.2 or 1.3"
    ))
}

/// Validate the entire file config structure.
pub(super) fn validate_config(file_config: &File) -> ValidationResult {
    let mut result = ValidationResult::ok();

    if let Some(ref profile) = file_config.profile {
        if let Err(e) = crate::profiles::UserProfile::validate(profile) {
            result = result.with_error(e);
        }
    }

    if let Some(ref theme) = file_config.theme {
        if let Err(e) = crate::theme::Theme::validate(theme) {
            result = result.with_error(e);
        }
    }

    if let Some(delimiter) = file_config.csv_delimiter {
        if let Err(e) = validate_csv_delimiter_config(delimiter) {
            result = result.with_error(e);
        }
    }

    if let Some(ref version) = file_config.tls_version {
        if let Err(e) = validate_tls_version_config(version) {
            result = result.with_error(e);
        }
    }

    if file_config.simple.unwrap_or(false) {
        result = result.with_warning(
            "'simple' option is deprecated. Use '--format simple' instead.".to_string(),
        );
    }
    if file_config.csv.unwrap_or(false) {
        result = result
            .with_warning("'csv' option is deprecated. Use '--format csv' instead.".to_string());
    }
    if file_config.json.unwrap_or(false) {
        result = result
            .with_warning("'json' option is deprecated. Use '--format json' instead.".to_string());
    }

    result
}

/// Get the configuration file path (also used by `--show-config-path`).
///
/// A config directory that cannot be created is reported by [`resolve`](super::resolve()).
#[must_use]
pub fn get_config_path_internal() -> Option<PathBuf> {
    standard_config_path().map(|(path, _)| path)
}

/// The standard config file path, and why its directory could not be created, if so.
fn standard_config_path() -> Option<(PathBuf, Option<String>)> {
    let proj_dirs = ProjectDirs::from("dev", "vibe", "netspeed-cli")?;
    let config_dir = proj_dirs.config_dir();
    let problem = fs::create_dir_all(config_dir)
        .err()
        .map(|e| format!("Failed to create config directory: {e}"));
    Some((config_dir.join("config.toml"), problem))
}

/// A config file's usable settings, and what was wrong with the rest.
#[derive(Debug, Clone)]
pub(super) struct LoadedFile {
    /// Settings that parsed. Invalid values are left unset.
    pub file: File,
    /// One error per invalid value and one warning per unknown key.
    pub report: ValidationResult,
    /// A TLS setting was invalid, or was lost or may have been lost because the file could not be
    /// parsed or read. The run must stop, strict or not, rather than continue without a
    /// protection the user asked for.
    pub tls_setting_lost: bool,
}

/// File keys whose invalid values must never fall back to a default.
const TLS_KEYS: [&str; 2] = ["tls_version", "pin_certs"];

impl From<File> for LoadedFile {
    fn from(file: File) -> Self {
        Self {
            file,
            report: ValidationResult::ok(),
            tls_setting_lost: false,
        }
    }
}

impl LoadedFile {
    fn unusable(error: impl Into<String>) -> Self {
        Self {
            report: ValidationResult::error(error),
            ..File::default().into()
        }
    }

    /// Like [`unusable`](Self::unusable), for a file whose text is known but is not valid TOML.
    fn unparsable(content: &str, error: impl Into<String>) -> Self {
        Self {
            tls_setting_lost: mentions_tls_setting(content),
            ..Self::unusable(error)
        }
    }
}

/// Whether text that is not valid TOML seems to set a TLS key.
///
/// The value cannot be trusted, so any mention outside a whole-line comment counts: stopping
/// needlessly is better than dropping a protection. Ignoring NUL characters finds the keys in
/// UTF-16 text, which some Windows tools write.
#[must_use]
fn mentions_tls_setting(content: &str) -> bool {
    content
        .replace('\0', "")
        .split(['\n', '\r'])
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| TLS_KEYS.iter().any(|key| line.contains(key)))
}

/// Parse config file text, dropping only the keys whose values are invalid.
///
/// An invalid TLS setting, or one in text that does not parse, also sets
/// [`LoadedFile::tls_setting_lost`].
pub(super) fn parse_config_file(content: &str) -> LoadedFile {
    use serde::Deserialize as _;

    let table = match content.parse::<toml::Table>() {
        Ok(table) => table,
        Err(e) => {
            return LoadedFile::unparsable(content, format!("Failed to parse config: {e}"));
        }
    };

    let mut report = ValidationResult::ok();
    let mut valid = toml::Table::new();
    let mut tls_setting_lost = false;
    for (key, value) in table {
        let alone = |value| toml::Table::from_iter([(key.clone(), value)]);
        // `File` ignores keys it does not know, and no setting accepts an array.
        if File::deserialize(alone(toml::Value::Array(Vec::new()))).is_ok() {
            report = report.with_warning(format!("Unknown config key '{key}' ignored."));
            continue;
        }
        let checked = match File::deserialize(alone(value.clone())) {
            Ok(File {
                timeout: Some(timeout),
                ..
            }) if !(1..=300).contains(&timeout) => Err(format!(
                "Invalid config timeout ({timeout}s, must be 1-300). Using default."
            )),
            Ok(File {
                tls_version: Some(version),
                ..
            }) => validate_tls_version_config(&version)
                .map_err(|e| format!("Invalid config value for '{key}': {e}")),
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Invalid config value for '{key}': {}", e.message())),
        };
        match checked {
            Ok(()) => {
                valid.insert(key, value);
            }
            Err(problem) => {
                report = report.with_error(problem);
                tls_setting_lost |= TLS_KEYS.contains(&key.as_str());
            }
        }
    }

    match File::deserialize(valid) {
        Ok(file) => LoadedFile {
            file,
            report,
            tls_setting_lost,
        },
        Err(e) => LoadedFile::unparsable(content, format!("Failed to parse config: {e}")),
    }
}

/// Read the config file from the standard path. A missing file is not a problem.
pub(super) fn read_config_file() -> LoadedFile {
    let empty = LoadedFile::from(File::default());
    let Some((path, problem)) = standard_config_path() else {
        return empty;
    };
    let mut loaded = if is_absent(&path) {
        empty
    } else {
        read_config_file_at(&path)
    };
    if let Some(problem) = problem {
        loaded.report.warnings.insert(0, problem);
    }
    loaded
}

/// Whether there is certainly nothing at `path`.
///
/// `Path::exists` is also false for a broken symbolic link and for a folder without access, where
/// a config file may well have been set up. Those count as present, so reading them fails visibly.
#[must_use]
fn is_absent(path: &Path) -> bool {
    for part in path.ancestors() {
        match fs::symlink_metadata(part) {
            // The nearest part that is there: `path` itself, or a folder that lacks the next part.
            // A folder that cannot be followed is a broken link.
            Ok(_) => return part != path && fs::metadata(part).is_ok(),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            Err(_) => return false,
        }
    }
    true
}

/// Read the config file at `path`. A missing file is an error in the report.
pub(super) fn read_config_file_at(path: &Path) -> LoadedFile {
    let problem =
        |e: &dyn std::fmt::Display| format!("Failed to read config file {}: {e}", path.display());
    match fs::read(path).map(String::from_utf8) {
        Ok(Ok(content)) => parse_config_file(&content),
        Ok(Err(e)) => LoadedFile::unparsable(&String::from_utf8_lossy(e.as_bytes()), problem(&e)),
        Err(e) if is_absent(path) => LoadedFile::unusable(problem(&e)),
        // Nothing is known about the content, so it may have set a TLS key.
        Err(e) => LoadedFile {
            tls_setting_lost: true,
            ..LoadedFile::unusable(if e.kind() == ErrorKind::NotFound {
                problem(&"the path contains a broken symbolic link")
            } else {
                problem(&e)
            })
        },
    }
}
