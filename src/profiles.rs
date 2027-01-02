// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! User profiles/roles that grade results for a use case.
//!
//! Each profile adjusts:
//! - Metric scoring weights (what matters most)
//! - Rating thresholds
//! - The wording of the plain-sentence summary
//!
//! Every profile shows the same report sections.

use serde::{Deserialize, Serialize};

/// Pre-defined user profiles.
///
/// # Example
///
/// ```
/// use netspeed_cli::profiles::UserProfile;
///
/// // Parse from a string name
/// assert_eq!(UserProfile::from_name("gamer"), Some(UserProfile::Gamer));
/// assert_eq!(UserProfile::from_name("streamer"), Some(UserProfile::Streamer));
/// assert_eq!(UserProfile::from_name("invalid"), None);
///
/// // Round-trip: name() → from_name()
/// assert_eq!(UserProfile::from_name(UserProfile::RemoteWorker.name()), Some(UserProfile::RemoteWorker));
///
/// // Default is Casual
/// assert_eq!(UserProfile::default(), UserProfile::Casual);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UserProfile {
    /// Tech-savvy users who expect fast connections; balanced weights.
    PowerUser,
    /// Online gamers focused on latency and jitter.
    Gamer,
    /// Content consumers (Netflix, `YouTube`, etc.) focused on download speed.
    Streamer,
    /// Work-from-home professionals focused on upload speed.
    RemoteWorker,
    /// Everyday users; relaxed thresholds. The default when no profile is set.
    #[default]
    Casual,
}

impl UserProfile {
    /// Get profile from string name (case-insensitive).
    ///
    /// Returns `Some(UserProfile)` for valid names (including aliases like
    /// `"poweruser"` and `"remote"`), or `None` for unrecognized names.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Canonical names
    /// assert_eq!(UserProfile::from_name("power-user"), Some(UserProfile::PowerUser));
    /// assert_eq!(UserProfile::from_name("gamer"), Some(UserProfile::Gamer));
    /// assert_eq!(UserProfile::from_name("streamer"), Some(UserProfile::Streamer));
    /// assert_eq!(UserProfile::from_name("remote-worker"), Some(UserProfile::RemoteWorker));
    /// assert_eq!(UserProfile::from_name("casual"), Some(UserProfile::Casual));
    ///
    /// // Aliases
    /// assert_eq!(UserProfile::from_name("poweruser"), Some(UserProfile::PowerUser));
    /// assert_eq!(UserProfile::from_name("remote"), Some(UserProfile::RemoteWorker));
    ///
    /// // Case-insensitive
    /// assert_eq!(UserProfile::from_name("GAMER"), Some(UserProfile::Gamer));
    /// assert_eq!(UserProfile::from_name("Casual"), Some(UserProfile::Casual));
    ///
    /// // Invalid names return None
    /// assert_eq!(UserProfile::from_name("admin"), None);
    /// ```
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::is_valid_name(name).then_some(Self::from_name_unchecked(name))
    }

    /// Check if a profile name is valid without returning the profile.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Canonical names are valid
    /// assert!(UserProfile::is_valid_name("power-user"));
    /// assert!(UserProfile::is_valid_name("gamer"));
    ///
    /// // Aliases are also valid
    /// assert!(UserProfile::is_valid_name("poweruser"));
    /// assert!(UserProfile::is_valid_name("remote"));
    ///
    /// // Case-insensitive
    /// assert!(UserProfile::is_valid_name("GAMER"));
    ///
    /// // Invalid names
    /// assert!(!UserProfile::is_valid_name("admin"));
    /// assert!(!UserProfile::is_valid_name(""));
    /// ```
    #[must_use]
    pub fn is_valid_name(name: &str) -> bool {
        matches!(
            name.to_lowercase().as_str(),
            "power-user"
                | "poweruser"
                | "gamer"
                | "streamer"
                | "remote-worker"
                | "remoteworker"
                | "remote"
                | "casual"
        )
    }

    /// Internal: convert validated name to profile (assumes valid input).
    fn from_name_unchecked(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "power-user" | "poweruser" => Self::PowerUser,
            "gamer" => Self::Gamer,
            "streamer" => Self::Streamer,
            "remote-worker" | "remoteworker" | "remote" => Self::RemoteWorker,
            "casual" => Self::Casual,
            _ => Self::Casual, // Safe default
        }
    }

    /// Validate this profile name and return error message if invalid.
    ///
    /// Returns `Ok(())` if valid, `Err(msg)` with the list of valid options if invalid.
    /// Use this for config-file validation where you need an error message;
    /// use [`from_name()`](UserProfile::from_name) if you just need the `UserProfile` value.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Valid names pass validation
    /// assert!(UserProfile::validate("power-user").is_ok());
    /// assert!(UserProfile::validate("gamer").is_ok());
    /// assert!(UserProfile::validate("streamer").is_ok());
    /// assert!(UserProfile::validate("remote-worker").is_ok());
    /// assert!(UserProfile::validate("casual").is_ok());
    ///
    /// // Invalid names produce a descriptive error
    /// let err = UserProfile::validate("admin").unwrap_err();
    /// assert!(err.contains("Invalid profile"));
    /// assert!(err.contains("admin"));
    /// assert!(err.contains("gamer"));  // lists valid options
    /// ```
    pub fn validate(name: &str) -> Result<(), String> {
        if Self::is_valid_name(name) {
            Ok(())
        } else {
            Err(format!(
                "Invalid profile '{}'. Valid options: {}",
                name,
                Self::VALID_NAMES.join(", ")
            ))
        }
    }

    /// Type identifier for error messages (DIP: shared validation pattern).
    pub const TYPE_NAME: &'static str = "profile";

    /// List of valid profile names for error messages.
    pub const VALID_NAMES: &'static [&'static str] =
        &["power-user", "gamer", "streamer", "remote-worker", "casual"];

    /// CLI-friendly name for the profile.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// assert_eq!(UserProfile::PowerUser.name(), "power-user");
    /// assert_eq!(UserProfile::Gamer.name(), "gamer");
    /// assert_eq!(UserProfile::Streamer.name(), "streamer");
    /// assert_eq!(UserProfile::RemoteWorker.name(), "remote-worker");
    /// assert_eq!(UserProfile::Casual.name(), "casual");
    /// ```
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::PowerUser => "power-user",
            Self::Gamer => "gamer",
            Self::Streamer => "streamer",
            Self::RemoteWorker => "remote-worker",
            Self::Casual => "casual",
        }
    }

    /// Display name with emoji for headers.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// assert_eq!(UserProfile::PowerUser.display_name(), "⚙️ Power User");
    /// assert_eq!(UserProfile::Gamer.display_name(), "🎮 Gamer");
    /// assert_eq!(UserProfile::Streamer.display_name(), "📺 Streamer");
    /// assert_eq!(UserProfile::RemoteWorker.display_name(), "💼 Remote Worker");
    /// assert_eq!(UserProfile::Casual.display_name(), "👤 Casual");
    /// ```
    #[must_use]
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::PowerUser => "⚙️ Power User",
            Self::Gamer => "🎮 Gamer",
            Self::Streamer => "📺 Streamer",
            Self::RemoteWorker => "💼 Remote Worker",
            Self::Casual => "👤 Casual",
        }
    }

    /// Description for help text.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Each description highlights the profile's focus
    /// assert!(UserProfile::Gamer.description().contains("Latency"));
    /// assert!(UserProfile::Gamer.description().contains("jitter"));
    ///
    /// assert!(UserProfile::Streamer.description().contains("Download"));
    /// assert!(UserProfile::Streamer.description().contains("streaming"));
    ///
    /// assert!(UserProfile::RemoteWorker.description().contains("Upload"));
    /// assert!(UserProfile::RemoteWorker.description().contains("video calls"));
    ///
    /// assert!(UserProfile::Casual.description().contains("Everyday"));
    ///
    /// assert!(UserProfile::PowerUser.description().contains("Balanced"));
    /// ```
    #[must_use]
    pub fn description(&self) -> &'static str {
        match self {
            Self::PowerUser => "Balanced across every metric — strictest speed thresholds",
            Self::Gamer => "Latency, jitter — optimized for gaming performance",
            Self::Streamer => "Download speed — optimized for streaming quality",
            Self::RemoteWorker => "Upload speed — optimized for video calls and cloud work",
            Self::Casual => "Everyday use — relaxed thresholds",
        }
    }

    /// Scoring weights for overall connection rating (ping, jitter, download, upload).
    ///
    /// Returns `(ping_weight, jitter_weight, download_weight, upload_weight)`.
    /// Weights always sum to ~1.0, but the distribution reflects each profile's
    /// priorities.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Gamer prioritizes latency and jitter
    /// let (ping, jitter, dl, ul) = UserProfile::Gamer.scoring_weights();
    /// assert!(ping > dl, "gamer weights ping over download");
    /// assert!(jitter > ul, "gamer weights jitter over upload");
    ///
    /// // Streamer prioritizes download speed
    /// let (_, _, dl, _) = UserProfile::Streamer.scoring_weights();
    /// assert!(dl >= 0.5, "streamer weights download highest");
    ///
    /// // RemoteWorker prioritizes upload speed
    /// let (_, _, _, ul) = UserProfile::RemoteWorker.scoring_weights();
    /// assert!(ul >= 0.35, "remote-worker weights upload highest");
    ///
    /// // All profiles' weights sum to ~1.0
    /// for profile in [UserProfile::PowerUser, UserProfile::Gamer,
    ///                UserProfile::Streamer, UserProfile::RemoteWorker,
    ///                UserProfile::Casual] {
    ///     let (p, j, d, u) = profile.scoring_weights();
    ///     assert!((p + j + d + u - 1.0).abs() < 0.01,
    ///             "weights must sum to ~1.0 for {profile:?}");
    /// }
    /// ```
    #[must_use]
    pub fn scoring_weights(&self) -> (f64, f64, f64, f64) {
        match self {
            Self::PowerUser => (0.25, 0.20, 0.30, 0.25), // Balanced
            Self::Gamer => (0.40, 0.30, 0.15, 0.15),     // Latency-focused
            Self::Streamer => (0.15, 0.15, 0.55, 0.15),  // Download-focused
            Self::RemoteWorker => (0.20, 0.15, 0.25, 0.40), // Upload-focused
            Self::Casual => (0.25, 0.15, 0.35, 0.25),    // Simplified balanced
        }
    }

    /// Speed rating thresholds for "Excellent" (in Mbps).
    ///
    /// Lower values = easier to achieve. PowerUser demands the highest
    /// bandwidth; Casual is satisfied with the least.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // PowerUser requires 500 Mbps for "Excellent"
    /// assert_eq!(UserProfile::PowerUser.excellent_speed_threshold(), 500.0);
    ///
    /// // Gamer and RemoteWorker need only 100 Mbps (latency matters more)
    /// assert_eq!(UserProfile::Gamer.excellent_speed_threshold(), 100.0);
    /// assert_eq!(UserProfile::RemoteWorker.excellent_speed_threshold(), 100.0);
    ///
    /// // Streamer needs 200 Mbps (4K streaming headroom)
    /// assert_eq!(UserProfile::Streamer.excellent_speed_threshold(), 200.0);
    ///
    /// // Casual is happy with 50 Mbps
    /// assert_eq!(UserProfile::Casual.excellent_speed_threshold(), 50.0);
    /// ```
    #[must_use]
    pub fn excellent_speed_threshold(&self) -> f64 {
        match self {
            Self::PowerUser => 500.0,
            Self::Gamer | Self::RemoteWorker => 100.0, // Gamers/remote workers don't need massive bandwidth
            Self::Streamer => 200.0, // 4K streaming needs ~50 Mbps, 200 gives headroom
            Self::Casual => 50.0,
        }
    }

    /// Ping rating thresholds for "Excellent" (in ms).
    ///
    /// Lower values = harder to achieve. Gamer demands ultra-low latency;
    /// Casual/Streamer tolerate higher ping.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Gamer needs ≤5 ms for "Excellent" ping
    /// assert_eq!(UserProfile::Gamer.excellent_ping_threshold(), 5.0);
    ///
    /// // PowerUser needs ≤10 ms
    /// assert_eq!(UserProfile::PowerUser.excellent_ping_threshold(), 10.0);
    ///
    /// // RemoteWorker tolerates ≤20 ms
    /// assert_eq!(UserProfile::RemoteWorker.excellent_ping_threshold(), 20.0);
    ///
    /// // Streamer and Casual are fine with ≤30 ms
    /// assert_eq!(UserProfile::Streamer.excellent_ping_threshold(), 30.0);
    /// assert_eq!(UserProfile::Casual.excellent_ping_threshold(), 30.0);
    /// ```
    #[must_use]
    pub fn excellent_ping_threshold(&self) -> f64 {
        match self {
            Self::PowerUser => 10.0,
            Self::Gamer => 5.0, // Gamers need ultra-low latency
            Self::RemoteWorker => 20.0,
            Self::Streamer | Self::Casual => 30.0, // Streaming buffers / casual users tolerate higher ping
        }
    }

    /// Jitter rating thresholds for "Excellent" (in ms).
    ///
    /// Lower values = harder to achieve. Gamer needs the most consistent
    /// latency; Casual/Streamer tolerate more variation.
    ///
    /// # Example
    ///
    /// ```
    /// use netspeed_cli::profiles::UserProfile;
    ///
    /// // Gamer needs ≤1 ms jitter for "Excellent"
    /// assert_eq!(UserProfile::Gamer.excellent_jitter_threshold(), 1.0);
    ///
    /// // PowerUser needs ≤2 ms
    /// assert_eq!(UserProfile::PowerUser.excellent_jitter_threshold(), 2.0);
    ///
    /// // RemoteWorker tolerates ≤3 ms
    /// assert_eq!(UserProfile::RemoteWorker.excellent_jitter_threshold(), 3.0);
    ///
    /// // Streamer and Casual are fine with ≤5 ms
    /// assert_eq!(UserProfile::Streamer.excellent_jitter_threshold(), 5.0);
    /// assert_eq!(UserProfile::Casual.excellent_jitter_threshold(), 5.0);
    /// ```
    #[must_use]
    pub fn excellent_jitter_threshold(&self) -> f64 {
        match self {
            Self::PowerUser => 2.0,
            Self::Gamer => 1.0, // Gamers need consistent latency
            Self::RemoteWorker => 3.0,
            Self::Streamer | Self::Casual => 5.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_name() {
        assert!(UserProfile::is_valid_name("gamer"));
        assert!(UserProfile::is_valid_name("GAMER"));
        assert!(UserProfile::is_valid_name("power-user"));
        // Aliases
        assert!(UserProfile::is_valid_name("remote")); // alias for remote-worker
        assert!(UserProfile::is_valid_name("poweruser")); // alias without hyphen
        assert!(!UserProfile::is_valid_name("invalid"));
    }

    #[test]
    fn test_validate_valid() {
        assert!(UserProfile::validate("gamer").is_ok());
        assert!(UserProfile::validate("streamer").is_ok());
        assert!(UserProfile::validate("casual").is_ok());
    }

    #[test]
    fn test_validate_invalid() {
        let result = UserProfile::validate("invalid");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Invalid profile"));
        assert!(err.contains("valid"));
    }

    #[test]
    fn test_profile_from_name() {
        assert!(UserProfile::from_name("gamer").is_some());
        assert!(UserProfile::from_name("GAMER").is_some());
        assert!(UserProfile::from_name("streamer").is_some());
        assert!(UserProfile::from_name("remote-worker").is_some());
        assert!(UserProfile::from_name("power-user").is_some());
        assert!(UserProfile::from_name("casual").is_some());
        assert!(UserProfile::from_name("invalid").is_none());
    }

    #[test]
    fn test_profile_name_roundtrip() {
        for profile in [
            UserProfile::PowerUser,
            UserProfile::Gamer,
            UserProfile::Streamer,
            UserProfile::RemoteWorker,
            UserProfile::Casual,
        ] {
            assert_eq!(UserProfile::from_name(profile.name()), Some(profile));
        }
    }

    #[test]
    fn test_scoring_weights_sum() {
        for profile in [
            UserProfile::PowerUser,
            UserProfile::Gamer,
            UserProfile::Streamer,
            UserProfile::RemoteWorker,
            UserProfile::Casual,
        ] {
            let (ping_w, jitter_w, dl_w, ul_w) = profile.scoring_weights();
            assert!(
                (ping_w + jitter_w + dl_w + ul_w - 1.0).abs() < 0.01,
                "Weights should sum to ~1.0 for {profile:?}"
            );
        }
    }

    #[test]
    fn test_gamer_profile_priorities() {
        let gamer = UserProfile::Gamer;
        let (ping_w, jitter_w, dl_w, ul_w) = gamer.scoring_weights();
        assert!(
            ping_w > dl_w,
            "Gamer: ping should weight more than download"
        );
        assert!(
            jitter_w > ul_w,
            "Gamer: jitter should weight more than upload"
        );
        assert!((gamer.excellent_ping_threshold() - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_streamer_profile_priorities() {
        let streamer = UserProfile::Streamer;
        let (_, _, dl_w, _) = streamer.scoring_weights();
        assert!(dl_w >= 0.5, "Streamer: download should have highest weight");
    }

    #[test]
    fn test_remote_worker_profile_priorities() {
        let remote_worker = UserProfile::RemoteWorker;
        let (_, _, _, ul_w) = remote_worker.scoring_weights();
        assert!(ul_w >= 0.35, "RemoteWorker: upload should have high weight");
    }
}
