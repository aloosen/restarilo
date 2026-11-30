//! Progress events for shared search-index builds.

use crate::restic_find::FindMatch;
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const SEARCH_DISPLAY_CAP: usize = 200;
pub const EVENT_SEARCH_INDEX_PROGRESS: &str = "search-index-progress";
pub const BUILD_EMIT_MIN_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchIndexProgress {
    pub action_id: String,
    pub repo_name: String,
    pub scope: String,
    pub snapshots_done: u32,
    pub snapshots_total: u32,
    pub entries_indexed: u64,
    pub partial: bool,
    pub truncated: bool,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matches: Option<Vec<FindMatch>>,
}

#[derive(Debug, Default)]
pub struct BuildEmitThrottle {
    last: Option<Instant>,
}

impl BuildEmitThrottle {
    pub fn allow(&mut self) -> bool {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|t| now.duration_since(t) < BUILD_EMIT_MIN_INTERVAL)
        {
            return false;
        }
        self.last = Some(now);
        true
    }
}

pub fn emit_progress(app: &AppHandle, payload: &SearchIndexProgress) {
    let _ = app.emit(EVENT_SEARCH_INDEX_PROGRESS, payload);
}

/// Emit build-phase progress at most every [`BUILD_EMIT_MIN_INTERVAL`].
pub fn emit_progress_build_throttled(
    app: &AppHandle,
    throttle: &mut BuildEmitThrottle,
    payload: &SearchIndexProgress,
) {
    if throttle.allow() {
        emit_progress(app, payload);
    }
}

pub fn cap_matches(mut matches: Vec<FindMatch>) -> (Vec<FindMatch>, bool) {
    let truncated = matches.len() > SEARCH_DISPLAY_CAP;
    if truncated {
        matches.truncate(SEARCH_DISPLAY_CAP);
    }
    (matches, truncated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_flags_truncation() {
        let hits: Vec<FindMatch> = (0..SEARCH_DISPLAY_CAP + 3)
            .map(|i| FindMatch {
                snapshot_id: "s".into(),
                path: format!("/p/{i}"),
                name: format!("{i}"),
                is_dir: false,
            })
            .collect();
        let (shown, truncated) = cap_matches(hits);
        assert!(truncated);
        assert_eq!(shown.len(), SEARCH_DISPLAY_CAP);
    }

    #[test]
    fn build_throttle_blocks_within_interval() {
        let mut t = BuildEmitThrottle::default();
        assert!(t.allow());
        assert!(!t.allow());
    }
}
