//! Atelier Cloud: sign-in, this account's computers and notifications, and tunnels to them.
//! Convex's client runs on its own thread with a small tokio runtime; results reach the app as `Msg`s.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use convex::{
    AuthTokenFetcher, AuthenticationToken, ConvexClient, FunctionResult, QuerySubscription, Value,
};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::api::{Api, ApiError};
use crate::state::Msg;

const UNREACHABLE: &str = "Couldn't reach Atelier Cloud.";
const SIGN_IN_FAILED: &str = "Couldn't sign in. Check your email and password.";
const CONNECT_FAILED: &str = "Couldn't open that computer.";
const LINK_FAILED: &str = "Couldn't make this computer available from your other devices.";
const UNLINK_FAILED: &str = "Couldn't take this computer off your other devices.";
/// A connect token lives five minutes; a new one is asked for after four.
const REFRESH_AFTER: Duration = Duration::from_secs(4 * 60);
const REFRESH_TICK: Duration = Duration::from_secs(30);

/// What the app keeps so it can sign back in on the next launch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub email: String,
    pub refresh_token: String,
}

/// The signed-in user's profile (display name and profile picture URL), synced with Convex and
/// cached locally in preferences so it works offline too.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub avatar_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub online: bool,
    pub active_tasks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub unread: bool,
}

/// Where a computer's app is reached: its tunnel address and the short-lived token that opens it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub base: String,
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudCmd {
    SignIn {
        email: String,
        password: String,
        create: bool,
    },
    Restore(Session),
    SignOut,
    ConnectTo(String),
    /// Keeps the connect token of the remote computer on screen fresh: its node id and generation.
    /// `None` when this computer is on screen, which needs no token.
    KeepFresh(Option<(String, u64)>),
    /// Updates the signed-in user's display name and profile picture URL in Convex.
    UpdateProfile {
        name: String,
        avatar_url: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudMsg {
    SignedIn(Session),
    SignInFailed(String),
    /// The saved session was refused; it is forgotten.
    RestoreFailed,
    /// The token was renewed; the app saves the new refresh token for the next launch.
    Renewed(String),
    /// Renewing the session was refused; the user must sign in again.
    SessionExpired,
    Computers(Vec<Computer>),
    Notifications(Vec<Notification>),
    Profile(Profile),
    Connected {
        node_id: String,
        link: Link,
    },
    /// A new connect token for the computer shown in that generation.
    Refreshed {
        generation: u64,
        link: Link,
    },
    /// A problem to show as a notice; nothing else changes.
    Problem(String),
}

/// The cloud address from the build or the run environment (`ATELIER_CLOUD_URL` or `CONVEX_URL`).
/// Without one, the app is only this computer.
pub fn configured_url() -> Option<String> {
    std::env::var("ATELIER_CLOUD_URL")
        .ok()
        .or_else(|| std::env::var("CONVEX_URL").ok())
        .or_else(|| option_env!("ATELIER_CLOUD_URL").map(str::to_owned))
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty())
}

pub struct CloudClient {
    commands: Option<UnboundedSender<CloudCmd>>,
}

impl CloudClient {
    /// Starts the worker only when an address is configured. It opens no connection until its first command.
    /// `local` is this computer's app, which is told when the account signs in or out.
    pub fn new(
        url: Option<String>,
        local: String,
        outbox: Sender<Msg>,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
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
                Ok(runtime) => runtime.block_on(Worker::run(url, local, inbox, Box::new(deliver))),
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
    /// This computer's app, for the link and unlink calls.
    local: Api,
    client: Option<ConvexClient>,
    computers: Option<QuerySubscription>,
    notifications: Option<QuerySubscription>,
    profile: Option<QuerySubscription>,
    /// The remote computer whose connect token is kept fresh, and its generation.
    keep: Option<(String, u64)>,
    /// When the connect token on screen was minted.
    minted: SystemTime,
    /// Where token renewals report back, so the state can keep the refresh token and sign out on failure.
    renewals: UnboundedSender<Renewal>,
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
    async fn run(
        url: String,
        local: String,
        mut inbox: UnboundedReceiver<CloudCmd>,
        deliver: Deliver,
    ) {
        let (renewals, mut renewal_inbox) = unbounded_channel();
        let mut worker = Worker {
            url,
            local: Api::new(local),
            client: None,
            computers: None,
            notifications: None,
            profile: None,
            keep: None,
            minted: SystemTime::now(),
            renewals,
            deliver,
        };
        let mut ticks = tokio::time::interval(REFRESH_TICK);
        loop {
            tokio::select! {
                command = inbox.recv() => match command {
                    Some(command) => worker.handle(command).await,
                    None => return,
                },
                Some(result) = next_result(&mut worker.computers) => worker.on_computers(result),
                Some(result) = next_result(&mut worker.notifications) => worker.on_notifications(result),
                Some(result) = next_result(&mut worker.profile) => worker.on_profile(result),
                Some(renewal) = renewal_inbox.recv() => worker.on_renewal(renewal),
                _ = ticks.tick() => worker.keep_fresh().await,
            }
        }
    }

    /// Mints a new connect token for the remote computer on screen once the last one is four minutes old.
    /// A failure is retried on the next tick and shows nothing; the old token still works for a while.
    async fn keep_fresh(&mut self) {
        let Some((node_id, generation)) = self.keep.clone() else {
            return;
        };
        // A clock that jumped back counts as due, so the token is renewed rather than left to expire.
        if self.minted.elapsed().is_ok_and(|age| age < REFRESH_AFTER) {
            return;
        }
        if let Some((base, token)) = self.connect_token(&node_id).await {
            self.minted = SystemTime::now();
            (self.deliver)(CloudMsg::Refreshed {
                generation,
                link: Link { base, token },
            });
        }
    }

    /// Runs one call to this computer's app off the worker, so the cloud keeps answering while it waits.
    async fn call_local(
        &self,
        call: impl FnOnce(&Api) -> Result<(), ApiError> + Send + 'static,
    ) -> bool {
        let api = self.local.clone();
        matches!(
            tokio::task::spawn_blocking(move || call(&api)).await,
            Ok(Ok(()))
        )
    }

    /// Runs after sign-in is reported, so a slow link never holds up the sign-in screen.
    async fn link(&self, token: Option<String>) {
        let Some(token) = token else {
            return;
        };
        let cloud = self.url.clone();
        if !self
            .call_local(move |api| api.link_cloud(&cloud, &token))
            .await
        {
            (self.deliver)(CloudMsg::Problem(LINK_FAILED.to_owned()));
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
                let token = result.as_ref().ok().map(|tokens| tokens.token.clone());
                let msg = match result {
                    Ok(tokens) => CloudMsg::SignedIn(Session {
                        email,
                        refresh_token: tokens.refresh_token,
                    }),
                    Err(Failure::Unreachable) => CloudMsg::SignInFailed(UNREACHABLE.to_owned()),
                    Err(Failure::Refused) => CloudMsg::SignInFailed(SIGN_IN_FAILED.to_owned()),
                };
                (self.deliver)(msg);
                self.link(token).await;
            }
            CloudCmd::Restore(session) => {
                let args = json!({ "refreshToken": session.refresh_token });
                let result = self.authenticate(args).await;
                let token = result.as_ref().ok().map(|tokens| tokens.token.clone());
                let msg = match result {
                    Ok(tokens) => CloudMsg::SignedIn(Session {
                        email: session.email,
                        refresh_token: tokens.refresh_token,
                    }),
                    Err(Failure::Unreachable) => CloudMsg::SignInFailed(UNREACHABLE.to_owned()),
                    Err(Failure::Refused) => CloudMsg::RestoreFailed,
                };
                (self.deliver)(msg);
                self.link(token).await;
            }
            CloudCmd::SignOut => {
                // Dropping the subscriptions stops them; the fetcher goes with the client's auth.
                self.computers = None;
                self.notifications = None;
                self.profile = None;
                self.keep = None;
                if let Some(client) = &mut self.client {
                    client.set_auth_callback(None).await;
                }
                if !self.call_local(|api| api.unlink_cloud()).await {
                    (self.deliver)(CloudMsg::Problem(UNLINK_FAILED.to_owned()));
                }
            }
            CloudCmd::KeepFresh(target) => {
                self.keep = target;
                self.minted = SystemTime::now();
            }
            CloudCmd::ConnectTo(node_id) => {
                let msg = match self.connect_token(&node_id).await {
                    Some((base, token)) => CloudMsg::Connected {
                        node_id,
                        link: Link { base, token },
                    },
                    None => CloudMsg::Problem(CONNECT_FAILED.to_owned()),
                };
                (self.deliver)(msg);
            }
            CloudCmd::UpdateProfile { name, avatar_url } => {
                if let Ok(client) = self.client().await {
                    let _ = client
                        .mutation(
                            "profile:update",
                            to_args(json!({ "name": name, "image": avatar_url })),
                        )
                        .await;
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
        let renewals = self.renewals.clone();
        let url = self.url.clone();
        let client = self.client().await?;
        let tokens = exchange(client, args).await?;
        // The Convex client calls the fetcher now and again after each reconnect, so an expired token is renewed there.
        client
            .set_auth_callback(Some(renewer(url, tokens.clone(), renewals)))
            .await;
        let computers = client
            .subscribe("nodes:list", BTreeMap::new())
            .await
            .map_err(|_| Failure::Unreachable)?;
        let notifications = client
            .subscribe("notifications:list", BTreeMap::new())
            .await
            .map_err(|_| Failure::Unreachable)?;
        self.profile = client.subscribe("profile:get", BTreeMap::new()).await.ok();
        self.computers = Some(computers);
        self.notifications = Some(notifications);
        Ok(tokens)
    }

    async fn connect_token(&mut self, node_id: &str) -> Option<(String, String)> {
        let client = self.client().await.ok()?;
        let reply = client
            .mutation(
                "nodes:issueConnectToken",
                to_args(json!({ "nodeId": node_id })),
            )
            .await
            .ok()?;
        let token: ConnectReply = serde_json::from_value(value_of(reply)?).ok()?;
        Some((token.tunnel_url, token.connect_token))
    }

    fn on_computers(&self, result: FunctionResult) {
        let Some(json) = value_of(result) else {
            (self.deliver)(CloudMsg::Problem(
                "Couldn't load your computers.".to_owned(),
            ));
            return;
        };
        match serde_json::from_value::<Vec<WireNode>>(json) {
            Ok(nodes) => (self.deliver)(CloudMsg::Computers(
                nodes
                    .into_iter()
                    .map(|node| Computer {
                        id: node.id,
                        name: node.name,
                        online: node.status == "online",
                        active_tasks: node.active_tasks_count as u32,
                    })
                    .collect(),
            )),
            Err(_) => (self.deliver)(CloudMsg::Problem(
                "Couldn't load your computers.".to_owned(),
            )),
        }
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
struct ConnectReply {
    tunnel_url: String,
    connect_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireNode {
    #[serde(rename = "_id")]
    id: String,
    name: String,
    status: String,
    /// Convex numbers are floats on the wire.
    active_tasks_count: f64,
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
    fn reads_a_computer_as_the_subscription_delivers_it() {
        // Convex numbers are 64-bit floats, so a count of two arrives as 2.0.
        let row =
            json!({ "_id": "n1", "name": "Node 1", "status": "online", "activeTasksCount": 2.0 });
        let row = Json::from(Value::try_from(row).unwrap());
        let node: WireNode = serde_json::from_value(row).unwrap();
        assert_eq!(node.name, "Node 1");
    }
}
