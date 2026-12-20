//! Every colour the app draws. Features never see these; they pick a primitive or a `Tone`.

use rune::Color;

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    /// The window behind the inset panels (and the flat sidebar).
    pub window: Color,
    pub panel: Color,
    pub panel_edge: Color,
    /// Row hover.
    pub raised: Color,
    pub selected: Color,
    pub selected_strong: Color,
    /// Inset groups inside a panel (Working / Settled).
    pub recessed: Color,
    /// Message hover, proposal and settings cards.
    pub card: Color,
    /// The darker shelf around the composer when it carries a context strip.
    pub shelf: Color,
    /// The composer pill.
    pub field: Color,
    pub field_edge: Color,
    /// Settings nav column.
    pub nav: Color,

    pub text: Color,
    pub body: Color,
    pub secondary: Color,
    pub muted: Color,
    pub faint: Color,
    pub fainter: Color,

    pub accent: Color,
    pub accent_tint: Color,
    pub accent_strong: Color,
    pub accent_hover: Color,
    pub on_accent: Color,
    pub send_disabled: Color,

    pub working: Color,
    pub working_tile: Color,
    pub failed: Color,
    pub failed_tile: Color,
    pub done: Color,
    pub done_tile: Color,
    pub offline_strip: Color,

    pub scrim_light: Color,
    pub scrim_dark: Color,
}

/// Solid room tiles (white letter), each with enough contrast for white on both themes: blue,
/// amber, green, rust, violet, teal, rose, slate.
pub const ROOM_COLORS: [u32; 8] = [
    0x3A4FD0, 0xC98A2B, 0x2F8A55, 0xC4532A, 0x7A4FC9, 0x22867F, 0xB8456E, 0x55627A,
];

impl Tokens {
    pub fn dark() -> Self {
        Self {
            window: Color::srgb(0x121110),
            panel: Color::srgb(0x1A1918),
            panel_edge: Color::WHITE.alpha(0.05),
            raised: Color::srgb(0x1C1B19),
            selected: Color::srgb(0x22211F),
            selected_strong: Color::srgb(0x2A2825),
            recessed: Color::srgb(0x151413),
            card: Color::srgb(0x201F1D),
            shelf: Color::srgb(0x171615),
            field: Color::srgb(0x22211F),
            field_edge: Color::WHITE.alpha(0.07),
            nav: Color::srgb(0x161514),
            text: Color::srgb(0xECEAE6),
            body: Color::srgb(0xDAD7D2),
            secondary: Color::srgb(0xB5B0A9),
            muted: Color::srgb(0x9A958E),
            faint: Color::srgb(0x7D7871),
            fainter: Color::srgb(0x6E6A65),
            accent: Color::srgb(0x8EA2FF),
            accent_tint: Color::srgb(0x1F2338),
            accent_strong: Color::srgb(0xC9D2FF),
            accent_hover: Color::srgb(0xB4C1FF),
            on_accent: Color::srgb(0x121110),
            send_disabled: Color::srgb(0x2C2A27),
            working: Color::srgb(0xE0A84A),
            working_tile: Color::srgb(0x2B2418),
            failed: Color::srgb(0xF08A5D),
            failed_tile: Color::srgb(0x3A2219),
            done: Color::srgb(0x6FC48D),
            done_tile: Color::srgb(0x1F3326),
            offline_strip: Color::srgb(0x2A1D17),
            scrim_light: Color::BLACK.alpha(0.45),
            scrim_dark: Color::BLACK.alpha(0.65),
        }
    }

    /// Same structure as dark: a warm ground, white panels, one blue accent.
    pub fn light() -> Self {
        Self {
            window: Color::srgb(0xFAF9F7),
            panel: Color::srgb(0xFFFFFF),
            panel_edge: Color::BLACK.alpha(0.06),
            raised: Color::srgb(0xF1EFEB),
            selected: Color::srgb(0xEAE8E3),
            selected_strong: Color::srgb(0xE2DFD9),
            recessed: Color::srgb(0xF6F5F2),
            card: Color::srgb(0xF4F2EE),
            shelf: Color::srgb(0xF1EFEB),
            field: Color::srgb(0xFFFFFF),
            field_edge: Color::BLACK.alpha(0.09),
            nav: Color::srgb(0xF6F5F2),
            text: Color::srgb(0x1B1A18),
            body: Color::srgb(0x2B2926),
            secondary: Color::srgb(0x4F4B46),
            muted: Color::srgb(0x6B665F),
            faint: Color::srgb(0x857F77),
            fainter: Color::srgb(0x9B958D),
            accent: Color::srgb(0x2F4BD8),
            accent_tint: Color::srgb(0xE9EDFD),
            accent_strong: Color::srgb(0x23389F),
            accent_hover: Color::srgb(0x1E36B0),
            on_accent: Color::srgb(0xFFFFFF),
            send_disabled: Color::srgb(0xE2DFD9),
            working: Color::srgb(0xB77A12),
            working_tile: Color::srgb(0xFBF0DC),
            failed: Color::srgb(0xC9541F),
            failed_tile: Color::srgb(0xFCE6DB),
            done: Color::srgb(0x2F8A55),
            done_tile: Color::srgb(0xE0F2E7),
            offline_strip: Color::srgb(0xFCEDE5),
            scrim_light: Color::BLACK.alpha(0.12),
            scrim_dark: Color::BLACK.alpha(0.32),
        }
    }
}

/// The room's tile colour, stable for its id.
pub fn room_color(seed: &str) -> Color {
    // FNV-1a: stable across runs and platforms, unlike the std hasher.
    let hash = seed.bytes().fold(0x811C_9DC5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    Color::srgb(ROOM_COLORS[hash as usize % ROOM_COLORS.len()])
}

#[cfg(test)]
mod tests {
    #[test]
    fn room_color_is_stable_and_spreads() {
        assert_eq!(super::room_color("abc"), super::room_color("abc"));
        let seen: std::collections::HashSet<_> = ["a", "b", "c", "d", "e", "f", "g", "h"]
            .iter()
            .map(|s| format!("{:?}", super::room_color(s)))
            .collect();
        assert!(seen.len() > 1);
    }
}
