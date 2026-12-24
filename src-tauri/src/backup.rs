//! One password-protected file with everything the person set up.
//!
//! The file is text, so every platform can save, send and open it. Its head names the format and
//! how the key is made from the password; head and content are authenticated together. The
//! password is not kept anywhere, and nobody can open a backup without it.
use crate::{AppState, route_presets::Preset};
use ai_free_vpn_model::{
    NetworkSettings, VirtualProfile,
    backup::{PASSWORD, Restored, Summary},
    capabilities::Capabilities,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    ChaCha20Poly1305, Nonce,
    aead::{AeadInOut, KeyInit},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, sync::Mutex};
use tauri::{Manager, State};
use zeroize::{Zeroize, Zeroizing};

const FORMAT: &str = "opengodai-freevpn-backup";
const VERSION: u32 = 1;
const EXTENSION: &str = "ogvpn";
/// The size of every other import. Compressed, it holds more nodes than a device can keep.
const MAX_FILE: usize = crate::importer::MAX_TEXT;
/// Unpacked content. More than the nodes of the largest store that a start accepts.
const MAX_CONTENT: u64 = 24 * 1024 * 1024;
const FOREIGN: &str = "这不是 OpenGodAI FreeVPN 的备份文件";
const NEWER: &str = "备份文件来自更新的版本，请先更新应用";
const LOCKED: &str = "密码不正确，或备份文件已损坏";
const DAMAGED: &str = "备份内容无效，未修改当前数据";
const INCOMPLETE: &str = "备份文件不完整";

/// Argon2id settings. They travel with the file, so later versions can raise them.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
struct Kdf {
    name: String,
    /// KiB
    memory: u32,
    passes: u32,
    lanes: u32,
    salt: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Envelope {
    format: String,
    version: u32,
    kdf: Kdf,
    nonce: String,
    data: String,
    /// Tells a damaged file from a wrong password. It protects nothing.
    check: String,
}
fn check(head: &[u8], data: &str) -> String {
    crate::digest::hash(&[head, data.as_bytes()].concat())[..16].to_owned()
}
fn pack(content: &Content) -> std::io::Result<Zeroizing<Vec<u8>>> {
    let plain = Zeroizing::new(serde_json::to_vec(content)?);
    // Never write what could not be opened again.
    if plain.len() as u64 > MAX_CONTENT {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    let mut packed = Zeroizing::new(Vec::new());
    let level = flate2::Compression::default();
    std::io::Read::read_to_end(
        &mut flate2::read::GzEncoder::new(&plain[..], level),
        &mut packed,
    )?;
    Ok(packed)
}
fn unpack(packed: &[u8]) -> Option<Content> {
    use std::io::Read;
    let mut plain = Zeroizing::new(Vec::new());
    let mut reader = flate2::read::GzDecoder::new(packed).take(MAX_CONTENT + 1);
    reader.read_to_end(&mut plain).ok()?;
    if plain.len() as u64 > MAX_CONTENT {
        return None;
    }
    serde_json::from_slice(&plain).ok()
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Content {
    created: u64,
    app: String,
    platform: String,
    nodes: Value,
    subscriptions: Value,
    network: NetworkSettings,
    #[serde(default)]
    presets: Vec<Preset>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    virtual_device: Option<VirtualProfile>,
}

/// The head of a file, bound to its content. No field can hold a line break.
fn head(version: u32, kdf: &Kdf, nonce: &str) -> Vec<u8> {
    format!(
        "{FORMAT}\n{version}\n{}\n{}\n{}\n{}\n{}\n{nonce}",
        kdf.name, kdf.memory, kdf.passes, kdf.lanes, kdf.salt
    )
    .into_bytes()
}
fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| "E_STORE_RANDOM")?;
    Ok(bytes)
}
/// The work a file asks for stays within what every supported device can do.
fn cipher(password: &str, kdf: &Kdf) -> Result<ChaCha20Poly1305, String> {
    let salt = STANDARD.decode(&kdf.salt).map_err(|_| FOREIGN)?;
    if kdf.name != "argon2id"
        || !(8 * 1024..=256 * 1024).contains(&kdf.memory)
        || !(1..=10).contains(&kdf.passes)
        || !(1..=4).contains(&kdf.lanes)
        || !(16..=64).contains(&salt.len())
    {
        return Err(NEWER.into());
    }
    let settings = argon2::Params::new(kdf.memory, kdf.passes, kdf.lanes, Some(32))
        .map_err(|_| "E_STORE_KEY_FORMAT")?;
    // A device without this much free memory gets an error instead of ending the application.
    let mut memory = Vec::new();
    memory
        .try_reserve_exact(settings.block_count())
        .map_err(|_| "内存不足，无法处理备份")?;
    memory.resize(settings.block_count(), argon2::Block::default());
    let mut key = Zeroizing::new([0; 32]);
    argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        settings,
    )
    .hash_password_into_with_memory(password.as_bytes(), &salt, &mut *key, &mut memory)
    .map_err(|_| "E_STORE_KEY_FORMAT")?;
    ChaCha20Poly1305::new_from_slice(&*key).map_err(|_| "E_STORE_KEY_FORMAT".into())
}
fn seal(content: &Content, password: &str) -> Result<String, String> {
    let kdf = Kdf {
        name: "argon2id".into(),
        memory: 64 * 1024,
        passes: 3,
        lanes: 1,
        salt: STANDARD.encode(random::<16>()?),
    };
    let nonce = random::<12>()?;
    let text = STANDARD.encode(nonce);
    let mut data = pack(content).map_err(|_| "备份文件过大")?;
    cipher(password, &kdf)?
        .encrypt_in_place(&Nonce::from(nonce), &head(VERSION, &kdf, &text), &mut *data)
        .map_err(|_| "E_STORE_ENCRYPT")?;
    let data = STANDARD.encode(&*data);
    let envelope = Envelope {
        format: FORMAT.into(),
        version: VERSION,
        check: check(&head(VERSION, &kdf, &text), &data),
        kdf,
        nonce: text,
        data,
    };
    let file = serde_json::to_string(&envelope).map_err(|_| "E_STORE_ENCRYPT")?;
    if file.len() > MAX_FILE {
        return Err("备份文件过大".into());
    }
    Ok(file)
}
/// Tells a backup of this application from any other file before a password is asked for.
fn recognised(file: &str) -> Result<Envelope, String> {
    #[derive(Deserialize)]
    struct Label {
        format: String,
        version: u32,
    }
    // A file cut short is still recognised by its first words.
    let unreadable = |_| if is_backup(file) { INCOMPLETE } else { FOREIGN };
    let label: Label = serde_json::from_str(file).map_err(unreadable)?;
    if label.format != FORMAT {
        return Err(FOREIGN.into());
    }
    if label.version != VERSION {
        return Err(NEWER.into());
    }
    let envelope: Envelope = serde_json::from_str(file).map_err(|_| INCOMPLETE)?;
    let head = head(envelope.version, &envelope.kdf, &envelope.nonce);
    if envelope.check != check(&head, &envelope.data) {
        return Err(INCOMPLETE.into());
    }
    Ok(envelope)
}
/// A later version can hold settings this one would drop without a word.
fn later(app: &str) -> bool {
    let parts = |version: &str| -> Vec<u32> {
        let parts = version.split('.');
        parts.map(|part| part.parse().unwrap_or(u32::MAX)).collect()
    };
    parts(app) > parts(env!("CARGO_PKG_VERSION"))
}
fn unseal(envelope: &Envelope, password: &str) -> Result<Content, String> {
    let nonce: [u8; 12] = STANDARD
        .decode(&envelope.nonce)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(LOCKED)?;
    let mut data = Zeroizing::new(STANDARD.decode(&envelope.data).map_err(|_| LOCKED)?);
    cipher(password, &envelope.kdf)?
        .decrypt_in_place(
            &Nonce::from(nonce),
            &head(envelope.version, &envelope.kdf, &envelope.nonce),
            &mut *data,
        )
        .map_err(|_| LOCKED)?;
    let content = unpack(&data).ok_or(DAMAGED)?;
    if later(&content.app) {
        return Err(NEWER.into());
    }
    Ok(content)
}
/// Whether text that was meant to be imported as a node is a backup.
pub fn is_backup(text: &str) -> bool {
    text.trim_start().starts_with('{')
        && text.chars().take(200).collect::<String>().contains(FORMAT)
}

fn summary(content: &Content) -> Summary {
    let count = |value: &Value| value.as_array().map_or(0, Vec::len);
    // Older versions could store a line twice; it counts once.
    let nodes = content.nodes["profiles"].as_array().into_iter().flatten();
    let nodes: std::collections::BTreeSet<&str> = nodes
        .map(|node| &node["summary"])
        .filter(|summary| summary["automatic"] != true)
        .filter_map(|summary| summary["id"].as_str())
        .collect();
    Summary {
        created: content.created,
        app: content.app.clone(),
        platform: content.platform.clone(),
        nodes: nodes.len(),
        subscriptions: count(&content.subscriptions["sources"]),
        rules: content.network.rules.len(),
        presets: content.presets.len(),
        left_out: 0,
        waiting: 0,
    }
}
/// Rules that would keep the selected node from connecting because their data is not here. A
/// complete configuration brings its own rules.
fn waiting(root: &Path, nodes: &Value, network: &NetworkSettings) -> usize {
    let mut profiles = nodes["profiles"].as_array().into_iter().flatten();
    let own = profiles.any(|node| {
        node["summary"]["id"] == nodes["selected"] && node["summary"]["fullConfig"] == true
    });
    if own {
        0
    } else {
        crate::routing_assets::waiting(root, network).len()
    }
}
/// The summary together with what a restore on this device would lack. Changes nothing.
fn preview(root: &Path, content: &Content) -> Result<Summary, String> {
    Ok(Summary {
        left_out: crate::engine::unusable(content.nodes.clone())?,
        waiting: waiting(root, &content.nodes, &content.network),
        ..summary(content)
    })
}
fn collect(root: &Path, engine: &Mutex<crate::engine::Engine>) -> Result<Content, String> {
    // Subscriptions wait, so nodes and their sources belong together.
    let _pause = crate::subscriptions::pause()?;
    let (nodes, network) = engine.lock().map_err(|_| "状态锁不可用")?.stored_state()?;
    Ok(Content {
        created: crate::http_latency::now_ms() / 1000,
        app: env!("CARGO_PKG_VERSION").into(),
        platform: std::env::consts::OS.into(),
        nodes,
        subscriptions: crate::subscriptions::sources(root)?,
        network,
        presets: crate::route_presets::stored(root)?,
        language: crate::preferences::saved_language(),
        theme: None,
        virtual_device: std::fs::read(root.join("virtual-device.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok()),
    })
}
/// The settings of a backup on this device, where `here` are the present ones. An option that
/// one of the two systems does not have stays as it is here, or off.
fn adopted(content: &Content, here: &NetworkSettings) -> NetworkSettings {
    let mut network = content.network.clone();
    let theirs = Capabilities::for_platform(&content.platform)
        .for_mode(content.nodes["mode"].as_str().unwrap_or_default());
    let android = content.platform == "android";
    for (known, value, kept) in [
        (
            theirs.supports_kill_switch,
            &mut network.kill_switch,
            here.kill_switch,
        ),
        (
            theirs.supports_background_reconnect,
            &mut network.auto_reconnect,
            here.auto_reconnect,
        ),
        (
            theirs.supports_disconnect_on_sleep,
            &mut network.disconnect_on_sleep,
            here.disconnect_on_sleep,
        ),
        // The phone has no switch for it, so nobody could turn it off there again.
        (
            !android && cfg!(not(target_os = "android")),
            &mut network.exclude_apns,
            here.exclude_apns,
        ),
        // Starting and connecting without a person present is agreed to on this device, never
        // by a file.
        (false, &mut network.auto_connect, here.auto_connect),
        (false, &mut network.start_at_login, here.start_at_login),
    ] {
        if !known {
            *value = kept;
        }
    }
    // Only Android has these. Another system passes them on when it got them from there.
    let bypass = |n: &NetworkSettings| {
        n.finance_bypass || !n.bypass_add.is_empty() || !n.bypass_remove.is_empty()
    };
    if !android && !bypass(&network) {
        network.finance_bypass = here.finance_bypass;
        network.bypass_add.clone_from(&here.bypass_add);
        network.bypass_remove.clone_from(&here.bypass_remove);
    }
    let mode = if cfg!(target_os = "android") {
        "tun"
    } else {
        content.nodes["mode"].as_str().unwrap_or_default()
    };
    // An option this system does not have would otherwise block every later save.
    Capabilities::for_platform(std::env::consts::OS)
        .for_mode(mode)
        .normalize_legacy(&mut network);
    network
}
/// Puts everything back, or leaves everything as it was.
fn apply(
    root: &Path,
    engine: &Mutex<crate::engine::Engine>,
    mut content: Content,
) -> Result<Restored, String> {
    let _pause = crate::subscriptions::pause()?;
    let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
    engine.ensure_stopped()?;
    let (present, here) = engine.stored_state()?;
    // A phone has only the tunnel; a computer keeps the mode chosen on it.
    if content.platform == "android" && content.nodes.is_object() {
        content.nodes["mode"] = present["mode"].clone();
    }
    let network = adopted(&content, &here);
    let kept_start = (network.auto_connect, network.start_at_login)
        != (content.network.auto_connect, content.network.start_at_login);
    let waiting = waiting(root, &content.nodes, &network);
    let (sources, _) = crate::subscriptions::checked(content.subscriptions).ok_or(DAMAGED)?;
    let mut files = vec![(
        "routing-presets.json",
        crate::route_presets::checked(&content.presets).ok_or(DAMAGED)?,
    )];
    if let Some(language) = &content.language {
        files.push((
            "preferences.json",
            crate::preferences::encoded(language).ok_or(DAMAGED)?,
        ));
    }
    if let Some(device) = &content.virtual_device {
        ai_free_vpn_model::virtual_device::validate(device).map_err(|_| DAMAGED)?;
        files.push((
            "virtual-device.json",
            serde_json::to_vec_pretty(device).map_err(|_| DAMAGED)?,
        ));
    }
    let left_out = engine.replace_all(content.nodes, network, &sources, &files)?;
    // The files are in place; a language that cannot be read again is no failed restore.
    let _ = crate::preferences::initialize(root);
    Ok(Restored {
        snapshot: engine.snapshot(),
        language: content.language,
        theme: content
            .theme
            .filter(|theme| ["dark", "light", "system"].contains(&theme.as_str())),
        left_out,
        waiting,
        kept_start,
    })
}

/// The file the person opened, first closed and then readable. Gone with the page.
enum Opened {
    Closed(Envelope),
    Readable(Box<Content>),
}
static OPENED: Mutex<Option<Opened>> = Mutex::new(None);
fn opened() -> Result<std::sync::MutexGuard<'static, Option<Opened>>, String> {
    OPENED.lock().map_err(|_| "E_STATE_BUSY".into())
}
fn folder(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|_| "无法读取应用目录".into())
}
fn file_name() -> String {
    let today = jiff::ZonedDateTime::now().date();
    format!("OpenGodAI-FreeVPN-backup-{today}.{EXTENSION}")
}

/// Writes a backup where the person wants it. False when they changed their mind.
#[tauri::command]
pub async fn export_backup(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut password: String,
    theme: Option<String>,
) -> Result<bool, String> {
    if password.chars().count() < PASSWORD {
        password.zeroize();
        return Err("密码至少需要 8 个字符".into());
    }
    let (root, engine) = (folder(&app)?, state.0.clone());
    let text = tauri::async_runtime::spawn_blocking(move || {
        let password = Zeroizing::new(password);
        let mut content = collect(&root, &engine)?;
        content.theme = theme;
        seal(&content, &password)
    })
    .await
    .map_err(|_| "E_STATE_BUSY")??;
    #[cfg(target_os = "android")]
    {
        let saved = crate::mobile_call(
            app,
            "saveFile",
            serde_json::json!({"name":file_name(),"text":text}),
        )
        .await?;
        Ok(saved["saved"] == true)
    }
    #[cfg(not(target_os = "android"))]
    {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_title(crate::preferences::tr("保存备份文件"))
            .set_file_name(file_name())
            .add_filter(crate::preferences::tr("备份文件"), &[EXTENSION])
            .save_file()
            .await
        else {
            return Ok(false);
        };
        let path = file.path().to_owned();
        tauri::async_runtime::spawn_blocking(move || write(&path, text.as_bytes()))
            .await
            .map_err(|_| "E_STATE_BUSY")??;
        Ok(true)
    }
}
/// The dialog grants this one path, so the file is written in place and read back.
#[cfg(not(target_os = "android"))]
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(path).and_then(|mut file| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
        }
        file.write_all(bytes)?;
        file.sync_all()
    });
    if written.is_err() || std::fs::read(path).ok().as_deref() != Some(bytes) {
        return Err("备份文件没有完整写入，请换一个位置重试".into());
    }
    Ok(())
}

/// Lets the person choose a file and returns its name. None when they changed their mind.
#[tauri::command]
pub async fn open_backup(app: tauri::AppHandle) -> Result<Option<String>, String> {
    *opened()? = None;
    #[cfg(target_os = "android")]
    let (name, text) = {
        let chosen = crate::mobile_call(app, "openFile", serde_json::json!({})).await?;
        let Some(text) = chosen["text"].as_str() else {
            return Ok(None);
        };
        let name = chosen["name"].as_str().unwrap_or_default().to_owned();
        (name, text.to_owned())
    };
    #[cfg(not(target_os = "android"))]
    let (name, text) = {
        let _ = app;
        // No filter: it would hide a renamed file. The content tells whether it is a backup.
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_title(crate::preferences::tr("选择备份文件"))
            .pick_file()
            .await
        else {
            return Ok(None);
        };
        let path = file.path().to_owned();
        let text = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
            use std::io::Read;
            let mut text = String::new();
            std::fs::File::open(path)
                .map_err(|_| "无法读取备份文件")?
                .take(MAX_FILE as u64 + 1)
                .read_to_string(&mut text)
                .map_err(|_| FOREIGN)?;
            Ok(text)
        })
        .await
        .map_err(|_| "E_STATE_BUSY")??;
        (file.file_name(), text)
    };
    if text.len() > MAX_FILE {
        return Err(FOREIGN.into());
    }
    *opened()? = Some(Opened::Closed(recognised(&text)?));
    Ok(Some(name.chars().take(120).collect()))
}
#[tauri::command]
pub async fn unlock_backup(app: tauri::AppHandle, mut password: String) -> Result<Summary, String> {
    let root = folder(&app)?;
    let envelope = match &*opened()? {
        Some(Opened::Closed(envelope)) => envelope.clone(),
        Some(Opened::Readable(content)) => {
            password.zeroize();
            return preview(&root, content);
        }
        None => return Err("请先选择备份文件".into()),
    };
    let (content, shown) = tauri::async_runtime::spawn_blocking(move || {
        let content = unseal(&envelope, &Zeroizing::new(password))?;
        let shown = preview(&root, &content)?;
        Ok::<_, String>((content, shown))
    })
    .await
    .map_err(|_| "E_STATE_BUSY")??;
    *opened()? = Some(Opened::Readable(Box::new(content)));
    Ok(shown)
}
#[tauri::command]
pub async fn restore_backup(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Restored, String> {
    let content = match &*opened()? {
        Some(Opened::Readable(content)) => content.clone(),
        _ => return Err("请先选择备份文件".into()),
    };
    #[cfg(target_os = "android")]
    crate::forget_session(app.clone(), &state.0).await?;
    let (root, engine) = (folder(&app)?, state.0.clone());
    let restored = tauri::async_runtime::spawn_blocking(move || apply(&root, &engine, *content))
        .await
        .map_err(|_| "E_STATE_BUSY")??;
    *opened()? = None;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(controller) =
        app.try_state::<std::sync::Arc<crate::connection_control::Controller>>()
    {
        controller.forget();
    }
    // Everything is in place; a menu that keeps its old language is no reason to report failure.
    #[cfg(target_os = "android")]
    if let Some(language) = &restored.language {
        let _ = crate::mobile_call(app, "setLanguage", serde_json::json!({"text":language})).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = crate::desktop::refresh_language(&app);
    Ok(restored)
}
/// Forgets the opened file.
#[tauri::command]
pub fn close_backup() -> Result<(), String> {
    *opened()? = None;
    Ok(())
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
