//! Private application preferences shared by native menus, dialogs, and the WebView.
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};
static LANGUAGE: AtomicU8 = AtomicU8::new(0);
static SAVED: AtomicBool = AtomicBool::new(false);
static WRITE_LOCK: Mutex<()> = Mutex::new(());
static TEXT: OnceLock<Vec<[String; 9]>> = OnceLock::new();
const CODES: [&str; 9] = ["zh-CN", "zh-TW", "en", "fr", "de", "nl", "es", "vi", "ko"];
#[derive(Serialize, Deserialize)]
struct Preferences {
    language: String,
}
fn index(code: &str) -> Result<u8, String> {
    match code {
        "zh-CN" | "zh-Hans" => Ok(0),
        "zh-TW" | "zh-Hant" => Ok(1),
        "en" => Ok(2),
        "fr" => Ok(3),
        "de" => Ok(4),
        "nl" => Ok(5),
        "es" => Ok(6),
        "vi" => Ok(7),
        "ko" => Ok(8),
        _ => Err("不支持的界面语言".into()),
    }
}
/// The stored form of a language the application has.
pub fn encoded(language: &str) -> Option<Vec<u8>> {
    let language = CODES[usize::from(index(language).ok()?)].to_owned();
    serde_json::to_vec(&Preferences { language }).ok()
}
pub fn initialize(root: &Path) -> Result<(), String> {
    let path = root.join("preferences.json");
    match std::fs::read(&path) {
        Ok(bytes) => {
            if bytes.len() > 1024 {
                return Err("语言设置文件无效".into());
            }
            let preference: Preferences =
                serde_json::from_slice(&bytes).map_err(|_| "语言设置文件无效")?;
            LANGUAGE.store(index(&preference.language)?, Ordering::Release);
            SAVED.store(true, Ordering::Release);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err("无法读取语言设置".into()),
    }
    Ok(())
}
pub fn saved_language() -> Option<String> {
    SAVED
        .load(Ordering::Acquire)
        .then(|| CODES[LANGUAGE.load(Ordering::Acquire) as usize].to_owned())
}
pub fn save(root: &Path, language: &str) -> Result<(), String> {
    let value = index(language)?;
    let _guard = WRITE_LOCK.lock().map_err(|_| "语言设置不可用")?;
    let bytes = encoded(language).ok_or("语言设置保存失败")?;
    crate::engine::private_write(&root.join("preferences.json"), &bytes)
        .map_err(|_| "语言设置保存失败")?;
    LANGUAGE.store(value, Ordering::Release);
    SAVED.store(true, Ordering::Release);
    Ok(())
}
fn rows() -> &'static [[String; 9]] {
    TEXT.get_or_init(|| {
        serde_json::from_str(include_str!("../../crates/ui/src/translations.json"))
            .expect("checked translation catalog")
    })
}
/// Whether `text` is a message this application wrote, in its source language.
pub fn known(text: &str) -> bool {
    rows().iter().any(|row| row[0] == text)
}
pub fn tr(text: &str) -> String {
    rows()
        .iter()
        .find(|row| row.iter().any(|item| item == text))
        .map(|row| row[LANGUAGE.load(Ordering::Acquire) as usize].clone())
        .unwrap_or_else(|| text.to_owned())
}
