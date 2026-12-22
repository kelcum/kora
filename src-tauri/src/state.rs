use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::error::Result;
use crate::minecraft::manifest::VersionManifest;
use crate::settings::Settings;
use crate::tasks::Tasks;
use crate::util;

pub const USER_AGENT: &str = concat!("vitra-launcher/", env!("CARGO_PKG_VERSION"));

pub struct RunningGame {
    pub pid: u32,
    pub started_at: i64,
    pub kill: tokio::sync::watch::Sender<bool>,
    pub log: tokio::sync::mpsc::WeakUnboundedSender<crate::minecraft::launch::LogLine>,
}

pub struct AppState {
    pub app: AppHandle,
    pub root: PathBuf,
    settings: RwLock<Settings>,
    settings_loaded: AtomicBool,
    settings_write: Mutex<()>,
    pub http: reqwest::Client,
    pub tasks: Tasks,
    pub running: Mutex<HashMap<String, RunningGame>>,
    pub launching: Mutex<HashSet<String>>,
    pub presence: crate::presence::Presence,
    pub friends: crate::friends::Friends,
    pub manifest: tokio::sync::Mutex<Option<(i64, VersionManifest)>>,
    pub auth_cancel: Mutex<Option<tokio::sync::watch::Sender<bool>>>,
}

impl AppState {
    pub fn new(app: AppHandle, root: PathBuf) -> Result<Arc<Self>> {
        std::fs::create_dir_all(&root)?;
        let loaded = Settings::load(&root.join("settings.json"));
        let settings_loaded = loaded.is_some();
        let mut settings = loaded.unwrap_or_default();
        if settings_loaded && settings.msa_client_id.as_deref().map(str::trim) == Some(crate::auth::builtin_client_id().as_str()) {
            settings.msa_client_id = None;
            let _ = util::write_json(&root.join("settings.json"), &settings);
        }
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(45))
            .pool_max_idle_per_host(32)
            .build()?;
        Ok(Arc::new(Self {
            tasks: Tasks::new(app.clone()),
            app,
            root,
            settings: RwLock::new(settings),
            settings_loaded: AtomicBool::new(settings_loaded),
            settings_write: Mutex::new(()),
            http,
            running: Mutex::new(HashMap::new()),
            launching: Mutex::new(HashSet::new()),
            presence: Default::default(),
            friends: Default::default(),
            manifest: tokio::sync::Mutex::new(None),
            auth_cancel: Mutex::new(None),
        }))
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().expect("settings lock").clone()
    }

    pub fn settings_loaded(&self) -> bool {
        self.settings_loaded.load(Ordering::SeqCst)
    }

    pub fn recover_settings(&self) -> bool {
        let _guard = self.settings_write.lock().unwrap_or_else(|e| e.into_inner());
        if self.settings_loaded() {
            return true;
        }
        let Some(settings) = Settings::load(&self.root.join("settings.json")) else {
            return false;
        };
        *self.settings.write().expect("settings lock") = settings.clone();
        self.settings_loaded.store(true, Ordering::SeqCst);
        let _ = self.app.emit("settings://changed", &settings);
        let _ = self.app.emit("instances://changed", ());
        true
    }

    fn store_settings(&self, settings: Settings) -> Result<()> {
        if self.settings_loaded() {
            util::write_json(&self.root.join("settings.json"), &settings)?;
        }
        *self.settings.write().expect("settings lock") = settings;
        Ok(())
    }

    pub fn replace_settings(&self, settings: Settings) -> Result<()> {
        let _guard = self.settings_write.lock().unwrap_or_else(|e| e.into_inner());
        self.store_settings(settings)
    }

    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let s = {
            let _guard = self.settings_write.lock().unwrap_or_else(|e| e.into_inner());
            let mut s = self.settings();
            f(&mut s);
            self.store_settings(s.clone())?;
            s
        };
        let _ = self.app.emit("settings://changed", &s);
        Ok(s)
    }

    pub fn in_use(&self, id: &str) -> bool {
        self.launching.lock().unwrap().contains(id) || self.running.lock().unwrap().contains_key(id)
    }

    pub fn data_dir(&self) -> PathBuf {
        match self.settings().game_data_dir {
            Some(dir) if !dir.trim().is_empty() => PathBuf::from(if cfg!(windows) { dir.trim().replace('/', "\\") } else { dir }),
            _ => self.root.clone(),
        }
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.data_dir().join("libraries")
    }
    pub fn assets_dir(&self) -> PathBuf {
        self.data_dir().join("assets")
    }
    pub fn versions_dir(&self) -> PathBuf {
        self.data_dir().join("versions")
    }
    pub fn runtimes_dir(&self) -> PathBuf {
        self.data_dir().join("runtimes")
    }
    pub fn instances_dir(&self) -> PathBuf {
        self.data_dir().join("instances")
    }
    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }
    pub fn skins_dir(&self) -> PathBuf {
        self.root.join("skins")
    }
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir().join("backups")
    }
}
