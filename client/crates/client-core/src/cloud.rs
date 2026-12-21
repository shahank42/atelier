//! Authenticated Atelier threads, profile and notifications.
//! Convex's client runs on its own thread with a small tokio runtime; results reach the app as `Msg`s.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use convex::{
    AuthTokenFetcher, AuthenticationToken, ConvexClient, FunctionResult, QuerySubscription, Value,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::state::Msg;
use crate::{ApiError, Cmd, RoomId, ServerEvent, Submission};

const UNREACHABLE: &str = "Couldn't reach Atelier Cloud.";
const SIGN_IN_FAILED: &str = "Couldn't sign in. Check your email and password.";
/// What the app keeps so it can sign back in on the next launch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub email: String,
    pub refresh_token: String,
}

/// The signed-in user’s current profile from Convex.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub avatar_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub unread: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CloudCmd {
    Workspace(Box<Cmd>),
    SignIn {
        email: String,
        password: String,
        create: bool,
    },
    Restore(Session),
    SignOut,
    /// Updates the signed-in user's display name and profile picture URL in Convex.
    UpdateProfile {
        name: String,
        avatar_url: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CloudMsg {
    Workspace(Box<Msg>),
    SignedIn(Session),
    SignInFailed(String),
    /// The saved session was refused; it is forgotten.
    RestoreFailed,
    /// The token was renewed; the app saves the new refresh token for the next launch.
    Renewed(String),
    /// Renewing the session was refused; the user must sign in again.
    SessionExpired,
    Notifications(Vec<Notification>),
    Profile(Profile),
    /// A problem to show as a notice; nothing else changes.
    Problem(String),
}

/// The cloud address from the build or the run environment (`CONVEX_URL`).
pub fn configured_url() -> Option<String> {
    std::env::var("CONVEX_URL")
        .ok()
        .or_else(|| option_env!("CONVEX_URL").map(str::to_owned))
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
}

pub struct CloudClient {
    commands: Option<UnboundedSender<CloudCmd>>,
}

impl CloudClient {
    /// Starts the worker only when an address is configured. It opens no connection until its first command.
    pub fn new(url: Option<String>, outbox: Sender<Msg>, wake: impl Fn() + Send + 'static) -> Self {
        let Some(url) = url else {
            return Self { commands: None };
        };
        let (commands, inbox) = unbounded_channel();
        let deliver = move |msg: CloudMsg| {
            // A closed outbox means the app is shutting down.
            let _ = outbox.send(Msg::Cloud(msg));
            wake();
        };
        std::thread::spawn(move || {
            match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime.block_on(Worker::run(url, inbox, Box::new(deliver))),
                Err(_) => deliver(CloudMsg::Problem(UNREACHABLE.to_owned())),
            }
        });
        Self {
            commands: Some(commands),
        }
    }

    /// Does nothing when no address is configured.
    pub fn send(&self, cmd: CloudCmd) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(cmd);
        }
    }
}

type Deliver = Box<dyn Fn(CloudMsg) + Send>;

struct Worker {
    url: String,
    rooms: Option<QuerySubscription>,
    preview: Option<(RoomId, QuerySubscription)>,
    tasks: Option<(crate::RoomId, QuerySubscription)>,
    last_rooms: Option<Value>,
    client: Option<ConvexClient>,
    notifications: Option<QuerySubscription>,
    profile: Option<QuerySubscription>,
    settings: Option<QuerySubscription>,
    /// Where token renewals report back, so the state can keep the refresh token and sign out on failure.
    renewals: UnboundedReceiver<Renewal>,
    deliver: Deliver,
}

/// Why a sign-in step failed: the server could not be reached, or it refused the request.
enum Failure {
    Unreachable,
    Refused,
}

/// A renewal of the session token made by the Convex client's token fetcher.
enum Renewal {
    Renewed(String),
    Failed,
}

impl Worker {
    async fn run(url: String, mut inbox: UnboundedReceiver<CloudCmd>, deliver: Deliver) {
        let mut worker = Worker {
            url,
            rooms: None,
            preview: None,
            tasks: None,
            last_rooms: None,
            client: None,
            notifications: None,
            profile: None,
            settings: None,
            renewals: unbounded_channel().1,
            deliver,
        };
        loop {
            tokio::select! {
                command = inbox.recv() => match command {
                    Some(command) => worker.handle(command).await,
                    None => return,
                },
                Some(result) = next_result(&mut worker.rooms) => {
                    // Other subscriptions can re-emit this snapshot. Reloading it would issue more queries.
                    if let FunctionResult::Value(value)=&result {
                        if worker.last_rooms.as_ref()==Some(value){continue;}
                        worker.last_rooms=Some(value.clone());
                    }
                    if let Ok(rooms)=decode(result) {
                        (worker.deliver)(CloudMsg::Workspace(Box::new(Msg::Event(ServerEvent::Connected{rooms}))));
                    } else { (worker.deliver)(CloudMsg::Problem("Couldn’t load your rooms.".into())); }
                },
                Some((room,result)) = async {
                    match &mut worker.tasks {
                        Some((room, stream)) => stream.next().await.map(|value| (room.clone(), value)),
                        None => std::future::pending().await,
                    }
                } => (worker.deliver)(CloudMsg::Workspace(Box::new(Msg::SubagentsLoaded(room,decode(result))))),
                Some((room,result)) = async {
                    match &mut worker.preview {
                        Some((room, stream)) => stream.next().await.map(|value| (room.clone(), value)),
                        None => std::future::pending().await,
                    }
                } => if let Ok(messages) = decode(result) {
                    (worker.deliver)(CloudMsg::Workspace(Box::new(Msg::Preview(room,messages))));
                },
                Some(result) = next_result(&mut worker.notifications) => worker.on_notifications(result),
                Some(result) = next_result(&mut worker.settings) => (worker.deliver)(CloudMsg::Workspace(Box::new(Msg::AiSettingsLoaded(decode(result))))),
                Some(result) = next_result(&mut worker.profile) => worker.on_profile(result),
                Some(renewal) = worker.renewals.recv() => worker.on_renewal(renewal),
            }
        }
    }

    fn on_renewal(&self, renewal: Renewal) {
        (self.deliver)(match renewal {
            Renewal::Renewed(refresh_token) => CloudMsg::Renewed(refresh_token),
            Renewal::Failed => CloudMsg::SessionExpired,
        });
    }

    async fn handle(&mut self, command: CloudCmd) {
        match command {
            CloudCmd::SignIn {
                email,
                password,
                create,
            } => {
                let flow = if create { "signUp" } else { "signIn" };
                let args = json!({
                    "provider": "password",
                    "params": { "email": email, "password": password, "flow": flow },
                });
                let result = self.authenticate(args).await;

                let msg = match result {
                    Ok(tokens) => CloudMsg::SignedIn(Session {
                        email,
                        refresh_token: tokens.refresh_token,
                    }),
                    Err(Failure::Unreachable) => CloudMsg::SignInFailed(UNREACHABLE.to_owned()),
                    Err(Failure::Refused) => CloudMsg::SignInFailed(SIGN_IN_FAILED.to_owned()),
                };
                (self.deliver)(msg);
            }
            CloudCmd::Restore(session) => {
                let args = json!({ "refreshToken": session.refresh_token });
                let result = self.authenticate(args).await;

                let msg = match result {
                    Ok(tokens) => CloudMsg::SignedIn(Session {
                        email: session.email,
                        refresh_token: tokens.refresh_token,
                    }),
                    Err(Failure::Unreachable) => CloudMsg::SignInFailed(UNREACHABLE.to_owned()),
                    Err(Failure::Refused) => CloudMsg::RestoreFailed,
                };
                (self.deliver)(msg);
            }
            CloudCmd::SignOut => {
                // Dropping the subscriptions stops them; the fetcher goes with the client's auth.
                self.notifications = None;
                self.profile = None;
                self.settings = None;
                if let Some(client) = &mut self.client {
                    let _ = client.action("auth:signOut", BTreeMap::new()).await;
                    client.set_auth_callback(None).await;
                }
                self.client = None;
                self.renewals.close();
                self.rooms = None;
                self.preview = None;
                self.tasks = None;
                self.last_rooms = None;
            }
            CloudCmd::Workspace(cmd) => {
                if let Some(client) = self.client.as_mut()
                    && self.rooms.is_some()
                {
                    let msg = match *cmd {
                        Cmd::LoadSubagents(id) => {
                            self.preview = client
                                .subscribe("threads:preview", to_args(json!({"roomId":id})))
                                .await
                                .ok()
                                .map(|stream| (id.clone(), stream));
                            self.tasks = None;
                            match client
                                .subscribe("threads:tasks", to_args(json!({"roomId":id})))
                                .await
                            {
                                Ok(stream) => {
                                    self.tasks = Some((id, stream));
                                    None
                                }
                                Err(err) => Some(Msg::SubagentsLoaded(
                                    id,
                                    Err(ApiError::Unreachable(err.to_string())),
                                )),
                            }
                        }
                        cmd => workspace(client, cmd).await,
                    };
                    if let Some(msg) = msg {
                        (self.deliver)(CloudMsg::Workspace(Box::new(msg)));
                    }
                }
            }
            CloudCmd::UpdateProfile { name, avatar_url } => {
                if let Some(client) = self.client.as_mut()
                    && self.profile.is_some()
                    && !matches!(
                        client
                            .mutation(
                                "profile:update",
                                to_args(json!({ "name": name, "image": avatar_url }))
                            )
                            .await,
                        Ok(FunctionResult::Value(_))
                    )
                {
                    (self.deliver)(CloudMsg::Problem("Couldn’t save your profile.".into()));
                }
            }
        }
    }

    /// Opens the client on first use, so nothing touches the network before a sign-in.
    async fn client(&mut self) -> Result<&mut ConvexClient, Failure> {
        if self.client.is_none() {
            self.client = Some(
                ConvexClient::new(&self.url)
                    .await
                    .map_err(|_| Failure::Unreachable)?,
            );
        }
        self.client.as_mut().ok_or(Failure::Unreachable)
    }

    /// Runs `auth:signIn`, sets the token fetcher on the client and starts the lists.
    async fn authenticate(&mut self, args: Json) -> Result<Tokens, Failure> {
        let (renewals, inbox) = unbounded_channel();
        let url = self.url.clone();
        let client = self.client().await?;
        let tokens = exchange(client, args).await?;
        // The Convex client calls the fetcher now and again after each reconnect, so an expired token is renewed there.
        client
            .set_auth_callback(Some(renewer(url, tokens.clone(), renewals)))
            .await;
        let rooms = client
            .subscribe("threads:list", BTreeMap::new())
            .await
            .map_err(|_| Failure::Unreachable)?;
        let notifications = client
            .subscribe("notifications:list", BTreeMap::new())
            .await
            .map_err(|_| Failure::Unreachable)?;
        let profile = client
            .subscribe("profile:get", BTreeMap::new())
            .await
            .map_err(|_| Failure::Unreachable)?;
        self.settings = Some(
            client
                .subscribe("threads:settings", BTreeMap::new())
                .await
                .map_err(|_| Failure::Unreachable)?,
        );
        self.profile = Some(profile);
        self.renewals = inbox;
        self.rooms = Some(rooms);
        self.notifications = Some(notifications);
        Ok(tokens)
    }

    fn on_notifications(&self, result: FunctionResult) {
        let Some(json) = value_of(result) else {
            return;
        };
        if let Ok(items) = serde_json::from_value::<Vec<WireNotification>>(json) {
            (self.deliver)(CloudMsg::Notifications(
                items
                    .into_iter()
                    .map(|item| Notification {
                        id: item.id,
                        title: item.title,
                        body: item.body,
                        unread: item.read_at.is_none(),
                    })
                    .collect(),
            ));
        }
    }

    fn on_profile(&self, result: FunctionResult) {
        let Some(json) = value_of(result) else {
            return;
        };
        if let Ok(wire) = serde_json::from_value::<WireProfile>(json) {
            (self.deliver)(CloudMsg::Profile(Profile {
                name: wire.name,
                avatar_url: wire.image,
            }));
        }
    }
}

/// The next result of a subscription; never ready while there is none.
async fn next_result(subscription: &mut Option<QuerySubscription>) -> Option<FunctionResult> {
    match subscription {
        Some(subscription) => subscription.next().await,
        None => std::future::pending().await,
    }
}

/// Runs `auth:signIn` with a password or a refresh token and reads the new tokens.
async fn exchange(client: &mut ConvexClient, args: Json) -> Result<Tokens, Failure> {
    let reply = client
        .action("auth:signIn", to_args(args))
        .await
        .map_err(|_| Failure::Unreachable)?;
    tokens_of(reply).ok_or(Failure::Refused)
}

fn tokens_of(reply: FunctionResult) -> Option<Tokens> {
    value_of(reply)
        .and_then(|json| serde_json::from_value::<SignInReply>(json).ok())
        .and_then(|reply| reply.tokens)
}

/// The Convex client's token fetcher. It returns the held token, and on a forced refresh (the
/// client asks after an expired token or a reconnect) trades the refresh token for new tokens.
/// A refusal signs the user out: it returns no token and reports `Failed`. A server that cannot be
/// reached is an error instead, so the client keeps its token and asks again on the next reconnect.
fn renewer(url: String, tokens: Tokens, renewals: UnboundedSender<Renewal>) -> AuthTokenFetcher {
    let held = Arc::new(Mutex::new(tokens));
    Box::new(move |force_refresh: bool| {
        let (url, held, renewals) = (url.clone(), Arc::clone(&held), renewals.clone());
        Box::pin(async move {
            if !force_refresh {
                let token = lock(&held).token.clone();
                return Ok(AuthenticationToken::User(token));
            }
            let refresh_token = lock(&held).refresh_token.clone();
            // A fresh client: the one serving the subscriptions is busy reconnecting.
            let mut client = match ConvexClient::new(&url).await {
                Ok(client) => client,
                Err(err) => return Err(err),
            };
            let args = json!({ "refreshToken": refresh_token });
            let reply = match client.action("auth:signIn", to_args(args)).await {
                Ok(reply) => reply,
                Err(err) => return Err(err),
            };
            match tokens_of(reply) {
                Some(tokens) => {
                    let token = tokens.token.clone();
                    let _ = renewals.send(Renewal::Renewed(tokens.refresh_token.clone()));
                    *lock(&held) = tokens;
                    Ok(AuthenticationToken::User(token))
                }
                None => {
                    let _ = renewals.send(Renewal::Failed);
                    Ok(AuthenticationToken::None)
                }
            }
        }) as Pin<Box<dyn Future<Output = _> + Send>>
    }) as AuthTokenFetcher
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

fn decode<T: serde::de::DeserializeOwned>(result: FunctionResult) -> Result<T, ApiError> {
    let mut value = value_of(result).ok_or(ApiError::Rejected(400))?;
    // Convex numbers arrive as doubles, even for millisecond timestamps.
    for row in match &mut value {
        Json::Array(rows) => rows.as_mut_slice(),
        row => std::slice::from_mut(row),
    } {
        for key in ["createdAt", "updatedAt", "revision"] {
            whole_number(row, key);
        }
        if let Some(artifact) = row.get_mut("artifact") {
            whole_number(artifact, "revision");
        }
    }
    serde_json::from_value(value).map_err(|e| ApiError::Malformed(e.to_string()))
}

/// Convex validators reject `null` for an optional field, so an absent edit is left out.
fn send_args(room: &RoomId, submission: &Submission) -> Json {
    let mut args = json!({"roomId":room,"body":submission.body,"requestId":submission.request_id,"references":submission.references,"decision":submission.decision});
    if let Some(edit) = &submission.artifact_edit {
        args["artifactEdit"] = json!(edit);
        args["artifactEdit"]["revision"] = json!(edit.revision as f64);
    }
    args
}

fn whole_number(row: &mut Json, key: &str) {
    if let Some(n) = row.get(key).and_then(Json::as_f64)
        && n.fract() == 0.0
    {
        row[key] = json!(n as i64);
    }
}

async fn workspace(client: &mut ConvexClient, cmd: Cmd) -> Option<Msg> {
    macro_rules! call {
        ($kind:ident,$path:literal,$args:expr) => {
            client
                .$kind($path, to_args($args))
                .await
                .map_err(|e| ApiError::Unreachable(e.to_string()))
                .and_then(decode)
        };
    }
    Some(match cmd {
        Cmd::LoadThread(id) => Msg::ThreadLoaded(
            id.clone(),
            call!(query, "threads:messages", json!({"roomId":id})),
        ),
        Cmd::SaveAiSettings {
            api_key,
            clear_api_key,
            model,
        } => Msg::AiSettingsSaved(call!(
            action,
            "frontDesk:configure",
            json!({"apiKey":api_key,"clear":clear_api_key,"model":model})
        )),
        Cmd::DraftRoom(idea) => {
            Msg::RoomDrafted(call!(action, "frontDesk:draft", json!({"idea":idea})))
        }
        Cmd::CreateRoom { name, purpose } => Msg::RoomCreated(call!(
            mutation,
            "threads:create",
            json!({"name":name,"purpose":purpose})
        )),
        Cmd::CreateOnboardingRoom => Msg::RoomCreated(call!(mutation, "threads:create", json!({}))),
        Cmd::Send(id, submission) => Msg::Sent(
            submission.request_id.clone(),
            call!(mutation, "threads:send", send_args(&id, &submission)),
        ),
        Cmd::PinRoom(id, pinned) => Msg::RoomPinned(call!(
            mutation,
            "threads:pin",
            json!({"roomId":id,"pinned":pinned})
        )),
        Cmd::DeleteRoom(id) => Msg::RoomDeleted(
            id.clone(),
            call!(mutation, "threads:remove", json!({"roomId":id})),
        ),
        _ => return None,
    })
}

fn value_of(result: FunctionResult) -> Option<Json> {
    match result {
        FunctionResult::Value(value) => Some(Json::from(value)),
        _ => None,
    }
}

fn to_args(json: Json) -> BTreeMap<String, Value> {
    match Value::try_from(json) {
        Ok(Value::Object(map)) => map,
        _ => BTreeMap::new(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignInReply {
    tokens: Option<Tokens>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tokens {
    token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireNotification {
    #[serde(rename = "_id")]
    id: String,
    title: String,
    body: String,
    read_at: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireProfile {
    #[serde(default)]
    name: String,
    #[serde(default)]
    image: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_convex_room_timestamps() {
        let rows =
            json!([{"id":"room","name":"Plans","status":"working","createdAt":1700000000000.0}]);
        let rooms: Vec<crate::Room> =
            decode(FunctionResult::Value(Value::try_from(rows).unwrap())).unwrap();
        assert_eq!(rooms[0].created_at, 1700000000000);
    }

    #[test]
    fn reads_artifact_revisions_and_sends_an_edit_only_when_there_is_one() {
        let rows = json!([{"id":"m","roomId":"r","author":"front_desk","body":"","createdAt":1.0,
            "artifact":{"id":"a","title":"T","body":"B","revision":2.0}}]);
        let messages: Vec<crate::Message> =
            decode(FunctionResult::Value(Value::try_from(rows).unwrap())).unwrap();
        assert_eq!(messages[0].artifact.as_ref().unwrap().revision, 2);

        let room: RoomId = serde_json::from_value(json!("r")).unwrap();
        let mut submission = Submission {
            request_id: "q".into(),
            body: String::new(),
            references: Default::default(),
            decision: None,
            artifact_edit: None,
        };
        assert!(send_args(&room, &submission).get("artifactEdit").is_none());
        submission.artifact_edit = Some(crate::ArtifactEdit {
            id: "a".into(),
            body: "C".into(),
            revision: 2,
        });
        assert_eq!(send_args(&room, &submission)["artifactEdit"]["body"], "C");
    }
}
