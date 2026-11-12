#![cfg(feature = "web")]
use deka_native_ui::Application;
use deka_ui::{components::*, prelude::*, web::BrowserApp};
use serde_json::Value;
use std::{cell::RefCell, rc::Rc};

fn frame(app: &mut BrowserApp) -> Value {
    serde_json::from_str(&app.frame_at(560., 480., 1., 200., true).unwrap()).unwrap()
}
fn semantics(app: &BrowserApp) -> Vec<Value> {
    serde_json::from_str(&app.semantic_nodes().unwrap()).unwrap()
}
fn id(app: &BrowserApp, name: &str) -> String {
    semantics(app)
        .into_iter()
        .find(|n| n["name"] == name)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .into()
}
fn click(app: &mut BrowserApp, name: &str) {
    let target = id(app, name);
    let scene = frame(app);
    let rect = &scene["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == target)
        .unwrap()["rect"];
    let x = rect["x"].as_f64().unwrap() + rect["width"].as_f64().unwrap() / 2.;
    let y = rect["y"].as_f64().unwrap() + rect["height"].as_f64().unwrap() / 2.;
    assert!(app.pointer(x as f32, y as f32));
}
fn contains(scene: &Value, text: &str) -> bool {
    scene["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["text"] == text)
}

#[test]
fn button_pointer_keyboard_focus_signal_and_disabled_ingress() {
    let mut state = None;
    let app = UiApp::new(|| {
        let count = signal(0);
        let disabled = signal(false);
        state = Some((count, disabled));
        view! {<view class="p-4 gap-3">
            <Button id="action" label="Add" disabled={disabled} on_press={move || {count.update(|n| *n += 1).unwrap();}}/>
            <Input label="Name" value={signal(String::new())}/>
            <p>"Count: {count}"</p>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    click(&mut browser, "Add");
    assert!(contains(&frame(&mut browser), "Count: 1"));
    let button = id(&browser, "Add");
    assert_eq!(browser.focus(), Some(button.clone()));
    assert!(browser.key("Enter", false));
    assert!(browser.key(" ", false));
    assert_eq!(state.unwrap().0.get().unwrap(), 3);
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Name")));
    assert!(browser.key("Tab", true));
    assert_eq!(browser.focus(), Some(button.clone()));
    state.unwrap().1.set(true);
    assert!(!browser.activate(&button));
    assert_eq!(state.unwrap().0.get().unwrap(), 3);
    browser.blur();
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Name")));
}

#[test]
fn button_secondary_variant_uses_surface_and_primary_stays_the_default() {
    let mut state = None;
    let app = UiApp::new(|| {
        let theme = signal(Theme::Light);
        let presses = signal(0);
        state = Some((theme, presses));
        provide_context(theme, || {
            view! {<view class="p-4 gap-3">
                <Button label="Save" on_press={||{}}/>
                <Button label="Cancel" variant={ButtonVariant::Secondary} on_press={move || presses.update(|n| *n += 1).unwrap()}/>
            </view>}
        })
    });
    let (theme, presses) = state.unwrap();
    for current in [Theme::Light, Theme::Dark] {
        theme.set(current);
        let t = current.tokens();
        let primary = class_of(&app, Some("Save"));
        let secondary = class_of(&app, Some("Cancel"));
        assert!(primary.contains(&format!("bg-[{}] text-[{}]", t.accent, t.accent_foreground)));
        // Styled like an inactive tab: surface fill, foreground text.
        assert!(
            secondary.contains(&format!("bg-[{}] text-[{}]", t.surface, t.foreground)),
            "{secondary}"
        );
        assert!(!secondary.contains(t.accent));
    }
    // Same behaviour as Primary.
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    click(&mut browser, "Cancel");
    assert!(browser.key("Enter", false));
    assert_eq!(presses.get().unwrap(), 2);
}

#[test]
fn input_pointer_two_way_signal_programmatic_updates_and_focus_order() {
    let mut value = None;
    let app = UiApp::new(|| {
        let text = signal("start".to_owned());
        value = Some(text);
        view! {<view class="p-4 gap-3">
            <Input id="editor" label="Name" value={text}/>
            <Button label="Clear" on_press={move ||text.set(String::new())}/>
            <p>"Hello {text}"</p>
        </view>}
    });
    let input_node = app.tree().get_element_by_id("editor").unwrap();
    let mut browser = BrowserApp::new(app);
    let scene = frame(&mut browser);
    let editor = id(&browser, "Name");
    let node = scene["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == editor)
        .unwrap();
    let rect = &node["rect"];
    browser.pointer(
        rect["x"].as_f64().unwrap() as f32 + 8.,
        rect["y"].as_f64().unwrap() as f32 + 8.,
    );
    assert_eq!(browser.focus(), Some(editor.clone()));
    assert!(browser.input(&editor, "日本"));
    assert_eq!(value.unwrap().get().unwrap(), "日本");
    assert!(contains(&frame(&mut browser), "Hello 日本"));
    value.unwrap().set("Sami".into());
    assert_eq!(
        semantics(&browser)
            .into_iter()
            .find(|n| n["id"] == editor)
            .unwrap()["value"],
        "Sami"
    );
    browser.blur();
    input_node.focus().unwrap();
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(editor.clone()));
    assert_eq!(browser.take_requested_focus(), Some(editor.clone()));
    assert_eq!(
        browser.take_requested_focus(),
        None,
        "deliver focus only once"
    );
    browser.blur();
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(editor));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Clear")));
    assert!(browser.key("Enter", false));
    assert_eq!(value.unwrap().get().unwrap(), "");
}

#[test]
fn list_reorder_keeps_identity_focus_handlers_and_updates_labels() {
    let mut state = None;
    let app = UiApp::new(|| {
        let items = signal(vec![
            ListItem::new("a", "Alpha"),
            ListItem::new("b", "Beta"),
        ]);
        let selected = signal(None);
        state = Some((items, selected));
        view! {<List id="list" label="Projects" items={items} selected={selected}/>}
    });
    let retained = app.tree();
    let alpha = retained.query_all("button").unwrap()[0].clone();
    let beta = retained.query_all("button").unwrap()[1].clone();
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    let beta_id = id(&browser, "Beta");
    click(&mut browser, "Beta");
    assert_eq!(state.unwrap().1.get().unwrap().as_deref(), Some("b"));
    state
        .unwrap()
        .0
        .update(|items| {
            items.reverse();
            items[0].label = "Renamed".into();
        })
        .unwrap();
    frame(&mut browser);
    assert_eq!(
        retained.query_all("button").unwrap(),
        [beta.clone(), alpha.clone()]
    );
    assert_eq!(id(&browser, "Renamed"), beta_id);
    assert_eq!(browser.focus(), Some(beta_id.clone()));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Alpha")));
    assert!(browser.key("Enter", false));
    assert_eq!(state.unwrap().1.get().unwrap().as_deref(), Some("a"));
    state
        .unwrap()
        .0
        .update(|items| {
            items.remove(1);
            items.push(ListItem::new("c", "Gamma"));
        })
        .unwrap();
    frame(&mut browser);
    assert!(alpha.parent_node().is_none());
    assert_eq!(browser.focus(), None, "removed row clears focus");
    assert_eq!(retained.query_all("button").unwrap()[0], beta);
    browser.blur();
    assert!(browser.key("Tab", false));
    assert!(browser.key(" ", false));
    assert_eq!(state.unwrap().1.get().unwrap().as_deref(), Some("b"));
    assert_eq!(
        semantics(&browser)
            .iter()
            .filter(|n| n["role"] == "listitem")
            .count(),
        2
    );
}

#[test]
fn keyed_rows_construct_once_keep_local_state_and_dispose_removed_owners() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let saved = Rc::new(RefCell::new(Vec::new()));
    let mut order = None;
    let app = UiApp::new(|| {
        let keys = signal(vec!["a".to_owned(), "b".to_owned()]);
        order = Some(keys);
        View::keyed(move || keys.get().unwrap(), {
            let calls = calls.clone();
            let saved = saved.clone();
            move |key| {
                calls.borrow_mut().push(key.clone());
                let clicks = signal(0);
                saved.borrow_mut().push(clicks);
                view! {<button onClick={move |_| { clicks.update(|n| *n += 1).unwrap(); }}>"{key}: {clicks}"</button>}
            }
        })
    });
    let buttons = app.tree().query_all("button").unwrap();
    let first_id = app
        .semantics()
        .into_iter()
        .find(|n| n.name == "a: 0")
        .unwrap()
        .id;
    let first_token = app.tree().children[0].children[0].on_click.unwrap();
    assert!(app.dispatch(first_token));
    assert_eq!(saved.borrow()[0].get().unwrap(), 1);
    order.unwrap().set(vec!["b".into(), "a".into()]);
    assert_eq!(&*calls.borrow(), &["a", "b"]);
    assert_eq!(
        app.tree().query_all("button").unwrap(),
        [buttons[1].clone(), buttons[0].clone()]
    );
    order.unwrap().set(vec!["b".into()]);
    assert!(
        saved.borrow()[0].get().is_err(),
        "removed row disposes its signal"
    );
    assert!(
        !app.dispatch_to(&first_id, Event::Click),
        "removed handler is not routed to another row"
    );
    order.unwrap().set(vec!["b".into(), "a".into()]);
    assert_eq!(&*calls.borrow(), &["a", "b", "a"]);
    assert_ne!(app.tree().query_all("button").unwrap()[1], buttons[0]);
    assert_eq!(saved.borrow()[2].get().unwrap(), 0);
    drop(app);
    assert!(saved.borrow()[1].get().is_err());
    assert!(saved.borrow()[2].get().is_err());
}

#[test]
fn duplicate_key_edit_reports_error_and_preserves_mounted_rows() {
    let mut keys = None;
    let app = UiApp::new_with_error_sink(
        || {
            let order = signal(vec!["a".to_owned()]);
            keys = Some(order);
            View::keyed(move || order.get().unwrap(), |key| view! {<p>"{key}"</p>})
        },
        Some(Rc::new(|_| {})),
    );
    let before = app.tree().query("p").unwrap().unwrap();
    keys.unwrap().set(vec!["a".into(), "a".into()]);
    assert_eq!(app.take_errors(), ["duplicate list key"]);
    assert_eq!(app.tree().query_all("p").unwrap(), [before]);
    keys.unwrap().set(vec!["a".into(), "b".into()]);
    assert_eq!(app.tree().query_all("p").unwrap().len(), 2);
}

#[test]
fn tabs_pointer_roving_keyboard_wrap_disabled_skipping_panels_and_signals() {
    let mut selected = None;
    let app = UiApp::new(|| {
        let choice = signal("a".to_owned());
        selected = Some(choice);
        let mut disabled = TabItem::new("b", "Disabled", || View::text("Never"));
        disabled.disabled = true;
        let tabs = vec![
            TabItem::new("a", "Alpha", || View::text("Alpha panel")),
            disabled,
            TabItem::new("c", "Gamma", || View::text("Gamma panel")),
        ];
        view! {<view class="p-4 gap-3">
            <Tabs id="tabs" label="Workspace" items={tabs} selected={choice}/>
            <Input label="Next field" value={signal(String::new())}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    assert!(contains(&frame(&mut browser), "Alpha panel"));
    let alpha = id(&browser, "Alpha");
    // Tab/panel share their accessible names; pick by role.
    let gamma = semantics(&browser)
        .into_iter()
        .find(|n| n["name"] == "Gamma" && n["role"] == "tab")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(alpha.clone()));
    assert!(browser.key("ArrowRight", false));
    assert_eq!(selected.unwrap().get().unwrap(), "c");
    assert_eq!(browser.focus(), Some(gamma.clone()));
    let next = frame(&mut browser);
    assert!(contains(&next, "Gamma panel"));
    assert!(!contains(&next, "Alpha panel"));
    assert!(browser.key("ArrowRight", false));
    assert_eq!(browser.focus(), Some(alpha.clone()));
    assert!(browser.key("ArrowLeft", false));
    assert_eq!(browser.focus(), Some(gamma.clone()));
    assert!(browser.key("Home", false));
    assert_eq!(browser.focus(), Some(alpha.clone()));
    assert!(browser.key("End", false));
    assert_eq!(browser.focus(), Some(gamma.clone()));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
    assert!(browser.key("Tab", true));
    assert_eq!(browser.focus(), Some(gamma.clone()));
    click(&mut browser, "Alpha");
    assert_eq!(selected.unwrap().get().unwrap(), "a");
    assert_eq!(browser.focus(), Some(alpha));
    let nodes = semantics(&browser);
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n["role"] == "tab" && n["selected"] == true && n["tabIndex"] == 0)
            .count(),
        1
    );
    assert!(
        nodes
            .iter()
            .filter(|n| n["role"] == "tab")
            .all(|n| n["controls"].is_string())
    );
    selected.unwrap().set("c".into());
    assert!(contains(&frame(&mut browser), "Gamma panel"));
}

#[test]
fn live_theme_signal_changes_all_components_without_replacing_controls() {
    let mut theme = None;
    let app = UiApp::new(|| {
        let current = signal(Theme::Light);
        theme = Some(current);
        view! {<view>
            <Button label="Action" theme={current} on_press={||{}}/>
            <Input label="Name" theme={current} value={signal(String::new())}/>
            <List label="Projects" theme={current} selected={signal(None)} items={signal(vec![ListItem::new("a","Alpha")])}/>
            <Tabs id="tabs" label="Workspace" theme={current} selected={signal("a".into())} items={vec![TabItem::new("a","Overview",||View::text("Panel"))]}/>
            <Badge label={signal("Ready".into())} theme={current}/>
            <Toast message={signal("Saved".into())} open={signal(true)} theme={current}/>
            <Dialog id="dialog" label="Profile" open={signal(true)} theme={current} content={|| View::text("Content")}/>
            <Menu id="menu" label="Actions" items={vec![MenuAction::new("edit", "Edit", ||{})]} theme={current}/>
        </view>}
    });
    let buttons = app.tree().query_all("button").unwrap();
    let before = app.tree().snapshot();
    theme.unwrap().set(Theme::Dark);
    assert_ne!(app.tree().snapshot(), before);
    assert_eq!(app.tree().query_all("button").unwrap(), buttons);
    assert!(app.take_errors().is_empty());
}

/// The class of the element with this accessible label; `None` labels the
/// keyed list row, the only button without one in the fixture below.
fn class_of(app: &UiApp, label: Option<&str>) -> String {
    for selector in ["button", "input", "span", "div"] {
        for element in app.tree().query_all(selector).unwrap() {
            if element.get_attribute("aria-label").as_deref() == label
                && (label.is_some() || selector == "button")
            {
                return element.get_attribute("class").unwrap();
            }
        }
    }
    panic!("no element labelled {label:?}");
}
fn themed(class: &str) -> Theme {
    let dark = Theme::Dark.tokens();
    let light = Theme::Light.tokens();
    let has = |tokens: ThemeTokens| {
        class.contains(&format!("bg-[{}]", tokens.surface))
            || class.contains(&format!("bg-[{}]", tokens.accent))
    };
    match (has(light), has(dark)) {
        (true, false) => Theme::Light,
        (false, true) => Theme::Dark,
        _ => panic!("class is not themed by exactly one theme: {class}"),
    }
}

#[test]
fn provided_theme_reaches_nested_and_later_mounted_components_and_subtree_override_wins() {
    let mut state = None;
    let app = UiApp::new(|| {
        let root = signal(Theme::Light);
        let inner = signal(Theme::Dark);
        let late = signal(false);
        state = Some((root, inner, late));
        // No component below takes a theme prop.
        provide_context(root, || {
            view! {<view>
                <Button label="Root action" on_press={||{}}/>
                <Input label="Root input" value={signal(String::new())}/>
                <List label="Projects" selected={signal(None)} items={signal(vec![ListItem::new("a","Alpha")])}/>
                <Tabs id="tabs" label="Workspace" selected={signal("a".into())}
                    items={vec![TabItem::new("a", "Overview", || view! {<Button label="Panel action" on_press={||{}}/>})]}/>
                <Toast message={signal("Saved".into())} open={signal(true)}/>
                <Dialog id="dialog" label="Profile" open={signal(true)}
                    content={|| view! {<Input label="Dialog input" value={signal(String::new())}/>}}/>
                {move || late.get().unwrap().then(|| view! {<Badge label={signal("Late".into())}/>})}
                {View::keyed(|| vec!["row".into()], |_| view! {<Button label="Row action" on_press={||{}}/>})}
                {provide_context(inner, || view! {<view><Button label="Override action" on_press={||{}}/></view>})}
            </view>}
        })
    });
    let (root, inner, late) = state.unwrap();
    let followers = [
        Some("Root action"),
        Some("Root input"),
        None,
        Some("Overview"),
        Some("Panel action"),
        Some("Saved"),
        Some("Dismiss notification"),
        Some("Profile"),
        Some("Dialog input"),
        Some("Close dialog"),
        Some("Row action"),
    ];
    let all = |theme: Theme, labels: &[Option<&str>]| {
        for label in labels {
            assert_eq!(themed(&class_of(&app, *label)), theme, "{label:?}");
        }
    };
    all(Theme::Light, &followers);
    all(Theme::Dark, &[Some("Override action")]);
    // Mounted after construction, still inside the provided root theme.
    late.set(true);
    all(Theme::Light, &[Some("Late")]);

    let buttons = app.tree().query_all("button").unwrap();
    root.set(Theme::Dark);
    all(Theme::Dark, &followers);
    all(Theme::Dark, &[Some("Late"), Some("Override action")]);
    // The override follows its own signal, not the root's.
    inner.set(Theme::Light);
    all(Theme::Light, &[Some("Override action")]);
    root.set(Theme::Light);
    all(Theme::Light, &followers);
    all(Theme::Light, &[Some("Late")]);
    // Switching patched the mounted controls; nothing was rebuilt.
    assert_eq!(app.tree().query_all("button").unwrap(), buttons);
    assert!(app.take_errors().is_empty());
}

#[test]
fn enter_exit_and_repeat_press_present_motion_and_reduced_motion_snaps() {
    use deka_native_ui::animation::Animator;
    let mut visible = None;
    let app = UiApp::new(|| {
        let shown = signal(true);
        visible = Some(shown);
        view! {<view>
            <Button label="Press" on_press={||{}}/>
            {move || shown.get().unwrap().then(|| View::element("view").attr("class",format!("{} {}",MotionPreset::Enter.classes(),MotionPreset::Exit.classes())).child("Presence"))}
        </view>}
    });
    let mut normal = Animator::default();
    let mut reduced = Animator::default();
    let initial = app.tree().snapshot();
    let (enter, moving) = normal.sample(&initial, 0., false);
    assert!(moving);
    assert_eq!(enter.children[1].style.opacity, 0.);
    let (snap, moving) = reduced.sample(&initial, 0., true);
    assert!(!moving);
    assert_eq!(snap.children[1].style.opacity, 1.);
    assert!(
        normal.sample(&initial, 80., false).0.children[1]
            .style
            .opacity
            > 0.
    );
    assert!(!normal.sample(&initial, 200., false).1);
    let handler = initial.children[0].on_click.unwrap();
    assert!(app.dispatch(handler));
    let pressed = app.tree().snapshot();
    normal.sample(&pressed, 200., false);
    let (press, moving) = normal.sample(&pressed, 248., false);
    assert!(moving);
    assert!(press.children[0].style.scale < 1.);
    assert_eq!(
        reduced.sample(&pressed, 248., true).0.children[0]
            .style
            .scale,
        1.
    );
    assert!(app.dispatch(handler));
    let again = app.tree().snapshot();
    normal.sample(&again, 248., false);
    assert!(
        normal.sample(&again, 288., false).1,
        "second press restarts the timeline"
    );
    assert!(!normal.sample(&again, 400., false).1);
    visible.unwrap().set(false);
    let removed = app.tree().snapshot();
    let (exit, moving) = normal.sample(&removed, 400., false);
    assert!(moving);
    assert_eq!(exit.children.len(), 2, "exit keeps an inert visual ghost");
    assert!(exit.children[1].on_click.is_none());
    assert_eq!(normal.sample(&removed, 600., false).0.children.len(), 1);
    assert_eq!(reduced.sample(&removed, 400., true).0.children.len(), 1);
}

#[test]
fn badge_live_status_click_keyboard_signal_and_focus_skipping() {
    let mut state = None;
    let app = UiApp::new(|| {
        let status = signal("Ready".to_owned());
        state = Some(status);
        view! {<view class="p-4 gap-3">
            <Badge label={status}/>
            <Button label="Update status" on_press={move || status.set("Published".into())}/>
            <Input label="Next field" value={signal(String::new())}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    assert!(contains(&frame(&mut browser), "Ready"));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Update status")));
    assert!(browser.key("Enter", false));
    assert_eq!(state.unwrap().get().unwrap(), "Published");
    assert!(contains(&frame(&mut browser), "Published"));
    let status = semantics(&browser)
        .into_iter()
        .find(|n| n["role"] == "status")
        .unwrap();
    assert_eq!(status["name"], "Published");
    assert!(status["tabIndex"].is_null());
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
    state.unwrap().set("Ready".into());
    click(&mut browser, "Update status");
    assert_eq!(state.unwrap().get().unwrap(), "Published");
}

#[test]
fn toast_dismissal_pointer_keyboard_signal_focus_and_remount() {
    let mut state = None;
    let app = UiApp::new(|| {
        let open = signal(true);
        let message = signal("Saved".to_owned());
        state = Some((open, message));
        view! {<view class="p-4 gap-3">
            <Button label="Show notification" on_press={move || open.set(true)}/>
            <Toast message={message} open={open}/>
            <Input label="Next field" value={signal(String::new())}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    assert!(contains(&frame(&mut browser), "Saved"));
    state.unwrap().1.set("Published".into());
    assert!(contains(&frame(&mut browser), "Published"));
    assert!(browser.key("Tab", false));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Dismiss notification")));
    assert!(browser.key(" ", false));
    assert!(!state.unwrap().0.get().unwrap());
    assert!(!contains(&frame(&mut browser), "Published"));
    assert_eq!(browser.focus(), None);
    click(&mut browser, "Show notification");
    frame(&mut browser);
    click(&mut browser, "Dismiss notification");
    assert!(!state.unwrap().0.get().unwrap());
    frame(&mut browser);
    browser.blur();
    browser.key("Tab", false);
    browser.key("Tab", false);
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
}

fn dialog_fixture() -> (BrowserApp, Signal<bool>, Signal<String>, Signal<i32>) {
    let mut state = None;
    let app = UiApp::new(|| {
        let open = signal(false);
        let text = signal("Sami".to_owned());
        let outside = signal(0);
        state = Some((open, text, outside));
        view! {<view class="p-4 gap-3">
            <Button label="Open dialog" on_press={move || open.set(true)}/>
            <Input label="Outside field" value={signal(String::new())}/>
            <Button label="Outside action" on_press={move || {outside.update(|n| *n += 1).unwrap();}}/>
            <Dialog id="dialog" label="Edit profile" open={open} content={move || view! {<view>
                <Input label="Profile name" value={text}/>
                <Button label="Disabled action" disabled={signal(true)} on_press={||{}}/>
            </view>}}/>
        </view>}
    });
    let (open, text, outside) = state.unwrap();
    (BrowserApp::new(app), open, text, outside)
}

#[test]
fn dialog_modal_entry_tab_wrap_inert_background_escape_restore_and_signals() {
    let (mut browser, open, text, outside) = dialog_fixture();
    frame(&mut browser);
    let opener = id(&browser, "Open dialog");
    let outside_id = id(&browser, "Outside action");
    let outside_field = id(&browser, "Outside field");
    click(&mut browser, "Open dialog");
    assert!(open.get().unwrap());
    frame(&mut browser);
    let first = id(&browser, "Profile name");
    let close = id(&browser, "Close dialog");
    assert_eq!(
        browser.focus(),
        Some(first.clone()),
        "enter modal at first enabled control"
    );
    assert!(!browser.focus_node(&outside_field, true));
    assert!(!browser.input(&outside_field, "Blocked"));
    assert!(!browser.activate(&outside_id));
    assert_eq!(outside.get().unwrap(), 0);
    assert!(browser.key("Tab", true));
    assert_eq!(
        browser.focus(),
        Some(close.clone()),
        "Shift-Tab wraps to last modal control"
    );
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(first.clone()));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(close));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(first.clone()));
    assert!(browser.input(&first, "Ava"));
    assert_eq!(text.get().unwrap(), "Ava");
    assert!(browser.key("Escape", false));
    assert!(!open.get().unwrap());
    frame(&mut browser);
    assert_eq!(
        browser.focus(),
        Some(opener.clone()),
        "restore opener after Escape"
    );
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "dialog"));
    click(&mut browser, "Open dialog");
    frame(&mut browser);
    click(&mut browser, "Close dialog");
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(opener));
    assert_eq!(text.get().unwrap(), "Ava", "parent state survives remount");
}

#[test]
fn dialog_programmatic_open_close_fallback_and_removed_opener() {
    let (mut browser, open, _, _) = dialog_fixture();
    frame(&mut browser);
    open.set(true);
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(id(&browser, "Profile name")));
    open.set(false);
    frame(&mut browser);
    assert_eq!(
        browser.focus(),
        None,
        "no opener to restore on programmatic opening"
    );
    let mut state = None;
    let app = UiApp::new(|| {
        let open = signal(false);
        let show_opener = signal(true);
        state = Some((open, show_opener));
        view! {<view>
            {move || show_opener.get().unwrap().then(|| view! {<Button label="Open" on_press={move || open.set(true)}/>})}
            <Dialog id="empty" label="Empty dialog" open={open} content={|| View::text("Information")}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    click(&mut browser, "Open");
    frame(&mut browser);
    state.unwrap().1.set(false);
    frame(&mut browser);
    browser.key("Escape", false);
    frame(&mut browser);
    assert_eq!(
        browser.focus(),
        None,
        "removed opener must never receive focus"
    );
}

#[test]
fn menu_pointer_keyboard_roving_wrap_disabled_escape_restore_and_signal() {
    let mut choice = None;
    let app = UiApp::new(|| {
        let selected = signal("None".to_owned());
        choice = Some(selected);
        let mut disabled = MenuAction::new("disabled", "Unavailable", || panic!("disabled action"));
        disabled.disabled = true;
        let items = vec![
            MenuAction::new("edit", "Edit", move || selected.set("Edit".into())),
            disabled,
            MenuAction::new("duplicate", "Duplicate", move || {
                selected.set("Duplicate".into())
            }),
        ];
        view! {<view class="p-4 gap-3"><Menu id="actions" label="Actions" items={items}/><Input label="Next field" value={signal(String::new())}/></view>}
    });
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    let trigger = id(&browser, "Actions");
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(trigger.clone()));
    assert!(browser.key("ArrowUp", false));
    frame(&mut browser);
    let edit = id(&browser, "Edit");
    let duplicate = id(&browser, "Duplicate");
    assert_eq!(browser.focus(), Some(duplicate.clone()));
    assert!(browser.key("ArrowDown", false));
    assert_eq!(browser.focus(), Some(edit.clone()));
    assert!(browser.key("ArrowUp", false));
    assert_eq!(browser.focus(), Some(duplicate.clone()));
    assert!(browser.key("Home", false));
    assert_eq!(browser.focus(), Some(edit.clone()));
    assert!(browser.key("End", false));
    assert_eq!(browser.focus(), Some(duplicate));
    assert!(browser.key("Enter", false));
    assert_eq!(choice.unwrap().get().unwrap(), "Duplicate");
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(trigger.clone()));
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "menuitem"));
    click(&mut browser, "Actions");
    frame(&mut browser);
    click(&mut browser, "Edit");
    assert_eq!(choice.unwrap().get().unwrap(), "Edit");
    frame(&mut browser);
    click(&mut browser, "Actions");
    frame(&mut browser);
    assert!(browser.key("Escape", false));
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(trigger));
    assert_eq!(
        choice.unwrap().get().unwrap(),
        "Edit",
        "Escape never selects"
    );
    browser.key(" ", false);
    frame(&mut browser);
    browser.key("Tab", false);
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
}

#[test]
fn nested_dialog_close_restores_parent_then_original_opener() {
    let mut state = None;
    let app = UiApp::new(|| {
        let parent = signal(false);
        let child = signal(false);
        state = Some((parent, child));
        view! {<view class="p-4 gap-3">
            <Button label="Open parent" on_press={move || parent.set(true)}/>
            <Dialog id="parent" label="Parent" open={parent} content={move || view! {<view>
                <Button label="Open child" on_press={move || child.set(true)}/>
                <Dialog id="child" label="Child" open={child} content={|| view! {<Input label="Child input" value={signal(String::new())}/>}}/>
            </view>}}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    let original = id(&browser, "Open parent");
    click(&mut browser, "Open parent");
    frame(&mut browser);
    let parent_opener = id(&browser, "Open child");
    assert_eq!(browser.focus(), Some(parent_opener.clone()));
    click(&mut browser, "Open child");
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(id(&browser, "Child input")));
    browser.key("Tab", true);
    browser.key("Tab", false);
    assert_eq!(browser.focus(), Some(id(&browser, "Child input")));
    browser.key("Escape", false);
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(parent_opener));
    assert!(state.unwrap().0.get().unwrap());
    assert!(!state.unwrap().1.get().unwrap());
    browser.key("Escape", false);
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(original));
    assert!(!state.unwrap().0.get().unwrap());
}

#[test]
fn empty_or_disabled_menu_escape_dismisses_without_selecting() {
    for disabled_only in [false, true] {
        let app = UiApp::new(|| {
            let mut item = MenuAction::new("disabled", "Unavailable", || panic!("disabled action"));
            item.disabled = true;
            view! {<Menu id="empty-menu" label="Actions" items={if disabled_only {vec![item]} else {vec![]}}/>}
        });
        let mut browser = BrowserApp::new(app);
        frame(&mut browser);
        click(&mut browser, "Actions");
        frame(&mut browser);
        assert!(semantics(&browser).iter().any(|n| n["role"] == "menu"));
        assert!(browser.key("Escape", false));
        frame(&mut browser);
        assert!(!semantics(&browser).iter().any(|n| n["role"] == "menu"));
        assert_eq!(browser.focus(), Some(id(&browser, "Actions")));
    }
}

#[test]
fn modal_ignores_explicit_background_focus_request_and_enters_content() {
    let mut state = None;
    let outside = node_ref();
    let app = UiApp::new(|| {
        let open = signal(false);
        state = Some(open);
        view! {<view>
            <input aria-label="Outside" node_ref={outside.clone()}/>
            <button onClick={move |_| { outside.focus().unwrap(); open.set(true); }}>"Open"</button>
            <Dialog id="modal" label="Profile" open={open} content={|| view! {<Input label="Inside" value={signal(String::new())}/>}}/>
        </view>}
    });
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    click(&mut browser, "Open");
    frame(&mut browser);
    assert!(state.unwrap().get().unwrap());
    assert_eq!(browser.focus(), Some(id(&browser, "Inside")));
}

fn node(app: &BrowserApp, name: &str) -> Value {
    semantics(app)
        .into_iter()
        .find(|n| n["name"] == name)
        .unwrap_or_else(|| panic!("no semantic node named {name}"))
}
fn rect(app: &mut BrowserApp, name: &str) -> Value {
    let target = id(app, name);
    frame(app)["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == target)
        .unwrap()["rect"]
        .clone()
}

/// The shared Checkbox/Switch contract: pointer and Space toggle the signal,
/// Enter does not, the role and checked state are in the accessibility tree,
/// the label names the control, the provided theme reaches it, and disabled
/// controls neither toggle nor take focus.
fn toggle_contract(role: &str, label: &str, control: fn(Signal<bool>, Signal<bool>) -> View) {
    let mut state = None;
    let app = UiApp::new(|| {
        let checked = signal(false);
        let disabled = signal(false);
        state = Some((checked, disabled));
        provide_context(signal(Theme::Dark), || {
            view! {<view class="p-4 gap-3">
                {control(checked, disabled)}
                <Input label="Next field" value={signal(String::new())}/>
            </view>}
        })
    });
    let (checked, disabled) = state.unwrap();
    assert_eq!(themed(&class_of(&app, Some(label))), Theme::Dark);
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    let target = id(&browser, label);
    assert_eq!(node(&browser, label)["role"], role);
    assert_eq!(node(&browser, label)["checked"], false);
    // The label text names the control; it is not a separate text node.
    assert!(
        !semantics(&browser)
            .iter()
            .any(|n| n["role"] == "text" && n["name"] == label)
    );
    click(&mut browser, label);
    assert!(checked.get().unwrap());
    assert_eq!(node(&browser, label)["checked"], true);
    assert_eq!(browser.focus(), Some(target.clone()));
    assert!(browser.key(" ", false));
    assert!(!checked.get().unwrap(), "Space toggles");
    assert_eq!(node(&browser, label)["checked"], false);
    browser.key("Enter", false);
    assert!(!checked.get().unwrap(), "Enter does not toggle");
    checked.set(true);
    assert_eq!(node(&browser, label)["checked"], true);
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
    disabled.set(true);
    assert_eq!(node(&browser, label)["disabled"], true);
    assert!(!browser.activate(&target));
    browser.key_to(&target, " ");
    assert!(checked.get().unwrap(), "disabled controls do not toggle");
    browser.blur();
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
}

#[test]
fn checkbox_pointer_space_toggle_checked_state_mark_and_disabled() {
    toggle_contract("checkbox", "Send usage data", |checked, disabled| {
        view! {<Checkbox label="Send usage data" checked={checked} disabled={disabled}/>}
    });
    // The check mark is visible only while checked.
    let mut state = None;
    let app = UiApp::new(|| {
        let checked = signal(false);
        state = Some(checked);
        view! {<view><Checkbox label="Remember me" checked={checked}/></view>}
    });
    // view > checkbox > box > inner > mark
    let mark =
        |app: &UiApp| app.tree().snapshot().children[0].children[0].children[0].children[0].clone();
    assert_eq!(mark(&app).style.opacity, 0.);
    state.unwrap().set(true);
    assert_eq!(mark(&app).style.opacity, 1.);
}

#[test]
fn switch_pointer_space_toggle_role_and_thumb_motion_respects_reduced_motion() {
    use deka_native_ui::animation::Animator;
    toggle_contract("switch", "Email updates", |checked, disabled| {
        view! {<Switch label="Email updates" checked={checked} disabled={disabled}/>}
    });
    let mut state = None;
    let app = UiApp::new(|| {
        let checked = signal(false);
        state = Some(checked);
        view! {<view><Switch label="Email updates" checked={checked}/></view>}
    });
    // view > switch > [label, track > thumb]
    let thumb = |root: &deka_native_ui::Node| root.children[0].children[1].children[0].clone();
    let track = |root: &deka_native_ui::Node| root.children[0].children[1].clone();
    let off = app.tree().snapshot();
    let mut normal = Animator::default();
    let mut reduced = Animator::default();
    assert_eq!(
        thumb(&normal.sample(&off, 0., false).0).style.translate_x,
        0.
    );
    reduced.sample(&off, 0., true);
    state.unwrap().set(true);
    let on = app.tree().snapshot();
    let travel = thumb(&on).style.translate_x;
    assert_eq!(travel, 20.);
    assert_ne!(track(&on).style.background, track(&off).style.background);
    normal.sample(&on, 100., false);
    let (mid, moving) = normal.sample(&on, 180., false);
    assert!(moving, "the thumb slides");
    let x = thumb(&mid).style.translate_x;
    assert!(x > 0. && x < travel, "mid-slide position {x}");
    assert_ne!(track(&mid).style.background, track(&on).style.background);
    let (snap, moving) = reduced.sample(&on, 100., true);
    assert!(!moving, "reduced motion snaps");
    assert_eq!(thumb(&snap).style.translate_x, travel);
    let (done, moving) = normal.sample(&on, 400., false);
    assert!(!moving);
    assert_eq!(thumb(&done).style.translate_x, travel);
}

#[test]
fn textarea_multiline_two_way_signal_rows_semantics_and_focus_order() {
    use deka_native_ui::Application;
    let mut state = None;
    let app = UiApp::new(|| {
        let text = signal("Line one".to_owned());
        let disabled = signal(false);
        state = Some((text, disabled));
        view! {<view class="p-4 gap-3">
            <Textarea id="bio" label="Bio" rows={3} placeholder="About you" value={text} disabled={disabled}/>
            <Button label="Clear" on_press={move || text.set(String::new())}/>
            <p>"Bio: {text}"</p>
        </view>}
    });
    let (text, disabled) = state.unwrap();
    let controls = app.text_controls();
    assert_eq!(controls.len(), 1);
    assert!(controls[0].multiline, "the host editor runs multiline");
    assert_eq!(controls[0].value, "Line one");
    assert_eq!(controls[0].placeholder, "About you");
    // The editor text inset is the field's padding, the same as Select's trigger.
    assert_eq!(controls[0].inset, (12., 10.));
    let mut browser = BrowserApp::new(app);
    let editor = id(&browser, "Bio");
    assert_eq!(node(&browser, "Bio")["role"], "textarea");
    // Three 24px rows plus the 10px top and bottom insets.
    assert_eq!(rect(&mut browser, "Bio")["height"], 92.);
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(editor.clone()));
    assert!(browser.input(&editor, "Line one\nLine two"));
    assert_eq!(text.get().unwrap(), "Line one\nLine two");
    assert_eq!(node(&browser, "Bio")["value"], "Line one\nLine two");
    assert!(contains(&frame(&mut browser), "Bio: Line one\nLine two"));
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Clear")));
    assert!(browser.key("Enter", false));
    assert_eq!(text.get().unwrap(), "");
    assert_eq!(node(&browser, "Bio")["value"], "");
    disabled.set(true);
    assert_eq!(node(&browser, "Bio")["disabled"], true);
    browser.blur();
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Clear")));
}

#[test]
fn select_popup_keyboard_typeahead_escape_pointer_focus_return_and_semantics() {
    let mut state = None;
    let app = UiApp::new(|| {
        let language = signal(Some("en".to_owned()));
        state = Some(language);
        let mut german = ListItem::new("de", "German");
        german.disabled = true;
        let options = vec![
            ListItem::new("en", "English"),
            ListItem::new("fr", "French"),
            german,
            ListItem::new("fi", "Finnish"),
            ListItem::new("ja", "Japanese"),
        ];
        view! {<view class="p-4 gap-3">
            <Select id="language" label="Language" options={options} selected={language}/>
            <Input label="Next field" value={signal(String::new())}/>
        </view>}
    });
    let language = state.unwrap();
    let mut browser = BrowserApp::new(app);
    frame(&mut browser);
    let trigger = id(&browser, "Language");
    let combobox = node(&browser, "Language");
    assert_eq!(combobox["role"], "combobox");
    assert_eq!(combobox["value"], "English");
    assert_eq!(combobox["expanded"], false);
    assert_eq!(combobox["hasPopup"], "listbox");
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "listbox"));

    // Pointer opens on the chosen option.
    click(&mut browser, "Language");
    frame(&mut browser);
    assert_eq!(node(&browser, "Language")["expanded"], true);
    let listbox = semantics(&browser)
        .into_iter()
        .find(|n| n["role"] == "listbox")
        .unwrap();
    assert_eq!(listbox["name"], "Language");
    let options: Vec<_> = semantics(&browser)
        .into_iter()
        .filter(|n| n["role"] == "option")
        .collect();
    assert_eq!(options.len(), 5);
    assert!(options.iter().all(|n| n["parent"] == listbox["id"]));
    assert_eq!(node(&browser, "English")["selected"], true);
    assert_eq!(node(&browser, "French")["selected"], false);
    assert_eq!(node(&browser, "German")["disabled"], true);
    assert_eq!(browser.focus(), Some(id(&browser, "English")));
    // Arrows wrap and skip the disabled option; Home/End jump.
    for (key, expected) in [
        ("ArrowDown", "French"),
        ("ArrowDown", "Finnish"),
        ("ArrowUp", "French"),
        ("End", "Japanese"),
        ("ArrowDown", "English"),
        ("ArrowUp", "Japanese"),
        ("Home", "English"),
        // Type-ahead: the next option starting with the typed character.
        ("f", "French"),
        ("F", "Finnish"),
        ("f", "French"),
        ("j", "Japanese"),
        ("g", "Japanese"),
    ] {
        assert!(browser.key(key, false));
        frame(&mut browser);
        assert_eq!(browser.focus(), Some(id(&browser, expected)), "{key}");
    }
    assert_eq!(
        language.get().unwrap().as_deref(),
        Some("en"),
        "moving never selects"
    );
    assert!(browser.key("Enter", false));
    frame(&mut browser);
    assert_eq!(language.get().unwrap().as_deref(), Some("ja"));
    assert_eq!(
        browser.focus(),
        Some(trigger.clone()),
        "focus returns to the trigger"
    );
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "option"));
    assert_eq!(node(&browser, "Language")["value"], "Japanese");
    assert_eq!(node(&browser, "Language")["expanded"], false);

    // Keyboard open on the chosen option, Escape closes without choosing.
    assert!(browser.key("ArrowDown", false));
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(id(&browser, "Japanese")));
    assert_eq!(node(&browser, "Japanese")["selected"], true);
    assert!(browser.key("ArrowUp", false));
    assert!(browser.key("Escape", false));
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(trigger.clone()));
    assert_eq!(
        language.get().unwrap().as_deref(),
        Some("ja"),
        "Escape never selects"
    );
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "listbox"));

    // Type-ahead on the closed trigger opens on the match; Space chooses.
    assert!(browser.key("e", false));
    frame(&mut browser);
    assert_eq!(browser.focus(), Some(id(&browser, "English")));
    assert!(browser.key(" ", false));
    frame(&mut browser);
    assert_eq!(language.get().unwrap().as_deref(), Some("en"));
    assert_eq!(browser.focus(), Some(trigger.clone()));

    // Pointer choice; a disabled option is inert.
    click(&mut browser, "Language");
    frame(&mut browser);
    assert!(!browser.activate(&id(&browser, "German")));
    click(&mut browser, "Finnish");
    frame(&mut browser);
    assert_eq!(language.get().unwrap().as_deref(), Some("fi"));
    assert_eq!(browser.focus(), Some(trigger.clone()));
    assert!(!semantics(&browser).iter().any(|n| n["role"] == "option"));

    // Programmatic selection updates the trigger; no selection shows the placeholder.
    language.set(Some("fr".into()));
    assert_eq!(node(&browser, "Language")["value"], "French");
    language.set(None);
    assert_eq!(node(&browser, "Language")["value"], "Choose…");
    assert!(browser.key("Tab", false));
    assert_eq!(browser.focus(), Some(id(&browser, "Next field")));
}
