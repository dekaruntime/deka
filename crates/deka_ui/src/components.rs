//! The first Rust component set, sharing the retained tree and native renderer.
use crate::{Event, EventKind, NodeRef, Signal, View, component, derived, node_ref, signal};
use std::rc::Rc;

/// The theme a component uses when it is given no `theme` prop: the nearest
/// `provide_context(theme, || ..)` around where it is written, else Light.
/// Providing a `Signal<Theme>` once themes a whole subtree; setting that
/// signal patches every mounted control without re-running constructors.
pub fn current_theme() -> Signal<Theme> {
    crate::use_context::<Signal<Theme>>().unwrap_or_else(|| signal(Theme::Light))
}

/// Explicit theme selection. A shared signal switches already mounted controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}
/// Semantic colours from zega.dev's light/dark palette.
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub background: &'static str,
    pub surface: &'static str,
    pub foreground: &'static str,
    pub muted: &'static str,
    /// Hairline for field outlines: between surface and muted.
    pub border: &'static str,
    pub accent: &'static str,
    pub accent_foreground: &'static str,
}
impl Theme {
    pub const fn tokens(self) -> ThemeTokens {
        match self {
            Self::Light => ThemeTokens {
                background: "#f3efe3",
                surface: "#fbf8f0",
                foreground: "#1a1611",
                muted: "#6a5b4c",
                border: "#d6cbb8",
                accent: "#0c8b43",
                accent_foreground: "#ffffff",
            },
            Self::Dark => ThemeTokens {
                background: "#1e1610",
                surface: "#2a2018",
                foreground: "#f5efe2",
                muted: "#a8937c",
                border: "#4d3e30",
                accent: "#3ccb77",
                accent_foreground: "#1a1611",
            },
        }
    }
    pub fn surface_class(self) -> String {
        let t = self.tokens();
        format!("bg-[{}] text-[{}]", t.surface, t.foreground)
    }
    pub fn page_class(self) -> String {
        let t = self.tokens();
        format!("bg-[{}] text-[{}]", t.background, t.foreground)
    }
    fn action_class(self, selected: bool) -> String {
        let t = self.tokens();
        if selected {
            format!("bg-[{}] text-[{}]", t.accent, t.accent_foreground)
        } else {
            self.surface_class()
        }
    }
}
/// Renderer-owned motion. Hosts supply their reduced-motion preference to frames.
#[derive(Clone, Copy, Debug)]
pub enum MotionPreset {
    Enter,
    Exit,
    Press,
}
impl MotionPreset {
    pub const fn classes(self) -> &'static str {
        match self {
            Self::Enter => "enter-fade duration-160 ease-out",
            Self::Exit => "exit-fade duration-160 ease-out",
            Self::Press => "frames-scale-[0:1,40:0.96,100:1] repeat-1 duration-120",
        }
    }
    fn activation(sequence: u64) -> &'static str {
        match sequence {
            0 => "",
            n if n % 2 == 1 => Self::Press.classes(),
            // Alternate the timeline to restart an already mounted animation
            // on every activation, including clicks during the previous press.
            _ => "frames-scale-[0:1,45:0.96,100:1] repeat-1 duration-120",
        }
    }
}
fn identified(view: View, id: String) -> View {
    if id.is_empty() {
        view
    } else {
        view.attr("id", id)
    }
}

/// A button's emphasis. Primary (the default) fills with the accent;
/// Secondary uses the surface and foreground, like an inactive tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
}

/// A labelled action, activated by pointer, Enter/Space, or accessibility.
#[component]
pub fn Button(
    label: String,
    on_press: Rc<dyn Fn()>,
    #[prop(default)] id: String,
    #[prop(default)] variant: ButtonVariant,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    let presses = signal(0u64);
    let view = View::element("button")
        .attr("aria-label", label.clone())
        .attr("disabled", move || disabled.get().unwrap_or(true))
        .attr("class", move || {
            format!(
                "px-4 py-2 rounded-lg {} {} {}",
                theme
                    .get()
                    .unwrap_or_default()
                    .action_class(variant == ButtonVariant::Primary),
                if disabled.get().unwrap_or(true) {
                    "opacity-50"
                } else {
                    "opacity-100"
                },
                MotionPreset::activation(presses.get().unwrap_or_default())
            )
        })
        .on_click(move |_| {
            if !disabled.get().unwrap_or(true) {
                presses.set(presses.get().unwrap_or_default().wrapping_add(1).max(1));
                on_press();
            }
        })
        .child(label);
    identified(view, id)
}

/// A controlled single-line native editor. The host owns selection, IME,
/// clipboard and focus; edits publish through the supplied string signal.
#[component]
pub fn Input(
    label: String,
    value: Signal<String>,
    #[prop(default)] id: String,
    #[prop(default)] placeholder: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    text_field(
        TextField {
            tag: "input",
            height: 10,
            label,
            placeholder,
            id,
        },
        value,
        theme,
        disabled,
    )
}

/// A controlled multiline native editor: `Input`'s host editor (selection,
/// IME, undo/redo, clipboard) with line breaks. `rows` sets the visible height.
#[component]
pub fn Textarea(
    label: String,
    value: Signal<String>,
    #[prop(default)] id: String,
    #[prop(default)] placeholder: String,
    #[prop(default = 4)] rows: usize,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    text_field(
        TextField {
            tag: "textarea",
            // One 24px line per row, plus the 10px top and bottom insets.
            height: rows.clamp(1, 40) * 6 + 5,
            label,
            placeholder,
            id,
        },
        value,
        theme,
        disabled,
    )
}

struct TextField {
    tag: &'static str,
    /// Height in spacing units (4px).
    height: usize,
    label: String,
    placeholder: String,
    id: String,
}
/// The host-edited text control shared by `Input` and `Textarea`.
fn text_field(
    field: TextField,
    value: Signal<String>,
    theme: Signal<Theme>,
    disabled: Signal<bool>,
) -> View {
    let height = field.height;
    outlined(
        identified(
            View::element(field.tag)
                .attr("aria-label", field.label)
                .attr("placeholder", field.placeholder)
                .attr("disabled", move || disabled.get().unwrap_or(true))
                .attr("class", move || {
                    format!(
                        // The same inner padding as Select's trigger, so
                        // field text lines up; the host editor insets by it.
                        "w-full h-{height} px-3 py-2.5 rounded-lg {} {}",
                        theme.get().unwrap_or_default().surface_class(),
                        dimmed(disabled)
                    )
                })
                .value(value),
            field.id,
        ),
        theme,
        String::new(),
    )
}
/// A 1px hairline in the `border` token around a field, so it reads on a
/// surface as well as on the page (the renderer has no borders).
fn outlined(field: View, theme: Signal<Theme>, extra: String) -> View {
    View::element("div")
        .attr("class", move || {
            format!(
                "w-full p-0.25 rounded-lg bg-[{}] {extra}",
                theme.get().unwrap_or_default().tokens().border
            )
        })
        .child(field)
}
fn dimmed(disabled: Signal<bool>) -> &'static str {
    if disabled.get().unwrap_or(true) {
        "opacity-50"
    } else {
        "opacity-100"
    }
}

/// Shared by `Checkbox` and `Switch`: pointer and Space toggle `checked`;
/// Enter does not (ARIA checkbox/switch). Disabled controls ignore both.
fn toggle(
    role: &'static str,
    label: String,
    checked: Signal<bool>,
    disabled: Signal<bool>,
) -> View {
    let flip = move || {
        if !disabled.get().unwrap_or(true) {
            checked.set(!checked.get().unwrap_or(false));
        }
    };
    View::element("button")
        .attr("role", role)
        .attr("aria-label", label)
        .attr("aria-checked", move || checked.get().unwrap_or(false))
        .attr("disabled", move || disabled.get().unwrap_or(true))
        .on_click(move |_| flip())
        .on(EventKind::KeyDown, move |event| {
            if matches!(event, Event::KeyDown(key) if key == " ") {
                flip();
            }
        })
}

/// A labelled two-state checkbox bound to `checked`.
#[component]
pub fn Checkbox(
    label: String,
    checked: Signal<bool>,
    #[prop(default)] id: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    let on = move || checked.get().unwrap_or(false);
    let tokens = move || theme.get().unwrap_or_default().tokens();
    // A 2px ring of the outer colour around the inner square stands in for a border.
    let mark = View::element("div")
        .attr("class", move || {
            let t = tokens();
            format!(
                "w-5 h-5 p-0.5 rounded shrink-0 bg-[{}] transition-colors duration-120 ease-out",
                if on() { t.accent } else { t.muted }
            )
        })
        .child(
            View::element("div")
                .attr("class", move || {
                    let t = tokens();
                    format!(
                        "w-full h-full rounded items-center justify-center bg-[{}] transition-colors duration-120 ease-out",
                        if on() { t.accent } else { t.surface },
                    )
                })
                // The checked mark is a filled square; it fades in and out
                // (no font dependency: not every face has a check glyph).
                .child(View::element("div").attr("class", move || {
                    format!(
                        "w-2 h-2 rounded bg-[{}] {} transition-opacity duration-120 ease-out",
                        tokens().accent_foreground,
                        if on() { "opacity-100" } else { "opacity-0" }
                    )
                })),
        );
    identified(
        toggle("checkbox", label.clone(), checked, disabled)
            .attr("class", move || {
                format!(
                    "px-2 py-2 gap-3 items-center rounded-lg {} {}",
                    theme.get().unwrap_or_default().surface_class(),
                    dimmed(disabled)
                )
            })
            .child(mark)
            .child(label),
        id,
    )
}

/// An on/off switch bound to `checked`. The thumb slides and the track
/// recolours through the renderer's animator; reduced motion snaps.
#[component]
pub fn Switch(
    label: String,
    checked: Signal<bool>,
    #[prop(default)] id: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    let on = move || checked.get().unwrap_or(false);
    let tokens = move || theme.get().unwrap_or_default().tokens();
    let track = View::element("div")
        .attr("class", move || {
            let t = tokens();
            format!(
                "w-11 h-6 p-0.5 rounded-lg shrink-0 flex-row bg-[{}] transition-colors duration-160 ease-out",
                if on() { t.accent } else { t.muted }
            )
        })
        .child(View::element("div").attr("class", move || {
            let t = tokens();
            format!(
                "w-5 h-5 rounded-lg bg-[{}] {} transition-transform duration-160 ease-out",
                if on() {
                    t.accent_foreground
                } else {
                    t.surface
                },
                if on() {
                    "translate-x-5"
                } else {
                    "translate-x-0"
                }
            )
        }));
    identified(
        toggle("switch", label.clone(), checked, disabled)
            .attr("class", move || {
                format!(
                    "w-full px-2 py-2 gap-3 items-center justify-between rounded-lg {} {}",
                    theme.get().unwrap_or_default().surface_class(),
                    dimmed(disabled)
                )
            })
            .child(label)
            .child(track),
        id,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub key: String,
    pub label: String,
    pub disabled: bool,
}
impl ListItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
        }
    }
}
/// Keyed selectable rows. Unique keys preserve nodes/handlers through reorder;
/// labels and disabled state remain signal bindings. Duplicate keys fail closed.
#[component]
pub fn List(
    label: String,
    items: Signal<Vec<ListItem>>,
    selected: Signal<Option<String>>,
    #[prop(default)] id: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    // Reorders don't change this shared lookup. Row bindings clone one Rc,
    // rather than cloning and scanning the full collection for every field.
    let indexed = derived(move || {
        Rc::new(
            items
                .get()
                .unwrap_or_default()
                .into_iter()
                .map(|item| (item.key.clone(), item))
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
    });
    let rows = View::keyed(
        move || {
            items
                .get()
                .unwrap_or_default()
                .into_iter()
                .map(|item| item.key)
                .collect()
        },
        move |key| {
            let text_key = key.clone();
            let disabled_key = key.clone();
            let style_key = key.clone();
            View::element("div").attr("role", "listitem").child(
                View::element("button")
                    .attr("class", move || {
                        format!(
                            "w-full px-4 py-2 rounded-lg {}",
                            theme.get().unwrap_or_default().action_class(
                                selected.get().unwrap_or_default().as_ref() == Some(&style_key)
                            )
                        )
                    })
                    .attr("disabled", move || {
                        indexed
                            .get()
                            .unwrap_or_default()
                            .get(&disabled_key)
                            .is_none_or(|item| item.disabled)
                    })
                    .on_click(move |_| {
                        selected.set(Some(key.clone()));
                    })
                    .child(View::live_text(move || {
                        indexed
                            .get()
                            .unwrap_or_default()
                            .get(&text_key)
                            .map(|item| item.label.clone())
                            .unwrap_or_default()
                    })),
            )
        },
    );
    identified(
        rows.attr("role", "list")
            .attr("aria-label", label)
            .attr("class", "gap-2"),
        id,
    )
}

/// One tab and its panel factory. Only the active panel is mounted; switching
/// disposes panel-local state. Keep persistent state in the parent signals.
#[derive(Clone)]
pub struct TabItem {
    pub key: String,
    pub label: String,
    pub disabled: bool,
    pub panel: Rc<dyn Fn() -> View>,
}
impl TabItem {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        panel: impl Fn() -> View + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
            panel: Rc::new(panel),
        }
    }
}

/// Horizontal tabs with automatic activation, roving focus, wraparound arrows,
/// Home/End, disabled skipping and labelled panels. IDs must be unique per app.
#[component]
pub fn Tabs(
    id: String,
    label: String,
    items: Vec<TabItem>,
    selected: Signal<String>,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    let mut unique = std::collections::BTreeSet::new();
    if id.is_empty()
        || items
            .iter()
            .any(|item| item.key.is_empty() || !unique.insert(item.key.clone()))
    {
        // Use the app's ordinary mount-error path, including its configured sink.
        return View::error("Tabs require a nonempty id and unique nonempty keys");
    }
    let items = Rc::new(items);
    let active_items = items.clone();
    let active = derived(move || {
        let key = selected.get().unwrap_or_default();
        active_items
            .iter()
            .find(|item| !item.disabled && item.key == key)
            .or_else(|| active_items.iter().find(|item| !item.disabled))
            .map(|item| item.key.clone())
            .unwrap_or_default()
    });
    let references = Rc::new(items.iter().map(|_| node_ref()).collect::<Vec<_>>());
    let tabs = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let key = item.key.clone();
            let active_key = key.clone();
            let style_key = key.clone();
            let tab_key = key.clone();
            let key_items = items.clone();
            let key_refs = references.clone();
            View::element("button")
                .attr("id", format!("{id}-tab-{index}"))
                .attr("role", "tab")
                .attr("aria-label", &item.label)
                .attr("aria-controls", format!("{id}-panel-{index}"))
                .attr("aria-selected", move || {
                    active.get().unwrap_or_default() == active_key
                })
                .attr("tabIndex", move || {
                    if active.get().unwrap_or_default() == tab_key {
                        0
                    } else {
                        -1
                    }
                })
                .attr("disabled", item.disabled)
                .attr("class", move || {
                    format!(
                        "px-4 py-2 rounded-lg {}",
                        theme
                            .get()
                            .unwrap_or_default()
                            .action_class(active.get().unwrap_or_default() == style_key)
                    )
                })
                .node_ref(references[index].clone())
                .on_click(move |_| selected.set(key.clone()))
                .on(EventKind::KeyDown, move |event| {
                    let Event::KeyDown(key) = event else { return };
                    let enabled: Vec<_> = key_items
                        .iter()
                        .enumerate()
                        .filter(|(_, item)| !item.disabled)
                        .map(|(i, _)| i)
                        .collect();
                    let next = if matches!(key.as_str(), "Enter" | " ") {
                        enabled.contains(&index).then_some(index)
                    } else {
                        roving(&enabled, index, &key, "ArrowLeft", "ArrowRight")
                    };
                    let Some(next) = next else { return };
                    selected.set(key_items[next].key.clone());
                    if let Some(node) = key_refs[next].get().and_then(|node| node.as_element()) {
                        // Attached refs are same-session handles. Host validates
                        // effective availability before applying the request.
                        if let Err(error) = node.focus() {
                            eprintln!("deka tabs focus: {error}");
                        }
                    }
                })
                .child(item.label.clone())
        })
        .collect::<Vec<_>>();
    let panels = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let key = item.key.clone();
            let hidden_key = key.clone();
            let style_key = key.clone();
            let panel = item.panel.clone();
            View::element("div")
                .attr("id", format!("{id}-panel-{index}"))
                .attr("role", "tabpanel")
                .attr("aria-label", &item.label)
                .attr("aria-hidden", move || {
                    active.get().unwrap_or_default() != hidden_key
                })
                .attr("class", move || {
                    if active.get().unwrap_or_default() == style_key {
                        format!(
                            "p-4 gap-3 rounded-lg {}",
                            theme.get().unwrap_or_default().surface_class()
                        )
                    } else {
                        "h-0 p-0 overflow-hidden shrink-0".into()
                    }
                })
                .child(View::dynamic(move || {
                    // Panel content follows this control's theme, prop or provided.
                    (active.get().unwrap_or_default() == key)
                        .then(|| crate::provide_context(theme, || panel()))
                }))
        })
        .collect::<Vec<_>>();
    View::element("div")
        .attr("id", id)
        .attr("class", "gap-3")
        .child(
            View::element("div")
                .attr("role", "tablist")
                .attr("aria-label", label)
                .attr("class", "flex-row gap-2")
                .child(tabs),
        )
        // Hidden zero-height panels must not add inter-panel layout gaps.
        .child(View::element("div").child(panels))
}

/// A passive, live status label. It never adds a stop to keyboard focus order.
#[component]
pub fn Badge(
    label: Signal<String>,
    #[prop(default)] id: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    identified(
        View::element("span")
            .attr("role", "status")
            .attr("aria-label", move || label.get().unwrap_or_default())
            .attr("class", move || {
                format!(
                    "self-start px-3 py-1 rounded-lg {}",
                    theme.get().unwrap_or_default().action_class(true)
                )
            })
            .child(View::live_text(move || label.get().unwrap_or_default())),
        id,
    )
}

/// A controlled notification. Dismissal is immediate; the renderer owns exit
/// motion. Applications own notification lifetime and scheduling explicitly.
#[component]
pub fn Toast(
    message: Signal<String>,
    open: Signal<bool>,
    #[prop(default)] id: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    // What the toast constructs, its own button included, follows its theme.
    View::dynamic(move || {
        crate::provide_context(theme, || {
            open.get().unwrap_or(false).then(|| {
        identified(View::element("div")
            .attr("role", "status")
            .attr("aria-label", move || message.get().unwrap_or_default())
            .attr("class", move || format!("p-4 gap-3 rounded-lg {} {} {}", theme.get().unwrap_or_default().surface_class(), MotionPreset::Enter.classes(), MotionPreset::Exit.classes()))
            .child(View::live_text(move || message.get().unwrap_or_default()))
            .child(crate::view! {<Button label="Dismiss notification" on_press={move || open.set(false)}/>}), id.clone())
    })
        })
    })
}

/// A controlled modal. The host enters, traps and restores focus; Escape closes
/// from any descendant. Content is mounted once per opening and disposed on
/// close. Keep persistent content state in parent signals.
#[component]
pub fn Dialog(
    id: String,
    label: String,
    open: Signal<bool>,
    content: Rc<dyn Fn() -> View>,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    if id.is_empty() || label.is_empty() {
        return View::error("Dialog requires a nonempty id and label");
    }
    // Content and the close button follow the dialog's theme, prop or provided.
    View::dynamic(move || {
        crate::provide_context(theme, || {
            open.get().unwrap_or(false).then(|| {
        View::element("div")
            .attr("id", id.clone())
            .attr("role", "dialog")
            .attr("aria-modal", "true")
            .attr("aria-label", label.clone())
            .attr("tabIndex", -1)
            .attr("class", move || format!("p-6 gap-4 rounded-lg {} {} {}", theme.get().unwrap_or_default().surface_class(), MotionPreset::Enter.classes(), MotionPreset::Exit.classes()))
            .on(EventKind::KeyDown, move |event| {
                if matches!(event, Event::KeyDown(key) if key == "Escape") {
                    open.set(false);
                }
            })
            .child(View::element("p").attr("class", "text-xl").child(label.clone()))
            .child(content())
            .child(crate::view! {<Button label="Close dialog" on_press={move || open.set(false)}/>})
    })
        })
    })
}

/// One fixed action in a menu. Keys must be unique and nonempty.
#[derive(Clone)]
pub struct MenuAction {
    pub key: String,
    pub label: String,
    pub disabled: bool,
    pub on_select: Rc<dyn Fn()>,
}
impl MenuAction {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        on_select: impl Fn() + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            disabled: false,
            on_select: Rc::new(on_select),
        }
    }
}
/// A menu button with roving item focus, Up/Down wrap, Home/End, disabled
/// skipping, Enter/Space selection and Escape dismissal. Tab leaves the menu.
#[component]
pub fn Menu(
    id: String,
    label: String,
    items: Vec<MenuAction>,
    #[prop(default = current_theme())] theme: Signal<Theme>,
) -> View {
    let mut unique = std::collections::BTreeSet::new();
    if id.is_empty()
        || items
            .iter()
            .any(|item| item.key.is_empty() || !unique.insert(item.key.clone()))
    {
        return View::error("Menu requires a nonempty id and unique nonempty keys");
    }
    let open = signal(false);
    let active = signal(0usize);
    let trigger = node_ref();
    let menu_id = format!("{id}-items");
    let refs = Rc::new(items.iter().map(|_| node_ref()).collect::<Vec<_>>());
    let items = Rc::new(items);
    let enabled = Rc::new(
        items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| (!item.disabled).then_some(i))
            .collect::<Vec<_>>(),
    );
    let focus_item: Rc<dyn Fn(usize)> = {
        let refs = refs.clone();
        Rc::new(move |index| {
            active.set(index);
            request_focus(&refs[index], "menu");
        })
    };
    let focus_trigger: Rc<dyn Fn()> = {
        let trigger = trigger.clone();
        Rc::new(move || {
            open.set(false);
            if let Some(node) = trigger.get().and_then(|n| n.as_element())
                && let Err(error) = node.focus()
            {
                eprintln!("deka menu focus: {error}");
            }
        })
    };
    let menu_label = label.clone();
    let menu = View::dynamic({
        let menu_id = menu_id.clone();
        let enabled = enabled.clone();
        let focus_item = focus_item.clone();
        let focus_trigger = focus_trigger.clone();
        move || {
            open.get().unwrap_or(false).then(|| {
                let rows = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let action = item.on_select.clone();
                        let key_action = action.clone();
                        let key_close = focus_trigger.clone();
                        let close = focus_trigger.clone();
                        let focus = focus_item.clone();
                        let dismiss = focus_trigger.clone();
                        let enabled = enabled.clone();
                        View::element("button")
                            .attr("role", "menuitem")
                            .attr("aria-label", item.label.clone())
                            .attr("disabled", item.disabled)
                            .attr("tabIndex", move || {
                                if active.get().unwrap_or_default() == index {
                                    0
                                } else {
                                    -1
                                }
                            })
                            .attr("class", move || {
                                format!(
                                    "px-4 py-2 rounded-lg {}",
                                    theme
                                        .get()
                                        .unwrap_or_default()
                                        .action_class(active.get().unwrap_or_default() == index)
                                )
                            })
                            .node_ref(refs[index].clone())
                            .on_click(move |_| {
                                action();
                                close();
                            })
                            .on(EventKind::KeyDown, move |event| {
                                let Event::KeyDown(key) = event else { return };
                                if key == "Escape" {
                                    dismiss();
                                    return;
                                }
                                if matches!(key.as_str(), "Enter" | " ") {
                                    if enabled.contains(&index) {
                                        key_action();
                                        key_close();
                                    }
                                    return;
                                }
                                let Some(next) =
                                    roving(&enabled, index, &key, "ArrowUp", "ArrowDown")
                                else {
                                    return;
                                };
                                focus(next);
                            })
                            .child(item.label.clone())
                    })
                    .collect::<Vec<_>>();
                View::element("div")
                    .attr("id", menu_id.clone())
                    .attr("role", "menu")
                    .attr("aria-label", menu_label.clone())
                    .attr("class", move || {
                        format!(
                            "p-2 gap-2 rounded-lg {} {} {}",
                            theme.get().unwrap_or_default().surface_class(),
                            MotionPreset::Enter.classes(),
                            MotionPreset::Exit.classes()
                        )
                    })
                    .child(rows)
            })
        }
    });
    // Ref bindings become available synchronously when open mounts the items.
    let show: Rc<dyn Fn(bool)> = {
        let enabled = enabled.clone();
        let focus_item = focus_item.clone();
        Rc::new(move |last| {
            open.set(true);
            if let Some(index) = if last {
                enabled.last()
            } else {
                enabled.first()
            } {
                focus_item(*index);
            }
        })
    };
    let click_show = show.clone();
    let key_show = show;
    let close = focus_trigger;
    let key_close = close.clone();
    View::element("div")
        .attr("id", id)
        .attr("class", "gap-2")
        .child(
            View::element("button")
                .attr("aria-label", label.clone())
                .attr("aria-haspopup", "menu")
                .attr("aria-controls", menu_id)
                .attr("aria-expanded", move || open.get().unwrap_or(false))
                .attr("class", move || {
                    format!(
                        "px-4 py-2 rounded-lg {}",
                        theme.get().unwrap_or_default().action_class(true)
                    )
                })
                .node_ref(trigger)
                .on_click(move |_| {
                    if open.get().unwrap_or(false) {
                        close();
                    } else {
                        click_show(false);
                    }
                })
                .on(EventKind::KeyDown, move |event| {
                    if let Event::KeyDown(key) = event {
                        match key.as_str() {
                            "ArrowDown" | "Enter" | " " => key_show(false),
                            "ArrowUp" => key_show(true),
                            "Escape" => key_close(),
                            _ => {}
                        }
                    }
                })
                .child(label),
        )
        .child(menu)
}

/// The enabled index a roving-focus key moves to from `index`: `back` and
/// `forward` wrap, Home/End jump. Shared by Tabs, Menu and Select.
fn roving(enabled: &[usize], index: usize, key: &str, back: &str, forward: &str) -> Option<usize> {
    let position = enabled.iter().position(|i| *i == index)?;
    Some(match key {
        _ if key == forward => enabled[(position + 1) % enabled.len()],
        _ if key == back => enabled[(position + enabled.len() - 1) % enabled.len()],
        "Home" => enabled[0],
        "End" => *enabled.last()?,
        _ => return None,
    })
}
/// Request host focus for a ref, after the current event's tree edits mount.
fn request_focus(reference: &NodeRef, control: &str) {
    if let Err(error) = reference.focus() {
        eprintln!("deka {control} focus: {error}");
    }
}
/// Where a key pressed on an open Select's option moves focus: Up/Down/Home/End,
/// else type-ahead.
fn option_target(
    options: &[ListItem],
    enabled: &[usize],
    index: usize,
    key: &str,
) -> Option<usize> {
    roving(enabled, index, key, "ArrowUp", "ArrowDown")
        .or_else(|| type_ahead(options, enabled, Some(index), key))
}
/// Type-ahead: the next enabled option after `from` whose label starts with
/// the typed character, wrapping. `None` for keys that are not one character.
fn type_ahead(
    options: &[ListItem],
    enabled: &[usize],
    from: Option<usize>,
    key: &str,
) -> Option<usize> {
    let mut chars = key.chars();
    let typed = chars.next().filter(|c| !c.is_whitespace())?;
    if chars.next().is_some() {
        return None;
    }
    let start = from
        .and_then(|from| enabled.iter().position(|i| *i == from))
        .map_or(0, |position| position + 1);
    (0..enabled.len())
        .map(|offset| enabled[(start + offset) % enabled.len()])
        .find(|index| {
            options[*index]
                .label
                .chars()
                .next()
                .is_some_and(|first| first.to_lowercase().eq(typed.to_lowercase()))
        })
}

/// A single choice from `options`. The trigger (`combobox`) opens a popup
/// `listbox` of `option`s: Up/Down wrap, Home/End, Enter/Space choose, Escape
/// closes, a typed character jumps to the next matching option. Choosing or
/// closing returns focus to the trigger. Keys must be unique and nonempty.
#[component]
pub fn Select(
    id: String,
    label: String,
    options: Vec<ListItem>,
    selected: Signal<Option<String>>,
    #[prop(default = String::from("Choose…"))] placeholder: String,
    #[prop(default = current_theme())] theme: Signal<Theme>,
    #[prop(default = signal(false))] disabled: Signal<bool>,
) -> View {
    let mut unique = std::collections::BTreeSet::new();
    if id.is_empty()
        || options
            .iter()
            .any(|item| item.key.is_empty() || !unique.insert(item.key.clone()))
    {
        return View::error("Select requires a nonempty id and unique nonempty keys");
    }
    let open = signal(false);
    let active = signal(0usize);
    let trigger = node_ref();
    let list_id = format!("{id}-options");
    let refs = Rc::new(options.iter().map(|_| node_ref()).collect::<Vec<_>>());
    let options = Rc::new(options);
    let enabled = Rc::new(
        options
            .iter()
            .enumerate()
            .filter_map(|(i, item)| (!item.disabled).then_some(i))
            .collect::<Vec<_>>(),
    );
    let chosen = {
        let options = options.clone();
        move || {
            let key = selected.get().unwrap_or_default()?;
            options.iter().position(|item| item.key == key)
        }
    };
    let focus_option: Rc<dyn Fn(usize)> = {
        let refs = refs.clone();
        Rc::new(move |index| {
            active.set(index);
            request_focus(&refs[index], "select");
        })
    };
    let close: Rc<dyn Fn()> = {
        let trigger = trigger.clone();
        Rc::new(move || {
            open.set(false);
            request_focus(&trigger, "select");
        })
    };
    let choose: Rc<dyn Fn(usize)> = {
        let options = options.clone();
        let close = close.clone();
        Rc::new(move |index| {
            selected.set(Some(options[index].key.clone()));
            close();
        })
    };
    // Opens on `target`, else the chosen option, else the first enabled one.
    let show: Rc<dyn Fn(Option<usize>)> = {
        let enabled = enabled.clone();
        let focus_option = focus_option.clone();
        let chosen = chosen.clone();
        Rc::new(move |target| {
            let start = target
                .or_else(|| chosen().filter(|index| enabled.contains(index)))
                .or_else(|| enabled.first().copied());
            open.set(true);
            if let Some(index) = start {
                focus_option(index);
            }
        })
    };
    let popup = View::dynamic({
        let options = options.clone();
        let enabled = enabled.clone();
        let list_id = list_id.clone();
        let label = label.clone();
        let close = close.clone();
        move || {
            open.get().unwrap_or(false).then(|| {
                let rows = options
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let key = item.key.clone();
                        let marked = key.clone();
                        let click = choose.clone();
                        let pick = choose.clone();
                        let dismiss = close.clone();
                        let move_to = focus_option.clone();
                        let enabled = enabled.clone();
                        let options = options.clone();
                        View::element("button")
                            .attr("role", "option")
                            .attr("aria-label", item.label.clone())
                            .attr("aria-selected", move || {
                                selected.get().unwrap_or_default().as_deref() == Some(&key)
                            })
                            .attr("disabled", item.disabled)
                            .attr("tabIndex", move || {
                                if active.get().unwrap_or_default() == index {
                                    0
                                } else {
                                    -1
                                }
                            })
                            // One treatment per state: the host's focus
                            // ring marks the active option, the dot the
                            // chosen one. No accent fill on top of the ring.
                            .attr("class", move || {
                                format!(
                                    "w-full px-3 py-2 gap-2 items-center rounded-lg {}",
                                    theme.get().unwrap_or_default().surface_class()
                                )
                            })
                            .node_ref(refs[index].clone())
                            .on_click(move |_| click(index))
                            .on(EventKind::KeyDown, move |event| {
                                let Event::KeyDown(key) = event else { return };
                                match key.as_str() {
                                    "Escape" => dismiss(),
                                    "Enter" | " " => {
                                        if enabled.contains(&index) {
                                            pick(index);
                                        }
                                    }
                                    _ => {
                                        if let Some(next) =
                                            option_target(&options, &enabled, index, &key)
                                        {
                                            move_to(next);
                                        }
                                    }
                                }
                            })
                            // An accent dot marks the chosen option.
                            .child(View::element("div").attr("class", move || {
                                let t = theme.get().unwrap_or_default().tokens();
                                let chosen =
                                    selected.get().unwrap_or_default().as_deref() == Some(&marked);
                                format!(
                                    "w-2 h-2 rounded shrink-0 bg-[{}]",
                                    if chosen { t.accent } else { t.surface }
                                )
                            }))
                            .child(item.label.clone())
                    })
                    .collect::<Vec<_>>();
                outlined(
                    View::element("div")
                        .attr("id", list_id.clone())
                        .attr("role", "listbox")
                        .attr("aria-label", label.clone())
                        .attr("class", move || {
                            format!(
                                "p-1 gap-1 rounded-lg {}",
                                theme.get().unwrap_or_default().surface_class(),
                            )
                        })
                        .child(rows),
                    theme,
                    // The renderer's presence motion for the whole popup.
                    [MotionPreset::Enter.classes(), MotionPreset::Exit.classes()].join(" "),
                )
            })
        }
    });
    let shown = {
        let options = options.clone();
        let chosen = chosen.clone();
        move || chosen().map_or_else(|| placeholder.clone(), |index| options[index].label.clone())
    };
    let value = shown.clone();
    let click_show = show.clone();
    let click_close = close.clone();
    let key_close = close;
    View::element("div")
        .attr("id", id)
        .attr("class", "gap-2")
        .child(outlined(
            View::element("button")
                .attr("role", "combobox")
                .attr("aria-label", label)
                .attr("aria-haspopup", "listbox")
                .attr("aria-controls", list_id)
                .attr("aria-expanded", move || open.get().unwrap_or(false))
                .attr("value", value)
                .attr("disabled", move || disabled.get().unwrap_or(true))
                .attr("class", move || {
                    format!(
                        "w-full h-10 px-3 items-center justify-between rounded-lg {} {}",
                        theme.get().unwrap_or_default().surface_class(),
                        dimmed(disabled)
                    )
                })
                .node_ref(trigger)
                .on_click(move |_| {
                    if open.get().unwrap_or(false) {
                        click_close();
                    } else {
                        click_show(None);
                    }
                })
                .on(EventKind::KeyDown, move |event| {
                    let Event::KeyDown(key) = event else { return };
                    match key.as_str() {
                        "ArrowDown" | "Enter" | " " => show(None),
                        "ArrowUp" => show(chosen().or_else(|| enabled.last().copied())),
                        "Escape" => key_close(),
                        _ => {
                            if let Some(index) = type_ahead(&options, &enabled, chosen(), &key) {
                                show(Some(index));
                            }
                        }
                    }
                })
                .child(View::element("span").child(View::live_text(shown)))
                .child(
                    View::element("span")
                        .attr("class", move || {
                            format!(
                                "text-sm text-[{}]",
                                theme.get().unwrap_or_default().tokens().muted
                            )
                        })
                        .child("▼"),
                ),
            theme,
            String::new(),
        ))
        .child(popup)
}
