#![forbid(unsafe_code)]

use client_core::{
    Appearance, CloudState, ConnectionState, Intent, Model, Page, SettingsTab, SizeClass,
    ZOOM_LEVELS,
};
use rune::{El, Pixels, ScrollSpec, TextEdit, col, row};
use ui::{
    Action, ButtonKind, DialogSpec, Draft, Host, NavRow, Theme, Tone, body, button, error_line,
    filled_field, form_button, glyph, group, icon_button, icon_text_button, icons, label, nav_row,
    scroll_area, segmented, setting_row, space, title, user_avatar,
};

const APPEARANCE: &[(Appearance, &str)] = &[
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
    (Appearance::System, "System"),
];

const TABS: &[(SettingsTab, &str)] = &[
    (SettingsTab::General, "General"),
    (SettingsTab::Profile, "Profile"),
    (SettingsTab::Assistant, "Assistant"),
    (SettingsTab::Cloud, "Cloud"),
];

const FREE_MODELS: &[(&str, &str)] = &[
    ("meta/muse-ember-1.1", "Muse Ember 1.1"),
    ("z-ai/glm-5.3:free", "GLM 5.3 (Free)"),
    (
        "nvidia/nemotron-3-ultra-550b-a55b:free",
        "Nemotron 3 Ultra (Free)",
    ),
    ("google/gemma-4-31b-it:free", "Gemma 4 31B (Free)"),
    ("openrouter/free", "Auto Free Router"),
    (
        "gemini-3.5-flash-lite",
        "Gemini 3.5 Flash-Lite (Google, free)",
    ),
    (
        "gemini-3.1-flash-lite",
        "Gemini 3.1 Flash-Lite (Google, free)",
    ),
];

/// One setting. Wide: name on the left, control on the right. Compact: name above, control below.
fn setting(t: &Theme, size: SizeClass, name: &str, detail: &str, control: El) -> El {
    if size != SizeClass::Compact {
        return setting_row(t, name, detail, control);
    }
    col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, name, Tone::Strong))
                .child(body(t, detail, Tone::Faint)),
        )
        .child(control)
}

/// A group of rows under its small section name.
fn titled(t: &Theme, name: &str, rows: El) -> El {
    col()
        .w_full()
        .gap(space::SM)
        .child(label(t, name, Tone::Faint))
        .child(rows)
}

fn ai_section<H: Host>(
    t: &Theme,
    model: &Model,
    _size: SizeClass,
    api_key: &TextEdit,
    ai_model: &TextEdit,
) -> El {
    let online = model.connection == ConnectionState::Online;
    let configured = model
        .ai_settings
        .as_ref()
        .is_some_and(|s| s.api_key_configured);
    let current_model = model.ai_settings.as_ref().map_or("", |s| s.model.as_str());
    // Gemini's key lives on the server, so there is nothing to disconnect here.
    let gemini = model
        .ai_settings
        .as_ref()
        .is_some_and(|s| s.provider == "google");
    let key_detail = match &model.ai_settings {
        Some(s) if gemini && s.api_key_configured => "Connected to Google".to_owned(),
        Some(_) if gemini => "Google isn't set up yet".to_owned(),
        Some(s) if s.api_key_configured && s.api_key_preview.is_empty() => {
            "Connected through Atelier".to_owned()
        }
        Some(s) if s.api_key_configured => {
            format!("Connected to OpenRouter (key ending {})", s.api_key_preview)
        }
        _ => "Not connected yet".to_owned(),
    };

    let provider = |icon: &'static rune::Icon, name: &str, current: bool| {
        let detail = if current { key_detail.as_str() } else { "" };
        ui::choice_tile(t, icon, name, detail, current)
    };
    let providers = titled(
        t,
        "Choose a brain",
        group(
            t,
            vec![
                row()
                    .gap(space::SM)
                    .child(provider(&icons::CLOUD, "OpenRouter", !gemini))
                    .child(provider(&icons::SPARKLES, "Google", gemini)),
            ],
        ),
    );

    let can_pick = online && !model.ai_settings_saving;
    let mut presets = col().w_full().gap(2.0);
    for (index, (id, display)) in FREE_MODELS.iter().enumerate() {
        let selected = current_model == *id;
        let action = if can_pick {
            Action::Dispatch(Intent::SelectAiModel((*id).to_owned()))
        } else {
            // nav_row has no disabled state; re-selecting this tab does nothing.
            Action::Dispatch(Intent::SetSettingsTab(SettingsTab::Assistant))
        };
        presets = presets.child(nav_row::<H>(
            t,
            NavRow {
                key: format!("ai-model-preset-{index}"),
                icon: None,
                name: display,
                selected,
                compact: false,
                trailing: Some(ui::radio(t, selected)),
                action,
            },
        ));
    }
    let custom = col()
        .w_full()
        .gap(space::SM)
        .child(filled_field::<H>(
            t,
            "ai-model-custom",
            "Custom model",
            ai_model,
            "Custom option: type any name from openrouter.ai/models, then Save",
            Draft::AiModel,
            Action::AiSettings,
            false,
        ))
        // Always one line, so a notice never grows the group.
        .child(error_line(
            t,
            model
                .ai_settings_notice
                .clone()
                .unwrap_or_else(|| " ".to_owned()),
        ));
    let models = titled(t, "Model", group(t, vec![presets, custom]));

    let can_save =
        can_pick && (!api_key.text.trim().is_empty() || !ai_model.text.trim().is_empty());
    let mut key_actions = row().gap(space::SM).center_y().child(
        button::<H>(
            t,
            "ai-settings-save",
            if model.ai_settings_saving {
                "Saving…"
            } else {
                "Save"
            },
            ButtonKind::Primary,
            can_save,
            Action::AiSettings,
        )
        // Wide enough for "Saving…" so Remove stays put.
        .min_w(96.0),
    );
    if model
        .ai_settings
        .as_ref()
        .is_some_and(|s| !s.api_key_preview.is_empty())
    {
        key_actions = key_actions.child(icon_text_button::<H>(
            t,
            "ai-key-clear",
            &icons::TRASH,
            "Remove my key",
            ButtonKind::Quiet,
            can_pick,
            Action::Dispatch(Intent::ClearAiApiKey),
        ));
    }
    let key_row = col()
        .w_full()
        .gap(space::SM)
        .child(body(
            t,
            "Create a key at openrouter.ai under Keys, then paste it here. Atelier encrypts your saved key.",
            Tone::Faint,
        ))
        .child(filled_field::<H>(
            t,
            "ai-api-key",
            "Access key",
            api_key,
            if configured {
                "Paste a new key to replace the saved one"
            } else {
                "sk-or-v1-…"
            },
            Draft::AiApiKey,
            Action::AiSettings,
            false,
        ))
        .child(key_actions);

    col()
        .w_full()
        .gap(space::XL)
        .child(providers)
        .child(models)
        .child(titled(t, "Access key", group(t, vec![key_row])))
}

fn general_section<H: Host>(t: &Theme, model: &Model, size: SizeClass) -> El {
    let appearance = setting(
        t,
        size,
        "Theme",
        "Light, dark, or match this computer",
        segmented::<H, Appearance>(
            t,
            "appearance",
            APPEARANCE,
            model.appearance,
            Intent::SetAppearance,
        ),
    );
    let minus = icon_button::<H>(
        t,
        "zoom-out",
        &icons::MINUS,
        "Smaller",
        model.zoom > ZOOM_LEVELS[0],
        Action::Dispatch(Intent::Zoom(-1)),
    );
    let level = row().key("zoom-level").w(48.0).center().child(label(
        t,
        format!("{:.0}%", model.zoom * 100.0),
        Tone::Strong,
    ));
    let plus = icon_button::<H>(
        t,
        "zoom-in",
        &icons::PLUS,
        "Larger",
        model.zoom < ZOOM_LEVELS[ZOOM_LEVELS.len() - 1],
        Action::Dispatch(Intent::Zoom(1)),
    );
    let zoom = ui::stepper(t, minus, level, plus);
    // The stepper is narrow enough to sit beside its name on phones.
    let zoom_row = setting_row(
        t,
        "Text size",
        if size == SizeClass::Compact {
            "Make words and buttons bigger or smaller"
        } else {
            "Ctrl + and Ctrl − also work"
        },
        zoom,
    );
    titled(t, "Appearance", group(t, vec![appearance, zoom_row]))
}

fn profile_section<H: Host>(
    t: &Theme,
    model: &Model,
    profile_name: &TextEdit,
    profile_avatar: &TextEdit,
    avatar: Option<&Pixels>,
) -> El {
    let preview_name = if profile_name.text.trim().is_empty() {
        model.display_name()
    } else {
        profile_name.text.trim()
    };
    let signed_in = matches!(model.cloud, CloudState::SignedIn { .. });
    let note = if signed_in {
        "Paste a link or file path to a photo, or leave blank to use your initial."
    } else {
        "Sign in to save your profile."
    };
    let preview = row()
        .w_full()
        .min_h(56.0)
        .center_y()
        .gap(space::LG)
        .child(user_avatar(t, preview_name, avatar, 56.0))
        .child(
            col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .gap(space::XS)
                .child(title(t, preview_name))
                .child(body(t, note, Tone::Faint)),
        );
    let field = |name: &str, input: El| {
        col()
            .w_full()
            .gap(6.0)
            .child(label(t, name, Tone::Faint))
            .child(input)
    };
    let name_field = field(
        "Your name",
        filled_field::<H>(
            t,
            "profile-name",
            "Your name",
            profile_name,
            "Your name",
            Draft::ProfileName,
            Action::Profile,
            false,
        ),
    );
    let avatar_field = field(
        "Profile picture",
        filled_field::<H>(
            t,
            "profile-avatar",
            "Profile picture",
            profile_avatar,
            "Link or file path",
            Draft::ProfileAvatar,
            Action::Profile,
            false,
        ),
    );
    let mut actions = row().w_full().gap(space::SM).justify_end().center_y();
    if matches!(model.cloud, CloudState::SignedOut) {
        actions = actions.child(button::<H>(
            t,
            "profile-sign-in",
            "Sign in to Atelier Cloud",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::OpenAccount),
        ));
    }
    actions = actions.child(form_button::<H>(
        t,
        "profile-save",
        "Save profile",
        signed_in,
        false,
        Action::Profile,
    ));

    col()
        .w_full()
        .gap(space::LG)
        .child(group(t, vec![preview]))
        .child(name_field)
        .child(avatar_field)
        .child(actions)
}

fn cloud_section<H: Host>(t: &Theme, model: &Model) -> El {
    // One frame for every state: same name, one-line detail, one button. Only text and button change.
    let (detail, label, kind, enabled) = match &model.cloud {
        CloudState::Unavailable => (
            "Not set up on this computer",
            "Sign in",
            ButtonKind::Primary,
            false,
        ),
        CloudState::SignedIn { email } => {
            (email.as_str(), "Manage account", ButtonKind::Quiet, true)
        }
        CloudState::Error(_) => (
            "Couldn't reach Atelier Cloud",
            "Try again",
            ButtonKind::Quiet,
            true,
        ),
        _ => (
            "Sync your profile across devices",
            "Sign in",
            ButtonKind::Primary,
            true,
        ),
    };
    let open = Action::Dispatch(Intent::OpenAccount);
    let control = if kind == ButtonKind::Primary {
        form_button::<H>(t, "cloud-open", label, enabled, false, open)
    } else {
        button::<H>(t, "cloud-open", label, kind, enabled, open)
    };
    let row_el = row()
        .w_full()
        .gap(space::SM)
        .center_y()
        .child(glyph(t, &icons::CLOUD, 18.0, Tone::Faint))
        .child(
            setting_row(t, "Atelier Cloud", detail, control)
                .min_w(0.0)
                .shrink(),
        );
    let mut page = col().w_full().gap(space::MD).child(group(t, vec![row_el]));
    if matches!(model.cloud, CloudState::SignedIn { .. }) {
        let sign_out = row().w_full().child(ui::icon_text_button::<H>(
            t,
            "cloud-sign-out",
            &icons::LOG_OUT,
            "Sign out",
            ButtonKind::Danger,
            true,
            Action::Dispatch(Intent::SignOut),
        ));
        page = page.child(group(t, vec![sign_out]));
    }
    page
}

pub struct SettingsDrafts<'a> {
    pub api_key: &'a TextEdit,
    pub ai_model: &'a TextEdit,
    pub profile_name: &'a TextEdit,
    pub profile_avatar: &'a TextEdit,
    pub user_avatar: Option<&'a Pixels>,
}

/// Mounts Settings as a modal dialog box (bottom sheet on phones) over the active workspace.
/// Wide: a navigation sidebar beside the active page. Compact: tabs above the page.
pub fn mount<H: Host>(
    t: &Theme,
    model: &Model,
    size: SizeClass,
    drafts: SettingsDrafts<'_>,
    layer: &mut Vec<El>,
) {
    let tab = model.settings_tab;
    let page = match tab {
        SettingsTab::General => general_section::<H>(t, model, size),
        SettingsTab::Profile => profile_section::<H>(
            t,
            model,
            drafts.profile_name,
            drafts.profile_avatar,
            drafts.user_avatar,
        ),
        SettingsTab::Assistant => ai_section::<H>(t, model, size, drafts.api_key, drafts.ai_model),
        SettingsTab::Cloud => cloud_section::<H>(t, model),
    };
    let scroller = col()
        .key("settings-scroll")
        .w_full()
        .scroll(ScrollSpec::default())
        .child(col().w_full().pb(space::SM).child(page));
    let pane = scroll_area(t, "settings-area", "settings-scroll", scroller);

    let spec = DialogSpec {
        key: "settings-dialog",
        title: "Settings",
        description: "",
        open: model.page == Page::Settings,
        close: Intent::CloseSettings,
    };
    if size == SizeClass::Compact {
        phone::<H>(t, model, drafts.user_avatar, pane, spec, layer);
    } else {
        let mut nav = col().w_full().gap(2.0);
        let entries = [
            (SettingsTab::General, "General", &icons::SLIDERS),
            (SettingsTab::Profile, "Profile", &icons::USER),
            (SettingsTab::Assistant, "Assistant", &icons::SPARKLES),
            (SettingsTab::Cloud, "Cloud", &icons::CLOUD),
        ];
        for (value, name, icon) in entries {
            let errored =
                value == SettingsTab::Cloud && matches!(model.cloud, CloudState::Error(_));
            nav = nav.child(nav_row::<H>(
                t,
                NavRow {
                    key: format!("settings-tab-{}", name.to_lowercase()),
                    icon: Some(icon),
                    name,
                    selected: tab == value,
                    compact: false,
                    trailing: errored.then(|| ui::rail::problem_dot(t)),
                    action: Action::Dispatch(Intent::SetSettingsTab(value)),
                },
            ));
        }
        ui::split_dialog::<H>(t, spec, nav, heading(tab), pane, layer);
    }
}

fn heading(tab: SettingsTab) -> &'static str {
    TABS.iter()
        .find(|(value, _)| *value == tab)
        .map_or("Settings", |(_, name)| name)
}

/// Phones: a list of sections, then one section with a way back to the list.
fn phone<H: Host>(
    t: &Theme,
    model: &Model,
    avatar: Option<&Pixels>,
    pane: El,
    spec: DialogSpec<'_>,
    layer: &mut Vec<El>,
) {
    let content = if model.settings_menu {
        let name = model.display_name();
        let entry = |value: SettingsTab, name: &str, icon: &'static rune::Icon| {
            nav_row::<H>(
                t,
                NavRow {
                    key: format!("settings-tab-{}", name.to_lowercase()),
                    icon: Some(icon),
                    name,
                    selected: false,
                    compact: false,
                    trailing: Some(glyph(t, &icons::CHEVRON_RIGHT, 16.0, Tone::Faint)),
                    action: Action::Dispatch(Intent::SetSettingsTab(value)),
                },
            )
        };
        let who = row()
            .key("settings-tab-profile")
            .label("Profile")
            .w_full()
            .gap(space::MD)
            .center_y()
            .on_press(move |host: &mut H| {
                host.perform(&Action::Dispatch(Intent::SetSettingsTab(
                    SettingsTab::Profile,
                )));
            })
            .child(user_avatar(t, name, avatar, 48.0))
            .child(
                col()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(2.0)
                    .child(title(t, name))
                    .child(label(t, "Profile", Tone::Faint)),
            )
            .child(glyph(t, &icons::CHEVRON_RIGHT, 16.0, Tone::Faint));
        col()
            .w_full()
            .gap(space::XL)
            .child(group(t, vec![who]))
            .child(group(
                t,
                vec![
                    entry(SettingsTab::General, "General", &icons::SLIDERS),
                    entry(SettingsTab::Assistant, "Assistant", &icons::SPARKLES),
                    entry(SettingsTab::Cloud, "Cloud", &icons::CLOUD),
                ],
            ))
    } else {
        col().w_full().grow(1.0).min_h(0.0).child(pane)
    };
    // The header's chevron goes up a level: section to list, list to the chat.
    let (key, up, shown) = if model.settings_menu {
        ("settings-close", spec.close.clone(), spec.title)
    } else {
        (
            "settings-back",
            Intent::ShowSettingsMenu,
            heading(model.settings_tab),
        )
    };
    let header = row()
        .w_full()
        .h(ui::size::HEADER)
        .px(space::MD)
        .gap(space::SM)
        .center_y()
        .child(icon_button::<H>(
            t,
            key,
            &icons::BACK,
            "Back",
            true,
            Action::Dispatch(up),
        ))
        .child(title(t, shown));
    let page = col().w_full().h_full().min_h(0.0).child(header).child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(space::LG)
            .py(space::SM)
            .child(content),
    );
    if spec.open {
        ui::phone_page::<H>(t, spec.key, spec.title, spec.close, page, layer);
    }
}
