use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{Listener, Emitter, State};
use tokio::sync::{Notify, Semaphore};

use crate::auth::{self, Identity};
use crate::bail;
use crate::cosmetics;
use crate::error::{Error, Result};
use crate::instances::{self, Instance};
use crate::presence::Place;
use crate::servers;
use crate::settings::Settings;
use crate::skins;
use crate::state::AppState;
use crate::util;

const BEAT: Duration = Duration::from_secs(60);
const OPEN_BEAT: Duration = Duration::from_secs(30);
const QUIET_BEAT: Duration = Duration::from_secs(180);
const IDLE: Duration = Duration::from_secs(600);
const MIN_GAP: Duration = Duration::from_secs(3);
const TIMEOUT: Duration = Duration::from_secs(10);
const HEAD_TTL: Duration = Duration::from_secs(3600);
const LOCAL_SUFFIXES: [&str; 10] =
    [".localhost", ".local", ".localdomain", ".lan", ".home", ".home.arpa", ".internal", ".intranet", ".corp", ".private"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendStatus {
    pub state: String,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub loader: Option<String>,
    #[serde(default)]
    pub since: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Friend {
    pub uuid: String,
    pub name: String,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub status: Option<FriendStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub uuid: String,
    pub name: String,
    #[serde(default)]
    pub created: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Lists {
    result: Option<String>,
    friends: Vec<Friend>,
    incoming: Vec<Person>,
    outgoing: Vec<Person>,
    blocked: Vec<Person>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub kind: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendsView {
    pub me: Option<String>,
    pub loaded: bool,
    pub problem: Option<Problem>,
    pub friends: Vec<Friend>,
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
    pub blocked: Vec<Person>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct News {
    kind: &'static str,
    uuid: String,
    name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Seen {
    incoming: Vec<String>,
    outgoing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Status {
    state: &'static str,
    server: Option<String>,
    version: Option<String>,
    loader: Option<String>,
}

#[derive(Debug, Clone)]
struct Player {
    uuid: String,
    name: String,
    owns_game: bool,
    token: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StandIn {
    uuid: String,
    name: String,
    token: Option<String>,
}

#[derive(Default)]
struct Sync {
    me: Option<String>,
    seen: Seen,
    sent: Option<(Status, Instant)>,
    checked: Option<Instant>,
    unknown_since: Option<Instant>,
    retry_at: Option<Instant>,
    fails: u32,
}

#[derive(Default)]
pub struct Friends {
    view: Mutex<FriendsView>,
    sync: tokio::sync::Mutex<Sync>,
    online_as: Mutex<Option<String>>,
    open: AtomicBool,
    closing: Notify,
}

enum Fault {
    Offline,
    Expired,
    SignIn(String),
    Refused(String),
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        Error::Msg(match fault {
            Fault::Offline => "KØRA can't reach its server right now. Check your internet connection and try again.".into(),
            Fault::Expired => "KØRA couldn't confirm your account. Try again in a moment.".into(),
            Fault::SignIn(why) => format!("SIGN_IN_AGAIN: {why}"),
            Fault::Refused(why) => why,
        })
    }
}

impl From<Error> for Fault {
    fn from(e: Error) -> Self {
        let text = match e {
            Error::Http(_) => return Fault::Offline,
            e => e.to_string(),
        };
        match text.strip_prefix("SIGN_IN_AGAIN: ") {
            Some(why) => Fault::SignIn(why.into()),
            None if text.starts_with("Couldn't reach") => Fault::Offline,
            None => Fault::Refused(text),
        }
    }
}

type Heads = HashMap<String, (Instant, Option<String>)>;

static STAND_IN: Mutex<Option<StandIn>> = Mutex::new(None);

fn player(state: &AppState) -> Option<Player> {
    if cfg!(debug_assertions) && let Some(p) = STAND_IN.lock().unwrap().clone() {
        return Some(Player { uuid: p.uuid, name: p.name, owns_game: true, token: p.token });
    }
    let account = auth::active_account(state)?;
    Some(Player { uuid: account.uuid.replace('-', "").to_lowercase(), name: account.name, owns_game: account.owns_game, token: None })
}

async fn token(state: &AppState, who: &Player) -> std::result::Result<String, Fault> {
    if let Some(token) = who.token.clone().or_else(|| cosmetics::cached_token(&who.uuid)) {
        return Ok(token);
    }
    let (account, access) = auth::access_token(state).await?;
    if account.uuid.replace('-', "").to_lowercase() != who.uuid {
        return Err(Fault::Expired);
    }
    let identity = Identity {
        name: who.name.clone(),
        uuid: account.uuid,
        token: access,
        xuid: String::new(),
        user_type: "msa".into(),
        demo: false,
    };
    Ok(cosmetics::game_token(state, &identity).await?)
}

async fn send(state: &AppState, token: &str, method: Method, path: &str, body: Option<&Value>) -> std::result::Result<Lists, Fault> {
    let mut req = state.http.request(method, format!("{}{path}", cosmetics::api())).bearer_auth(token).timeout(TIMEOUT);
    if let Some(body) = body {
        req = req.json(body);
    }
    let resp = req.send().await.map_err(|_| Fault::Offline)?;
    let status = resp.status();
    if status.is_success() {
        return resp.json().await.map_err(|_| Fault::Offline);
    }
    if status == StatusCode::UNAUTHORIZED {
        return Err(Fault::Expired);
    }
    if !status.is_client_error() {
        return Err(Fault::Offline);
    }
    let why = resp.json::<Value>().await.ok().and_then(|v| v["error"].as_str().map(String::from));
    Err(Fault::Refused(why.unwrap_or_else(|| format!("KØRA's server answered {status}. Try again in a minute."))))
}

async fn call(
    state: &AppState,
    who: &Player,
    asked: bool,
    method: Method,
    path: &str,
    body: Option<&Value>,
) -> std::result::Result<Lists, Fault> {
    let status = path == "/v1/me/status";
    let first = token(state, who).await?;
    if status {
        *state.friends.online_as.lock().unwrap() = Some(first.clone());
    }
    match send(state, &first, method.clone(), path, body).await {
        Err(Fault::Expired) => {
            cosmetics::forget_token();
            if !asked {
                return Err(Fault::Expired);
            }
            let fresh = token(state, who).await?;
            if status {
                *state.friends.online_as.lock().unwrap() = Some(fresh.clone());
            }
            send(state, &fresh, method, path, body).await
        }
        other => other,
    }
}

async fn is_known(state: &AppState, uuid: &str) -> std::result::Result<bool, Fault> {
    let resp = state
        .http
        .post(format!("{}/v1/lookup", cosmetics::api()))
        .json(&json!({ "players": [uuid] }))
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|_| Fault::Offline)?;
    if !resp.status().is_success() {
        return Err(Fault::Offline);
    }
    Ok(resp.json::<Value>().await.map_err(|_| Fault::Offline)?["players"][uuid].is_object())
}

async fn go_offline(state: &AppState) {
    let token = state.friends.online_as.lock().unwrap().take();
    if let Some(token) = token {
        let _ = send(state, &token, Method::DELETE, "/v1/me/status", None).await;
    }
}

fn is_local_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_documentation()
        || a == 0
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || is_proxy_v4(ip)
}

fn is_proxy_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 198 && (b == 18 || b == 19)
}

fn embedded_v4(ip: Ipv6Addr) -> Option<Ipv4Addr> {
    let nat64 = ip.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0];
    ip.to_ipv4_mapped().or_else(|| nat64.then(|| Ipv4Addr::from(ip.to_bits() as u32)))
}

fn is_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_local_v4(ip),
        IpAddr::V6(ip) => match embedded_v4(ip) {
            Some(ip) => is_local_v4(ip),
            None => {
                let [a, b, ..] = ip.segments();
                a & 0xe000 != 0x2000 || a == 0x2002 || a == 0x3fff || (a == 0x2001 && matches!(b, 0 | 0x10 | 0x20 | 0xdb8))
            }
        },
    }
}

pub(crate) fn public_address(address: &str) -> Option<String> {
    let (host, port) = servers::split_address(address).ok()?;
    let host = host.trim_end_matches('.');
    if host.starts_with('-') || port == Some(0) {
        return None;
    }
    let written = if host.contains(':') { format!("[{host}]") } else { host.to_string() };
    let url = reqwest::Url::parse(&format!("http://{written}/")).ok()?;
    let host = url.host_str()?;
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(ip) if is_local_ip(ip) => return None,
        Ok(_) => {}
        Err(_) if !host.contains('.') || LOCAL_SUFFIXES.iter().any(|s| host.ends_with(s)) => return None,
        Err(_) => {}
    }
    Some(match port {
        Some(port) if port != 25565 => format!("{host}:{port}"),
        _ => host.to_string(),
    })
}

fn leads_home(ips: &[IpAddr]) -> bool {
    ips.iter().any(|ip| is_local_ip(*ip) && !matches!(ip, IpAddr::V4(v4) if is_proxy_v4(*v4)))
}

async fn stays_home(address: &str) -> Option<bool> {
    static CHECKED: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());
    if let Some((_, home)) = CHECKED.lock().unwrap().iter().find(|(a, _)| a == address) {
        return Some(*home);
    }
    let (host, port) = servers::split_address(address).ok()?;
    let (host, port) = servers::resolve(&host, port).await;
    let found = tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((host.as_str(), port))).await.ok()?.ok()?;
    let ips: Vec<IpAddr> = found.map(|a| a.ip()).collect();
    if ips.is_empty() {
        return None;
    }
    let home = leads_home(&ips);
    let mut checked = CHECKED.lock().unwrap();
    checked.retain(|(a, _)| a != address);
    checked.insert(0, (address.to_string(), home));
    checked.truncate(64);
    Some(home)
}

fn valid_version(version: &str) -> bool {
    version.len() <= 32
        && version.starts_with(|c: char| c.is_ascii_alphanumeric())
        && version.chars().all(|c| c.is_ascii_alphanumeric() || " ._+-".contains(c))
}

async fn current_status(state: &AppState, settings: &Settings) -> Status {
    let Some(game) = state.presence.playing() else {
        return Status { state: "launcher", server: None, version: None, loader: None };
    };
    let (place, server) = match &game.place {
        Place::Menu => ("menu", None),
        Place::World => ("world", None),
        Place::Server(address) => ("server", public_address(address).filter(|_| settings.friends_show_server)),
    };
    let server = match server {
        Some(address) if stays_home(&address).await == Some(false) => Some(address),
        _ => None,
    };
    Status {
        state: place,
        server,
        version: Some(game.version).filter(|v| valid_version(v)),
        loader: Some(game.loader).filter(|l| instances::LOADERS.contains(&l.as_str())),
    }
}

fn seen_path(state: &AppState) -> std::path::PathBuf {
    state.root.join("friends.json")
}

fn save_seen(state: &AppState, uuid: &str, seen: Option<&Seen>) {
    let path = seen_path(state);
    let mut all: HashMap<String, Seen> = util::read_json_or_default(&path);
    match seen {
        Some(seen) => {
            all.insert(uuid.to_string(), seen.clone());
        }
        None => {
            all.remove(uuid);
        }
    }
    if let Err(e) = util::write_json(&path, &all) {
        log::warn!("Couldn't save friends.json: {e}");
    }
}

fn news(seen: &Seen, lists: &Lists) -> Vec<News> {
    let asked = lists
        .incoming
        .iter()
        .filter(|p| !seen.incoming.contains(&p.uuid))
        .map(|p| News { kind: "request", uuid: p.uuid.clone(), name: p.name.clone() });
    let accepted = lists
        .friends
        .iter()
        .filter(|f| seen.outgoing.contains(&f.uuid))
        .map(|f| News { kind: "accepted", uuid: f.uuid.clone(), name: f.name.clone() });
    asked.chain(accepted).collect()
}

fn emit(state: &AppState, news: &[News]) {
    let view = state.friends.view.lock().unwrap().clone();
    let _ = state.app.emit("friends://changed", json!({ "view": view, "news": news }));
}

fn cleaned(state: &AppState, mut friend: Friend) -> Friend {
    if let Some(status) = &mut friend.status {
        status.server = status.server.as_deref().filter(|_| status.state == "server").and_then(public_address);
        status.server_name = status.server.as_deref().and_then(|a| servers::name_for(state, a));
        status.version = status.version.take().filter(|v| valid_version(v));
        status.loader = status.loader.take().filter(|l| instances::LOADERS.contains(&l.as_str()));
    }
    friend.online = friend.status.is_some();
    friend
}

fn apply(state: &AppState, sync: &mut Sync, who: &Player, lists: Lists) {
    let news = news(&sync.seen, &lists);
    let seen = Seen {
        incoming: lists.incoming.iter().map(|p| p.uuid.clone()).collect(),
        outgoing: lists.outgoing.iter().map(|p| p.uuid.clone()).collect(),
    };
    if seen != sync.seen {
        save_seen(state, &who.uuid, Some(&seen));
        sync.seen = seen;
    }
    sync.checked = Some(Instant::now());
    sync.unknown_since = None;
    sync.retry_at = None;
    sync.fails = 0;
    *state.friends.view.lock().unwrap() = FriendsView {
        me: Some(who.uuid.clone()),
        loaded: true,
        problem: None,
        friends: lists.friends.into_iter().map(|f| cleaned(state, f)).collect(),
        incoming: lists.incoming,
        outgoing: lists.outgoing,
        blocked: lists.blocked,
    };
    emit(state, &news);
}

fn show_problem(state: &AppState, kind: &'static str, message: String) {
    let problem = Some(Problem { kind, message });
    let mut view = state.friends.view.lock().unwrap();
    if view.problem != problem {
        view.problem = problem;
        drop(view);
        emit(state, &[]);
    }
}

fn back_off(fails: u32) -> Duration {
    Duration::from_secs(10 << fails.saturating_sub(1).min(5))
}

fn failed(state: &AppState, sync: &mut Sync, fault: Fault) -> Duration {
    sync.fails += 1;
    sync.sent = None;
    let kind = match &fault {
        Fault::Offline | Fault::Expired => "offline",
        Fault::SignIn(_) => "signIn",
        Fault::Refused(_) => "error",
    };
    let wait = if kind == "signIn" { IDLE } else { back_off(sync.fails) };
    let message = Error::from(fault).to_string().trim_start_matches("SIGN_IN_AGAIN: ").to_string();
    log::debug!("Friends: {message}");
    show_problem(state, kind, message);
    sync.retry_at = Some(Instant::now() + wait);
    wait
}

async fn settle(state: &AppState, sync: &mut Sync) -> Option<Player> {
    let who = player(state);
    let me = who.as_ref().map(|w| w.uuid.clone());
    if sync.me != me {
        let seen = me.as_ref().and_then(|me| util::read_json_or_default::<HashMap<String, Seen>>(&seen_path(state)).remove(me));
        *sync = Sync { me: me.clone(), seen: seen.unwrap_or_default(), ..Sync::default() };
        *state.friends.view.lock().unwrap() = FriendsView { me, ..FriendsView::default() };
        emit(state, &[]);
        go_offline(state).await;
    }
    who
}

fn left(since: Option<Instant>, every: Duration) -> Duration {
    since.map_or(Duration::ZERO, |t| every.saturating_sub(t.elapsed()))
}

async fn tick(state: &AppState, asked: bool) -> Duration {
    if !state.settings_loaded() {
        return OPEN_BEAT;
    }
    let mut sync = state.friends.sync.lock().await;
    let sync = &mut *sync;
    let Some(who) = settle(state, sync).await else { return IDLE };
    let settings = state.settings();
    let open = state.friends.open.load(Ordering::SeqCst);
    if !settings.friends_online {
        go_offline(state).await;
        sync.sent = None;
    }
    if !who.owns_game {
        show_problem(state, "notOwned", "This account doesn't own Minecraft: Java Edition.".into());
        return IDLE;
    }
    if !(asked || open || settings.friends_online || settings.cosmetics) {
        return IDLE;
    }
    if !asked && let Some(at) = sync.retry_at && at > Instant::now() {
        return at - Instant::now();
    }
    if !(asked || open) && who.token.is_none() && cosmetics::cached_token(&who.uuid).is_none() {
        let wait = left(sync.unknown_since, IDLE);
        if !wait.is_zero() {
            return wait;
        }
        match is_known(state, &who.uuid).await {
            Ok(true) => sync.unknown_since = None,
            Ok(false) => {
                sync.unknown_since = Some(Instant::now());
                return IDLE;
            }
            Err(fault) => return failed(state, sync, fault),
        }
    }
    let has_friends = || !state.friends.view.lock().unwrap().friends.is_empty();
    let beat = if open { OPEN_BEAT } else { BEAT };
    if !(settings.friends_online && has_friends()) {
        go_offline(state).await;
        sync.sent = None;
        let every = if open { beat } else { QUIET_BEAT };
        let wait = left(sync.checked, every);
        if !asked && !wait.is_zero() {
            return wait;
        }
        match call(state, &who, asked || open, Method::GET, "/v1/friends", None).await {
            Ok(lists) => apply(state, sync, &who, lists),
            Err(fault) => return failed(state, sync, fault),
        }
        if !(settings.friends_online && has_friends()) {
            return every;
        }
    }
    let status = current_status(state, &settings).await;
    if !asked && let Some((sent, at)) = &sync.sent {
        let wait = left(Some(*at), if *sent == status { beat } else { MIN_GAP });
        if !wait.is_zero() {
            return wait;
        }
    }
    match call(state, &who, asked || open, Method::PUT, "/v1/me/status", Some(&json!(status))).await {
        Ok(lists) => {
            sync.sent = Some((status, Instant::now()));
            apply(state, sync, &who, lists);
            if has_friends() { beat } else { Duration::ZERO }
        }
        Err(fault) => failed(state, sync, fault),
    }
}

pub fn start(state: Arc<AppState>) {
    let ready = Arc::new(Notify::new());
    let page = ready.clone();
    state.app.once("ui://ready", move |_| page.notify_one());
    tauri::async_runtime::spawn(async move {
        let _ = tokio::time::timeout(Duration::from_secs(10), ready.notified()).await;
        loop {
            let wait = tokio::select! {
                wait = tick(&state, false) => wait,
                _ = state.friends.closing.notified() => return,
            };
            tokio::select! {
                _ = state.presence.moved.notified() => {}
                _ = tokio::time::sleep(wait) => {}
                _ = state.friends.closing.notified() => return,
            }
        }
    });
}

pub async fn shutdown(state: &AppState) {
    state.friends.closing.notify_one();
    let leave = async {
        let _sync = state.friends.sync.lock().await;
        go_offline(state).await;
    };
    let _ = tokio::time::timeout(Duration::from_secs(1), leave).await;
}

pub(crate) async fn forget(state: &AppState, uuid: &str) {
    let uuid = uuid.replace('-', "").to_lowercase();
    let mut sync = state.friends.sync.lock().await;
    save_seen(state, &uuid, None);
    if sync.me.as_deref() == Some(uuid.as_str()) {
        *state.friends.online_as.lock().unwrap() = None;
        *sync = Sync { me: Some(uuid.clone()), ..Sync::default() };
        *state.friends.view.lock().unwrap() = FriendsView { me: Some(uuid), ..FriendsView::default() };
        emit(state, &[]);
    }
}

async fn act(state: &AppState, method: Method, path: &str, body: Option<Value>) -> Result<Option<String>> {
    let mut sync = state.friends.sync.lock().await;
    let Some(who) = settle(state, &mut sync).await else {
        bail!("Sign in with a Microsoft account first.");
    };
    if !who.owns_game {
        bail!("Friends needs an account that owns Minecraft: Java Edition.");
    }
    let mut lists = call(state, &who, true, method, path, body.as_ref()).await?;
    let result = lists.result.take();
    apply(state, &mut sync, &who, lists);
    state.presence.moved.notify_one();
    Ok(result)
}

fn player_path(uuid: &str, rest: &str) -> Result<String> {
    if uuid.len() != 32 || !uuid.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("That isn't a Minecraft player.");
    }
    Ok(format!("/v1/friends/{}{rest}", uuid.to_lowercase()))
}

fn snapshot(state: &AppState) -> FriendsView {
    state.friends.view.lock().unwrap().clone()
}

#[tauri::command]
pub fn friends_view(state: State<'_, Arc<AppState>>) -> FriendsView {
    snapshot(&state)
}

#[tauri::command]
pub fn friends_watch(state: State<'_, Arc<AppState>>, open: bool) -> FriendsView {
    if state.friends.open.swap(open, Ordering::SeqCst) != open && open {
        let fresh = state.friends.sync.try_lock().is_ok_and(|s| s.fails == 0 && s.checked.is_some_and(|t| t.elapsed() < MIN_GAP));
        let state = state.inner().clone();
        tauri::async_runtime::spawn(async move {
            if !fresh {
                tick(&state, true).await;
            }
            state.presence.moved.notify_one();
        });
    }
    snapshot(&state)
}

#[tauri::command]
pub async fn friends_refresh(state: State<'_, Arc<AppState>>) -> Result<FriendsView> {
    tick(&state, true).await;
    state.presence.moved.notify_one();
    Ok(snapshot(&state))
}

#[derive(Debug, Serialize)]
pub struct Added {
    pub name: String,
    pub accepted: bool,
}

#[tauri::command]
pub async fn add_friend(state: State<'_, Arc<AppState>>, name: String) -> Result<Added> {
    let found = skins::find_player(&state, &name).await?;
    let uuid = found.id.replace('-', "").to_lowercase();
    let view = snapshot(&state);
    if view.me.as_deref() == Some(uuid.as_str()) {
        bail!("That's you. Add someone else's name.");
    }
    if view.friends.iter().any(|f| f.uuid == uuid) {
        bail!("You and {} are already friends.", found.name);
    }
    if view.outgoing.iter().any(|p| p.uuid == uuid) {
        bail!("You already asked {}. They haven't answered yet.", found.name);
    }
    if view.blocked.iter().any(|p| p.uuid == uuid) {
        bail!("You blocked {}. Unblock them first.", found.name);
    }
    let result = act(&state, Method::POST, "/v1/friends", Some(json!({ "uuid": uuid }))).await?;
    Ok(Added { name: found.name, accepted: result.as_deref() == Some("accepted") })
}

#[tauri::command]
pub async fn accept_friend(state: State<'_, Arc<AppState>>, uuid: String) -> Result<()> {
    act(&state, Method::PUT, &player_path(&uuid, "")?, None).await.map(|_| ())
}

#[tauri::command]
pub async fn remove_friend(state: State<'_, Arc<AppState>>, uuid: String) -> Result<()> {
    act(&state, Method::DELETE, &player_path(&uuid, "")?, None).await.map(|_| ())
}

#[tauri::command]
pub async fn set_friend_blocked(state: State<'_, Arc<AppState>>, uuid: String, blocked: bool) -> Result<()> {
    let method = if blocked { Method::PUT } else { Method::DELETE };
    act(&state, method, &player_path(&uuid, "/block")?, None).await.map(|_| ())
}

#[tauri::command]
pub async fn friend_head(state: State<'_, Arc<AppState>>, uuid: String) -> Result<Option<String>> {
    static HEADS: Mutex<Option<Heads>> = Mutex::new(None);
    static SLOTS: Semaphore = Semaphore::const_new(4);
    player_path(&uuid, "")?;
    let known = |uuid: &str| HEADS.lock().unwrap().get_or_insert_default().get(uuid).filter(|(at, _)| at.elapsed() < HEAD_TTL).map(|(_, h)| h.clone());
    if let Some(head) = known(&uuid) {
        return Ok(head);
    }
    let _slot = SLOTS.acquire().await;
    if let Some(head) = known(&uuid) {
        return Ok(head);
    }
    let saved = state.cache_dir().join("heads").join(&uuid);
    let Ok(skin) = skins::player_skin(&state, &uuid).await else {
        return Ok(std::fs::read_to_string(saved).ok());
    };
    let head = skin.map(|s| s.data_url);
    if let Some(data) = &head {
        let _ = util::write_atomic(&saved, data.as_bytes());
    }
    HEADS.lock().unwrap().get_or_insert_default().insert(uuid, (Instant::now(), head.clone()));
    Ok(head)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinPlan {
    pub name: String,
    pub server: String,
    pub server_name: Option<String>,
    pub version: Option<String>,
    pub instance_id: Option<String>,
}

fn pick_instance(all: &[Instance], selected: Option<&str>, version: Option<&str>, busy: impl Fn(&str) -> bool) -> Option<String> {
    all.iter()
        .filter(|i| Some(i.game_version.as_str()) == version)
        .max_by_key(|i| (!busy(&i.id), selected == Some(i.id.as_str()), i.last_played, i.created_at))
        .map(|i| i.id.clone())
}

#[tauri::command]
pub async fn plan_friend_join(state: State<'_, Arc<AppState>>, uuid: String) -> Result<JoinPlan> {
    let Some(friend) = snapshot(&state).friends.into_iter().find(|f| f.uuid == uuid) else {
        bail!("You're not friends anymore.");
    };
    let Some(status) = friend.status.filter(|s| s.state == "server") else {
        bail!("{} isn't on a server anymore.", friend.name);
    };
    let Some(server) = status.server.as_deref().and_then(public_address) else {
        bail!("KØRA can't tell which server {} is on.", friend.name);
    };
    if stays_home(&server).await == Some(true) {
        bail!("{}'s server is on a home network, so you can't join it from here.", friend.name);
    }
    let selected = state.settings().selected_instance;
    let instance_id = pick_instance(&instances::list_all(&state), selected.as_deref(), status.version.as_deref(), |id| state.in_use(id));
    Ok(JoinPlan { name: friend.name, server_name: servers::name_for(&state, &server), server, version: status.version, instance_id })
}

#[tauri::command]
pub fn friends_stand_in(state: State<'_, Arc<AppState>>, player: Option<StandIn>) -> Result<()> {
    if !cfg!(debug_assertions) {
        bail!("Only available in development builds.");
    }
    *STAND_IN.lock().unwrap() = player;
    state.presence.poke();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_local_addresses_private() {
        for local in [
            "localhost", "LOCALHOST.", "localhost:25570", "127.0.0.1", "127.0.0.1:25565", "127.1", "2130706433", "0x7f000001", "017700000001",
            "10.0.0.2", "10.0.0.2:25570", "172.16.0.1", "172.31.255.255", "192.168.1.20:25565", "192.168.257", "169.254.10.10", "100.64.0.1",
            "100.127.255.254", "0.0.0.0", "255.255.255.255", "224.0.0.1", "198.18.0.5", "192.0.2.1", "[::1]", "[::1]:25565", "[::]", "[fe80::1]",
            "[fd12:3456::1]:25570", "[::ffff:192.168.0.2]", "[64:ff9b::c0a8:1]", "[2001:db8::1]", "[2002:c0a8:101::1]", "steamdeck", "my-pc:25565",
            "nas.local", "server.lan", "box.home.arpa", "mc.internal", "world.localhost",
        ] {
            assert_eq!(public_address(local), None, "{local}");
        }
    }

    #[test]
    fn shares_public_addresses_in_one_form() {
        for (typed, shared) in [
            ("mc.hypixel.net", "mc.hypixel.net"),
            (" MC.Hypixel.net. ", "mc.hypixel.net"),
            ("mc.hypixel.net:25565", "mc.hypixel.net"),
            ("play.example.com:25570", "play.example.com:25570"),
            ("1.1.1.1", "1.1.1.1"),
            ("172.32.0.1:1234", "172.32.0.1:1234"),
            ("100.128.0.1", "100.128.0.1"),
            ("[2606:4700:0:0::1111]:25570", "[2606:4700::1111]:25570"),
            ("[64:ff9b::101:101]", "[64:ff9b::101:101]"),
        ] {
            assert_eq!(public_address(typed).as_deref(), Some(shared), "{typed}");
        }
    }

    #[test]
    fn refuses_anything_that_is_not_an_address() {
        for bad in [
            "", " ", "-Xmx1G.com", "--demo", "-foo.example.com:25565", "play.example.com --demo", "play.example.com\n--demo", "a.com:0", "a.com:99999", "a.com:x",
            "a.com:25565:1", "http://a.com", "a.com/x", "a.com?x", "user@a.com", "${auth_access_token}.com", "%USERPROFILE%.com", "\"a.com\"", "a.com;b", "[::1", "[a.com]/x",
            "[2606:4700::1111%eth0]", "[2606:4700::1111]x", "999.1.1.1", "пример.com",
        ] {
            assert_eq!(public_address(bad), None, "{bad}");
        }
        assert_eq!(public_address(&format!("{}.com", "a".repeat(260))), None);
    }

    #[test]
    fn spots_names_that_lead_home() {
        let ips = |list: &[&str]| list.iter().map(|i| i.parse().unwrap()).collect::<Vec<IpAddr>>();
        assert!(leads_home(&ips(&["192.168.1.5"])));
        assert!(leads_home(&ips(&["1.1.1.1", "127.0.0.1"])));
        assert!(leads_home(&ips(&["fd00::2"])));
        assert!(!leads_home(&ips(&["1.1.1.1", "2606:4700::1111"])));
        assert!(!leads_home(&ips(&["198.18.0.12"])));
    }

    fn instance(id: &str, version: &str, last_played: Option<i64>, created_at: i64) -> Instance {
        Instance { id: id.into(), game_version: version.into(), last_played, created_at, ..Instance::default() }
    }

    #[test]
    fn picks_the_instance_to_join_with() {
        let all = [
            instance("old", "26.3", Some(10), 1),
            instance("recent", "26.3", Some(20), 2),
            instance("fresh", "26.3", None, 99),
            instance("other", "1.21.4", Some(500), 3),
        ];
        let pick = |selected, version, busy: &[&str]| pick_instance(&all, selected, Some(version), |id| busy.contains(&id));
        assert_eq!(pick(Some("old"), "26.3", &[]).as_deref(), Some("old"));
        assert_eq!(pick(Some("other"), "26.3", &[]).as_deref(), Some("recent"));
        assert_eq!(pick(None, "26.3", &[]).as_deref(), Some("recent"));
        assert_eq!(pick(None, "26.3", &["recent"]).as_deref(), Some("old"));
        assert_eq!(pick(Some("old"), "26.3", &["old"]).as_deref(), Some("recent"));
        assert_eq!(pick(Some("old"), "26.3", &["old", "recent", "fresh"]).as_deref(), Some("old"));
        assert_eq!(pick(None, "26.3", &["old", "recent"]).as_deref(), Some("fresh"));
        assert_eq!(pick(Some("old"), "1.21.4", &[]).as_deref(), Some("other"));
        assert_eq!(pick(Some("old"), "1.21", &[]), None);
        assert_eq!(pick_instance(&all, Some("old"), None, |_| false), None);
    }

    #[test]
    fn tells_what_is_new_once() {
        let person = |id: &str| Person { uuid: id.into(), name: id.to_uppercase(), created: 0 };
        let friend = |id: &str| Friend { uuid: id.into(), name: id.to_uppercase(), badge: None, online: false, status: None };
        let lists = Lists { friends: vec![friend("a"), friend("b")], incoming: vec![person("c"), person("d")], ..Lists::default() };
        let seen = Seen { incoming: vec!["c".into()], outgoing: vec!["a".into()] };
        let kinds: Vec<_> = news(&seen, &lists).into_iter().map(|n| (n.kind, n.name)).collect();
        assert_eq!(kinds, [("request", "D".to_string()), ("accepted", "A".to_string())]);
        assert!(news(&Seen { incoming: vec!["c".into(), "d".into()], outgoing: vec![] }, &lists).is_empty());
    }

    #[test]
    fn backs_off_up_to_five_minutes() {
        let secs: Vec<u64> = [1, 2, 3, 4, 5, 6, 7, 60].map(|n| back_off(n).as_secs()).to_vec();
        assert_eq!(secs, [10, 20, 40, 80, 160, 320, 320, 320]);
    }

    #[test]
    fn game_versions() {
        for good in ["26.3", "1.21.11", "24w14a", "1.20.1-forge", "26.4 Pre-Release 1"] {
            assert!(valid_version(good), "{good}");
        }
        for bad in ["", "-1", " 26.3", "<b>", "26.3\n", "123456789012345678901234567890123"] {
            assert!(!valid_version(bad), "{bad}");
        }
    }

    #[test]
    fn player_paths_only_take_uuids() {
        assert_eq!(player_path("A3656B003A2940E8B2315FDD4037B8E5", "/block").unwrap(), "/v1/friends/a3656b003a2940e8b2315fdd4037b8e5/block");
        for bad in ["", "../me", "a3656b00-3a29-40e8-b231-5fdd4037b8e5", "a3656b003a2940e8b2315fdd4037b8e/"] {
            assert!(player_path(bad, "").is_err(), "{bad}");
        }
    }
}
