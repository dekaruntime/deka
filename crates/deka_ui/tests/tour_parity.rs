#![cfg(feature = "tour")]
//! Every tour lesson against the frozen DekaScript reference.
//!
//! `tests/tour_reference/<lesson>.txt` is what the DekaScript VM produced for the original
//! lesson (0.61.0, the last DekaScript release), recorded before the VM left the workspace
//! (deka#1470) while this test still compared both sides live and they matched. It holds the
//! VM's retained tree at every compared frame of every history. Both sides fed one shared
//! `Renderer`, so an equal tree at every frame is the same guarantee as an equal scene, and
//! renderer changes do not invalidate the reference. Nothing regenerates it: a lesson that
//! renders differently from its original fails here. If `Node` or `Style` changes shape, rewrite
//! the reference mechanically in a commit that changes nothing else, after this test passes.
use deka_native_ir::Node;
use deka_native_ui::scene::{Renderer, Scene};
use deka_ui::UiApp;
use deka_ui::tour::{self, Action, handler_nodes};
use serde_json::Value;
use std::{collections::BTreeSet, fmt::Write, path::Path};

fn reference_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tour_reference")
}

#[test]
fn every_original_lesson_has_a_runnable_rust_twin_and_a_gate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    fn inventory(root: &Path, extension: &str) -> BTreeSet<String> {
        std::fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == extension))
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
            .collect()
    }
    let expected: BTreeSet<_> = tour::LESSONS
        .iter()
        .map(|lesson| lesson.id.to_owned())
        .collect();
    assert_eq!(expected.len(), 27);
    assert_eq!(inventory(&reference_dir(), "txt"), expected);
    assert_eq!(inventory(&root.join("examples/tour"), "rs"), expected);
    let manifest = include_str!("../Cargo.toml");
    for name in tour::LESSONS.iter().map(|lesson| lesson.id) {
        assert!(manifest.contains(&format!("name = \"tour-{name}\"")));
    }
}

/// One node per line: depth, identity, text, handler and complete style.
fn tree_text(node: &Node) -> String {
    fn lines(node: &Node, depth: usize, out: &mut String) {
        writeln!(
            out,
            "{}{:?} text={:?} click={:?} {:?}",
            "  ".repeat(depth),
            node.id,
            node.text,
            node.on_click,
            node.style
        )
        .unwrap();
        for child in &node.children {
            lines(child, depth + 1, out);
        }
    }
    let mut out = String::new();
    lines(node, 0, &mut out);
    out
}

/// The recorded frames of one history: (timestamp, expected tree).
type History = Vec<(f64, String)>;
struct Reference {
    /// Keyed by "<width> <height> <scale> reduced=<bool> <script|discovery>".
    runs: Vec<(String, History)>,
}
impl Reference {
    fn load(lesson: &str) -> Self {
        let path = reference_dir().join(format!("{lesson}.txt"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut sequences = Vec::new();
        let mut trees: Vec<String> = Vec::new();
        for line in text.lines() {
            if let Some(run) = line.strip_prefix("run ") {
                let (key, frames) = ["script", "discovery"]
                    .into_iter()
                    .find_map(|kind| {
                        let (head, frames) = run.split_once(&format!(" {kind} "))?;
                        Some((format!("{head} {kind}"), frames))
                    })
                    .unwrap_or_else(|| panic!("malformed run line: {line}"));
                sequences.push((key, frames.to_owned()));
            } else if let Some(index) = line.strip_prefix("tree ") {
                assert_eq!(index.parse::<usize>().unwrap(), trees.len());
                trees.push(String::new());
            } else {
                let tree = trees.last_mut().expect("tree line before any tree header");
                tree.push_str(line);
                tree.push('\n');
            }
        }
        let runs = sequences
            .into_iter()
            .map(|(key, frames)| {
                let history = frames
                    .split(' ')
                    .map(|frame| {
                        let (time, tree) = frame.split_once(':').unwrap();
                        (
                            time.parse().unwrap(),
                            trees[tree.parse::<usize>().unwrap()].clone(),
                        )
                    })
                    .collect();
                (key, history)
            })
            .collect();
        Reference { runs }
    }
    fn history(&self, viewport: (f32, f32, f32), reduced: bool, kind: &str) -> History {
        let key = format!(
            "{} {} {} reduced={reduced} {kind}",
            viewport.0, viewport.1, viewport.2
        );
        self.runs
            .iter()
            .find(|(run, _)| *run == key)
            .unwrap_or_else(|| panic!("reference has no run {key}"))
            .1
            .clone()
    }
}

fn serialized(scene: &Scene) -> Value {
    let mut value = serde_json::to_value(scene).unwrap();
    // The renderer's glyph-image cache is an unordered map; canonicalize its order only.
    value["images"]
        .as_array_mut()
        .unwrap()
        .sort_by_key(|image| image["id"].as_str().unwrap().to_owned());
    value
}

struct Run {
    name: &'static str,
    rust: UiApp,
    renderer: Renderer,
    viewport: (f32, f32, f32),
    reduced: bool,
    /// The original's frames still to match, in order; `None` for harness-only cases.
    expected: Option<std::vec::IntoIter<(f64, String)>>,
    comparisons: usize,
}
impl Run {
    fn new(
        name: &'static str,
        app: fn() -> UiApp,
        viewport: (f32, f32, f32),
        reduced: bool,
        expected: Option<History>,
    ) -> Self {
        Run {
            name,
            rust: app(),
            renderer: Renderer::new(),
            viewport,
            reduced,
            expected: expected.map(Vec::into_iter),
            comparisons: 0,
        }
    }
    fn frame(&mut self, time: f64) -> Scene {
        let (width, height, scale) = self.viewport;
        let tree = self.rust.tree();
        if let Some(expected) = &mut self.expected {
            let (original_time, original) = expected.next().unwrap_or_else(|| {
                panic!("{}: more frames than the original at {time}ms", self.name)
            });
            assert_eq!(
                original_time, time,
                "{}: frame timestamps diverge from the original",
                self.name
            );
            let actual = tree_text(&tree);
            if let Some((line, (original, rust))) = original
                .lines()
                .zip(actual.lines())
                .enumerate()
                .find(|(_, (a, b))| a != b)
            {
                panic!(
                    "{} {:?} reduced={} time={time}ms, tree line {line}:\n original: {original}\n     rust: {rust}",
                    self.name, self.viewport, self.reduced
                );
            }
            assert_eq!(
                original.lines().count(),
                actual.lines().count(),
                "{} {:?} reduced={} time={time}ms: node counts differ",
                self.name,
                self.viewport,
                self.reduced
            );
            self.comparisons += 1;
        }
        self.renderer
            .render_at(&tree, width, height, scale, time, self.reduced)
    }
    fn finish(&mut self) {
        if let Some(expected) = &mut self.expected {
            assert!(
                expected.next().is_none(),
                "{}: fewer frames than the original",
                self.name
            );
        }
    }
    fn click(&mut self, handler: usize, time: f64) {
        let scene = self.frame(time);
        if let Some((x, y)) = tour::click_point(&scene, handler) {
            // The original resolved the same point; equal trees make the hit equal too.
            scene
                .hit(x, y)
                .expect("the handler's own point hit nothing");
        } else {
            // A clipped handler still needs event/effect coverage: dispatch its retained route.
            assert!(
                handler_nodes(&self.rust.tree())
                    .iter()
                    .any(|(_, token)| *token == handler),
                "{}: missing retained handler {handler}",
                self.name
            );
        }
        let before = self.rust.tree().snapshot();
        assert!(self.rust.dispatch(handler));
        self.assert_click_effect(&before, &self.rust.tree(), handler);
        self.frame(time);
    }
    fn assert_click_effect(&self, before: &Node, after: &Node, handler: usize) {
        let (width, height, scale) = self.viewport;
        let (width, height) = (width.max(2048.), height.max(2048.));
        // Two isolated renderer histories start with the exact same authored tree. Observe the
        // clicked history against the unclicked one at equal timestamps. Normal motion makes
        // keyframe toggles observable even in a reduced-motion configuration; the recorded
        // histories still prove that configuration's motion policy.
        let idle = Renderer::new();
        let clicked = Renderer::new();
        idle.render_at(before, width, height, scale, 0., false);
        clicked.render_at(before, width, height, scale, 0., false);
        clicked.render_at(after, width, height, scale, 0., false);
        let changed = [0., 100., 350.].into_iter().any(|time| {
            serialized(&idle.render_at(before, width, height, scale, time, false))
                != serialized(&clicked.render_at(after, width, height, scale, time, false))
        });
        assert!(
            changed,
            "{}: scripted click handler {handler} changed no scene",
            self.name
        );
    }
    fn exercise_discovered_handlers(&mut self, expected: usize) {
        let mut exercised = BTreeSet::new();
        for step in 0..64 {
            let Some((id, handler)) = handler_nodes(&self.rust.tree())
                .into_iter()
                .find(|(id, _)| !exercised.contains(id))
            else {
                assert!(
                    exercised.len() >= expected,
                    "{}: exercised {} handlers, expected at least {expected}",
                    self.name,
                    exercised.len()
                );
                return;
            };
            exercised.insert(id);
            self.click(handler, 100. + step as f64 * 2000.);
            // The next iteration collects again after this event, so newly mounted handlers
            // enter the walk before any coverage assertion.
        }
        panic!("{}: handler discovery exceeded 64 clicks", self.name);
    }
}
// Counts describe real authored handlers across all lesson states, including fade/menu close
// buttons and each item emitted by lists.
fn expected_handlers(name: &str) -> usize {
    if let Some(lesson) = tour::LESSONS.iter().find(|lesson| lesson.id == name) {
        return lesson.handlers;
    }
    match name {
        "late-handler" | "clipped-handler" => 2,
        "no-op" | "missing-target" => 1,
        _ => panic!("{name}: missing expected handler count"),
    }
}

fn parity(name: &'static str, app: fn() -> UiApp, motion: bool, reference: Option<&Reference>) {
    for (viewport, reduced) in [
        ((560., 480., 1.), false),
        ((360., 640., 2.), false),
        ((560., 480., 1.), true),
    ] {
        let history = |kind| reference.map(|r| r.history(viewport, reduced, kind));
        let mut run = Run::new(name, app, viewport, reduced, history("script"));
        let scene = run.frame(0.);
        let handlers: Vec<_> = scene
            .targets
            .iter()
            .map(|target| target.handler)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let expected = expected_handlers(name);
        assert!(
            expected == 0 || !handlers.is_empty(),
            "{name}: expected handlers but initial scene has no targets"
        );
        for action in tour::script(&handlers, motion).into_iter().skip(1) {
            match action {
                Action::Frame(time) => {
                    run.frame(time);
                }
                Action::Click(handler, time) => run.click(handler, time),
            }
        }
        run.finish();
        // An independent coverage history, so motion retarget scripts and intentionally
        // idempotent reset/selection buttons keep their ordering.
        let mut discovery = Run::new(name, app, viewport, reduced, history("discovery"));
        discovery.frame(0.);
        discovery.exercise_discovered_handlers(expected);
        discovery.finish();
        println!(
            "{name}: {viewport:?}, reduced={reduced}, {} frames matched the original, every handler exercised",
            run.comparisons + discovery.comparisons
        );
    }
}

#[test]
fn all_lessons_match_the_original_trees() {
    for lesson in tour::LESSONS {
        parity(
            lesson.id,
            lesson.app,
            lesson.motion,
            Some(&Reference::load(lesson.id)),
        );
    }
}

#[test]
#[should_panic(expected = "scripted click handler 0 changed no scene")]
fn noop_handlers_are_rejected() {
    parity(
        "no-op",
        || UiApp::new(|| deka_ui::view! {<view><button onClick={|_| {}}>"Same"</button></view>}),
        false,
        None,
    );
}

#[test]
#[should_panic(expected = "initial scene has no targets")]
fn authored_handlers_cannot_pass_with_an_empty_scene_inventory() {
    parity(
        "missing-target",
        || {
            UiApp::new(
                || deka_ui::view! {<view><view class="h-0 overflow-hidden"><button onClick={|_| {}}>"Hidden"</button></view></view>},
            )
        },
        false,
        None,
    );
}
#[test]
#[should_panic(expected = "scripted click handler 1 changed no scene")]
fn newly_mounted_noop_handler_is_exercised() {
    parity(
        "late-handler",
        || {
            UiApp::new(|| {
                let open = deka_ui::signal(false);
                deka_ui::view! {<view><button onClick={move |_| open.toggle()}>"Toggle"</button>
                    {move || open.get().expect("open is live for the lesson").then(|| deka_ui::view!{<button onClick={|_| {}}>"Late"</button>})}
                </view>}
            })
        },
        false,
        None,
    );
}
#[test]
#[should_panic(expected = "scripted click handler 1 changed no scene")]
fn clipped_noop_handler_is_exercised() {
    parity(
        "clipped-handler",
        || {
            UiApp::new(|| {
                let mut count = deka_ui::signal(0);
                deka_ui::view! {<view><button onClick={move |_| count+=1}>"Count: {count}"</button>
                    <view class="h-0 overflow-hidden"><button onClick={|_| {}}>"Hidden"</button></view>
                </view>}
            })
        },
        false,
        None,
    );
}
