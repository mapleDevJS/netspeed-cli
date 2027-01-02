// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Where a message that is not part of the final report goes while a test runs.
//!
//! A one-shot run prints immediately, as it always has. A run with a live
//! display routes through it instead, unchanged. A run with no display at
//! all — the supported library entry point, and any future caller that
//! renders its own presentation (#319) — captures these messages instead of
//! printing them, so the caller can inspect them once the run ends.

use std::sync::{Arc, Mutex};

/// Warnings captured from a run with no display, for the caller to inspect.
#[derive(Clone, Default)]
pub(crate) struct WarningSink(Arc<Mutex<Vec<String>>>);

impl WarningSink {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&self, message: &str) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(message.to_string());
    }

    /// Take every captured message, leaving the sink empty.
    #[allow(dead_code, reason = "exercised only by tests until #319 lands")]
    pub(crate) fn drain(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Where a message that is not part of the final report goes.
#[derive(Clone)]
pub(crate) enum Presentation {
    /// A live display is running: route through it.
    Live(crate::live::Handle),
    /// No live display, but a one-shot run: print immediately, as before.
    Terminal,
    /// No display at all: capture instead of printing.
    Captured(WarningSink),
}

impl Presentation {
    /// A sink that discards every message, for a caller that does not need one.
    pub(crate) fn discard() -> Self {
        Self::Captured(WarningSink::new())
    }

    /// Report a problem that does not stop the run.
    pub(crate) fn warning(&self, message: &str) {
        match self {
            Self::Live(live) => live.warning(message),
            Self::Terminal => eprintln!("{message}"),
            Self::Captured(sink) => sink.push(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_sink_collects_messages_in_order() {
        let sink = WarningSink::new();
        let presentation = Presentation::Captured(sink.clone());

        presentation.warning("first");
        presentation.warning("second");

        assert_eq!(
            sink.drain(),
            vec!["first".to_string(), "second".to_string()]
        );
    }

    #[test]
    fn draining_leaves_the_sink_empty() {
        let sink = WarningSink::new();
        sink.push("one");

        assert_eq!(sink.drain(), vec!["one".to_string()]);
        assert!(sink.drain().is_empty());
    }

    #[test]
    fn discard_accepts_warnings_without_panicking() {
        let presentation = Presentation::discard();
        presentation.warning("nobody is listening");
    }

    #[test]
    fn cloned_sinks_share_captured_state() {
        let sink = WarningSink::new();
        let clone = sink.clone();

        clone.push("shared");

        assert_eq!(sink.drain(), vec!["shared".to_string()]);
    }
}
