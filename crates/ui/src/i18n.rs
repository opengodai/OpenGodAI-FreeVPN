//! Application-owned text only. User names, inputs, URLs, and provider data are never rewritten.
use leptos::prelude::*;
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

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
    pub fn parse(value: &str) -> Self {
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
/// The first entry holding a text in any language, as a page asks for dozens of texts at once.
fn index() -> &'static HashMap<&'static str, usize> {
    static INDEX: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = HashMap::new();
        for (position, entry) in catalog().iter().enumerate() {
            for text in entry {
                index.entry(text.as_str()).or_insert(position);
            }
        }
        index
    })
}
pub fn translate(text: &str, language: Language) -> String {
    index()
        .get(text)
        .map(|entry| catalog()[*entry][language as usize].clone())
        .unwrap_or_else(|| text.to_owned())
}
/// Whether `text` is one of the application's own catalog strings.
pub fn known(text: &str) -> bool {
    index().contains_key(text)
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

const CHOICES: [(Language, &str, &str); 9] = [
    (Language::Simplified, "CN", "简体中文"),
    (Language::Traditional, "TW", "繁體中文"),
    (Language::English, "US", "English"),
    (Language::French, "FR", "Français"),
    (Language::German, "DE", "Deutsch"),
    (Language::Dutch, "NL", "Nederlands"),
    (Language::Spanish, "ES", "Español"),
    (Language::Vietnamese, "VN", "Tiếng Việt"),
    (Language::Korean, "KR", "한국어"),
];
#[component]
pub fn LanguageSelector() -> impl IntoView {
    use wasm_bindgen::JsCast;
    let warning = RwSignal::new(String::new());
    let saving = RwSignal::new(false);
    let open = RwSignal::new(false);
    let trigger = NodeRef::<leptos::html::Button>::new();
    let panel = NodeRef::<leptos::html::Div>::new();
    let position = RwSignal::new((12.0_f64, 60.0_f64, 420.0_f64));
    let restore = move || {
        open.set(false);
        if let Some(button) = trigger.get() {
            let _ = button.focus();
        }
    };
    Effect::new(move |_| {
        if open.get() {
            if let Some(panel) = panel.get() {
                if let Ok(Some(option)) = panel.query_selector("[aria-selected=true]") {
                    if let Ok(option) = option.dyn_into::<web_sys::HtmlElement>() {
                        let _ = option.focus();
                    }
                }
            }
        }
    });
    view! {<div class="inline-label language-selector"><span>{move||tr("语言")}</span>
        <button class="language-trigger" aria-disabled=move||saving.get().to_string() aria-busy=move||saving.get().to_string() aria-label=move||tr("语言") aria-haspopup="listbox" aria-expanded=move||open.get().to_string() aria-controls="language-options" on:keydown=move|event|{if matches!(event.key().as_str(),"ArrowDown"|"ArrowUp"){event.prevent_default();if !open.get_untracked(){if let Some(button)=trigger.get(){button.click();}}}} on:click=move |_|{
            if saving.get_untracked(){return;}
            if let Some(button)=trigger.get(){let r=button.get_bounding_client_rect();if let Some(window)=web_sys::window(){let width=window.inner_width().ok().and_then(|v|v.as_f64()).unwrap_or(360.0);let height=window.inner_height().ok().and_then(|v|v.as_f64()).unwrap_or(800.0);let top=(r.bottom()+4.0).min((height-180.0).max(12.0));position.set(((r.right()-240.0).max(12.0).min((width-252.0).max(12.0)),top,(height-top-16.0).max(160.0)));}}
            open.update(|v|*v=!*v);
        } node_ref=trigger><crate::flags::CountryFlag code=Signal::derive(||CHOICES[current() as usize].1.to_owned())/><span>{move||CHOICES[current() as usize].2}</span><crate::Icon name="arrow"/></button>
        <Show when=move||open.get()><div class="modal-backdrop language-overlay" on:click=move|event|{if event.target()==event.current_target(){restore();}} on:keydown=move|event|{
            let key=event.key();if key=="Escape" {event.prevent_default();restore();return;}
            if matches!(key.as_str(),"ArrowDown"|"ArrowUp"|"Home"|"End") {
                event.prevent_default();if let Some(panel)=panel.get(){if let Ok(options)=panel.query_selector_all("[role=option]"){let active=web_sys::window().and_then(|w|w.document()).and_then(|d|d.active_element());let index=(0..options.length()).find(|i|options.item(*i).and_then(|n|n.dyn_into::<web_sys::Element>().ok()).as_ref()==active.as_ref()).unwrap_or(0);let count=options.length();if count>0{let next=match key.as_str(){"Home"=>0,"End"=>count-1,"ArrowUp"=>(index+count-1)%count,_=>(index+1)%count};if let Some(item)=options.item(next).and_then(|n|n.dyn_into::<web_sys::HtmlElement>().ok()){let _=item.focus();}}}}return;
            }crate::navigation::dialog_keys(event);
        }><div class="language-popup" node_ref=panel id="language-options" role="listbox" aria-label=move||tr("语言") style=move||{let(left,top,height)=position.get();format!("left:{left}px;top:{top}px;max-height:{height}px")}>
            <For each=||CHOICES key=|item|item.0.code() children=move|(language,region,label)|view!{
                <button role="option" data-language=language.code() aria-selected=move||(current()==language).to_string() on:click=move |_|{
                    match set(language){Ok(())=>warning.set(String::new()),Err(error)=>warning.set(error)}restore();saving.set(true);sync_error_set(String::new());
                    wasm_bindgen_futures::spawn_local(async move{match crate::rpc::<()>("set_app_language",serde_json::json!({"language":language.code()})).await{Err(error)=>sync_error_set(error),Ok(())=>warning.set(String::new())}saving.set(false);});
                }><crate::flags::CountryFlag code=Signal::derive(move||region.to_owned())/><span>{label}</span><span class="language-check" aria-hidden="true">{move||if current()==language{"✓"}else{""}}</span></button>
            }/>
        </div></div></Show>
        <Show when=move||!warning.get().is_empty()><small role="status">{move||crate::failures::display(&warning.get())}</small></Show>
        <Show when=move||!sync_error().is_empty()><small role="status">{move||crate::failures::display(&sync_error())}</small></Show>
    </div>}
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
