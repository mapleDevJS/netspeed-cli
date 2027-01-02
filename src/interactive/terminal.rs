// SPDX-License-Identifier: MIT
// Copyright (c) 2026 netspeed-cli contributors
//! Raw mode and the alternate screen, entered once and always restored.
//!
//! `ratatui::try_init()` already enables raw mode, enters the alternate screen, and
//! installs a panic hook that restores both before the previous hook runs — exactly the
//! "terminal is restored after quit, error [and] panic" part of #325's acceptance
//! criteria. [`Guard`] only adds the `Drop` side for the ordinary-quit path; termination
//! signals are handled in [`super`], which asks the same event loop that handles `Q` to
//! exit, so they go through this same `Drop`.

pub(crate) struct Guard {
    pub(crate) terminal: ratatui::DefaultTerminal,
}

impl Guard {
    pub(crate) fn enter() -> std::io::Result<Self> {
        Ok(Self {
            terminal: ratatui::try_init()?,
        })
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        ratatui::restore();
    }
}
