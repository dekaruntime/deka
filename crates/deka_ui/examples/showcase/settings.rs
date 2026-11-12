use deka_ui::{
    components::{
        Button, ButtonVariant, Checkbox, Input, ListItem, Select, Switch, TabItem, Tabs, Textarea,
        Theme,
    },
    prelude::*,
};

/// Everything the page edits. Save keeps a copy; Cancel restores it.
#[derive(Clone, PartialEq)]
struct Settings {
    name: String,
    bio: String,
    email: bool,
    push: bool,
    digest: bool,
    usage: bool,
    theme: Option<String>,
    language: Option<String>,
}

#[component]
pub fn App(#[prop(default = signal(Theme::Light))] theme: Signal<Theme>) -> View {
    let initial = Settings {
        name: "Sami".into(),
        bio: "Building native apps in Rust.".into(),
        email: true,
        push: false,
        digest: true,
        usage: false,
        theme: Some(
            match theme.get().unwrap_or_default() {
                Theme::Light => "light",
                Theme::Dark => "dark",
            }
            .into(),
        ),
        language: Some("en".into()),
    };
    let saved = signal(initial.clone());
    let name = signal(initial.name);
    let bio = signal(initial.bio);
    let email = signal(initial.email);
    let push = signal(initial.push);
    let digest = signal(initial.digest);
    let usage = signal(initial.usage);
    let theme_choice = signal(initial.theme);
    let language = signal(initial.language);
    let status = signal(String::new());
    let current = move || Settings {
        name: name.get().unwrap_or_default(),
        bio: bio.get().unwrap_or_default(),
        email: email.get().unwrap_or_default(),
        push: push.get().unwrap_or_default(),
        digest: digest.get().unwrap_or_default(),
        usage: usage.get().unwrap_or_default(),
        theme: theme_choice.get().unwrap_or_default(),
        language: language.get().unwrap_or_default(),
    };
    let save = move || {
        let settings = current();
        // The theme choice applies on save, to the whole page.
        theme.set(match settings.theme.as_deref() {
            Some("dark") => Theme::Dark,
            _ => Theme::Light,
        });
        saved.set(settings);
        status.set("Saved".into());
    };
    let cancel = move || {
        let settings = saved.get().unwrap_or_else(|_| current());
        name.set(settings.name);
        bio.set(settings.bio);
        email.set(settings.email);
        push.set(settings.push);
        digest.set(settings.digest);
        usage.set(settings.usage);
        theme_choice.set(settings.theme);
        language.set(settings.language);
        status.set("Changes discarded".into());
    };
    let section = signal("account".to_owned());
    let tabs = vec![
        TabItem::new("account", "Account", move || {
            view! {<div class="gap-2">
                <p>"Name"</p>
                <Input id="name" label="Name" placeholder="Your name" value={name}/>
                <p>"Bio"</p>
                <Textarea id="bio" label="Bio" placeholder="A line about you" rows={3} value={bio}/>
            </div>}
        }),
        TabItem::new("notifications", "Notifications", move || {
            view! {<div class="gap-1">
                <Switch label="Email updates" checked={email}/>
                <Switch label="Push notifications" checked={push}/>
                <Switch label="Weekly digest" checked={digest}/>
            </div>}
        }),
        TabItem::new("preferences", "Preferences", move || {
            view! {<div class="gap-3">
                <div class="flex-row gap-3 items-start">
                    <div class="w-1/2 gap-2">
                        <p>"Theme"</p>
                        <Select id="theme" label="Theme" selected={theme_choice}
                            options={vec![ListItem::new("light", "Light"), ListItem::new("dark", "Dark")]}/>
                    </div>
                    <div class="w-1/2 gap-2">
                        <p>"Language"</p>
                        <Select id="language" label="Language" selected={language}
                            options={vec![
                                ListItem::new("en", "English"),
                                ListItem::new("fr", "Français"),
                                ListItem::new("de", "Deutsch"),
                                ListItem::new("ja", "日本語"),
                            ]}/>
                    </div>
                </div>
                <Checkbox label="Send usage data" checked={usage}/>
            </div>}
        }),
    ];
    // Provided once: every component below follows this theme.
    provide_context(theme, || {
        view! {<view class={move || format!("w-full h-full p-6 gap-3 {}", theme.get().unwrap_or_default().page_class())}>
            <div class="flex-row items-center justify-between gap-3">
                <p class="text-2xl">"Settings"</p>
                <div class="flex-row items-center gap-3">
                    <p>"{status}"</p>
                    <Button label="Cancel" variant={ButtonVariant::Secondary} on_press={cancel}/>
                    <Button label="Save" on_press={save}/>
                </div>
            </div>
            <Tabs id="settings" label="Settings sections" items={tabs} selected={section}/>
        </view>}
    })
}
#[cfg(all(not(test), feature = "desktop", not(target_arch = "wasm32")))]
#[allow(dead_code)] // The tour also imports this source as a module.
fn main() {
    deka_ui::launch(App);
}
