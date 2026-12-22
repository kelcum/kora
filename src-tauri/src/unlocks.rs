use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{Emitter, Listener, State};
use tokio::sync::Notify;

use crate::auth::{self, Account, Identity};
use crate::cosmetics;
use crate::error::Result;
use crate::memories::{self, Memory};
use crate::state::AppState;
use crate::util;

const UNLOCKS: &[(&str, &str, &str, &str, &str)] = &[
    ("diamond", "hat", "Diamond tiara", "Find your first diamonds", "story.mine_diamond"),
    ("horns", "hat", "Dragon horns", "Defeat the Ender Dragon", "end.kill_dragon"),
    ("ender", "wings", "Ender wings", "Find a pair of elytra", "end.elytra"),
    ("netherite", "wings", "Netherite wings", "Wear full netherite armor", "nether.netherite_armor"),
    ("sculk", "aura", "Sculk aura", "Come face to face with the Warden", "minecraft:warden"),
    ("beacon", "aura", "Beacon aura", "Run a beacon at full power", "nether.create_full_beacon"),
];
const RETRY: Duration = Duration::from_secs(20);
const RETRY_MAX: Duration = Duration::from_secs(15 * 60);
const IDLE: Duration = Duration::from_secs(6 * 3600);

static CHANGED: Notify = Notify::const_new();
static LOOK: AtomicBool = AtomicBool::new(false);
static CHECKING: AtomicBool = AtomicBool::new(false);
static STORE: Mutex<()> = Mutex::new(());
static SYNC: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Progress {
    scanned: bool,
    earned: Vec<String>,
    saved: Vec<String>,
    news: Vec<String>,
    known: bool,
    owner: bool,
    paused: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct Reply {
    unlocked: Vec<String>,
    #[serde(default)]
    owner: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub how: &'static str,
    pub open: bool,
    pub needs_mod: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockStatus {
    pub account: Option<String>,
    pub looks: Vec<Look>,
    pub news: Vec<String>,
    pub owner: bool,
    pub known: bool,
    pub checking: bool,
}

fn matches<'a>(memories: impl IntoIterator<Item = &'a Memory>) -> Vec<String> {
    let seen: Vec<&str> = memories.into_iter().filter_map(|m| m.advancement_id.as_deref()).collect();
    UNLOCKS.iter().filter(|u| seen.contains(&u.4)).map(|u| u.0.to_string()).collect()
}

fn counts_for(memory: &Memory, uuid: &str) -> bool {
    memory.account.as_deref().is_none_or(|a| key(a) == key(uuid))
}

impl Progress {
    fn earn(&mut self, ids: Vec<String>) {
        for id in ids {
            if self.earned.contains(&id) {
                continue;
            }
            if !self.owner && !self.saved.contains(&id) {
                self.news.push(id.clone());
            }
            self.earned.push(id);
        }
    }

    fn pending(&self) -> Vec<String> {
        self.earned.iter().filter(|id| !self.saved.contains(id)).cloned().collect()
    }

    fn learn(&mut self, reply: Reply) {
        if !self.known {
            self.news.retain(|id| !reply.unlocked.contains(id));
        }
        self.known = true;
        self.owner = reply.owner;
        self.saved = reply.unlocked;
        if self.owner {
            self.news.clear();
        }
    }

    fn open(&self, id: &str) -> bool {
        self.owner || self.earned.iter().chain(&self.saved).any(|i| i == id)
    }
}

fn key(uuid: &str) -> String {
    uuid.replace('-', "").to_lowercase()
}

fn progress(state: &AppState, uuid: &str) -> Progress {
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let mut all: HashMap<String, Progress> = util::read_json_or_default(&state.root.join("unlocks.json"));
    all.remove(&key(uuid)).unwrap_or_default()
}

fn change(state: &AppState, uuid: &str, f: impl FnOnce(&mut Progress)) -> Progress {
    let _guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let path = state.root.join("unlocks.json");
    let mut all: HashMap<String, Progress> = util::read_json_or_default(&path);
    let entry = all.entry(key(uuid)).or_default();
    let before = entry.clone();
    f(entry);
    let after = entry.clone();
    if after != before
        && let Err(e) = util::write_json(&path, &all)
    {
        log::warn!("Couldn't note an unlock: {e}");
    }
    after
}

pub fn start(state: Arc<AppState>) {
    state.app.listen("settings://changed", |_| poke());
    tauri::async_runtime::spawn(run(state));
}

pub fn poke() {
    CHANGED.notify_one();
}

pub fn account_of(state: &AppState, player: &str) -> Option<String> {
    let account = auth::load_accounts(state).into_iter().find(|a| a.name == player).or_else(|| auth::active_account(state));
    account.map(|a| a.uuid)
}

pub fn remembered(state: &AppState, memory: &Memory) {
    let ids = matches([memory]);
    let Some(uuid) = memory.account.as_deref().filter(|_| !ids.is_empty()) else { return };
    change(state, uuid, |p| p.earn(ids));
    announce(state);
    poke();
}

pub async fn hold() -> tokio::sync::MutexGuard<'static, ()> {
    SYNC.lock().await
}

pub fn forget(state: &AppState, uuid: &str) {
    change(state, uuid, |p| {
        p.saved.clear();
        p.news.clear();
        p.paused = true;
    });
    announce(state);
}

pub fn resume(state: &AppState, uuid: &str) {
    if progress(state, uuid).paused {
        change(state, uuid, |p| p.paused = false);
        poke();
    }
}

pub async fn claim_first(state: &AppState, account: &Account, token: &str, id: &str) {
    if !UNLOCKS.iter().any(|u| u.0 == id) {
        return;
    }
    change(state, &account.uuid, |p| p.paused = false);
    let now = progress(state, &account.uuid);
    if now.pending().iter().any(|i| i == id)
        && let Err(e) = sync(state, account, token).await
    {
        log::warn!("Couldn't save an unlock yet: {e}");
    }
}

async fn run(state: Arc<AppState>) {
    let mut retry = RETRY;
    loop {
        let look = LOOK.swap(false, Ordering::SeqCst);
        let wait = match check(&state, look).await {
            Ok(()) => {
                retry = RETRY;
                IDLE
            }
            Err(e) => {
                log::debug!("Unlocks: {e}");
                LOOK.fetch_or(look, Ordering::SeqCst);
                let wait = retry;
                retry = (retry * 2).min(RETRY_MAX);
                wait
            }
        };
        CHECKING.store(false, Ordering::SeqCst);
        announce(&state);
        tokio::select! {
            _ = CHANGED.notified() => {}
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

async fn check(state: &Arc<AppState>, look: bool) -> Result<()> {
    if !state.settings_loaded() {
        return Ok(());
    }
    let settings = state.settings();
    let Some(account) = auth::active_account(state) else { return Ok(()) };
    let mut now = progress(state, &account.uuid);
    if settings.memories && !now.scanned && state.data_dir().is_dir() {
        let dir = memories::dir(state);
        let uuid = account.uuid.clone();
        let ids = tokio::task::spawn_blocking(move || matches(memories::all(&dir).iter().filter(|m| counts_for(m, &uuid)))).await.unwrap_or_default();
        now = change(state, &account.uuid, |p| {
            p.scanned = true;
            p.earn(ids);
        });
    }
    if !settings.cosmetics || !account.owns_game || now.paused || (!look && now.pending().is_empty()) {
        return Ok(());
    }
    let (account, token) = cosmetics::account_token(state).await?;
    sync(state, &account, &token).await
}

async fn sync(state: &AppState, account: &Account, token: &str) -> Result<()> {
    let _one_at_a_time = SYNC.lock().await;
    let mut now = progress(state, &account.uuid);
    if now.paused {
        return Ok(());
    }
    if !now.known || now.pending().is_empty() {
        let reply = ask(state, account, token, None).await?;
        now = change(state, &account.uuid, |p| p.learn(reply));
    }
    let pending = now.pending();
    if !pending.is_empty() {
        let reply = ask(state, account, token, Some(&pending)).await?;
        change(state, &account.uuid, |p| p.learn(reply));
    }
    Ok(())
}

async fn ask(state: &AppState, account: &Account, token: &str, ids: Option<&[String]>) -> Result<Reply> {
    let identity = Identity {
        name: account.name.clone(),
        uuid: account.uuid.clone(),
        token: token.to_string(),
        xuid: "0".into(),
        user_type: "msa".into(),
        demo: false,
    };
    let url = format!("{}/v1/me/unlocks", cosmetics::api());
    let mut again = true;
    loop {
        let bearer = cosmetics::game_token(state, &identity).await?;
        let req = match ids {
            Some(ids) => state.http.put(&url).json(&json!({ "ids": ids })),
            None => state.http.get(&url),
        };
        let resp = req.bearer_auth(bearer).send().await?;
        if resp.status().as_u16() == 401 && again {
            again = false;
            cosmetics::forget_token();
            continue;
        }
        if !resp.status().is_success() {
            return Err(cosmetics::api_error(resp).await);
        }
        return Ok(resp.json().await?);
    }
}

fn status(state: &AppState) -> UnlockStatus {
    let settings = state.settings();
    let account = auth::active_account(state);
    let now = account.as_ref().map(|a| progress(state, &a.uuid)).unwrap_or_default();
    let online = settings.cosmetics && account.as_ref().is_some_and(|a| a.owns_game) && !now.paused;
    UnlockStatus {
        looks: UNLOCKS.iter().map(|&(id, kind, name, how, by)| Look { id, kind, name, how, open: now.open(id), needs_mod: by.contains(':') }).collect(),
        news: if now.known && online { now.news.clone() } else { vec![] },
        owner: now.owner,
        known: now.known || !online,
        checking: online && !now.known && CHECKING.load(Ordering::SeqCst),
        account: account.map(|a| a.uuid),
    }
}

fn announce(state: &AppState) {
    let status = status(state);
    if !status.news.is_empty() {
        let _ = state.app.emit("unlock://earned", &status);
    }
    let _ = state.app.emit("unlock://changed", &status);
}

#[tauri::command]
pub fn unlock_status(state: State<'_, Arc<AppState>>, refresh: bool) -> UnlockStatus {
    if refresh {
        LOOK.store(true, Ordering::SeqCst);
        CHECKING.store(true, Ordering::SeqCst);
        poke();
    }
    status(&state)
}

#[tauri::command]
pub fn unlocks_seen(state: State<'_, Arc<AppState>>, account: String, ids: Vec<String>) {
    change(&state, &account, |p| p.news.retain(|id| !ids.contains(id)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(id: Option<&str>) -> Memory {
        serde_json::from_value(json!({
            "id": "20261222-120000-abcdef", "at": 1, "instanceId": "a", "instanceName": "A", "gameVersion": "26.3", "loader": "fabric",
            "world": null, "server": null, "category": "treasure", "title": "T", "description": "D", "advancement": "A",
            "advancementId": id, "favorite": false
        }))
        .unwrap()
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn reply(list: &[&str], owner: bool) -> Reply {
        Reply { unlocked: ids(list), owner }
    }

    #[test]
    fn every_milestone_opens_its_own_look() {
        for (memory_id, look) in [
            ("story.mine_diamond", "diamond"),
            ("end.kill_dragon", "horns"),
            ("end.elytra", "ender"),
            ("nether.netherite_armor", "netherite"),
            ("minecraft:warden", "sculk"),
            ("nether.create_full_beacon", "beacon"),
        ] {
            assert_eq!(matches([&memory(Some(memory_id))]), ids(&[look]));
        }
    }

    #[test]
    fn near_misses_open_nothing() {
        for id in [
            None,
            Some(""),
            Some("story.shiny_gear"),
            Some("nether.create_beacon"),
            Some("end.respawn_dragon"),
            Some("nether.obtain_ancient_debris"),
            Some("minecraft:deep_dark"),
            Some("warden"),
            Some("othermod:story.mine_diamond"),
        ] {
            assert!(matches([&memory(id)]).is_empty(), "{id:?}");
        }
    }

    #[test]
    fn repeats_count_once() {
        let all = [memory(Some("end.elytra")), memory(None), memory(Some("end.elytra")), memory(Some("story.mine_diamond"))];
        assert_eq!(matches(&all), ids(&["diamond", "ender"]));
        let mut p = Progress::default();
        p.earn(matches(&all));
        p.earn(matches(&all));
        assert_eq!(p.earned, ids(&["diamond", "ender"]));
        assert_eq!(p.news, ids(&["diamond", "ender"]));
    }

    #[test]
    fn claims_are_sent_once() {
        let mut p = Progress::default();
        p.earn(ids(&["diamond"]));
        p.learn(reply(&[], false));
        assert_eq!(p.pending(), ids(&["diamond"]));
        assert_eq!(p.news, ids(&["diamond"]));
        p.learn(reply(&["diamond"], false));
        assert!(p.pending().is_empty());
        assert_eq!(p.news, ids(&["diamond"]));
        p.earn(ids(&["diamond"]));
        assert!(p.pending().is_empty());
        p.earn(ids(&["horns"]));
        assert_eq!(p.pending(), ids(&["horns"]));
    }

    #[test]
    fn a_look_from_another_computer_is_not_news() {
        let mut p = Progress::default();
        p.earn(ids(&["diamond", "ender"]));
        p.learn(reply(&["diamond", "sculk"], false));
        assert_eq!(p.news, ids(&["ender"]));
        assert!(p.open("sculk") && p.open("diamond") && p.open("ender"));
        assert!(!p.open("horns"));
        p.earn(ids(&["sculk"]));
        assert_eq!(p.news, ids(&["ender"]));
    }

    #[test]
    fn the_owner_has_everything_and_hears_nothing() {
        let all: Vec<&str> = UNLOCKS.iter().map(|u| u.0).collect();
        let mut p = Progress::default();
        p.earn(ids(&["diamond"]));
        p.learn(reply(&all, true));
        assert!(UNLOCKS.iter().all(|u| p.open(u.0)));
        assert!(p.news.is_empty() && p.pending().is_empty());
        p.earn(ids(&["horns"]));
        assert!(p.news.is_empty() && p.pending().is_empty());
    }

    #[test]
    fn memories_on_disk_count_and_other_files_do_not() {
        let dir = std::env::temp_dir().join(format!("kora-unlocks-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        util::write_json(&dir.join("a.json"), &memory(Some("nether.netherite_armor"))).unwrap();
        util::write_json(&dir.join("b.json"), &memory(Some("minecraft:warden"))).unwrap();
        util::write_json(&dir.join("sightings.json"), &json!({ "world:a/b": ["minecraft:warden", "story.mine_diamond"] })).unwrap();
        std::fs::write(dir.join("broken.json"), b"{ story.mine_diamond").unwrap();
        let found = matches(&memories::all(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, ids(&["netherite", "sculk"]));
    }

    #[test]
    fn a_memory_only_counts_for_the_account_that_made_it() {
        let (old, mut new) = (memory(Some("story.mine_diamond")), memory(Some("end.kill_dragon")));
        new.account = Some("0A1B2C3D-4E5F-4A7B-8C9D-0E1F2A3B4C5D".into());
        let found = |uuid: &str| matches([&old, &new].into_iter().filter(|m| counts_for(m, uuid)));
        assert_eq!(found("0a1b2c3d4e5f4a7b8c9d0e1f2a3b4c5d"), ids(&["diamond", "horns"]));
        assert_eq!(found("11111111-2222-4333-8444-555555555555"), ids(&["diamond"]));
    }

    #[test]
    fn old_progress_files_still_load() {
        let p: Progress = serde_json::from_str(r#"{"earned":["diamond"],"later":1}"#).unwrap();
        assert_eq!(p, Progress { earned: ids(&["diamond"]), ..Progress::default() });
    }
}
