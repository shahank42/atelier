#![forbid(unsafe_code)]

use client_core::{
    Appearance, CloudState, ConnectionState, Intent, Model, Page, SettingsTab, SizeClass,
    ZOOM_LEVELS,
};
use rune::{El, Pixels, ScrollSpec, TextEdit, col, row};
use ui::{
    Action, ButtonKind, DialogSpec, Draft, Host, NavRow, Status, Theme, Tone, body, button,
    dialog_sized, error_line, form_field, group, icon_button, icons, label, model_chip, nav_row,
    password_field, scroll_area, segmented, setting_row, space, status, title, user_avatar,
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

fn ai_section<H: Host>(
    t: &Theme,
    model: &Model,
    size: SizeClass,
    api_key: &TextEdit,
    ai_model: &TextEdit,
) -> El {
    let online = model.connection == ConnectionState::Online;
    let configured = model
        .ai_settings
        .as_ref()
        .is_some_and(|s| s.api_key_configured);
    let current_model = model
        .ai_settings
        .as_ref()
        .map_or("meta/muse-ember-1.1", |s| s.model.as_str());
    // Gemini's key lives on the server, so there is nothing to disconnect here.
    let gemini = current_model.starts_with("gemini-");
    let key_detail = match &model.ai_settings {
        Some(s) if gemini && s.api_key_configured => "Connected to Google".to_owned(),
        Some(_) if gemini => "Google isn't set up on your Atelier server yet.".to_owned(),
        Some(s) if s.api_key_configured => {
            format!("Connected to OpenRouter (key ending {})", s.api_key_preview)
        }
        _ => "Not connected yet. Add an access key below so the assistant can reply.".to_owned(),
    };

    let status_row = setting(
        t,
        size,
        "Connection",
        &key_detail,
        status(
            t,
            if configured {
                Status::Connected
            } else {
                Status::Offline
            },
        ),
    );

    let can_save = online
        && !model.ai_settings_saving
        && (!api_key.text.trim().is_empty() || !ai_model.text.trim().is_empty());

    let mut key_actions = row().gap(space::SM).center_y().child(button::<H>(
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
    ));
    if configured && !gemini {
        key_actions = key_actions.child(button::<H>(
            t,
            "ai-key-clear",
            "Disconnect",
            ButtonKind::Quiet,
            online && !model.ai_settings_saving,
            Action::Dispatch(Intent::ClearAiApiKey),
        ));
    }

    let key_row = col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Access key", Tone::Strong))
                .child(body(
                    t,
                    "Get a free one at openrouter.ai, under Keys, then paste it here. It stays private on your Atelier server.",
                    Tone::Faint,
                )),
        )
        .child(password_field::<H>(
            t,
            "ai-api-key",
            api_key,
            if configured {
                "Paste a new key to replace the saved one"
            } else {
                "sk-or-v1-…"
            },
            Draft::AiApiKey,
            Action::AiSettings,
        ))
        .child(key_actions);

    let mut preset_rows = col().w_full().gap(space::XS);
    for (index, (id, display)) in FREE_MODELS.iter().enumerate() {
        let model_id = (*id).to_owned();
        preset_rows = preset_rows.child(model_chip::<H>(
            t,
            &format!("ai-model-preset-{index}"),
            display,
            current_model == *id,
            online && !model.ai_settings_saving,
            Action::Dispatch(Intent::SelectAiModel(model_id)),
        ));
    }

    let mut model_row = col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Choose a brain", Tone::Strong))
                .child(body(
                    t,
                    format!("Options that work well. In use now: {current_model}"),
                    Tone::Faint,
                )),
        )
        .child(preset_rows)
        .child(form_field::<H>(
            t,
            "ai-model-custom",
            ai_model,
            "Custom option: type any name from openrouter.ai/models, then Save",
            Draft::AiModel,
            Action::AiSettings,
        ));
    if let Some(err) = &model.ai_settings_notice {
        model_row = model_row.child(error_line(t, err.clone()));
    }

    col()
        .w_full()
        .gap(space::SM)
        .child(group(t, vec![status_row, key_row, model_row]))
}

fn general_section<H: Host>(t: &Theme, model: &Model, size: SizeClass) -> El {
    let appearance = setting(
        t,
        size,
        "Appearance",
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
    let zoom_row = setting(
        t,
        size,
        "Text size",
        if size == SizeClass::Compact {
            "Make words and buttons bigger or smaller"
        } else {
            "Ctrl + and Ctrl − also work"
        },
        zoom,
    );
    col()
        .w_full()
        .gap(space::SM)
        .child(group(t, vec![appearance, zoom_row]))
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
    let sync_note = match &model.cloud {
        CloudState::SignedIn { email } => {
            format!("Signed in as {email} — changes sync to your Atelier account.")
        }
        _ => "Saved on this computer. Sign in to Atelier Cloud to sync across devices.".to_owned(),
    };
    let mut preview_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(space::XS)
        .child(title(t, preview_name))
        .child(body(t, sync_note, Tone::Faint));
    if matches!(model.cloud, CloudState::SignedOut) {
        preview_col = preview_col.child(row().pt(space::XS).child(button::<H>(
            t,
            "profile-sign-in",
            "Sign in to Atelier Cloud",
            ButtonKind::Quiet,
            true,
            Action::Dispatch(Intent::OpenAccount),
        )));
    }
    let preview = row()
        .w_full()
        .center_y()
        .gap(space::MD)
        .child(user_avatar(t, preview_name, avatar, 52.0))
        .child(preview_col);
    let name_row = col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Display name", Tone::Strong))
                .child(body(
                    t,
                    "How your name appears next to your messages in chat.",
                    Tone::Faint,
                )),
        )
        .child(form_field::<H>(
            t,
            "profile-name",
            profile_name,
            "Your name",
            Draft::ProfileName,
            Action::Profile,
        ));
    let avatar_row = col()
        .w_full()
        .gap(space::SM)
        .child(
            col()
                .gap(2.0)
                .child(body(t, "Profile picture", Tone::Strong))
                .child(body(
                    t,
                    "Paste a link or file path to a photo, or leave blank to use your initial.",
                    Tone::Faint,
                )),
        )
        .child(form_field::<H>(
            t,
            "profile-avatar",
            profile_avatar,
            "https://… or /path/to/photo.png",
            Draft::ProfileAvatar,
            Action::Profile,
        ))
        .child(row().gap(space::SM).center_y().child(button::<H>(
            t,
            "profile-save",
            "Save profile",
            ButtonKind::Primary,
            true,
            Action::Profile,
        )));

    col()
        .w_full()
        .gap(space::SM)
        .child(group(t, vec![preview, name_row, avatar_row]))
}

fn cloud_section<H: Host>(t: &Theme, model: &Model, size: SizeClass) -> El {
    let row_el = match &model.cloud {
        CloudState::Unavailable => col()
            .w_full()
            .gap(space::XS)
            .child(body(t, "Not connected in this run", Tone::Strong))
            .child(body(
                t,
                "Set CONVEX_URL or ATELIER_CLOUD_URL in packages/convex/.env.local and restart Atelier to sign in and sync your profile and computers.",
                Tone::Faint,
            )),
        CloudState::SignedIn { email } => setting(
            t,
            size,
            "Signed in",
            email,
            button::<H>(
                t,
                "cloud-open",
                "Manage account",
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::OpenAccount),
            ),
        ),
        CloudState::Error(err) => setting(
            t,
            size,
            "Cloud sync",
            err,
            button::<H>(
                t,
                "cloud-open",
                "Try again",
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::OpenAccount),
            ),
        ),
        _ => setting(
            t,
            size,
            "Atelier Cloud account",
            "Sign in or create an account to sync your profile and reach your rooms from other devices.",
            button::<H>(
                t,
                "cloud-open",
                "Sign in",
                ButtonKind::Primary,
                true,
                Action::Dispatch(Intent::OpenAccount),
            ),
        ),
    };
    col().w_full().gap(space::SM).child(group(t, vec![row_el]))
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
        SettingsTab::Cloud => cloud_section::<H>(t, model, size),
    };
    let scroller = col()
        .key("settings-scroll")
        .w_full()
        .scroll(ScrollSpec::default())
        .child(col().w_full().pb(space::SM).child(page));
    let pane = scroll_area(t, "settings-area", "settings-scroll", scroller);

    let body = if size == SizeClass::Compact {
        col()
            .w_full()
            .h(500.0)
            .min_h(0.0)
            .gap(space::MD)
            .child(segmented::<H, SettingsTab>(
                t,
                "settings-tabs",
                &TABS[..2],
                tab,
                Intent::SetSettingsTab,
            ))
            .child(segmented::<H, SettingsTab>(
                t,
                "settings-service-tabs",
                &TABS[2..],
                tab,
                Intent::SetSettingsTab,
            ))
            .child(col().w_full().grow(1.0).min_h(0.0).child(pane))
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
        let heading = match tab {
            SettingsTab::General => "General",
            SettingsTab::Profile => "Profile",
            SettingsTab::Assistant => "Assistant",
            SettingsTab::Cloud => "Cloud",
        };
        let spec = DialogSpec {
            key: "settings-dialog",
            title: "Settings",
            description: "",
            open: model.page == Page::Settings,
            close: Intent::CloseSettings,
        };
        ui::split_dialog::<H>(t, spec, nav, heading, pane, layer);
        return;
    };

    let spec = DialogSpec {
        key: "settings-dialog",
        title: "Settings",
        description: "",
        open: model.page == Page::Settings,
        close: Intent::CloseSettings,
    };
    dialog_sized::<H>(t, spec, 800.0, None, body, layer);
}
