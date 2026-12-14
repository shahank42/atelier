#![forbid(unsafe_code)]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use client_core::{Api, Cmd, Intent, Model, Msg};
use rune::{AppSpec, Cx, El, TextEdit, Tx, Waker, col, row};
use ui::{Draft, Host};

const NARROW_BELOW: f32 = 760.0;

struct State {
    model: Model,
    api: Api,
    new_room: TextEdit,
    composer: TextEdit,
    outbox: Sender<Msg>,
    inbox: Receiver<Msg>,
    waker: Option<Waker>,
}

impl Default for State {
    fn default() -> Self {
        let (outbox, inbox) = channel();
        let base =
            std::env::var("ATELIER_API").unwrap_or_else(|_| "http://127.0.0.1:4319".to_owned());
        Self {
            model: Model::default(),
            api: Api::new(base),
            new_room: TextEdit::new(""),
            composer: TextEdit::new(""),
            outbox,
            inbox,
            waker: None,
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

    fn run(&self, cmds: Vec<Cmd>) {
        for cmd in cmds {
            let (api, outbox, waker) = (self.api.clone(), self.outbox.clone(), self.waker.clone());
            std::thread::spawn(move || {
                let msg = match cmd {
                    Cmd::LoadThread(room) => Msg::ThreadLoaded(room.clone(), api.messages(&room)),
                    Cmd::CreateRoom(name) => Msg::RoomCreated(api.create_room(&name)),
                    Cmd::Send(room, body) => Msg::Sent(api.send(&room, &body)),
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
    let desk = feature_front_desk::front_desk::<State>(&state.model, &state.composer);
    if cx.window_size().0 < NARROW_BELOW {
        return col().w_full().h_full().child(desk);
    }
    row()
        .w_full()
        .h_full()
        .child(feature_rooms::rail::<State>(&state.model, &state.new_room))
        .child(desk)
        .child(feature_right_panel::right_panel::<State>(&state.model))
}

fn main() {
    let mut spec = AppSpec::new("Atelier", (1120.0, 720.0), State::default, view);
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
