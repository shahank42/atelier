#![forbid(unsafe_code)]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use client_core::{Api, Appearance, Cmd, Intent, Model, Msg, ZOOM_LEVELS};
use rune::prefs::Prefs;
use rune::{AppSpec, Cx, El, Key, KeyEvent, TextEdit, Tx, Waker, col, row};
use ui::{Draft, Host, Theme, space};

const NARROW_BELOW: f32 = 760.0;
const APPEARANCE: &str = "appearance";
const ZOOM: &str = "zoom";

struct State {
    model: Model,
    api: Api,
    new_room: TextEdit,
    composer: TextEdit,
    outbox: Sender<Msg>,
    inbox: Receiver<Msg>,
    waker: Option<Waker>,
    prefs: Prefs,
}

impl Default for State {
    fn default() -> Self {
        let (outbox, inbox) = channel();
        let base =
            std::env::var("ATELIER_API").unwrap_or_else(|_| "http://127.0.0.1:4319".to_owned());
        let prefs =
            std::env::var("ATELIER_PREFS").map_or_else(|_| Prefs::open("atelier"), Prefs::at);
        let model = Model {
            appearance: prefs.get(APPEARANCE).unwrap_or_default(),
            zoom: prefs
                .get::<f32>(ZOOM)
                .unwrap_or(1.0)
                .clamp(ZOOM_LEVELS[0], ZOOM_LEVELS[ZOOM_LEVELS.len() - 1]),
            ..Model::default()
        };
        Self {
            model,
            api: Api::new(base),
            new_room: TextEdit::new(""),
            composer: TextEdit::new(""),
            outbox,
            inbox,
            waker: None,
            prefs,
        }
    }
}

impl State {
    fn deliver(outbox: &Sender<Msg>, waker: Option<&Waker>, msg: Msg) -> bool {
        let delivered = outbox.send(msg).is_ok();
        if let Some(wake) = waker {
            wake();
        }
        delivered
    }

    fn run(&mut self, cmds: Vec<Cmd>) {
        for cmd in cmds {
            let saved = match cmd {
                Cmd::SaveAppearance(appearance) => Some(self.prefs.set(APPEARANCE, &appearance)),
                Cmd::SaveZoom(zoom) => Some(self.prefs.set(ZOOM, &zoom)),
                _ => None,
            };
            if let Some(result) = saved {
                if let Err(err) = result {
                    self.model.notice = Some(format!("couldn't save your settings: {err}"));
                }
                continue;
            }
            let (api, outbox, waker) = (self.api.clone(), self.outbox.clone(), self.waker.clone());
            std::thread::spawn(move || {
                let msg = match cmd {
                    Cmd::LoadThread(room) => Msg::ThreadLoaded(room.clone(), api.messages(&room)),
                    Cmd::CreateRoom(name) => Msg::RoomCreated(api.create_room(&name)),
                    Cmd::Send(room, body) => Msg::Sent(api.send(&room, &body)),
                    Cmd::SaveAppearance(_) | Cmd::SaveZoom(_) => return,
                };
                Self::deliver(&outbox, waker.as_ref(), msg);
            });
        }
    }

    fn connect(&self) {
        let (api, outbox, waker) = (self.api.clone(), self.outbox.clone(), self.waker.clone());
        std::thread::spawn(move || {
            for attempt in 1.. {
                if !Self::deliver(&outbox, waker.as_ref(), Msg::Reconnecting { attempt }) {
                    return;
                }
                let down = api.stream_events(|event| {
                    Self::deliver(&outbox, waker.as_ref(), Msg::Event(event));
                });
                if !Self::deliver(&outbox, waker.as_ref(), Msg::StreamDown(down)) {
                    return;
                }
                std::thread::sleep(Duration::from_secs(u64::from(attempt.min(5))));
            }
        });
    }
}

impl Host for State {
    fn dispatch(&mut self, intent: Intent) -> bool {
        let cmds = self.model.intent(intent);
        let issued = !cmds.is_empty();
        self.run(cmds);
        issued
    }

    fn draft(&mut self, draft: Draft) -> &mut TextEdit {
        match draft {
            Draft::NewRoom => &mut self.new_room,
            Draft::Composer => &mut self.composer,
        }
    }
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let dark = match state.model.appearance {
        Appearance::Dark => true,
        Appearance::Light => false,
        Appearance::System => cx.system_dark(),
    };
    cx.zoom(state.model.zoom);
    let t = Theme::new(dark);
    let desk = feature_front_desk::front_desk::<State>(&t, &state.model, &state.composer);
    let shell = if cx.window_size().0 < NARROW_BELOW {
        col().w_full().h_full().padding(space::SM).child(desk)
    } else {
        row()
            .w_full()
            .h_full()
            .padding(space::SM)
            .gap(space::SM)
            .child(feature_rooms::rail::<State>(
                &t,
                &state.model,
                &state.new_room,
            ))
            .child(desk)
            .child(feature_right_panel::right_panel::<State>(&t, &state.model))
    };
    let mut layer = Vec::new();
    feature_settings::mount::<State>(&t, &state.model, &mut layer);
    ui::root(&t, shell, layer)
}

fn on_key(state: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    let intent = match ev.key {
        _ if ev.is_command(',') => Intent::ToggleSettings,
        _ if ev.is_command('=') || ev.is_command('+') => Intent::Zoom(1),
        _ if ev.is_command('-') => Intent::Zoom(-1),
        _ if ev.is_command('0') => Intent::Zoom(0),
        Key::Escape if state.model.settings_open => Intent::CloseSettings,
        _ => return false,
    };
    state.dispatch(intent);
    true
}

fn main() {
    let mut spec = AppSpec::new("Atelier", (1120.0, 720.0), State::default, view);
    spec.on_key = Some(on_key);
    spec.scenes = &[
        ("dark", |state| state.model.appearance = Appearance::Dark),
        ("light", |state| state.model.appearance = Appearance::Light),
        ("settings", |state| {
            state.model.appearance = Appearance::Light;
            state.model.settings_open = true;
        }),
    ];
    spec.setup = Some(|state: &mut State, waker| {
        state.waker = Some(waker);
        state.connect();
    });
    spec.poll = Some(|state: &mut State, _, _: &mut Tx| {
        let mut changed = false;
        while let Ok(msg) = state.inbox.try_recv() {
            let cmds = state.model.apply(msg);
            state.run(cmds);
            changed = true;
        }
        changed
    });
    rune::run(spec);
}
