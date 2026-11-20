//! Application-owned text only. User names, inputs, URLs, and provider data are never rewritten.
use leptos::prelude::*;
use std::{cell::RefCell, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum Language {
    Simplified,
    Traditional,
    English,
    French,
    German,
    Dutch,
    Spanish,
    Vietnamese,
    Korean,
}
impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Simplified => "zh-CN",
            Self::Traditional => "zh-TW",
            Self::English => "en",
            Self::French => "fr",
            Self::German => "de",
            Self::Dutch => "nl",
            Self::Spanish => "es",
            Self::Vietnamese => "vi",
            Self::Korean => "ko",
        }
    }
    pub fn web_locale(self) -> &'static str {
        match self {
            Self::English => "en-US",
            _ => self.code(),
        }
    }
    fn parse(value: &str) -> Self {
        match value {
            "zh-TW" | "zh-Hant" => Self::Traditional,
            "en" => Self::English,
            "fr" => Self::French,
            "de" => Self::German,
            "nl" => Self::Dutch,
            "es" => Self::Spanish,
            "vi" => Self::Vietnamese,
            "ko" => Self::Korean,
            _ => Self::Simplified,
        }
    }
}
thread_local! {static LANGUAGE:RefCell<Option<RwSignal<Language>>>=const{RefCell::new(None)};}
thread_local! {static SYNC_ERROR:RefCell<Option<RwSignal<String>>>=const{RefCell::new(None)};}
static CATALOG: OnceLock<Vec<[String; 9]>> = OnceLock::new();
const STORAGE_KEY: &str = "ai-free-vpn.language";
pub fn initialize() {
    SYNC_ERROR.with(|cell| *cell.borrow_mut() = Some(RwSignal::new(String::new())));
    let stored = web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten());
    let language = RwSignal::new(Language::parse(stored.as_deref().unwrap_or("zh-CN")));
    LANGUAGE.with(|cell| *cell.borrow_mut() = Some(language));
    let initial = language.get_untracked();
    wasm_bindgen_futures::spawn_local(async move {
        match crate::rpc::<Option<String>>("get_app_language", serde_json::json!({})).await {
            Ok(Some(saved)) if language.get_untracked() == initial => {
                let _ = set(Language::parse(&saved));
            }
            Ok(None) => {
                let selected = language.get_untracked();
                if let Err(error) = crate::rpc::<()>(
                    "set_app_language",
                    serde_json::json!({"language":selected.code()}),
                )
                .await
                {
                    sync_error_set(error);
                }
            }
            Err(error) => sync_error_set(error),
            _ => (),
        }
    });
}
fn sync_error_set(error: String) {
    SYNC_ERROR.with(|cell| {
        if let Some(signal) = *cell.borrow() {
            signal.set(error)
        }
    })
}
fn sync_error() -> String {
    SYNC_ERROR.with(|cell| cell.borrow().map(|signal| signal.get()).unwrap_or_default())
}
pub fn current() -> Language {
    LANGUAGE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|signal| signal.get())
            .unwrap_or(Language::Simplified)
    })
}
pub fn set(language: Language) -> Result<(), String> {
    LANGUAGE.with(|cell| {
        if let Some(signal) = *cell.borrow() {
            signal.set(language);
        }
    });
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .ok_or("无法保存语言选择；当前会话仍已切换")?
        .set_item(STORAGE_KEY, language.code())
        .map_err(|_| "无法保存语言选择；当前会话仍已切换".into())
}
fn catalog() -> &'static Vec<[String; 9]> {
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("translations.json"))
            .expect("checked translation catalog")
    })
}
pub fn translate(text: &str, language: Language) -> String {
    let index = language as usize;
    catalog()
        .iter()
        .find(|entry| entry.iter().any(|candidate| candidate == text))
        .map(|entry| entry[index].clone())
        .unwrap_or_else(|| text.to_owned())
}
pub fn tr(text: &str) -> String {
    translate(text, current())
}
/// Interpolate only explicit application templates; values are never translated.
pub fn tf(template: &str, values: &[String]) -> String {
    let mut text = tr(template);
    for value in values {
        text = text.replacen("{}", value, 1);
    }
    text
}
pub fn status(text: &str) -> String {
    let translated = tr(text);
    if translated != text {
        return translated;
    }
    // Application log prefixes contain a timestamp; translate only the event suffix.
    if let Some((prefix, event)) = text.split_once("] ") {
        let event = tr(event);
        return format!("{prefix}] {event}");
    }
    if let Some((prefix, event)) = text.split_once("  ") {
        if prefix.len() == 8
            && prefix.bytes().enumerate().all(|(index, byte)| {
                if index == 2 || index == 5 {
                    byte == b':'
                } else {
                    byte.is_ascii_digit()
                }
            })
        {
            return format!("{prefix}  {}", tr(event));
        }
    }
    text.to_owned()
}

#[component]
pub fn LanguageSelector() -> impl IntoView {
    let warning = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    view! {<label class="inline-label language-selector" style="max-width:210px"><span>{move||tr("语言")}</span>
        <select disabled=move||saving.get() aria-label=move||tr("语言") prop:value=move||current().code() on:change=move|event|{
            let selected=Language::parse(&event_target_value(&event));
            match set(selected){Ok(())=>warning.set(String::new()),Err(error)=>warning.set(error)}
            saving.set(true);sync_error_set(String::new());
            wasm_bindgen_futures::spawn_local(async move{
                match crate::rpc::<()>("set_app_language",serde_json::json!({"language":selected.code()})).await{Err(error)=>sync_error_set(error),Ok(())=>warning.set(String::new())}
                saving.set(false);
            });
        }><option value="zh-CN">"🇨🇳 简体中文"</option><option value="zh-TW">"🇹🇼 繁體中文"</option><option value="en">"🇺🇸 English"</option><option value="fr">"🇫🇷 Français"</option><option value="de">"🇩🇪 Deutsch"</option><option value="nl">"🇳🇱 Nederlands"</option><option value="es">"🇪🇸 Español"</option><option value="vi">"🇻🇳 Tiếng Việt"</option><option value="ko">"🇰🇷 한국어"</option></select>
        <Show when=move||!warning.get().is_empty()><small role="status">{move||crate::failures::display(&warning.get())}</small></Show>
        <Show when=move||!sync_error().is_empty()><small role="status">{move||crate::failures::display(&sync_error())}</small></Show>
    </label>}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_catalog_entries_have_nine_nonempty_locales() {
        for entry in catalog() {
            assert!(entry.iter().all(|s| !s.is_empty()), "missing translation");
        }
    }
    #[test]
    fn all_locale_codes_round_trip_and_old_chinese_codes_migrate() {
        for language in [
            Language::Simplified,
            Language::Traditional,
            Language::English,
            Language::French,
            Language::German,
            Language::Dutch,
            Language::Spanish,
            Language::Vietnamese,
            Language::Korean,
        ] {
            assert_eq!(Language::parse(language.code()), language);
            assert!(!translate("连接", language).is_empty());
        }
        assert_eq!(Language::parse("zh-Hans").code(), "zh-CN");
        assert_eq!(Language::parse("zh-Hant").code(), "zh-TW");
        assert_eq!(
            translate("保存日志级别", Language::Korean),
            "로그 수준 저장"
        );
        assert_eq!(
            translate("订阅管理", Language::French),
            "Gestion des abonnements"
        );
        assert_eq!(
            translate("断开并退出", Language::German),
            "Trennen und beenden"
        );
    }
    #[test]
    fn language_switching_preserves_unknown_user_data() {
        let name = "My 私人节点 token=abc123";
        assert_eq!(translate(name, Language::English), name);
        assert_eq!(translate("连接", Language::English), "Connect");
        assert_eq!(translate("Connect", Language::Traditional), "連接");
    }
}
