#![forbid(unsafe_code)]

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use client_core::{
    Api, Appearance, CloudClient, CloudState, Cmd, Computer, Intent, Link, Model, Msg, NewRoom,
    Notification, Page, Patience, Profile, Screen, Session, SizeClass, Wait, ZOOM_LEVELS,
    configured_url, fetch_bytes, size_class,
};
use rune::prefs::Prefs;
use rune::{
    AppSpec, Cx, El, Image, ImageCache, Key, KeyEvent, Pixels, TextEdit, Tx, Waker, col, el, row,
};
use ui::{
    Draft, Host, Theme, animated_main_slot, collapsible_rail, resize_handle, size, space,
    toast_notice,
};

const APPEARANCE: &str = "appearance";
const DISMISSALS: &str = "dismissed_tasks";
const ZOOM: &str = "zoom";
const RAIL_WIDTH: &str = "rail_width";
const PANEL_WIDTH: &str = "panel_width";
const CLOUD: &str = "cloud";
const PROFILE: &str = "profile";

pub struct State {
    model: Model,
    api: Api,
    /// This computer's API address, to go back to.
    local: String,
    idea: TextEdit,
    composer: TextEdit,
    composer_room: Option<client_core::RoomId>,
    saved_composers: std::collections::HashMap<client_core::RoomId, TextEdit>,
    email: TextEdit,
    password: TextEdit,
    ai_api_key: TextEdit,
    ai_model: TextEdit,
    profile_name: TextEdit,
    profile_avatar: TextEdit,
    images: Option<ImageCache>,
    avatar_image: Option<Image>,
    avatar_loaded_url: String,
    avatar_outbox: Sender<(String, Vec<u8>)>,
    avatar_inbox: Receiver<(String, Vec<u8>)>,
    outbox: Sender<Msg>,
    inbox: Receiver<Msg>,
    waker: Option<Waker>,
    prefs: Prefs,
    cloud: CloudClient,
    /// Bumped each time the window switches computer; a stream from an older generation goes quiet.
    generation: Arc<AtomicU64>,
    /// The size class the last frame laid out at, read by Escape handling (which gets no `Cx`).
    size: Cell<SizeClass>,
    /// Phone: how far the chat is pushed right to show the sidebar, live under the finger.
    push: rune::Live<[f32; 2]>,
    /// The resting push the last frame asked for, so a frame only springs when it changes.
    push_rest: Cell<f32>,
    /// The phone drag's last move (dx, when) and its speed in points per millisecond.
    push_track: std::rc::Rc<Cell<(f32, std::time::Instant, f32)>>,
}

impl Default for State {
    fn default() -> Self {
        let (outbox, inbox) = channel();
        let (avatar_outbox, avatar_inbox) = channel();
        let base =
            std::env::var("ATELIER_API").unwrap_or_else(|_| "http://127.0.0.1:4319".to_owned());
        let prefs =
            std::env::var("ATELIER_PREFS").map_or_else(|_| Prefs::open("atelier"), Prefs::at);
        let profile: Profile = prefs.get(PROFILE).unwrap_or_default();
        let mut model = Model {
            dismissed: prefs.get(DISMISSALS).unwrap_or_default(),
            appearance: prefs.get(APPEARANCE).unwrap_or_default(),
            zoom: prefs
                .get::<f32>(ZOOM)
                .unwrap_or(1.0)
                .clamp(ZOOM_LEVELS[0], ZOOM_LEVELS[ZOOM_LEVELS.len() - 1]),
            profile: profile.clone(),
            ..Model::default()
        };
        model.set_cloud_configured(configured_url().is_some());
        // The model clamps saved widths to its ranges; the command it returns is not saved again.
        model.intent(Intent::ResizeRail(
            prefs.get(RAIL_WIDTH).unwrap_or(model.rail_width),
        ));
        model.intent(Intent::ResizePanel(
            prefs.get(PANEL_WIDTH).unwrap_or(model.panel_width),
        ));
        Self {
            model,
            api: Api::new(base.clone()),
            local: base.clone(),
            idea: TextEdit::new(""),
            composer: TextEdit::new(""),
            composer_room: None,
            saved_composers: Default::default(),
            email: TextEdit::new(""),
            password: TextEdit::new(""),
            ai_api_key: TextEdit::new(""),
            ai_model: TextEdit::new(""),
            profile_name: TextEdit::new(&profile.name),
            profile_avatar: TextEdit::new(&profile.avatar_url),
            images: None,
            avatar_image: None,
            avatar_loaded_url: String::new(),
            avatar_outbox,
            avatar_inbox,
            // Replaced in setup, once the waker exists; with no address it does nothing.
            cloud: CloudClient::new(None, base, outbox.clone(), || {}),
            outbox,
            inbox,
            waker: None,
            prefs,
            generation: Arc::new(AtomicU64::new(0)),
            size: Cell::new(SizeClass::Expanded),
            push: rune::Live::new([0.0, 0.0]),
            push_rest: Cell::new(f32::NAN),
            push_track: std::rc::Rc::new(Cell::new((0.0, std::time::Instant::now(), 0.0))),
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
        if cmds.iter().any(|c| matches!(c, Cmd::Reconnect(..))) {
            self.saved_composers.clear();
            self.composer_room = None;
            self.composer = TextEdit::new("");
        }
        if self.composer_room != self.model.selected {
            let next = self
                .model
                .selected
                .as_ref()
                .and_then(|id| self.saved_composers.remove(id))
                .unwrap_or_else(|| TextEdit::new(""));
            let previous = std::mem::replace(&mut self.composer, next);
            if let Some(room) = self.composer_room.take() {
                self.saved_composers.insert(room, previous);
            }
            self.composer_room = self.model.selected.clone();
            self.saved_composers
                .retain(|id, _| self.model.rooms.iter().any(|r| &r.id == id));
        }
        if self.model.page == Page::Rooms
            && (self.size.get() == SizeClass::Expanded || self.model.agents_open)
        {
            self.model.mark_seen();
        }
        if let Some(wait) = self.model.track_reply() {
            self.time_reply(wait);
        }
        for cmd in cmds {
            let Some(cmd) = self.local(cmd) else {
                continue;
            };
            let (api, outbox, waker) = (self.api.clone(), self.outbox.clone(), self.waker.clone());
            let generation = self.generation.load(Ordering::SeqCst);
            std::thread::spawn(move || {
                let msg = match cmd {
                    Cmd::LoadThread(room) => Msg::ThreadLoaded(room.clone(), api.messages(&room)),
                    Cmd::LoadSubagents(room) => {
                        Msg::SubagentsLoaded(room.clone(), api.subagents(&room))
                    }
                    Cmd::LoadAiSettings => Msg::AiSettingsLoaded(api.ai_settings()),
                    Cmd::SaveAiSettings {
                        api_key,
                        clear_api_key,
                        model,
                    } => Msg::AiSettingsSaved(api.update_ai_settings(
                        api_key.as_deref(),
                        clear_api_key,
                        model.as_deref(),
                    )),
                    Cmd::DraftRoom(idea) => Msg::RoomDrafted(api.draft_room(&idea)),
                    Cmd::CreateRoom { name, purpose } => {
                        Msg::RoomCreated(api.create_room(&name, &purpose))
                    }
                    Cmd::CreateOnboardingRoom => Msg::RoomCreated(api.create_onboarding_room()),
                    Cmd::Send(room, body) => {
                        Msg::Sent(body.request_id.clone(), api.send(&room, &body))
                    }
                    Cmd::PinRoom(room, pinned) => Msg::RoomPinned(api.pin_room(&room, pinned)),
                    Cmd::DeleteRoom(room) => Msg::RoomDeleted(room.clone(), api.delete_room(&room)),
                    Cmd::SaveAppearance(_)
                    | Cmd::SaveDismissals
                    | Cmd::SaveZoom(_)
                    | Cmd::SaveLayout(..)
                    | Cmd::SaveProfile(_)
                    | Cmd::ResetNewRoom
                    | Cmd::Cloud(_)
                    | Cmd::SaveSession(_)
                    | Cmd::Reconnect(..)
                    | Cmd::Relink(_) => return,
                };
                Self::deliver(
                    &outbox,
                    waker.as_ref(),
                    Msg::Reply(generation, Box::new(msg)),
                );
            });
        }
    }

    /// Reports when an awaited reply has become slow. The model ignores reports for old waits.
    fn time_reply(&self, wait: Wait) {
        // "slow,very slow" in milliseconds; the screenshot gallery shortens them.
        let after = std::env::var("ATELIER_REPLY_WAIT_MS").ok();
        let (slow, very_slow) = after
            .as_deref()
            .and_then(|v| v.split_once(','))
            .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
            .unwrap_or((8_000, 30_000));
        let (outbox, waker) = (self.outbox.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let start = Instant::now();
            for (ms, patience) in [(slow, Patience::Slow), (very_slow, Patience::VerySlow)] {
                std::thread::sleep(Duration::from_millis(ms).saturating_sub(start.elapsed()));
                Self::deliver(&outbox, waker.as_ref(), Msg::Waited(wait.clone(), patience));
            }
        });
    }

    /// Cmds this app answers itself, leaving the ones that need the server.
    fn local(&mut self, cmd: Cmd) -> Option<Cmd> {
        if let Cmd::Cloud(_) | Cmd::SaveSession(_) | Cmd::Reconnect(..) | Cmd::Relink(_) = cmd {
            self.account(cmd);
            return None;
        }
        let saved = match &cmd {
            Cmd::SaveAppearance(appearance) => Some(self.prefs.set(APPEARANCE, appearance)),
            Cmd::SaveDismissals => Some(self.prefs.set(DISMISSALS, &self.model.dismissed)),
            Cmd::SaveZoom(zoom) => Some(self.prefs.set(ZOOM, zoom)),
            Cmd::SaveLayout(rail, panel) => Some(
                self.prefs
                    .set(RAIL_WIDTH, rail)
                    .and_then(|()| self.prefs.set(PANEL_WIDTH, panel)),
            ),
            Cmd::SaveProfile(profile) => {
                if self.profile_name.text != profile.name {
                    self.profile_name = TextEdit::new(&profile.name);
                }
                if self.profile_avatar.text != profile.avatar_url {
                    self.profile_avatar = TextEdit::new(&profile.avatar_url);
                }
                self.sync_avatar();
                Some(self.prefs.set(PROFILE, profile))
            }
            _ => None,
        };
        if let Some(result) = saved {
            if let Err(err) = result {
                self.model.notice = Some(format!("couldn't save your settings: {err}"));
            }
            return None;
        }
        match cmd {
            Cmd::ResetNewRoom => {
                self.idea = TextEdit::new("");
                None
            }
            other => Some(other),
        }
    }

    /// Account commands: the cloud worker, the saved session and the switch between computers.
    fn account(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Cloud(cmd) => self.cloud.send(cmd),
            Cmd::SaveSession(session) => {
                let saved = match session {
                    Some(session) => self.prefs.set(CLOUD, &session),
                    None => self.prefs.remove(CLOUD),
                };
                if let Err(err) = saved {
                    self.model.notice = Some(format!("couldn't save your settings: {err}"));
                }
            }
            Cmd::Reconnect(generation, link) => self.reconnect(generation, link),
            Cmd::Relink(link) => self.api.relink(&link),
            _ => {}
        }
    }

    /// Points the API at a remote computer's tunnel, or back at this one, and streams from it.
    /// The model picked the generation; the older stream sees it has moved on and goes quiet.
    fn reconnect(&mut self, generation: u64, link: Option<Link>) {
        self.generation.store(generation, Ordering::SeqCst);
        self.api = match link {
            Some(link) => Api::new(link.base).with_token(Some(link.token)),
            None => Api::new(self.local.clone()),
        };
        self.connect_generation(generation);
    }

    fn connect(&self) {
        self.connect_generation(self.generation.load(Ordering::SeqCst));
    }

    /// Loads or clears the user's profile picture whenever `model.profile.avatar_url` changes.
    fn sync_avatar(&mut self) {
        let url = self.model.profile.avatar_url.trim().to_owned();
        if url == self.avatar_loaded_url {
            return;
        }
        self.avatar_loaded_url = url.clone();
        if url.is_empty() {
            self.avatar_image = None;
            return;
        }
        if url.starts_with("http://") || url.starts_with("https://") {
            let outbox = self.avatar_outbox.clone();
            let waker = self.waker.clone();
            std::thread::spawn(move || {
                if let Some(bytes) = fetch_bytes(&url) {
                    let _ = outbox.send((url, bytes));
                    if let Some(wake) = waker {
                        wake();
                    }
                }
            });
        } else if let Some(cache) = &self.images {
            self.avatar_image = Some(cache.url(&url, 80.0, 2.0));
        }
    }

    fn connect_generation(&self, generation: u64) {
        let current = Arc::clone(&self.generation);
        let live = move || current.load(Ordering::SeqCst) == generation;
        let (api, outbox, waker) = (self.api.clone(), self.outbox.clone(), self.waker.clone());
        std::thread::spawn(move || {
            for attempt in 1.. {
                let reconnecting = Msg::Reconnecting {
                    generation,
                    attempt,
                };
                if !live() || !Self::deliver(&outbox, waker.as_ref(), reconnecting) {
                    return;
                }
                let down = api.stream_events(|event| {
                    if live() {
                        Self::deliver(&outbox, waker.as_ref(), Msg::Event(generation, event));
                    }
                });
                if !live()
                    || !Self::deliver(&outbox, waker.as_ref(), Msg::StreamDown(generation, down))
                {
                    return;
                }
                std::thread::sleep(Duration::from_secs(u64::from(attempt.min(5))));
            }
        });
    }
}

impl Host for State {
    fn model(&self) -> &Model {
        &self.model
    }

    fn dispatch(&mut self, intent: Intent) -> bool {
        let cmds = self.model.intent(intent);
        let issued = !cmds.is_empty();
        self.run(cmds);
        issued
    }

    fn draft(&mut self, draft: Draft) -> &mut TextEdit {
        match draft {
            Draft::RoomIdea => &mut self.idea,
            Draft::Composer => &mut self.composer,
            Draft::Email => &mut self.email,
            Draft::Password => &mut self.password,
            Draft::AiApiKey => &mut self.ai_api_key,
            Draft::AiModel => &mut self.ai_model,
            Draft::ProfileName => &mut self.profile_name,
            Draft::ProfileAvatar => &mut self.profile_avatar,
        }
    }

    fn user_avatar(&self) -> Option<&Pixels> {
        self.avatar_image
            .as_ref()
            .filter(|img| img.is_ready())
            .map(Image::pixels)
    }
}

/// The room rail, in its own animated collapsible column at the effective width (clamped to window
/// size so the chat pane always keeps breathing room).
fn rail_column(state: &State, t: &Theme, width: f32, layer: &mut Vec<El>) -> El {
    collapsible_rail(
        state.model.rail_open,
        width,
        feature_rooms::rail::<State>(t, &state.model, state.user_avatar(), layer),
    )
}

/// The right panel, in its own column that shrinks gracefully on narrow windows without getting
/// squished by wide chat content.
fn panel_column(state: &State, t: &Theme, width: f32) -> El {
    col()
        .key("panel-slot")
        .w(width)
        .shrink_by(0.0)
        .h_full()
        .min_h(0.0)
        .child(feature_right_panel::right_panel::<State>(t, &state.model))
}

fn rail_handle(t: &Theme, width: f32) -> El {
    resize_handle::<State>(t, "rail-resize", width, 1.0, Intent::ResizeRail)
}

fn panel_handle(t: &Theme, width: f32) -> El {
    resize_handle::<State>(t, "panel-resize", width, -1.0, Intent::ResizePanel)
}

/// The page that replaces the rooms: Atelier Cloud account. Settings is a modal dialog.
fn full_page(state: &State, t: &Theme, size: SizeClass) -> Option<El> {
    match state.model.page {
        Page::Rooms | Page::Settings => None,
        Page::Account => Some(feature_account::page::<State>(
            t,
            &state.model,
            size,
            &state.email,
            &state.password,
        )),
    }
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let dark = match state.model.appearance {
        Appearance::Dark => true,
        Appearance::Light => false,
        Appearance::System => cx.system_dark(),
    };
    cx.zoom(state.model.zoom);
    ui::set_reduced_motion(cx.system_reduced_motion());
    let (width, _) = cx.window_size();
    let size = size_class(width);
    state.size.set(size);
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());
    let t = Theme::new(dark, size).with_safe_area([top, right, bottom, left]);
    let mut layer = Vec::new();
    let page = full_page(state, &t, size);
    let rooms = state.model.page == Page::Rooms;
    let shell = if size == SizeClass::Compact {
        match page {
            Some(page) => col().w_full().h_full().min_h(0.0).child(page),
            None => phone_shell(state, &t, width, &mut layer),
        }
    } else {
        let eff_rail_w = state.model.rail_width.min((width - 420.0).max(180.0));
        let rail_taken = if state.model.rail_open {
            eff_rail_w
        } else {
            size::RAIL_COLLAPSED
        };
        let eff_panel_w = state
            .model
            .panel_width
            .min((width - rail_taken - 260.0).max(200.0));
        let mut shell = row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(rail_column(state, &t, eff_rail_w, &mut layer))
            .child(rail_handle(&t, rail_taken));
        match page {
            Some(page) => shell.child(page),
            None => {
                shell = shell.child(animated_main_slot(
                    &t,
                    feature_front_desk::front_desk::<State>(
                        &t,
                        &state.model,
                        &state.composer,
                        size,
                    ),
                ));
                if size == SizeClass::Expanded {
                    shell = shell
                        .child(panel_handle(&t, eff_panel_w))
                        .child(panel_column(state, &t, eff_panel_w));
                }
                shell
            }
        }
    };
    // Compact screens run edge to edge and keep only the system insets; wider layouts keep their gutter.
    let pad = if size == SizeClass::Compact {
        0.0
    } else {
        space::SM
    };
    let shell = shell
        .pt(pad + top)
        .pr(pad + right)
        .pb(pad + bottom)
        .pl(pad + left);
    if rooms && size != SizeClass::Expanded {
        feature_right_panel::right_panel_sheet::<State>(&t, &state.model, &mut layer);
    }
    feature_settings::mount::<State>(
        &t,
        &state.model,
        size,
        feature_settings::SettingsDrafts {
            api_key: &state.ai_api_key,
            ai_model: &state.ai_model,
            profile_name: &state.profile_name,
            profile_avatar: &state.profile_avatar,
            user_avatar: state.user_avatar(),
        },
        &mut layer,
    );
    if let Some(notice) = &state.model.notice {
        toast_notice::<State>(&t, notice, Intent::DismissNotice, &mut layer);
    }
    ui::root(&t, shell, layer)
}

/// Phones: the chat is home. Swiping right (or the room tile) pushes it aside to reveal the
/// sidebar beneath, old Discord style; the chat keeps a rounded sliver at the right edge.
fn phone_shell(state: &State, t: &Theme, width: f32, layer: &mut Vec<El>) -> El {
    let chat = feature_front_desk::front_desk::<State>(
        t,
        &state.model,
        &state.composer,
        SizeClass::Compact,
    );
    let sidebar_w = (width - 56.0).max(240.0);
    let pushed = state.model.screen == Screen::Rooms;
    let rest = if pushed { sidebar_w } else { 0.0 };
    // Spring to the new resting place only when it changes; drags move it directly.
    if state.push_rest.get() != rest {
        if state.push_rest.get().is_nan() {
            state.push.snap([rest, 0.0]);
        } else {
            state.push.set([rest, 0.0]);
        }
        state.push_rest.set(rest);
    }
    let live = state.push.clone();
    let track = state.push_track.clone();
    let back = state.model.selected.clone();
    // The chat is a rounded card on phones whenever it can move, so no square edge shows mid-drag.
    let content = col().w_full().h_full().min_h(0.0);
    let surface = ui::pushed_panel(
        t,
        if pushed { content.inert() } else { content }.child(chat),
    );
    let mut front = col()
        .key("pushed-chat")
        .w_full()
        .h_full()
        .min_h(0.0)
        .live_offset(state.push.smooth_with(ui::ease()))
        .touch_drag_axis(true)
        .claims_drag_axis(true)
        .drag_threshold(10.0)
        .on_drag::<State>(move |host, d, tx| {
            let from = if host.model.screen == Screen::Rooms {
                sidebar_w
            } else {
                0.0
            };
            let raw = from + d.dx;
            // Past either end it resists, as swipe-to-reply does, instead of stopping dead.
            let x = if raw < 0.0 {
                -24.0 * (1.0 - (raw / 24.0).exp())
            } else if raw > sidebar_w {
                sidebar_w + 24.0 * (1.0 - (-(raw - sidebar_w) / 24.0).exp())
            } else {
                raw
            };
            // Release speed in points per millisecond, from the last two moves.
            let now = std::time::Instant::now();
            let (last_x, last_t, speed) = track.get();
            let ms = now.duration_since(last_t).as_secs_f32() * 1000.0;
            let speed = if d.phase == rune::Phase::Down || ms <= 0.0 || ms > 80.0 {
                if d.phase == rune::Phase::Down {
                    0.0
                } else {
                    speed
                }
            } else {
                (d.dx - last_x) / ms
            };
            track.set((d.dx, now, speed));
            if d.phase != rune::Phase::Up {
                live.snap([x, 0.0]);
                tx.live_only();
                return;
            }
            // A flick (over 0.11 pt/ms) wins; otherwise past a third of the width opens.
            let open = !d.cancelled()
                && if speed.abs() > 0.11 {
                    speed > 0.0
                } else {
                    x > sidebar_w / 3.0
                };
            live.set_with_velocity(
                [if open { sidebar_w } else { 0.0 }, 0.0],
                [speed * 1000.0, 0.0],
            );
            match (open, host.model.selected.clone()) {
                (true, _) if host.model.screen == Screen::Room => {
                    host.dispatch(Intent::ShowRooms);
                }
                (false, Some(room)) if host.model.screen == Screen::Rooms => {
                    host.dispatch(Intent::SelectRoom(room));
                }
                _ => tx.live_only(),
            }
        })
        .child(surface);
    if pushed {
        front = front
            .label("Back to the chat")
            .py(space::SM)
            .on_press(move |host: &mut State| {
                if let Some(room) = back.clone() {
                    host.dispatch(Intent::SelectRoom(room));
                }
            });
    }
    el().w_full()
        .h_full()
        .min_h(0.0)
        .clip_rounded(0.0)
        .child(
            col()
                .absolute(0.0, 0.0)
                .w(sidebar_w)
                .h_full()
                .min_h(0.0)
                .child(feature_rooms::rooms_screen::<State>(
                    t,
                    &state.model,
                    state.user_avatar(),
                    layer,
                )),
        )
        .child(front)
}

/// What Escape closes first. Android Back reaches the app as Escape, so this is also the Back order:
/// menus and sheets, then Settings, then the room back to the rooms list on phones.
fn back_intent(model: &Model, size: SizeClass) -> Option<Intent> {
    if model.menu.is_some() {
        return Some(Intent::SetMenu(None));
    }
    if model.room_menu.is_some() {
        return Some(Intent::CloseRoomMenu);
    }
    if !matches!(model.new_room, NewRoom::Closed) {
        return Some(Intent::CloseNewRoom);
    }
    if model.confirm_delete.is_some() {
        return Some(Intent::CancelDeleteRoom);
    }
    if size != SizeClass::Expanded && model.agents_open {
        return Some(Intent::ToggleAgents);
    }
    if model.page == Page::Account {
        return Some(Intent::CloseAccount);
    }
    if model.page == Page::Settings {
        return Some(Intent::CloseSettings);
    }
    if model
        .references()
        .is_some_and(|draft| draft.reply_to.is_some())
    {
        return Some(Intent::ClearReply);
    }
    if size == SizeClass::Compact && model.screen == Screen::Room {
        return Some(Intent::ShowRooms);
    }
    None
}

fn on_key(state: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    let intent = match ev.key {
        _ if ev.is_command(',') && state.model.page == Page::Settings => Intent::CloseSettings,
        _ if ev.is_command(',') => Intent::OpenSettings,
        _ if ev.is_command('n') => Intent::OpenNewRoom,
        _ if ev.is_command('b') => Intent::ToggleRail,
        _ if ev.is_command('=') || ev.is_command('+') => Intent::Zoom(1),
        _ if ev.is_command('-') => Intent::Zoom(-1),
        _ if ev.is_command('0') => Intent::Zoom(0),
        Key::Escape => match back_intent(&state.model, state.size.get()) {
            Some(intent) => intent,
            None => return false,
        },
        _ => return false,
    };
    state.dispatch(intent);
    true
}

/// The whole app, shared by the desktop binary and the Android library.
pub fn spec() -> AppSpec<State> {
    let mut spec = AppSpec::new("Atelier", (1120.0, 720.0), State::default, view);
    spec.on_key = Some(on_key);
    spec.scenes = &[
        ("dark", |state| state.model.appearance = Appearance::Dark),
        ("light", |state| state.model.appearance = Appearance::Light),
        ("settings", |state| {
            state.model.appearance = Appearance::Light;
            state.model.page = Page::Settings;
        }),
        ("new-room", |state| {
            state.model.appearance = Appearance::Light;
            state.model.new_room = NewRoom::Describing { error: None };
        }),
        ("phone-rooms", |state| {
            state.model.appearance = Appearance::Light;
            state.model.screen = Screen::Rooms;
        }),
        ("phone-room", |state| {
            state.model.appearance = Appearance::Light;
            state.model.screen = Screen::Room;
        }),
        ("dark-phone-rooms", |state| {
            state.model.appearance = Appearance::Dark;
            state.model.screen = Screen::Rooms;
        }),
        ("dark-phone-room", |state| {
            state.model.appearance = Appearance::Dark;
            state.model.screen = Screen::Room;
        }),
        ("account", |state| {
            state.model.appearance = Appearance::Light;
            state.model.set_cloud_configured(true);
            state.model.page = Page::Account;
        }),
        ("account-signed-in", |state| {
            state.model.appearance = Appearance::Light;
            state.model.set_cloud_configured(true);
            state.model.cloud = CloudState::SignedIn {
                email: "sam@example.com".to_owned(),
            };
            state.model.computers = vec![
                Computer {
                    id: "n1".to_owned(),
                    name: "Studio Mac".to_owned(),
                    online: true,
                    active_tasks: 2,
                },
                Computer {
                    id: "n2".to_owned(),
                    name: "Kitchen PC".to_owned(),
                    online: false,
                    active_tasks: 0,
                },
            ];
            state.model.notifications = vec![Notification {
                id: "n-1".to_owned(),
                title: "Garden is ready".to_owned(),
                body: "Plant tomatoes in May".to_owned(),
                unread: true,
            }];
            state.model.page = Page::Account;
        }),
    ];
    spec.setup = Some(|state: &mut State, waker| {
        let wake = waker.clone();
        let img_wake = waker.clone();
        let local = state.local.clone();
        state.images = Some(ImageCache::new(img_wake));
        state.cloud = CloudClient::new(configured_url(), local, state.outbox.clone(), move || {
            wake()
        });
        state.waker = Some(waker);
        state.sync_avatar();
        state.connect();
        // A saved session signs back in; nothing touches the network without one.
        if let Some(session) = state.prefs.get::<Session>(CLOUD) {
            state.dispatch(Intent::RestoreSession(session));
        }
    });
    spec.poll = Some(|state: &mut State, _, _: &mut Tx| {
        let mut changed = false;
        while let Ok(msg) = state.inbox.try_recv() {
            let cmds = state.model.apply(msg);
            state.run(cmds);
            changed = true;
        }
        while let Ok((url, bytes)) = state.avatar_inbox.try_recv() {
            if url == state.avatar_loaded_url
                && let Some(cache) = &state.images
            {
                state.avatar_image = Some(cache.load(bytes));
                changed = true;
            }
        }
        changed
    });
    spec
}
