//! `tracing` instrumentation (APS 72 amendment, part A, proposed).
//!
//! deka-ui emits spans and events; the application installs a subscriber, or
//! none. deka never installs one. Targets and levels:
//!
//! | target | what | level |
//! |---|---|---|
//! | `deka_ui::reactive` | `dispatch` span per event (kind, node, component, patches) | DEBUG |
//! | `deka_ui::reactive` | `batch` span per reaction pass (signal_writes, derived, bindings, patches) | DEBUG |
//! | `deka_ui::reactive` | `patch` event per changed retained property (node, binding) | DEBUG |
//! | `deka_ui::tree` | `mount` / `unmount` events per `#[component]` root (component, node) | INFO |
//! | `deka_ui::error` | `ui_error` event per `UiError` (path, binding) | ERROR |
//! | `deka_ui::frame` | `frame` span and stage spans (deka-ui-native) | TRACE |
//! | `deka_ui::frame` | `dropped_frame` event naming the slowest stage (deka-ui-native) | DEBUG |
//! | `deka_ui::startup` | `startup` event per start-up mark (deka-ui-native) | INFO |
//!
//! Fields carry structure only: node ids, tags, component and binding names,
//! counts and durations. They never carry text content, input values, attribute
//! values, key names or clipboard data. A `UiError`'s message can quote an
//! authored value (a class token, an app's `View::error` text), so the event
//! carries its path and binding; the message reaches the `ErrorSink` and
//! `UiApp::take_errors` as before.
//!
//! Without the `trace` feature this module and every callsite compile out.
use std::cell::Cell;

thread_local! {
    /// Retained patches applied on this thread, read as a delta per batch.
    static PATCHES: Cell<u64> = const { Cell::new(0) };
}

/// Count one applied retained patch.
pub(crate) fn patched() {
    PATCHES.with(|patches| patches.set(patches.get().wrapping_add(1)));
}
pub(crate) fn patches() -> u64 {
    PATCHES.with(Cell::get)
}

/// Writes and reactions since the last reaction pass ended.
#[derive(Clone, Copy, Default)]
pub(crate) struct Counts {
    pub(crate) signal_writes: u64,
    pub(crate) derived: u64,
    pub(crate) bindings: u64,
}
impl Counts {
    pub(crate) fn is_empty(&self) -> bool {
        self.signal_writes == 0 && self.derived == 0 && self.bindings == 0
    }
}
