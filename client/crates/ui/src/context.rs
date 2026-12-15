//! A right-click menu over a trigger. Each choice dispatches its intent and then the close intent,
//! so the menu's open state lives in the app model.

use client_core::Intent;
use rune::{El, Icon, PointerPress};
use rune_kit::MenuItem;

use crate::{Host, Theme};

pub struct Choice {
    pub key: String,
    pub name: String,
    pub icon: &'static Icon,
    pub danger: bool,
    pub intent: Intent,
}

/// Opens at `at` (the pointer, in view points) when it is `Some`; `close` runs when the menu closes.
pub fn context_menu<H: Host>(
    t: &Theme,
    key: &str,
    trigger: El,
    at: Option<(f32, f32)>,
    choices: Vec<Choice>,
    close: Intent,
    layer: &mut Vec<El>,
) -> El {
    let point = at.map(|(x, y)| PointerPress { x, y });
    let mut menu = rune_kit::context_menu(key.to_owned(), trigger, point);
    for choice in choices {
        let close_too = close.clone();
        let intent = choice.intent;
        let item = MenuItem::new(choice.name)
            .key(choice.key)
            .icon(choice.icon)
            .danger(choice.danger)
            .on_select(move |host: &mut H| {
                host.dispatch(close_too.clone());
                host.dispatch(intent.clone());
            });
        menu = menu.item(item);
    }
    menu.on_close(move |host: &mut H| {
        host.dispatch(close.clone());
    })
    .build(&t.kit, layer)
}
