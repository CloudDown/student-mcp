//! Login progress reported to the local UI while the browser starts.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize)]
pub(super) struct Progress {
    pub phase: &'static str,
}

impl Default for Progress {
    fn default() -> Self {
        Self { phase: "preparing" }
    }
}

pub(super) fn check_cancelled(cancelled: &AtomicBool) -> Result<(), String> {
    if cancelled.load(Ordering::SeqCst) {
        Err("Browser sign-in cancelled.".into())
    } else {
        Ok(())
    }
}
