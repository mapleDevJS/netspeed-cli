// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Terminal environment detection and abstraction.
//!
//! This module provides terminal display environment detection functions
//! and a trait abstraction for terminal capabilities.
//!
//! Functions:
//! - [`no_color()`] — Detect if colored output should be disabled (`NO_COLOR` env)
//! - [`no_emoji()`] — Detect if emojis should be disabled (`NO_EMOJI` env)
//! - [`no_animation()`] — Detect if animations should be skipped (`PREFER_REDUCED_MOTION`)
//!
//! Trait:
//! - [`Capabilities`] — Abstraction for terminal display capabilities

/// Detect if [`NO_COLOR`](https://no-color.org/) environment variable is set.
///
/// When set, all colorization should be disabled regardless of theme settings.
/// This follows the standard: <https://no-color.org/>
///
/// # Example
///
/// ```
/// use netspeed_cli::terminal::no_color;
///
/// if no_color() {
///     println!("Plain output");
/// } else {
///     println!("Colorized output");
/// }
/// ```
#[must_use]
pub fn no_color() -> bool {
    std::env::var("NO_COLOR").is_ok()
}

/// Detect if emojis should be disabled.
///
/// Checked via `NO_EMOJI` environment variable, or set programmatically
/// via `--no-emoji` flag in the CLI.
///
/// # Example
///
/// ```
/// use netspeed_cli::terminal::no_emoji;
///
/// let rating = if no_emoji() { "Good" } else { "✅ Good" };
/// ```
#[must_use]
pub fn no_emoji() -> bool {
    std::env::var("NO_EMOJI").is_ok()
}

/// Detect if animations should be skipped.
///
/// Skips intentional-friction delays and spinner animations for users with
/// vestibular disorders. Follows the `PREFER_REDUCED_MOTION` accessibility
/// media query convention.
///
/// # Example
///
/// ```
/// use netspeed_cli::terminal::no_animation;
///
/// if no_animation() {
///     print!("Result: A");
/// } else {
///     // Skip animation for accessibility
///     print!("Result: A (animation skipped)");
/// }
/// ```
#[must_use]
pub fn no_animation() -> bool {
    std::env::var("PREFER_REDUCED_MOTION").is_ok()
}

/// Whether the selected output stream supports live terminal updates.
#[must_use]
pub fn supports_live_updates(is_terminal: bool) -> bool {
    is_terminal && std::env::var("TERM").as_deref() != Ok("dumb")
}

/// Remove terminal control sequences and bound untrusted display text by columns.
#[must_use]
pub fn sanitize_display_text(text: &str, max_width: usize) -> String {
    let plain = strip_terminal_sequences(text);
    let safe: String = plain
        .chars()
        .filter(|ch| !is_unsafe_display_character(*ch))
        .collect();
    console::truncate_str(&safe, max_width, "…").into_owned()
}

/// Make a warning safe to print. The limit bounds text sent by a server, but leaves room for a
/// long URL followed by the causes of the failure, which come last.
pub(crate) fn sanitize_warning(text: &str) -> String {
    sanitize_display_text(text, 1000)
}

fn strip_terminal_sequences(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\u{001b}' => skip_escape_sequence(&mut chars),
            '\u{009b}' => skip_csi_sequence(&mut chars),
            '\u{0090}' | '\u{0098}' | '\u{009d}' | '\u{009e}' | '\u{009f}' => {
                skip_string_control_sequence(&mut chars, ch == '\u{009d}');
            }
            '\u{009c}' => {}
            other => plain.push(other),
        }
    }
    plain
}

fn skip_escape_sequence(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    let Some(kind) = chars.next() else {
        return;
    };
    match kind {
        '[' => skip_csi_sequence(chars),
        ']' | 'P' | 'X' | '^' | '_' => skip_string_control_sequence(chars, kind == ']'),
        intermediate if (' '..='/').contains(&intermediate) => {
            while chars.peek().is_some_and(|ch| (' '..='/').contains(ch)) {
                chars.next();
            }
            if chars.peek().is_some_and(|ch| ('0'..='~').contains(ch)) {
                chars.next();
            }
        }
        _ => {}
    }
}

fn skip_csi_sequence(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    for ch in chars {
        if ('@'..='~').contains(&ch) {
            break;
        }
    }
}

fn skip_string_control_sequence(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    allow_bel: bool,
) {
    while let Some(ch) = chars.next() {
        if ch == '\u{009c}' || (allow_bel && ch == '\u{0007}') {
            break;
        }
        if ch == '\u{001b}' && chars.next_if_eq(&'\\').is_some() {
            break;
        }
    }
}

fn is_unsafe_display_character(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch as u32,
            0x061c | 0x200e | 0x200f | 0x2028 | 0x2029 | 0x202a..=0x202e | 0x2066..=0x2069 | 0xfeff
        )
}

/// Trait for terminal display capabilities.
///
/// Implement this trait to provide custom terminal display behavior,
/// useful for testing or alternative terminal implementations.
pub trait Capabilities {
    /// Returns true if colored output should be disabled.
    fn is_color_disabled(&self) -> bool;

    /// Returns true if emojis should be disabled.
    fn is_emoji_disabled(&self) -> bool;

    /// Returns true if animations should be skipped.
    fn prefers_reduced_motion(&self) -> bool;
}

/// Default terminal display based on environment variables.
pub struct Env;

impl Capabilities for Env {
    fn is_color_disabled(&self) -> bool {
        no_color()
    }

    fn is_emoji_disabled(&self) -> bool {
        no_emoji()
    }

    fn prefers_reduced_motion(&self) -> bool {
        no_animation()
    }
}

/// Terminal settings resolved at startup.
///
/// Captures terminal capabilities once to avoid repeated env var lookups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// Whether colors should be disabled.
    pub no_color: bool,
    /// Whether emojis should be disabled.
    pub no_emoji: bool,
    /// Whether animations should be skipped.
    pub no_animation: bool,
}

impl Settings {
    /// Create terminal settings from current environment.
    ///
    /// This captures the environment state at initialization time.
    /// For testing, construct manually or use `Settings::default()`.
    #[must_use]
    pub fn from_environment() -> Self {
        Self {
            no_color: no_color(),
            no_emoji: no_emoji(),
            no_animation: no_animation(),
        }
    }
}

impl Capabilities for Settings {
    fn is_color_disabled(&self) -> bool {
        self.no_color
    }

    fn is_emoji_disabled(&self) -> bool {
        self.no_emoji
    }

    fn prefers_reduced_motion(&self) -> bool {
        self.no_animation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_color_default() {
        // Just verify it doesn't panic - actual value depends on env
        let _ = no_color();
    }

    #[test]
    fn test_no_emoji_default() {
        let _ = no_emoji();
    }

    #[test]
    fn test_no_animation_default() {
        let _ = no_animation();
    }

    #[test]
    fn sanitize_display_text_removes_ansi_and_controls() {
        let text = sanitize_display_text("x\u{1b}[31mY\n東京", 4);
        assert!(!text.contains('\u{1b}'));
        assert!(!text.contains('\n'));
        assert!(console::measure_text_width(&text) <= 4);
    }

    #[test]
    fn sanitize_display_text_removes_bidi_and_unicode_line_controls() {
        let controls = [
            0x061c, 0x200e, 0x200f, 0x2028, 0x2029, 0x202a, 0x202b, 0x202c, 0x202d, 0x202e, 0x2066,
            0x2067, 0x2068, 0x2069, 0xfeff,
        ];
        let hostile = controls
            .into_iter()
            .filter_map(char::from_u32)
            .collect::<String>();
        assert_eq!(sanitize_display_text(&hostile, 120), "");

        let text = sanitize_display_text(
            "server\u{202e}txt\u{2066}hidden\u{2069}\u{2028}next\u{feff}",
            120,
        );
        assert_eq!(text, "servertxthiddennext");
    }

    #[test]
    fn sanitize_display_text_removes_c1_controls_and_ansi_osc_sequences() {
        let text = sanitize_display_text(
            "name\u{009b}2J\u{009d}8;;https://bad.invalid\u{0007}\u{0090}dcs\u{009c}\u{0098}sos\u{009c}\u{009e}pm\u{009c}\u{009f}apc\u{009c}safe",
            120,
        );
        assert!(!text.contains('\u{009b}'));
        assert!(!text.contains('\u{009d}'));
        assert!(!text.contains('\u{0007}'));
        assert_eq!(text, "namesafe");

        let text = sanitize_display_text(
            "start\u{001b}[2J\u{001b}]8;;https://bad.invalid\u{0007}\u{001b}Pprivate\u{001b}\\\u{001b}Xsos\u{001b}\\\u{001b}^pm\u{001b}\\\u{001b}_apc\u{001b}\\end",
            120,
        );
        assert_eq!(text, "startend");

        let text = sanitize_display_text("before\u{009d}unterminated payload", 120);
        assert_eq!(text, "before");
    }

    #[test]
    fn sanitize_display_text_respects_wide_and_combining_character_widths() {
        let text = sanitize_display_text("A界e\u{301}Z", 4);
        assert!(console::measure_text_width(&text) <= 4);
        assert!(text.starts_with('A'));
        assert!(text.contains('界'));
    }

    #[test]
    fn live_updates_require_a_terminal_and_non_dumb_term() {
        assert!(!supports_live_updates(false));
        if std::env::var("TERM").as_deref() == Ok("dumb") {
            assert!(!supports_live_updates(true));
        }
    }

    #[test]
    fn test_terminal_settings_default() {
        let settings = Settings::default();
        // Default is all false (unless env vars set)
        assert!(!settings.is_color_disabled() || no_color());
    }

    #[test]
    fn test_terminal_settings_from_environment() {
        let settings = Settings::from_environment();
        assert_eq!(settings.is_color_disabled(), no_color());
        assert_eq!(settings.is_emoji_disabled(), no_emoji());
        assert_eq!(settings.prefers_reduced_motion(), no_animation());
    }

    #[test]
    fn test_default_terminal_trait() {
        let terminal = Env;
        // Just verify trait methods don't panic
        let _ = terminal.is_color_disabled();
        let _ = terminal.is_emoji_disabled();
        let _ = terminal.prefers_reduced_motion();
    }
}
