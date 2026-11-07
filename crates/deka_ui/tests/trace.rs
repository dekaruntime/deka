//! deka-ui's `tracing` instrumentation (APS 72 amendment, part A): a capture
//! subscriber records every span and event deka emits for a real click.
use deka_ui::prelude::*;
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex},
};
use tracing::{
    Event as TraceEvent, Id, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Record},
    subscriber::Interest,
};

/// One recorded span or event: its name, target, parent span name and every
/// field rendered as text (values recorded later on a span are appended).
#[derive(Clone, Debug)]
#[cfg_attr(
    not(feature = "trace"),
    allow(dead_code, reason = "without `trace` the test only counts entries")
)]
struct Entry {
    span: bool,
    name: String,
    target: String,
    level: tracing::Level,
    parent: Option<String>,
    fields: Vec<(String, String)>,
}
impl Entry {
    #[cfg(feature = "trace")]
    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .rev()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.as_str())
    }
}
struct Fields<'a>(&'a mut Vec<(String, String)>);
impl Visit for Fields<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.push((field.name().into(), format!("{value:?}")));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.push((field.name().into(), value.into()));
    }
}
#[derive(Clone, Default)]
struct Capture {
    entries: Arc<Mutex<Vec<Entry>>>,
    stack: Arc<Mutex<Vec<u64>>>,
}
impl Capture {
    fn entries(&self) -> Vec<Entry> {
        self.entries.lock().unwrap().clone()
    }
    fn parent(&self) -> Option<String> {
        let stack = self.stack.lock().unwrap();
        let entries = self.entries.lock().unwrap();
        stack
            .last()
            .map(|id| entries[*id as usize - 1].name.clone())
    }
}
impl Subscriber for Capture {
    fn register_callsite(&self, _: &'static Metadata<'static>) -> Interest {
        Interest::always()
    }
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, span: &Attributes<'_>) -> Id {
        let mut fields = vec![];
        span.record(&mut Fields(&mut fields));
        let parent = self.parent();
        let mut entries = self.entries.lock().unwrap();
        entries.push(Entry {
            span: true,
            name: span.metadata().name().into(),
            target: span.metadata().target().into(),
            level: *span.metadata().level(),
            parent,
            fields,
        });
        Id::from_u64(entries.len() as u64)
    }
    fn record(&self, span: &Id, values: &Record<'_>) {
        let mut entries = self.entries.lock().unwrap();
        values.record(&mut Fields(
            &mut entries[span.into_u64() as usize - 1].fields,
        ));
    }
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &TraceEvent<'_>) {
        let mut fields = vec![];
        event.record(&mut Fields(&mut fields));
        let parent = self.parent();
        self.entries.lock().unwrap().push(Entry {
            span: false,
            name: event.metadata().name().into(),
            target: event.metadata().target().into(),
            level: *event.metadata().level(),
            parent,
            fields,
        });
    }
    fn enter(&self, span: &Id) {
        self.stack.lock().unwrap().push(span.into_u64());
    }
    fn exit(&self, span: &Id) {
        let mut stack = self.stack.lock().unwrap();
        if let Some(position) = stack.iter().rposition(|id| *id == span.into_u64()) {
            stack.remove(position);
        }
    }
}

mod widgets {
    use deka_ui::prelude::*;
    #[component]
    pub fn Counter(count: Signal<i32>, label: Signal<String>) -> View {
        let doubled = derived(move || count.get().unwrap() * 2);
        view! { <div class="p-4">
            <button id="secret-button-id" onClick={move |_| count.set(count.get().unwrap() + 1)}>"Sentinel clicks: {count}"</button>
            <p>"Doubled sentinel {doubled}"</p>
            <input placeholder="sentinel-placeholder" value={move || label.get().unwrap()}
                onInput={move |event| if let Event::Input(text) = event { label.set(text) }}
                onKeyDown={move |_| label.set(String::new())}/>
        </div> }
    }
}

/// Text, input values and attribute values that must never reach a field.
#[cfg(feature = "trace")]
const CONTENT: [&str; 6] = [
    "Sentinel",
    "sentinel",
    "secret-typed-value",
    "secret-button-id",
    "p-4",
    "Escape",
];

fn mount(capture: &Capture) -> (UiApp, Signal<i32>) {
    let signals = Rc::new(Cell::new(None));
    let output = signals.clone();
    let app = tracing::subscriber::with_default(capture.clone(), || {
        UiApp::new(move || {
            let count = signal(0);
            let label = signal(String::new());
            output.set(Some(count));
            view! { <view><widgets::Counter count={count} label={label}/></view> }
        })
    });
    (app, signals.get().unwrap())
}

#[cfg(feature = "trace")]
#[test]
fn a_click_emits_dispatch_batch_and_patch_spans_with_counts_and_no_content() {
    let capture = Capture::default();
    let (app, _) = mount(&capture);
    let mounted = capture.entries();
    let button = app.tree().get_element_by_id("secret-button-id").unwrap();
    let node = button_node_id(&app);
    let mount = mounted
        .iter()
        .find(|e| e.target == "deka_ui::tree" && e.name == "mount")
        .expect("component mount event");
    assert_eq!(mount.level, tracing::Level::INFO);
    assert_eq!(mount.field("component"), Some("Counter"));
    assert!(mount.field("node").is_some_and(|n| n.starts_with("view/")));

    let before = capture.entries().len();
    tracing::subscriber::with_default(capture.clone(), || {
        assert!(app.dispatch_to(&node, Event::Click));
    });
    assert_eq!(button.text_content(), "Sentinel clicks: 1");
    let click = capture.entries()[before..].to_vec();

    let dispatch = click
        .iter()
        .find(|e| e.span && e.name == "dispatch")
        .expect("dispatch span");
    assert_eq!(dispatch.target, "deka_ui::reactive");
    assert_eq!(dispatch.level, tracing::Level::DEBUG);
    assert_eq!(dispatch.field("kind"), Some("click"));
    assert_eq!(dispatch.field("node"), Some(node.as_str()));
    assert_eq!(dispatch.field("component"), Some("Counter"));
    assert_eq!(dispatch.field("patches"), Some("2"));

    let batch = click
        .iter()
        .find(|e| e.span && e.name == "batch")
        .expect("batch span");
    assert_eq!(batch.parent.as_deref(), Some("dispatch"));
    assert_eq!(batch.field("signal_writes"), Some("1"));
    // `doubled` recomputes once; the two text bindings re-evaluate.
    assert_eq!(batch.field("derived"), Some("1"));
    assert_eq!(batch.field("bindings"), Some("2"));
    assert_eq!(batch.field("patches"), Some("2"));

    let patches: Vec<_> = click
        .iter()
        .filter(|e| !e.span && e.name == "patch")
        .collect();
    assert_eq!(patches.len(), 2, "{patches:#?}");
    for patch in &patches {
        assert_eq!(patch.parent.as_deref(), Some("batch"));
        assert_eq!(patch.field("binding"), Some("text"));
        assert!(patch.field("node").is_some_and(|n| n.starts_with("view/")));
    }

    // Typing, a key and a failed write: none of their content reaches a field.
    let input = app.tree().query("input").unwrap().unwrap();
    let input_id = renderer_id(&app, "input");
    tracing::subscriber::with_default(capture.clone(), || {
        assert!(app.dispatch_to(&input_id, Event::Input("secret-typed-value".into())));
        assert_eq!(
            input.get_attribute("value").as_deref(),
            Some("secret-typed-value")
        );
        assert!(app.dispatch_to(&input_id, Event::KeyDown("Escape".into())));
        input.class_list().add("p-4").unwrap();
    });
    let all = capture.entries();
    for kind in ["input", "keydown"] {
        assert!(all.iter().any(|e| e.field("kind") == Some(kind)), "{kind}");
    }
    // The typed value was patched into the input's `value`: named, not carried.
    assert!(
        all.iter()
            .any(|e| e.name == "patch" && e.field("binding") == Some("value"))
    );
    for entry in &all {
        for (field, value) in &entry.fields {
            for content in CONTENT {
                assert!(
                    !value.contains(content),
                    "{} field {field} carries content {value:?}",
                    entry.name
                );
            }
        }
    }

    tracing::subscriber::with_default(capture.clone(), || drop(app));
    let unmount = capture.entries();
    let unmount = unmount
        .iter()
        .find(|e| e.target == "deka_ui::tree" && e.name == "unmount")
        .expect("component unmount event");
    assert_eq!(unmount.field("component"), Some("Counter"));
    assert_eq!(unmount.field("node"), mount.field("node"));
}

#[cfg(feature = "trace")]
#[test]
fn ui_errors_are_emitted_at_error_with_structure_only() {
    let capture = Capture::default();
    let sink: deka_ui::ErrorSink = Rc::new(|_| {});
    let app = tracing::subscriber::with_default(capture.clone(), || {
        UiApp::new_with_error_sink(
            || {
                // A class bound at run time, so the macro cannot reject it.
                let classes = signal("sentinel-not-a-utility");
                View::element("view").child(
                    View::element("p")
                        .attr("class", move || classes.get().unwrap())
                        .child("x"),
                )
            },
            Some(sink),
        )
    });
    assert_eq!(app.take_errors().len(), 1);
    let error = capture
        .entries()
        .into_iter()
        .find(|e| e.target == "deka_ui::error")
        .expect("error event");
    assert_eq!(error.level, tracing::Level::ERROR);
    assert_eq!(error.field("binding"), Some("mount"));
    for (field, value) in &error.fields {
        assert!(!value.contains("sentinel"), "{field} carries {value:?}");
    }
}

#[cfg(not(feature = "trace"))]
#[test]
fn without_the_trace_feature_deka_emits_nothing() {
    let capture = Capture::default();
    let (app, _) = mount(&capture);
    let node = button_node_id(&app);
    tracing::subscriber::with_default(capture.clone(), || {
        assert!(app.dispatch_to(&node, Event::Click));
    });
    let deka: Vec<_> = capture
        .entries()
        .into_iter()
        .filter(|e| e.target.starts_with("deka_ui"))
        .collect();
    assert!(deka.is_empty(), "{deka:#?}");
}

fn button_node_id(app: &UiApp) -> String {
    renderer_id(app, "button")
}
fn renderer_id(app: &UiApp, selector: &str) -> String {
    // The printed tree carries the node id `dispatch_to` takes.
    let printed = app.tree().query(selector).unwrap().unwrap().to_string();
    let (_, rest) = printed.split_once("node=").unwrap();
    rest.split([' ', '>']).next().unwrap().to_owned()
}
