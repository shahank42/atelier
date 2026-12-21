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
    stroke!(r#"<path d="M3 10l9-7 9 7v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#),
);
pub static AGENT: Icon = lucide(
    "atelier-agent",
    stroke!(
        r#"<rect x="4" y="8" width="16" height="12" rx="2"/><path d="M12 8V4M8 14h.01M16 14h.01"/>"#
    ),
);
pub static CLOSE: Icon = lucide(
    "atelier-close",
    stroke!(r#"<path d="M18 6L6 18M6 6l12 12"/>"#),
);
pub static INBOX: Icon = lucide(
    "atelier-inbox",
    stroke!(
        r#"<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
    ),
);
pub static LOGO: Icon = lucide(
    "atelier-logo",
    stroke!(r#"<path d="M12 3L4 20h16L12 3z"/><path d="M8.5 14h7"/>"#),
);
pub static THREADS: Icon = lucide(
    "atelier-threads",
    stroke!(r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#),
);
pub static WIDGETS: Icon = lucide(
    "atelier-widgets",
    stroke!(
        r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>"#
    ),
);
pub static SLIDERS: Icon = lucide(
    "atelier-sliders",
    stroke!(r#"<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>"#),
);
pub static SPARKLES: Icon = lucide(
    "atelier-sparkles",
    stroke!(
        r#"<path d="M12 3l1.9 5.8a2 2 0 0 0 1.3 1.3L21 12l-5.8 1.9a2 2 0 0 0-1.3 1.3L12 21l-1.9-5.8a2 2 0 0 0-1.3-1.3L3 12l5.8-1.9a2 2 0 0 0 1.3-1.3L12 3z"/>"#
    ),
);
pub static CLOUD: Icon = lucide(
    "atelier-cloud",
    stroke!(r#"<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9z"/>"#),
);
pub static USER: Icon = lucide(
    "atelier-user",
    stroke!(
        r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/>"#
    ),
);
pub static SPINNER: Icon = lucide(
    "atelier-spinner",
    stroke!(r#"<path d="M21 12a9 9 0 1 1-6.22-8.56"/>"#),
);
pub static CHECK: Icon = lucide("atelier-check", stroke!(r#"<path d="M20 6L9 17l-5-5"/>"#));
pub static ALERT: Icon = lucide(
    "atelier-alert",
    stroke!(r#"<path d="M12 6v7M12 17.5h.01"/>"#),
);
pub static QUESTION: Icon = lucide(
    "atelier-question",
    stroke!(r#"<path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 3-3 3M12 17h.01"/>"#),
);
pub static REPLY: Icon = lucide(
    "atelier-reply",
    stroke!(r#"<path d="M9 17l-5-5 5-5"/><path d="M20 18v-2a4 4 0 0 0-4-4H4"/>"#),
);
pub static HANDOFF: Icon = lucide(
    "atelier-handoff",
    stroke!(r#"<path d="M15 10l5 5-5 5"/><path d="M4 4v7a4 4 0 0 0 4 4h12"/>"#),
);
pub static WIFI_OFF: Icon = lucide(
    "atelier-wifi-off",
    stroke!(
        r#"<path d="M12 20h.01M8.5 16.43a5 5 0 0 1 7 0M5 12.86a10 10 0 0 1 5.17-2.69M19 12.86a10 10 0 0 0-2.01-1.52M2 8.82a15 15 0 0 1 4.18-2.65M22 8.82a15 15 0 0 0-11.29-3.76M2 2l20 20"/>"#
    ),
);
pub static CLOCK: Icon = lucide(
    "atelier-clock",
    stroke!(r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#),
);
pub static RETRY: Icon = lucide(
    "atelier-retry",
    stroke!(r#"<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>"#),
);
pub static CHEVRON_DOWN: Icon = lucide(
    "atelier-chevron-down",
    stroke!(r#"<path d="M6 9l6 6 6-6"/>"#),
);
pub static CHEVRON_LEFT: Icon = lucide(
    "atelier-chevron-left",
    stroke!(r#"<path d="M15 6l-6 6 6 6"/>"#),
);
pub static CHEVRON_RIGHT: Icon = lucide(
    "atelier-chevron-right",
    stroke!(r#"<path d="M9 6l6 6-6 6"/>"#),
);
pub static COPY: Icon = lucide(
    "atelier-copy",
    stroke!(r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4V4h11v1"/>"#),
);
pub static FILE: Icon = lucide(
    "atelier-file",
    stroke!(r#"<path d="M14 3H6v18h12V7z"/><path d="M14 3v4h4M9 13h6M9 17h6"/>"#),
);
pub static FILE_X: Icon = lucide(
    "atelier-file-x",
    stroke!(r#"<path d="M14 3H6v18h12V7z"/><path d="M14 3v4h4M9.5 12.5l5 5M14.5 12.5l-5 5"/>"#),
);
pub static BOLD: Icon = lucide(
    "atelier-bold",
    stroke!(r#"<path d="M7 5h6a3.5 3.5 0 0 1 0 7H7zM7 12h7a3.5 3.5 0 0 1 0 7H7z"/>"#),
);
pub static ITALIC: Icon = lucide(
    "atelier-italic",
    stroke!(r#"<path d="M19 4h-9M14 20H5M15 4 9 20"/>"#),
);
pub static LIST: Icon = lucide(
    "atelier-list",
    stroke!(r#"<path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/>"#),
);
pub static CHECKLIST: Icon = lucide(
    "atelier-checklist",
    stroke!(r#"<path d="M13 6h8M13 12h8M13 18h8M3 17l2 2 4-4M3 7l2 2 4-4"/>"#),
);
pub static QUOTE: Icon = lucide(
    "atelier-quote",
    stroke!(r#"<path d="M17 6H3M21 12H8M21 18H8M3 12v6"/>"#),
);

pub static EYE: Icon = lucide(
    "atelier-eye",
    stroke!(r#"<path d="M2 12Q12 -4 22 12Q12 28 2 12ZM15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0"/>"#),
);

pub static EYE_OFF: Icon = lucide(
    "atelier-eye-off",
    stroke!(r#"<path d="M3 3l18 18M9 5Q17 3 22 12l-3 4M5 8l-3 4q5 9 14 6M10 10a3 3 0 0 0 4 4"/>"#),
);

pub static LOG_OUT: Icon = lucide(
    "atelier-log-out",
    stroke!(r#"<path d="M10 3H4v18h6M10 12h12m-5-5 5 5-5 5"/>"#),
);
