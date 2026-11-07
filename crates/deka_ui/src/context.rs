//! Typed values provided once for a subtree and read by anything constructed
//! inside it: a theme, a focus scope, form state, a locale.
//!
//! `provide_context(value, || view! {...})` makes `value` the nearest `T` while
//! that closure constructs its views; `use_context::<T>()` returns a clone of
//! the nearest one. Views that mount later (`View::dynamic`, keyed rows, dialog
//! content, tab panels) keep the values that were provided where they were
//! written, so a subtree reads the same context when it first mounts and when a
//! signal remounts it. Context is read while constructing, not in event handlers:
//! read it once in the component body and capture the value.
use std::{
    any::{Any, TypeId},
    cell::RefCell,
    rc::Rc,
};

struct Frame {
    key: TypeId,
    value: Rc<dyn Any>,
    parent: Option<Rc<Frame>>,
}
/// The provided values at one point of construction. Cloning is one `Rc`.
#[derive(Clone, Default)]
pub(crate) struct Captured(Option<Rc<Frame>>);

thread_local! {
    static CURRENT: RefCell<Captured> = RefCell::new(Captured::default());
}

/// Make `value` the nearest `T` for everything `run` constructs. An inner
/// `provide_context` of the same type overrides it for its own subtree only.
pub fn provide_context<T: Clone + 'static, R>(value: T, run: impl FnOnce() -> R) -> R {
    let parent = capture().0;
    let frame = Captured(Some(Rc::new(Frame {
        key: TypeId::of::<T>(),
        value: Rc::new(value),
        parent,
    })));
    restore(&frame, run)
}
/// The nearest provided `T`, if any.
pub fn use_context<T: Clone + 'static>() -> Option<T> {
    CURRENT.with(|current| {
        let mut frame = current.borrow().0.clone();
        while let Some(next) = frame {
            if next.key == TypeId::of::<T>() {
                return next.value.downcast_ref::<T>().cloned();
            }
            frame = next.parent.clone();
        }
        None
    })
}
pub(crate) fn capture() -> Captured {
    CURRENT.with(|current| current.borrow().clone())
}
/// Run with `captured` as the provided values, restoring the previous ones
/// afterwards, including when `run` unwinds.
pub(crate) fn restore<R>(captured: &Captured, run: impl FnOnce() -> R) -> R {
    struct Restore(Option<Captured>);
    impl Drop for Restore {
        fn drop(&mut self) {
            if let Some(previous) = self.0.take() {
                CURRENT.with(|current| current.replace(previous));
            }
        }
    }
    let previous = CURRENT.with(|current| current.replace(captured.clone()));
    let _restore = Restore(Some(previous));
    run()
}
