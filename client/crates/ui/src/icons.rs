//! The app's icons, drawn on a 24 point grid in the Lucide style (MIT): 2 point round strokes in
//! `currentColor`, so they take the ink of whatever draws them.

use rune::Icon;

const fn lucide(name: &'static str, body: &'static str) -> Icon {
    Icon {
        name,
        view: 24.0,
        body,
    }
}

macro_rules! stroke {
    ($d:literal) => {
        concat!(
            r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"#,
            $d,
            "</g>"
        )
    };
}

pub static MENU: Icon = lucide(
    "atelier-menu",
    stroke!(r#"<path d="M4 6h16M4 12h16M4 18h16"/>"#),
);
pub static SIDEBAR: Icon = lucide(
    "atelier-sidebar",
    stroke!(r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/>"#),
);
pub static PLUS: Icon = lucide("atelier-plus", stroke!(r#"<path d="M12 5v14M5 12h14"/>"#));
pub static MINUS: Icon = lucide("atelier-minus", stroke!(r#"<path d="M5 12h14"/>"#));
pub static SEND: Icon = lucide(
    "atelier-send",
    stroke!(r#"<path d="M12 19V5M5 12l7-7 7 7"/>"#),
);
pub static BACK: Icon = lucide(
    "atelier-back",
    stroke!(r#"<path d="M19 12H5M12 19l-7-7 7-7"/>"#),
);
pub static PIN: Icon = lucide(
    "atelier-pin",
    stroke!(
        r#"<path d="M12 17v5M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#
    ),
);
pub static TRASH: Icon = lucide(
    "atelier-trash",
    stroke!(
        r#"<path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#
    ),
);
pub static SETTINGS: Icon = lucide(
    "atelier-settings",
    stroke!(
        r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#
    ),
);
pub static ROOM: Icon = lucide(
    "atelier-room",
    stroke!(r#"<path d="M3 10l9-7 9 7v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#),
);
pub static AGENT: Icon = lucide(
    "atelier-agent",
    stroke!(
        r#"<rect x="4" y="8" width="16" height="12" rx="2"/><path d="M12 8V4M8 14h.01M16 14h.01"/>"#
    ),
);
pub static INBOX: Icon = lucide(
    "atelier-inbox",
    stroke!(
        r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
    ),
);
