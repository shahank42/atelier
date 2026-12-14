#![forbid(unsafe_code)]

use client_core::Intent;
use rune::tok::type_;
use rune::{Color, El, TextEdit, TextStyle, el, text};

pub mod color {
    use rune::Color;

    pub fn canvas() -> Color {
        Color::srgb(0xF7F1E8)
    }
    pub fn rail() -> Color {
        Color::srgb(0xEFE4D3)
    }
    pub fn card() -> Color {
        Color::srgb(0xFFFCF7)
    }
    pub fn line() -> Color {
        Color::srgb(0xE2D5C2)
    }
    pub fn ink() -> Color {
        Color::srgb(0x3B2F26)
    }
    pub fn muted() -> Color {
        Color::srgb(0x8A7867)
    }
    pub fn accent() -> Color {
        Color::srgb(0xC0633A)
    }
    pub fn accent_soft() -> Color {
        Color::srgb(0xF3DCCB)
    }
    pub fn on_accent() -> Color {
        Color::srgb(0xFFF8F1)
    }
    pub fn calm() -> Color {
        Color::srgb(0x5E8C61)
    }
    pub fn alert() -> Color {
        Color::srgb(0xB4553A)
    }
}

pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const RADIUS: f32 = 10.0;
}

pub mod font {
    use rune::TextStyle;
    use rune::tok::type_;

    pub const HEADING: TextStyle = TextStyle::new(17.0, 600.0);
    pub const BODY: TextStyle = TextStyle::new(14.0, 400.0);
    pub const LABEL: TextStyle = type_::LABEL;
    pub const SMALL: TextStyle = TextStyle::new(11.0, 500.0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draft {
    NewRoom,
    Composer,
}

pub trait Host: 'static {
    fn dispatch(&mut self, intent: Intent) -> bool;
    fn draft(&mut self, draft: Draft) -> &mut TextEdit;

    fn submit(&mut self, draft: Draft, to_intent: fn(String) -> Intent) {
        let text = self.draft(draft).text.clone();
        if self.dispatch(to_intent(text)) {
            *self.draft(draft) = TextEdit::new("");
        }
    }
}

pub fn heading(label: impl Into<String>) -> El {
    text(label.into()).font(font::HEADING).color(color::ink())
}

pub fn caption(label: impl Into<String>) -> El {
    text(label.into()).font(font::SMALL).color(color::muted())
}

pub fn body(label: impl Into<String>, tint: Color) -> El {
    text(label.into()).font(font::BODY).color(tint).wrap()
}

pub fn pill(label: impl Into<String>, tint: Color) -> El {
    el().px(space::SM)
        .py(2.0)
        .radius(999.0)
        .fill(tint.alpha(0.14))
        .child(text(label.into()).font(font::SMALL).color(tint))
}

pub fn field(edit: &TextEdit, style: TextStyle, placeholder: &str) -> El {
    rune::text_input(edit, style)
        .label(placeholder)
        .placeholder(placeholder, color::muted())
        .color(color::ink())
        .single_line()
        .h(36.0)
        .px(space::MD)
        .py(9.0)
        .radius(space::RADIUS)
        .fill(color::card())
        .border(1.0, color::line())
}

pub fn button(label: impl Into<String>, enabled: bool) -> El {
    let (fill, tint) = if enabled {
        (color::accent(), color::on_accent())
    } else {
        (color::line(), color::muted())
    };
    el().h(36.0)
        .px(space::LG)
        .center()
        .radius(space::RADIUS)
        .fill(fill)
        .child(text(label.into()).font(type_::LABEL).color(tint))
}
