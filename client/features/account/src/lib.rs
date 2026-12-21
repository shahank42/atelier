#![forbid(unsafe_code)]

use client_core::{CloudState, Intent, Model, SizeClass};
use rune::{El, TextEdit, col, row};
use ui::{
    Action, ButtonKind, Draft, Host, Theme, Tone, body, button, card, error_line, form_field,
    icon_button, icons, label, panel, panel_header, password_field, space, title,
};

/// The Atelier Cloud page: sign in, account and notifications.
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
            .child(title(t, "Atelier Cloud")),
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
    let (inset, top) = if compact {
        (space::LG, space::LG)
    } else {
        (space::XL, space::XXL)
    };
    panel(
        t,
        col().h_full().grow(1.0).child(header).child(
            row().w_full().justify_center().child(
                col()
                    .w_full()
                    .max_w(640.0)
                    .px(inset)
                    .py(top)
                    .gap(space::LG)
                    .child(content),
            ),
        ),
    )
}

fn signed_out<H: Host>(t: &Theme, model: &Model, email: &TextEdit, password: &TextEdit) -> El {
    let busy = model.cloud == CloudState::SigningIn;
    let mut form = col()
        .w_full()
        .gap(space::SM)
        .child(body(
            t,
            "Sign in to see your rooms on any device.",
            Tone::Muted,
        ))
        .child(label(t, "Email", Tone::Muted))
        .child(form_field::<H>(
            t,
            "account-email",
            email,
            "Email",
            Draft::Email,
            Action::Form(|email, password| Intent::SignIn { email, password }),
        ))
        .child(label(t, "Password", Tone::Muted))
        .child(password_field::<H>(
            t,
            "account-password",
            password,
            "Password",
            Draft::Password,
            Action::Form(|email, password| Intent::SignIn { email, password }),
        ));
    // The error line always holds its row, so a failure pushes the buttons nowhere.
    let reason = match &model.cloud {
        CloudState::Error(reason) => reason.as_str(),
        _ => " ",
    };
    form = form.child(error_line(t, reason));
    form = form.child(
        row()
            .gap(space::SM)
            .center_y()
            .child(button::<H>(
                t,
                "account-sign-in",
                "Sign in",
                ButtonKind::Primary,
                !busy,
                Action::Form(|email, password| Intent::SignIn { email, password }),
            ))
            .child(button::<H>(
                t,
                "account-create",
                "Create account",
                ButtonKind::Quiet,
                !busy,
                Action::Form(|email, password| Intent::SignUp { email, password }),
            ))
            .child(label(
                t,
                if busy { "Signing in…" } else { " " },
                Tone::Faint,
            )),
    );
    card(t, "Sign in", form)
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
