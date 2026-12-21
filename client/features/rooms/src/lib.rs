#![forbid(unsafe_code)]

mod context;

use std::borrow::Cow;
use std::rc::Rc;

use client_core::{Intent, Model, RoomStatus};
use rune::{El, GrowthSpec, Pixels, PointerEvent, PointerPress, ScrollSpec, Spring, Tx, col, el};
use ui::rail::{RoomRow, rail_brand, rail_footer, room_row};
use ui::{Action, Host, Theme, scroll_area, size, space};

fn preview(message: &client_core::Message) -> String {
    if let Some(draft) = message.room_proposal() {
        return plain_line(&draft.name);
    }
    if message.body.is_empty()
        && let Some(c) = message.citations.first()
    {
        return plain_line(&c.note);
    }
    // Sent with document edits and no words.
    match &message.artifact {
        Some(artifact) if message.body.is_empty() => format!("Changes in {}", artifact.title),
        _ => plain_line(&message.body),
    }
}

/// The first non-blank line with markdown syntax removed: heading and list markers, emphasis,
/// backticks, and `[text](url)` links keep only their text.
fn plain_line(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let line = line.trim_start_matches(['#', '>']).trim_start();
    let line = ["- ", "* ", "+ "]
        .iter()
        .find_map(|m| line.strip_prefix(m))
        .unwrap_or(line);
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let line = match line[digits..].strip_prefix(". ") {
        Some(rest) if digits > 0 => rest,
        _ => line,
    };
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '`' | '*' | '~' => {}
            '_' if chars.get(i + 1) == Some(&'_')
                || i == 0
                || !chars[i - 1].is_alphanumeric()
                || chars.get(i + 1).is_none_or(|c| !c.is_alphanumeric()) => {}
            '!' if chars.get(i + 1) == Some(&'[') => {}
            '[' => {
                let rest: String = chars[i + 1..].iter().collect();
                if let Some(close) = rest.find("](")
                    && let Some(end) = rest[close..].find(')')
                {
                    out.push_str(&rest[..close]);
                    i += 1 + rest[..close + end].chars().count() + 1;
                    continue;
                }
                out.push('[');
            }
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// Virtualized room list with overlay scroll bar.
fn room_rows<H: Host>(t: &Theme, model: &Model, layer: &mut Vec<El>, compact: bool) -> El {
    context::active_room_menu::<H>(t, model, layer);
    context::delete_dialog::<H>(t, model, layer);

    let ordered = model.ordered_rooms();
    let count = ordered.len();
    let row_h = size::ROOM_ROW;
    let dark = t.dark();
    let size_class = t.size();

    let version: Vec<(String, String, bool, bool, bool, String)> = ordered
        .iter()
        .map(|room| {
            (
                room.id.as_str().to_owned(),
                room.name.clone(),
                room.pinned,
                room.status == RoomStatus::Working,
                model.unread.contains(&room.id),
                model.last_message(&room.id).map_or_else(
                    || plain_line(room.last_reply.as_deref().unwrap_or(&room.purpose)),
                    preview,
                ),
            )
        })
        .collect();
    let cache_key = (
        dark,
        size_class as u8,
        compact,
        model.selected.clone(),
        version,
    );

    let row_theme = Rc::new(Theme::new(dark, size_class));
    let list = col()
        .key(if ordered.first().is_some_and(|r| r.pinned) {
            "rooms-pinned"
        } else {
            "rooms"
        })
        .w_full()
        .min_w(0.0)
        .gap(2.0)
        .instant_changes()
        .instant_entrances()
        .growth(GrowthSpec {
            spring: Spring::NONE,
            ..GrowthSpec::default()
        })
        .virtual_rows::<H>(
            count,
            row_h + 2.0,
            move |_host: &H, index: usize| -> Cow<'_, str> { Cow::Owned(format!("room-{index}")) },
            move |host: &H, index: usize| {
                let m = host.model();
                let ordered = m.ordered_rooms();
                let Some(room) = ordered.get(index) else {
                    return el().h(row_h);
                };
                let preview = m.last_message(&room.id).map_or_else(
                    || plain_line(room.last_reply.as_deref().unwrap_or(&room.purpose)),
                    preview,
                );
                let secondary_id = room.id.clone();
                let hold_id = room.id.clone();
                room_row::<H>(
                    &row_theme,
                    RoomRow {
                        key: format!("room-{index}"),
                        name: &room.name,
                        seed: room.id.as_str(),
                        preview: &preview,
                        selected: m.selected.as_ref() == Some(&room.id),
                        unread: m.unread.contains(&room.id),
                        working: room.status == RoomStatus::Working,
                        unnamed: room.unnamed(),
                        compact,
                        action: Action::Dispatch(Intent::SelectRoom(room.id.clone())),
                    },
                )
                .on_secondary_press(move |host: &mut H, press: PointerPress, _: &mut Tx| {
                    host.dispatch(Intent::OpenRoomMenu(secondary_id.clone(), press.x, press.y));
                })
                .on_long_press(
                    move |host: &mut H, press: PointerEvent, _: &mut Tx| {
                        host.dispatch(Intent::OpenRoomMenu(
                            hold_id.clone(),
                            press.window_x,
                            press.window_y,
                        ));
                    },
                )
            },
        )
        .virtual_rows_version(cache_key)
        .whole_rows();

    let scroller = col()
        .key("rooms-scroll")
        .w_full()
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .child(list);

    scroll_area(t, "rooms-area", "rooms-scroll", scroller)
}

/// The sidebar, flat on the window: wordmark and New room, the rooms, the user and Settings.
pub fn rail<H: Host>(t: &Theme, model: &Model, avatar: Option<&Pixels>, layer: &mut Vec<El>) -> El {
    let compact = !model.rail_open;
    col()
        .key("rail")
        .w_full()
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .px(space::XS)
        .child(rail_brand::<H>(t, compact))
        .child(if model.loading() {
            ui::chat::loading_list(t, "Loading rooms")
                .key("rooms-loading")
                .grow(1.0)
        } else {
            room_rows::<H>(t, model, layer, compact)
        })
        .child(rail_footer::<H>(t, model.display_name(), avatar, compact))
}

/// The phone's sidebar: the same rail at full width, revealed beside the pushed chat.
pub fn rooms_screen<H: Host>(
    t: &Theme,
    model: &Model,
    avatar: Option<&Pixels>,
    layer: &mut Vec<El>,
) -> El {
    col()
        .key("rooms-screen")
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(space::SM)
        .child(rail_brand::<H>(t, false))
        .child(if model.loading() {
            ui::chat::loading_list(t, "Loading rooms")
                .key("rooms-loading")
                .grow(1.0)
        } else {
            room_rows::<H>(t, model, layer, false)
        })
        .child(rail_footer::<H>(t, model.display_name(), avatar, false))
}

#[cfg(test)]
mod tests {
    use super::plain_line;

    #[test]
    fn strips_markdown() {
        assert_eq!(
            plain_line("**Bottom line up front:** use `x`"),
            "Bottom line up front: use x"
        );
        assert_eq!(plain_line("\n## Title"), "Title");
        assert_eq!(
            plain_line("- see [the docs](https://a.b/c_d) now"),
            "see the docs now"
        );
        assert_eq!(
            plain_line("2. __bold__ and snake_case"),
            "bold and snake_case"
        );
    }
}
