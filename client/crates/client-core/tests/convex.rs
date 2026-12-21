use client_core::{CloudClient, CloudCmd, CloudMsg, Cmd, Msg, ServerEvent};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

fn next(inbox: &Receiver<Msg>) -> Result<Msg, Box<dyn std::error::Error>> {
    loop {
        match inbox.recv_timeout(Duration::from_secs(15))? {
            Msg::Cloud(CloudMsg::Workspace(msg))
                if matches!(*msg, Msg::Event(ServerEvent::Connected { .. })) =>
            {
                return Ok(*msg);
            }
            Msg::Cloud(CloudMsg::Problem(reason) | CloudMsg::SignInFailed(reason)) => {
                panic!("{reason}")
            }
            _ => {}
        }
    }
}

#[test]
#[ignore = "creates a test user on a Convex development deployment"]
fn independent_devices_share_rooms() -> Result<(), Box<dyn std::error::Error>> {
    let deployment = std::env::var("CONVEX_DEPLOYMENT")?;
    let name = deployment
        .strip_prefix("dev:")
        .ok_or("Expected a development deployment")?;
    let url = std::env::var("CONVEX_URL")?;
    assert_eq!(url, format!("https://{name}.convex.cloud"));
    let email = format!("{}@example.com", uuid::Uuid::new_v4());
    let password = uuid::Uuid::new_v4().to_string();
    let login = |create| -> Result<_, Box<dyn std::error::Error>> {
        let (send, receive) = channel();
        let client = CloudClient::new(Some(url.clone()), send, || {});
        client.send(CloudCmd::SignIn {
            email: email.clone(),
            password: password.clone(),
            create,
        });
        assert!(
            matches!(next(&receive)?,Msg::Event(ServerEvent::Connected{rooms}) if rooms.is_empty())
        );
        Ok((client, receive))
    };
    let (first, _first_inbox) = login(true)?;
    let (_second, second_inbox) = login(false)?;
    first.send(CloudCmd::Workspace(Box::new(Cmd::CreateRoom {
        name: "Plans".into(),
        purpose: "Trip".into(),
    })));
    let update = next(&second_inbox)?;
    assert!(
        matches!(&update,Msg::Event(ServerEvent::Connected{rooms}) if rooms.len()==1 && rooms[0].name=="Plans"),
        "{update:?}"
    );
    first.send(CloudCmd::UpdateProfile {
        name: "Sam".into(),
        avatar_url: String::new(),
    });
    first.send(CloudCmd::Workspace(Box::new(Cmd::SaveAiSettings {
        model: Some("gemini-3.1-flash-lite".into()),
        api_key: None,
        clear_api_key: false,
    })));
    let mut profile_seen = false;
    let mut settings_seen = false;
    while !profile_seen || !settings_seen {
        match second_inbox.recv_timeout(Duration::from_secs(15))? {
            Msg::Cloud(CloudMsg::Profile(profile)) => profile_seen = profile.name == "Sam",
            Msg::Cloud(CloudMsg::Workspace(msg)) => {
                if let Msg::AiSettingsLoaded(result) = *msg {
                    let settings = result.expect("settings subscription");
                    settings_seen =
                        settings.model == "gemini-3.1-flash-lite" && settings.provider == "google";
                }
            }
            _ => {}
        }
    }
    Ok(())
}
