//! Start-up marks: when each step of opening the window and drawing frame one
//! happened, read by the measurements. Only the first marks of a process are
//! kept (start-up is over long before); nothing in the window depends on them.
//! With the `trace` feature each kept mark is also a `startup` event (INFO,
//! target `deka_ui::startup`) carrying the label and the time since the first.
use std::sync::Mutex;
use std::time::Instant;

static MARKS: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());
const KEPT: usize = 64;

/// Record `label` now.
pub fn mark(label: &'static str) {
    let now = Instant::now();
    let _first = match MARKS.lock() {
        Ok(mut marks) if marks.len() < KEPT => {
            marks.push((label, now));
            marks[0].1
        }
        _ => return,
    };
    // Emitted after the lock is released: a subscriber may read the marks.
    #[cfg(feature = "trace")]
    tracing::info!(
        name: "startup",
        target: "deka_ui::startup",
        mark = label,
        since_first_us = u64::try_from(now.duration_since(_first).as_micros()).unwrap_or(u64::MAX),
    );
}

/// One window frame: the `frame` span (TRACE, target `deka_ui::frame`) and,
/// while DEBUG is enabled for that target, the time of each coarse stage so a
/// frame over budget emits a `dropped_frame` event naming its slowest stage.
/// The fine stages (`layout`, `scene`, `encode`, `draw`, `submit`, `present`)
/// are child spans opened where the work happens.
#[cfg(feature = "trace")]
pub(crate) struct Frame {
    _span: tracing::span::EnteredSpan,
    timing: Option<Timing>,
}
#[cfg(feature = "trace")]
struct Timing {
    start: Instant,
    last: Instant,
    stages: Vec<(&'static str, std::time::Duration)>,
}
#[cfg(feature = "trace")]
impl Frame {
    pub(crate) fn start(index: u64) -> Self {
        let span = tracing::trace_span!(target: "deka_ui::frame", "frame", index).entered();
        let timing =
            tracing::enabled!(target: "deka_ui::frame", tracing::Level::DEBUG).then(|| {
                let now = Instant::now();
                Timing {
                    start: now,
                    last: now,
                    stages: Vec::with_capacity(4),
                }
            });
        Self {
            _span: span,
            timing,
        }
    }
    /// The coarse stage `name` ended now.
    pub(crate) fn stage(&mut self, name: &'static str) {
        if let Some(timing) = &mut self.timing {
            let now = Instant::now();
            timing.stages.push((name, now - timing.last));
            timing.last = now;
        }
    }
    /// The frame was presented; `budget` is the display's refresh interval.
    pub(crate) fn presented(self, budget: impl FnOnce() -> std::time::Duration) {
        let Some(timing) = self.timing else {
            return;
        };
        let total = timing.last - timing.start;
        let budget = budget();
        if total <= budget {
            return;
        }
        let micros = |d: std::time::Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
        if let Some((stage, took)) = timing.stages.iter().max_by_key(|(_, took)| *took) {
            tracing::debug!(
                name: "dropped_frame",
                target: "deka_ui::frame",
                stage = *stage,
                stage_us = micros(*took),
                frame_us = micros(total),
                budget_us = micros(budget),
            );
        }
    }
}

/// The marks recorded so far, oldest first.
pub fn marks() -> Vec<(&'static str, Instant)> {
    MARKS.lock().map(|m| m.clone()).unwrap_or_default()
}
