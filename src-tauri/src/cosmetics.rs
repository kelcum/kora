use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use base64::Engine;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::sha2::{Digest, Sha256};
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::path::BaseDirectory;
use tauri::{Manager, State};

use crate::auth::{self, Account, Identity};
use crate::bail;
use crate::error::{Error, Result};
use crate::instances::Instance;
use crate::minecraft::loaders::version_key;
use crate::state::AppState;
use crate::util;

const API: &str = "https://api.xan.gripe";
const TOKEN_MARGIN_MS: i64 = 2 * 3600 * 1000;

const TARGETS: [(&str, &str, &[&str]); 11] = [
    ("26.4", "0.18.0", &["26.4", "26.4.1"]),
    ("26.3", "0.18.0", &["26.3"]),
    ("26.2", "0.18.0", &["26.2"]),
    ("26.1", "0.18.0", &["26.1", "26.1.1", "26.1.2"]),
    ("1.21.11", "0.17.0", &["1.21.11"]),
    ("1.21.10", "0.16.0", &["1.21.9", "1.21.10"]),
    ("1.21.8", "0.16.0", &["1.21.6", "1.21.7", "1.21.8"]),
    ("1.21.5", "0.16.0", &["1.21.5"]),
    ("1.21.4", "0.16.0", &["1.21.4"]),
    ("1.21.1", "0.15.11", &["1.21", "1.21.1"]),
    ("1.20.1", "0.14.21", &["1.20", "1.20.1"]),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VitraCape {
    pub id: String,
    pub url: String,
    pub w: u32,
    pub h: u32,
    pub frames: u32,
    pub delay: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub slug: String,
    pub name: String,
    pub cape: VitraCape,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CosmeticsStatus {
    pub cape: Option<VitraCape>,
    pub presets: Vec<Preset>,
    pub online: Option<u64>,
    pub players: Option<u64>,
}

static GAME_TOKEN: Mutex<Option<(String, String, i64)>> = Mutex::new(None);

pub(crate) fn api() -> String {
    if cfg!(debug_assertions) && let Ok(url) = std::env::var("KORA_API") {
        return url;
    }
    API.to_string()
}

pub(crate) fn cached_token(uuid: &str) -> Option<String> {
    let (owner, token, expires) = GAME_TOKEN.lock().unwrap().clone()?;
    (owner.replace('-', "") == uuid && expires - util::now_millis() > TOKEN_MARGIN_MS).then_some(token)
}

pub(crate) fn forget_token() {
    *GAME_TOKEN.lock().unwrap() = None;
}

fn certificates_url() -> String {
    if cfg!(debug_assertions) && std::env::var("KORA_API").is_ok() {
        return format!("{}/player/certificates", api());
    }
    "https://api.minecraftservices.com/player/certificates".to_string()
}

pub(crate) async fn account_token(state: &AppState) -> Result<(Account, String)> {
    if cfg!(debug_assertions)
        && std::env::var("KORA_API").is_ok()
        && let Some(account) = auth::active_account(state)
    {
        let token = format!("test:{}", account.uuid);
        return Ok((account, token));
    }
    auth::access_token(state).await
}

pub(crate) async fn api_error(resp: reqwest::Response) -> Error {
    let status = resp.status();
    let msg = resp.json::<Value>().await.ok().and_then(|v| v["error"].as_str().map(String::from));
    Error::Msg(msg.unwrap_or_else(|| format!("KØRA's cape server answered {status}.")))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Certificates {
    key_pair: KeyPair,
    public_key_signature_v2: String,
    expires_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyPair {
    private_key: String,
    public_key: String,
}

async fn proof(state: &AppState, uuid: &str, token: &str, purpose: &str) -> Result<Value> {
    let resp = state.http.post(certificates_url()).bearer_auth(token).send().await?;
    if !resp.status().is_success() {
        bail!("Mojang didn't hand out this account's key ({}). Try signing in again.", resp.status());
    }
    let certs: Certificates = resp.json().await?;
    let b64 = base64::engine::general_purpose::STANDARD;
    let der = |pem: &str| b64.decode(pem.lines().filter(|l| !l.starts_with("-----")).collect::<String>());
    let private = der(&certs.key_pair.private_key).map_err(|_| Error::Msg("Mojang sent an unreadable key.".into()))?;
    let public = der(&certs.key_pair.public_key).map_err(|_| Error::Msg("Mojang sent an unreadable key.".into()))?;
    let expires_at = chrono::DateTime::parse_from_rfc3339(&certs.expires_at)
        .map_err(|_| Error::Msg("Mojang sent an unreadable key.".into()))?
        .timestamp_millis();
    let key = RsaPrivateKey::from_pkcs8_der(&private).map_err(|_| Error::Msg("Mojang sent an unreadable key.".into()))?;
    let uuid = uuid.replace('-', "");
    let ts = util::now_millis();
    let signature = SigningKey::<Sha256>::new(key).sign(format!("vitra|{uuid}|{ts}|{purpose}").as_bytes());
    Ok(json!({
        "uuid": uuid,
        "publicKey": b64.encode(public),
        "expiresAt": expires_at,
        "keySignature": certs.public_key_signature_v2,
        "ts": ts,
        "signature": b64.encode(signature.to_bytes()),
    }))
}

fn mod_target(game_version: &str) -> Option<(&'static str, &'static str)> {
    TARGETS.iter().find(|(.., serves)| serves.contains(&game_version)).map(|(target, loader, _)| (*target, *loader))
}

fn loader_too_old(inst: &Instance) -> bool {
    let oldest = mod_target(&inst.game_version).map(|(_, loader)| version_key(loader));
    inst.loader_version.as_deref().is_some_and(|v| Some(version_key(v)) < oldest)
}

fn mod_jar(state: &AppState, game_version: &str) -> Option<PathBuf> {
    let name = format!("resources/mods/vitra-cosmetics-{}.jar", mod_target(game_version)?.0);
    state.app.path().resolve(name, BaseDirectory::Resource).ok().filter(|p| p.is_file()).map(|p| dunce::simplified(&p).to_path_buf())
}

pub(crate) async fn game_token(state: &AppState, identity: &Identity) -> Result<String> {
    if let Some((uuid, token, expires)) = GAME_TOKEN.lock().unwrap().clone() {
        if uuid == identity.uuid && expires - util::now_millis() > TOKEN_MARGIN_MS {
            return Ok(token);
        }
    }
    let proof = proof(state, &identity.uuid, &identity.token, "auth").await?;
    let resp = state
        .http
        .post(format!("{}/v1/auth", api()))
        .json(&json!({ "name": identity.name, "proof": proof }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    let body: Value = resp.json().await?;
    let token = body["token"].as_str().ok_or_else(|| Error::Msg("KØRA's cape server sent no token.".into()))?.to_string();
    let expires = util::now_millis() + body["expiresIn"].as_i64().unwrap_or(0);
    *GAME_TOKEN.lock().unwrap() = Some((identity.uuid.clone(), token.clone(), expires));
    Ok(token)
}

pub async fn launch_args(state: &AppState, inst: &Instance, identity: &Identity) -> Vec<String> {
    let settings = state.settings();
    if !(settings.cosmetics || settings.memories) || inst.loader != "fabric" {
        return vec![];
    }
    if loader_too_old(inst) {
        log::warn!("KØRA cosmetics need a newer Fabric Loader than {} in this instance", inst.loader_version.as_deref().unwrap_or_default());
        return vec![];
    }
    let Some(jar) = mod_jar(state, &inst.game_version) else { return vec![] };
    let jar = jar.to_string_lossy();
    let mut args = vec![format!("-Dfabric.addMods={}", jar.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC")).unwrap_or(&jar))];
    if settings.memories {
        args.push("-Dvitra.moments=true".into());
    }
    if !settings.cosmetics {
        args.push("-Dvitra.cosmetics.off=true".into());
    } else if !identity.demo {
        match game_token(state, identity).await {
            Ok(token) => {
                args.push(format!("-Dvitra.cosmetics.token={token}"));
                crate::unlocks::resume(state, &identity.uuid);
            }
            Err(e) => log::warn!("KØRA badge is off for this session: {e}"),
        }
    }
    args
}

#[tauri::command]
pub fn cosmetics_supported(state: State<'_, Arc<AppState>>, loader: String, game_version: String) -> bool {
    loader == "fabric" && mod_jar(&state, &game_version).is_some()
}

#[tauri::command]
pub async fn cosmetics_status(state: State<'_, Arc<AppState>>) -> Result<CosmeticsStatus> {
    let presets = async {
        let resp = state.http.get(format!("{}/v1/presets", api())).send().await?;
        if !resp.status().is_success() {
            return Err(api_error(resp).await);
        }
        Ok::<Vec<Preset>, Error>(serde_json::from_value(resp.json::<Value>().await?["presets"].take())?)
    };
    let cape = async {
        let account = auth::active_account(&state)?;
        let resp = state.http.get(format!("{}/v1/players/{}", api(), account.uuid.replace('-', ""))).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        serde_json::from_value::<Option<VitraCape>>(resp.json::<Value>().await.ok()?["cape"].take()).ok().flatten()
    };
    let stats = async {
        match state.http.get(format!("{}/v1/stats", api())).send().await {
            Ok(r) if r.status().is_success() => r.json::<Value>().await.unwrap_or_default(),
            _ => Value::Null,
        }
    };
    let (presets, cape, stats) = tokio::join!(presets, cape, stats);
    Ok(CosmeticsStatus { cape, presets: presets?, online: stats["online"].as_u64(), players: stats["players"].as_u64() })
}

#[tauri::command]
pub async fn delete_vitra_data(state: State<'_, Arc<AppState>>) -> Result<()> {
    let (account, token) = account_token(&state).await?;
    let proof = proof(&state, &account.uuid, &token, "delete").await?;
    let resp = state
        .http
        .delete(format!("{}/v1/me", api()))
        .json(&json!({ "name": account.name, "proof": proof }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    forget_token();
    crate::friends::forget(&state, &account.uuid).await;
    crate::unlocks::forget(&state, &account.uuid);
    Ok(())
}

#[tauri::command]
pub async fn set_vitra_cape(
    state: State<'_, Arc<AppState>>,
    preset: Option<String>,
    image: Option<String>,
    frames: Option<u32>,
    delay: Option<u32>,
) -> Result<Option<VitraCape>> {
    let (account, token) = account_token(&state).await?;
    if image.as_ref().is_some_and(|i| i.len() > 2_100_000) {
        bail!("That cape is too big. Keep it under 1.5 MB.");
    }
    let mut body = json!({ "name": account.name });
    let purpose = match (preset, image) {
        (Some(slug), _) => {
            let purpose = format!("cape:preset:{slug}");
            body["preset"] = json!(slug);
            purpose
        }
        (None, Some(img)) => {
            let purpose = format!("cape:image:{}", hex::encode(Sha256::digest(img.as_bytes())));
            body["image"] = json!(img);
            body["frames"] = json!(frames);
            body["delay"] = json!(delay.unwrap_or(100));
            purpose
        }
        (None, None) => {
            body["remove"] = json!(true);
            "cape:remove".to_string()
        }
    };
    body["proof"] = proof(&state, &account.uuid, &token, &purpose).await?;
    let resp = state.http.put(format!("{}/v1/me/cape", api())).json(&body).send().await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    Ok(serde_json::from_value(resp.json::<Value>().await?["cape"].take()).ok().flatten())
}

fn look_kind(kind: &str) -> Result<&'static str> {
    match kind {
        "hat" => Ok("hat"),
        "wings" => Ok("wings"),
        "aura" => Ok("aura"),
        _ => bail!("Unknown cosmetic."),
    }
}

#[tauri::command]
pub async fn vitra_look(state: State<'_, Arc<AppState>>, kind: String) -> Result<Option<String>> {
    let kind = look_kind(&kind)?;
    let Some(account) = auth::active_account(&state) else { return Ok(None) };
    let resp = state.http.get(format!("{}/v1/players/{}", api(), account.uuid.replace('-', ""))).send().await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    Ok(resp.json::<Value>().await?[kind].as_str().map(String::from))
}

#[tauri::command]
pub async fn set_vitra_look(state: State<'_, Arc<AppState>>, kind: String, id: Option<String>) -> Result<Option<String>> {
    let kind = look_kind(&kind)?;
    let (account, token) = account_token(&state).await?;
    let purpose = match &id {
        Some(id) if id.len() <= 32 && id.bytes().all(|b| b.is_ascii_lowercase()) => format!("{kind}:{id}"),
        Some(_) => bail!("That cosmetic doesn't exist."),
        None => format!("{kind}:remove"),
    };
    if let Some(id) = &id {
        crate::unlocks::claim_first(&state, &account, &token, id).await;
    }
    let proof = proof(&state, &account.uuid, &token, &purpose).await?;
    let mut body = json!({ "name": account.name, "proof": proof });
    body[kind] = json!(id);
    let resp = state.http.put(format!("{}/v1/me/{kind}", api())).json(&body).send().await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    Ok(resp.json::<Value>().await?[kind].as_str().map(String::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_build_made_for_the_version() {
        for (version, target) in [
            ("26.4.1", "26.4"),
            ("26.4", "26.4"),
            ("26.3", "26.3"),
            ("26.2", "26.2"),
            ("26.1.2", "26.1"),
            ("26.1.1", "26.1"),
            ("26.1", "26.1"),
            ("1.21.11", "1.21.11"),
            ("1.21.10", "1.21.10"),
            ("1.21.9", "1.21.10"),
            ("1.21.8", "1.21.8"),
            ("1.21.7", "1.21.8"),
            ("1.21.6", "1.21.8"),
            ("1.21.5", "1.21.5"),
            ("1.21.4", "1.21.4"),
            ("1.21.1", "1.21.1"),
            ("1.21", "1.21.1"),
            ("1.20.1", "1.20.1"),
            ("1.20", "1.20.1"),
        ] {
            assert_eq!(mod_target(version).map(|(t, _)| t), Some(target), "{version}");
        }
        for version in ["26.5", "26.4.2", "26.4-rc1", "26.3.1", "27.1", "1.21.3", "1.21.2", "1.20.6", "1.20.2", "1.19.4", "1.12.2", "26", "1", ""] {
            assert_eq!(mod_target(version), None, "{version}");
        }
    }

    #[test]
    fn leaves_instances_with_an_old_loader_alone() {
        let inst = |game: &str, loader: Option<&str>| Instance {
            game_version: game.into(),
            loader: "fabric".into(),
            loader_version: loader.map(Into::into),
            ..Default::default()
        };
        assert!(loader_too_old(&inst("1.20.1", Some("0.14.9"))));
        assert!(loader_too_old(&inst("26.4", Some("0.17.3"))));
        assert!(!loader_too_old(&inst("1.20.1", Some("0.14.21"))));
        assert!(!loader_too_old(&inst("1.21.1", Some("0.16.14"))));
        assert!(!loader_too_old(&inst("26.4", Some("0.20.1"))));
        assert!(!loader_too_old(&inst("26.4", None)));
    }

    #[test]
    fn every_build_is_bundled_and_says_the_same_versions() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/mods");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), TARGETS.len());
        for (target, loader, serves) in TARGETS {
            let jar = std::fs::File::open(folder.join(format!("vitra-cosmetics-{target}.jar"))).unwrap();
            let mut jar = zip::ZipArchive::new(jar).unwrap();
            let info: Value = serde_json::from_reader(jar.by_name("fabric.mod.json").unwrap()).unwrap();
            assert_eq!(info["depends"]["minecraft"], json!(serves), "{target}");
            assert_eq!(info["depends"]["fabricloader"], json!(format!(">={loader}")), "{target}");
        }
    }
}
