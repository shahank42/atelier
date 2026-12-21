#![forbid(unsafe_code)]

use client_core::{CloudState, Intent, Model, SizeClass};
use rune::{El, TextEdit, col, row};
use ui::{
    Action, ButtonKind, Draft, Host, Theme, Tone, body, button, card, error_line, filled_field,
    form_button, glyph, icon_button, icons, label, link, panel, panel_header, space, title,
};

/// The Atelier Cloud page: the sign-in form, or the account and its notifications.
/// The email and password fields are the host's drafts, passed in like the composer.
pub fn page<H: Host>(
    t: &Theme,
    model: &Model,
    size: SizeClass,
    email: &TextEdit,
    password: &TextEdit,
) -> El {
    let compact = size == SizeClass::Compact;
    let header = panel_header(
        t,
        row()
            .pl(if compact {
                ui::size::TOUCH_HEADER_INSET
            } else {
                space::SM
            })
            .pr(space::XL)
            .gap(if compact { space::XS } else { space::SM })
            .child(icon_button::<H>(
                t,
                "account-back",
                &icons::BACK,
                "Back",
                true,
                Action::Dispatch(Intent::CloseAccount),
            ))
            .children(
                matches!(model.cloud, CloudState::SignedIn { .. })
                    .then(|| title(t, "Atelier Cloud")),
            ),
    );
    let content = match &model.cloud {
        CloudState::Unavailable => card(
            t,
            "Atelier Cloud",
            body(
                t,
                "Atelier Cloud is not set up on this device.",
                Tone::Muted,
            ),
        ),
        CloudState::SignedIn { email } => signed_in::<H>(t, model, email),
        CloudState::SignedOut | CloudState::SigningIn | CloudState::Error(_) => {
            signed_out::<H>(t, model, email, password)
        }
    };
    let signing_in = matches!(
        model.cloud,
        CloudState::SignedOut | CloudState::SigningIn | CloudState::Error(_)
    );
    // The form sits in the middle of the page; account cards read from the top.
    let max_w = if signing_in { 380.0 } else { 640.0 };
    let column = col()
        .w_full()
        .max_w(max_w + 2.0 * space::LG)
        .px(space::LG)
        .py(space::LG)
        .gap(space::LG)
        .child(content);
    let mut stage = col().w_full().grow(1.0).min_h(0.0);
    if signing_in {
        stage = stage.justify_center();
    }
    let page = col()
        .w_full()
        .h_full()
        .grow(1.0)
        .child(header)
        .child(stage.child(row().w_full().justify_center().child(column)));
    if compact {
        ui::plain_page(t, page)
    } else {
        panel(t, page)
    }
}

fn signed_out<H: Host>(t: &Theme, model: &Model, email: &TextEdit, password: &TextEdit) -> El {
    let busy = model.cloud == CloudState::SigningIn;
    let creating = model.creating_account;
    let submit_form = || {
        if creating {
            Action::Form(|email, password| Intent::SignUp { email, password })
        } else {
            Action::Form(|email, password| Intent::SignIn { email, password })
        }
    };
    let (heading_text, sub_text) = if creating {
        ("Create account", "Sync your profile across devices")
    } else {
        (
            "Sign in to Atelier Cloud",
            "Sign in to see your rooms on any device.",
        )
    };
    let heading = col()
        .w_full()
        .gap(6.0)
        .child(ui::page_heading(t, heading_text))
        .child(body(t, sub_text, Tone::Muted));
    let failed = matches!(model.cloud, CloudState::Error(_));
    let email_field = col()
        .w_full()
        .gap(6.0)
        .child(label(t, "Email", Tone::Faint))
        .child(filled_field::<H>(
            t,
            "account-email",
            "Email",
            email,
            "you@example.com",
            Draft::Email,
            submit_form(),
            false,
        ));
    let password_row = col()
        .w_full()
        .gap(6.0)
        .child(label(t, "Password", Tone::Faint))
        .child(filled_field::<H>(
            t,
            "account-password",
            "Password",
            password,
            if creating {
                "At least 8 characters"
            } else {
                ""
            },
            Draft::Password,
            submit_form(),
            failed,
        ));
    // The error line always holds its row, so a failure pushes the buttons nowhere.
    let mut error = row().w_full().min_h(20.0).gap(6.0).center_y();
    if let CloudState::Error(reason) = &model.cloud {
        error = error
            .child(glyph(t, &icons::ALERT, 13.0, Tone::Danger).shrink_by(0.0))
            .child(error_line(t, reason.as_str()).shrink().min_w(0.0));
    }
    let (key, name, other_key, other_name, question) = if creating {
        (
            "account-create",
            "Create account",
            "account-to-sign-in",
            "Sign in",
            "Have an account?",
        )
    } else {
        (
            "account-sign-in",
            "Sign in",
            "account-to-create",
            "Create account",
            "New here?",
        )
    };
    let busy_name = if creating {
        "Creating account…"
    } else {
        "Signing in…"
    };
    let submit = form_button::<H>(
        t,
        key,
        if busy { busy_name } else { name },
        !busy,
        busy,
        submit_form(),
    )
    .w_full();
    let swap = row()
        .w_full()
        .gap(space::XS)
        .justify_center()
        .center_y()
        .child(body(t, question, Tone::Faint))
        .child(link::<H>(
            t,
            other_key,
            other_name,
            Action::Dispatch(Intent::SetCreatingAccount(!creating)),
        ));
    col()
        .w_full()
        .gap(space::XL)
        .child(row().child(ui::logo_tile(t)))
        .child(heading)
        .child(
            col()
                .w_full()
                .gap(space::MD)
                .child(email_field)
                .child(password_row)
                .child(error),
        )
        .child(submit)
        .child(swap)
}

fn signed_in<H: Host>(t: &Theme, model: &Model, email: &str) -> El {
    let notes: Vec<El> = if model.notifications.is_empty() {
        vec![body(t, "No notifications yet", Tone::Faint)]
    } else {
        model
            .notifications
            .iter()
            .map(|note| {
                let emphasis = if note.unread {
                    Tone::Strong
                } else {
                    Tone::Muted
                };
                col()
                    .w_full()
                    .gap(2.0)
                    .child(body(t, note.title.clone(), emphasis))
                    .child(label(t, note.body.clone(), Tone::Faint))
            })
            .collect()
    };
    let notifications = card(
        t,
        "Notifications",
        col().w_full().gap(space::MD).children(notes),
    );

    let account = card(
        t,
        "Account",
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(body(t, email, Tone::Strong))
            .child(button::<H>(
                t,
                "account-sign-out",
                "Sign out",
                ButtonKind::Quiet,
                true,
                Action::Dispatch(Intent::SignOut),
            )),
    );

    col()
        .w_full()
        .gap(space::LG)
        .child(account)
        .child(notifications)
}
