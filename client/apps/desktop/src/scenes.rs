//! Offline inputs for Rune's interaction tests.
use super::*;
use client_core::{ConnectionState, RightPanelTab, SettingsTab, Thread};
use serde_json::{from_value, json};

#[allow(clippy::expect_used)] // Static scene data must match the wire format.
pub(super) fn workspace(state: &mut State, scene: &str) {
    let m = &mut state.model;
    m.appearance = Appearance::Dark;
    m.cloud = CloudState::SignedIn {
        email: "you@example.com".into(),
    };
    m.connection = ConnectionState::Online;
    m.profile.name = "Shounak".into();
    m.page = Page::Rooms;
    m.screen = Screen::Room;
    m.rooms = ["Personal", "Family", "Nutrition", "Office"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            from_value(json!({"id":name,"name":name,"createdAt":i,"purpose":(["Planning my week, meals and errands","School runs and weekend plans","Meals and protein","Work errands"][i]),"lastReply":(["Three dinners for ₹1,320…","3:15 or 3:30 for pickup?","Logged lunch, 620 kcal","Invoice reminder"][i]),"status":"ready"}))
                .expect("scene room")
        })
        .collect();
    let room = m.rooms[0].id.clone();
    m.selected = Some(room.clone());
    let body = "Three dinners for this week, ₹1,320 in total, under your ₹1,500 budget. Each serves two with leftovers for lunch.\n\n## Dinners\n\n- Mon · Chana masala with jeera rice · ₹420\n- Wed · Paneer bhurji wraps · ₹510\n- Fri · Vegetable khichdi with curd · ₹390\n\n## Shopping list\n\n- Chickpeas, 500 g\n- Paneer, 400 g\n- Moong dal, 250 g\n- Whole wheat wraps, 8\n- Curd, 400 g";
    let mut messages: Vec<client_core::Message> = from_value(json!([
        {"id":"q","roomId":"Personal","author":"you","createdAt":1,"body":"Plan three vegetarian dinners for this week. Keep it under ₹1,500. Also, how much protein is in 250 g of rice?"},
        {"id":"a","taskIds":["dinners","rice"],"roomId":"Personal","author":"front_desk","createdAt":2,"body":"About **6.8 g of protein** in 250 g of cooked rice.\n\nI've handed the dinners to a background task and will post the plan here."},
        {"id":"done","roomId":"Personal","author":"front_desk","createdAt":3,"body":"Your three dinners come to ₹1,320. The plan and a shopping list are in the document.","artifact":{"id":"plan","title":"Vegetarian dinners","body":body,"revision":1}}
    ])).expect("scene messages");
    let reply = messages[1].id.clone();
    if scene == "document-handoff" {
        messages[1].task_ids.clear();
        messages[1].body = "I'll save the dinner plan and shopping list.".into();
        messages[1].document_handoff = Some("plan".into());
        messages[1].reply_to = Some(messages[0].id.clone());
        messages[2].reply_to = Some(messages[0].id.clone());
        messages[0].body = "Keep it under ₹1,500.".into();
        messages.insert(0, from_value(json!({"id":"first","roomId":"Personal","author":"you","createdAt":0,"body":"Plan three vegetarian dinners for this week."})).expect("first message"));
    }
    let working = matches!(
        scene,
        "chat" | "quote" | "thinking" | "streaming" | "generating"
    );
    let status = match scene {
        "attention" => "needs_input",
        "offline" => "failed",
        _ if working => "working",
        _ => "done",
    };
    let tasks = [
        (
            "dinners",
            "Vegetarian dinners",
            status,
            if working {
                "Pricing three recipes…"
            } else {
                "Plan ready"
            },
        ),
        ("rice", "Rice protein", "done", "6.8 g in 250 g cooked rice"),
    ];
    m.subagents.insert(room.clone(), tasks.into_iter().map(|(id,name,status,summary)| from_value(json!({
        "id":id,"roomId":"Personal","name":name,"role":"assistant","task":name,"status":status,"summary":summary,"output":"","createdAt":1,"updatedAt":2
    })).expect("scene task")).collect());
    if working || scene == "attention" {
        messages.pop();
    }
    if matches!(scene, "thinking" | "streaming" | "generating") {
        m.rooms[0].status = client_core::RoomStatus::Working;
        messages.push(from_value(json!({"id":"followup","roomId":"Personal","author":"you","body":"Make one of them high in protein.","replyTo":"a","createdAt":4})).expect("scene quote"));
        if scene != "thinking" {
            m.streaming.insert(
                room.clone(),
                vec![client_core::StreamingMessage {
                    handoff: None,
                    id: from_value(json!("live")).expect("scene id"),
                    body: "I'll make the Wednesday dinner high in protein.".into(),
                    reply_to: None,
                }],
            );
        }
    }
    if scene == "offline" {
        m.connection = ConnectionState::Offline {
            reason: "Offline".into(),
        };
        messages[2].failed = true;
    }
    if scene == "updated"
        && let Some(doc) = &mut messages[2].artifact
    {
        doc.body = body.replace("Paneer", "Tofu");
        doc.revision = 2;
    }
    if scene == "table" {
        messages[2].artifact.as_mut().expect("table fixture document").body="## Weekly Layout\n\n| Day | Focus |\n| --- | --- |\n| Day 1 | Full Body A |\n| Day 2 | Rest or light walk |\n| Day 3 | Full Body B |\n\n## Day 1 • Full Body A\n\n| Exercise | Sets | Rest |\n| --- | ---: | ---: |\n| Squat or leg press | 3 × 6–10 | 2–3 min |\n| Bench press | 3 × 6–10 | 2 min |".into();
    }
    if scene == "no-room" {
        m.selected = None;
    }
    if scene == "empty-room" {
        messages.clear();
        m.rooms[0].onboarding = true;
        m.rooms[0].name = "New room".into();
    }
    m.threads.insert(
        room,
        if scene == "loading" {
            Thread::Loading
        } else {
            Thread::Ready(messages)
        },
    );
    match scene {
        "quote" => {
            m.intent(Intent::Reply(reply, None));
        }
        "table" | "document" | "editing" | "discard" | "changes" | "updated" | "updating" => {
            m.intent(Intent::OpenArtifact("plan".into()));
            if !matches!(scene, "table" | "document" | "updated") {
                m.intent(Intent::EditArtifact(body.replace("Paneer", "Tofu")));
            }
            if scene == "updating" {
                m.intent(Intent::Send("Use tofu instead.".into()));
            }
            if scene == "discard" {
                m.intent(Intent::RequestDiscard);
            }
            if scene == "changes" {
                m.agents_open = false;
            }
        }
        "doc-loading" | "doc-error" => {
            m.open_artifact = Some("missing".into());
            m.agents_open = true;
            if scene == "doc-loading" {
                m.threads.clear();
                m.threads.insert(m.rooms[0].id.clone(), Thread::Loading);
            }
        }
        "list" => m.agents_open = true,
        "widgets" => {
            m.agents_open = true;
            m.right_panel_tab = RightPanelTab::Widgets;
        }
        "rooms" => m.screen = Screen::Rooms,
        "login" | "busy" | "error" | "signup" => {
            m.page = Page::Account;
            if matches!(scene, "error" | "busy") {
                state.email = TextEdit::new("you@example.com");
                state.password = TextEdit::new("example123");
            }
            m.creating_account = scene == "signup";
            m.cloud = match scene {
                "busy" => CloudState::SigningIn,
                "error" => {
                    CloudState::Error("Couldn't sign in. Check your email and password.".into())
                }
                _ => CloudState::SignedOut,
            };
        }
        "no-key" | "general" | "profile" | "assistant" | "cloud" | "menu" | "signed-out" => {
            m.page = Page::Settings;
            if scene == "assistant" {
                m.ai_settings = Some(client_core::AiSettings {
                    provider: "openrouter".into(),
                    model: "".into(),
                    api_key_configured: true,
                    api_key_preview: "••••1234".into(),
                });
            }
            m.settings_menu = scene == "menu";
            if scene == "signed-out" {
                m.cloud = CloudState::SignedOut;
            }
            m.settings_tab = match scene {
                "profile" => SettingsTab::Profile,
                "assistant" | "no-key" => SettingsTab::Assistant,
                "cloud" | "signed-out" => SettingsTab::Cloud,
                _ => SettingsTab::General,
            };
        }
        _ => {}
    }
    state.composer_room = state.model.selected.clone();
    state.sync_document();
}
