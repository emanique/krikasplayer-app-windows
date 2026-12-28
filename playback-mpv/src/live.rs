//! Going back in a broadcast, within what MPV keeps of it.

use serde::Deserialize;

/// The options of the file for a broadcast. Without the cache there is nothing to go back to.
pub(crate) const FILE_OPTIONS: &str = "cache=yes,demuxer-max-back-bytes=268435456";

/// Seconds that stay between the newest picture received and what is shown, for the next to arrive.
const CUSHION: f64 = 6.0;
const MIN_SEEKABLE: f64 = 10.0;
const TOLERANCE: f64 = 8.0;

/// In seconds, on the same clock as the position of the player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveWindow {
    pub start: f64,
    pub end: f64,
}

#[derive(Deserialize)]
struct CacheState {
    #[serde(default, rename = "seekable-ranges")]
    ranges: Vec<Range>,
}

#[derive(Deserialize)]
struct Range {
    #[serde(default)]
    start: f64,
    #[serde(default)]
    end: f64,
}

impl LiveWindow {
    /// From the property `demuxer-cache-state`, as text.
    pub(crate) fn from_cache_state(state: &str) -> Option<Self> {
        let state: CacheState = serde_json::from_str(state).ok()?;
        // The last one is not always the newest.
        let newest = state.ranges.iter().max_by(|a, b| a.end.total_cmp(&b.end))?;
        Some(Self {
            start: newest.start,
            end: newest.start.max(newest.end - CUSHION),
        })
    }

    #[must_use]
    pub fn is_seekable(self) -> bool {
        self.end - self.start >= MIN_SEEKABLE
    }

    /// How far `time` is behind the broadcast; zero while it is as close as it gets.
    #[must_use]
    pub fn delay(self, time: f64) -> f64 {
        let delay = self.end - time;
        if delay > TOLERANCE { delay } else { 0.0 }
    }

    /// Where `time` is, from 0 to 1.
    #[must_use]
    pub fn progress(self, time: f64) -> f64 {
        if self.end > self.start {
            ((time - self.start) / (self.end - self.start)).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    #[must_use]
    pub fn at(self, progress: f64) -> f64 {
        self.start + (self.end - self.start) * progress.clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn clamp(self, time: f64) -> f64 {
        time.clamp(self.start, self.end.max(self.start))
    }
}

#[cfg(test)]
mod tests {
    use super::LiveWindow;

    #[test]
    fn the_newest_range_is_the_one_that_can_be_watched() {
        let state = r#"{"cache-end":130.0,"seekable-ranges":[{"start":40.0,"end":130.0},{"start":1.0,"end":20.0}],"eof":false}"#;
        let window = LiveWindow::from_cache_state(state).unwrap();
        assert_eq!(window, LiveWindow { start: 40.0, end: 124.0 });
        assert!(window.is_seekable());
        assert_eq!(window.delay(120.0), 0.0);
        assert_eq!(window.delay(64.0), 60.0);
        assert_eq!(window.at(0.5), 82.0);
        assert_eq!(window.progress(82.0), 0.5);
        assert_eq!(window.clamp(500.0), 124.0);
    }

    #[test]
    fn nothing_received_is_not_a_window() {
        assert_eq!(LiveWindow::from_cache_state(r#"{"seekable-ranges":[]}"#), None);
        assert_eq!(LiveWindow::from_cache_state("{}"), None);
        assert_eq!(LiveWindow::from_cache_state(""), None);
        let window = LiveWindow::from_cache_state(r#"{"seekable-ranges":[{"start":3.0,"end":5.0}]}"#).unwrap();
        assert_eq!(window, LiveWindow { start: 3.0, end: 3.0 });
        assert!(!window.is_seekable());
        assert_eq!(window.progress(4.0), 1.0);
    }
}
