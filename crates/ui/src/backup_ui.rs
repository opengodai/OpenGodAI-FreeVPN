//! Settings page for the encrypted backup file.
use crate::{
    geodata_ui,
    i18n::{self, tf, tr},
    navigation::ConfirmAction,
    rpc,
};
use ai_free_vpn_model::{
    Snapshot,
    backup::{PASSWORD, Restored, Summary},
};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

fn platform(name: &str) -> &str {
    match name {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "android" => "Android",
        other => other,
    }
}
/// The same characters whichever keyboard typed them; an accent can be sent in two ways.
fn composed(password: &str) -> String {
    js_sys::JsString::from(password).normalize("NFC").into()
}
/// What a restore on this device lacks, one sentence each: before it and after it.
fn lacks(left_out: usize, waiting: usize) -> Vec<String> {
    let mut notes = vec![];
    for (count, text) in [
        (left_out, "{} 个节点的内容无效，已略过。"),
        (waiting, geodata_ui::WAITING),
    ] {
        if count > 0 {
            notes.push(tf(text, &[count.to_string()]));
        }
    }
    notes
}
fn notes(restored: &Restored) -> Vec<String> {
    let mut notes = lacks(restored.left_out, restored.waiting);
    if restored.kept_start {
        notes.push(tr(
            "登录时启动和自动连接按设备单独设置，此设备的选择保持不变。",
        ));
    }
    notes
}

#[component]
pub(crate) fn Page(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    theme: RwSignal<String>,
) -> impl IntoView {
    view! {<section class="feature-pane backup-page">
        <Save theme error/>
        <Restore snapshot error theme/>
    </section>}
}

#[component]
fn Save(theme: RwSignal<String>, error: RwSignal<String>) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let again = RwSignal::new(String::new());
    let working = RwSignal::new(false);
    let saved = RwSignal::new(false);
    let differs = move || !again.get().is_empty() && again.get() != password.get();
    let ready = move || password.get().chars().count() >= PASSWORD && again.get() == password.get();
    let save = move |_| {
        if working.get_untracked() || !ready() {
            return;
        }
        working.set(true);
        saved.set(false);
        error.set(String::new());
        spawn_local(async move {
            let password_text = composed(&password.get_untracked());
            let args = json!({"password":password_text,"theme":theme.get_untracked()});
            match rpc::<bool>("export_backup", args).await {
                Ok(true) => {
                    saved.set(true);
                    password.set(String::new());
                    again.set(String::new());
                }
                Ok(false) => (),
                Err(cause) => error.set(cause),
            }
            working.set(false);
        });
    };
    view! {<div class="feature-card"><h4>{move||tr("备份")}</h4>
        <p class="field-help">{move||tr("把节点、订阅、设置和分流规则保存到一个加密文件，可在其他设备上恢复。")}</p>
        <div class="form-grid">
            <label>{move||tr("备份密码")}<input type="password" autocomplete="new-password" maxlength="256" disabled=move||working.get() prop:value=move||password.get() on:input=move|e|{saved.set(false);password.set(event_target_value(&e))}/></label>
            <label>{move||tr("再次输入密码")}<input type="password" autocomplete="new-password" maxlength="256" disabled=move||working.get() prop:value=move||again.get() on:input=move|e|again.set(event_target_value(&e))/></label>
        </div>
        <p class="field-help" class:inline-error=differs role="status">{move||if differs(){tr("两次输入的密码不一致")}else{tr("至少 8 个字符。密码不会保存，忘记后无法打开备份。")}}</p>
        <button class="primary-button" disabled=move||working.get()||!ready() on:click=save>{move||if working.get(){tr("处理中…")}else{tr("保存备份文件")}}</button>
        <Show when=move||saved.get()><p class="success-message" role="status">{move||tr("备份已保存")}</p></Show>
    </div>}
}

#[component]
fn Restore(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    theme: RwSignal<String>,
) -> impl IntoView {
    let name = RwSignal::new(None::<String>);
    let password = RwSignal::new(String::new());
    let shown = RwSignal::new(None::<Summary>);
    let result = RwSignal::new(None::<Restored>);
    let working = RwSignal::new(false);
    let refresh = use_context::<crate::SubscriptionRefresh>().map(|signal| signal.0);
    let blocked = move || {
        snapshot.with(|s| {
            !["disconnected", "error"].contains(&s.state.as_str())
                || s.guard_active
                || s.recovery_pending
        })
    };
    // The opened file does not outlive the page.
    on_cleanup(|| {
        spawn_local(async {
            let _ = rpc::<()>("close_backup", json!({})).await;
        })
    });
    let begin = move || {
        if working.get_untracked() {
            return false;
        }
        working.set(true);
        error.set(String::new());
        true
    };
    let choose = move |_| {
        if !begin() {
            return;
        }
        spawn_local(async move {
            match rpc::<Option<String>>("open_backup", json!({})).await {
                Ok(chosen) => {
                    password.set(String::new());
                    shown.set(None);
                    result.set(None);
                    name.set(chosen);
                }
                Err(cause) => {
                    name.set(None);
                    shown.set(None);
                    error.set(cause);
                }
            }
            working.set(false);
        });
    };
    let unlock = move || {
        if password.get_untracked().is_empty() || !begin() {
            return;
        }
        spawn_local(async move {
            let args = json!({"password":composed(&password.get_untracked())});
            match rpc::<Summary>("unlock_backup", args).await {
                Ok(summary) => {
                    password.set(String::new());
                    shown.set(Some(summary));
                }
                Err(cause) => error.set(cause),
            }
            working.set(false);
        });
    };
    let restore = move |_| {
        if blocked() || !begin() {
            return;
        }
        spawn_local(async move {
            match rpc::<Restored>("restore_backup", json!({})).await {
                Ok(restored) => {
                    name.set(None);
                    shown.set(None);
                    if let Some(value) = &restored.theme {
                        crate::navigation::use_theme(theme, value);
                    }
                    if let Some(code) = &restored.language {
                        let _ = i18n::set(i18n::Language::parse(code));
                    }
                    snapshot.set(restored.snapshot.clone());
                    if let Some(refresh) = refresh {
                        refresh.update(|revision| *revision = revision.wrapping_add(1));
                    }
                    result.set(Some(restored));
                }
                Err(cause) => error.set(cause),
            }
            working.set(false);
        });
    };
    let fact = |label: &'static str, value: String| view! {<div><dt>{move||tr(label)}</dt><dd>{value}</dd></div>};
    view! {<div class="feature-card"><h4>{move||tr("恢复")}</h4>
        <p class="field-help">{move||tr("恢复会用备份替换当前的全部节点、订阅、设置和分流规则。")}</p>
        <Show when=move||blocked()&&shown.get().is_none()><p class="field-help">{move||tr("请先断开连接再修改配置")}</p></Show>
        <button class="secondary-button" disabled=move||working.get() on:click=choose>{move||tr("选择备份文件")}</button>
        <Show when=move||name.get().is_some()><p class="backup-file"><crate::Icon name="file"/><span>{move||name.get().unwrap_or_default()}</span></p></Show>
        <Show when=move||name.get().is_some()&&shown.get().is_none()>
            <label>{move||tr("备份密码")}<input type="password" autocomplete="off" maxlength="256" disabled=move||working.get() prop:value=move||password.get() on:input=move|e|password.set(event_target_value(&e)) on:keydown=move|e|if e.key()=="Enter"{unlock()}/></label>
            <button class="primary-button" disabled=move||working.get()||password.get().is_empty() on:click=move |_|unlock()>{move||if working.get(){tr("处理中…")}else{tr("打开备份")}}</button>
        </Show>
        {move||shown.get().map(|s|view!{<dl class="backup-facts">
            {fact("备份时间",crate::diagnostics::time(Some(s.created)))}
            {fact("来源",format!("{} · {}",platform(&s.platform),s.app))}
            {fact("节点",s.nodes.to_string())}
            {fact("订阅",s.subscriptions.to_string())}
            {fact("分流规则",s.rules.to_string())}
        </dl>{lacks(s.left_out,s.waiting).into_iter().map(|note|view!{<p class="field-help" role="status">{note}</p>}).collect_view()}})}
        <Show when=move||shown.get().is_some()>
            <Show when=blocked><p class="field-help">{move||tr("请先断开连接再修改配置")}</p></Show>
            <ConfirmAction label="恢复此备份" detail="当前的节点、订阅、设置和分流规则将被替换，无法撤销。" confirm="替换当前数据" disabled=Signal::derive(move||working.get()||blocked()) on_confirm=restore/>
        </Show>
        {move||result.get().map(|r|view!{<div role="status"><p class="success-message">{tr("备份已恢复")}</p>{notes(&r).into_iter().map(|note|view!{<p class="field-help">{note}</p>}).collect_view()}</div>})}
    </div>}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_finished_restore_says_what_is_missing_and_nothing_else() {
        let mut restored = Restored {
            snapshot: Snapshot::default(),
            language: None,
            theme: None,
            left_out: 0,
            waiting: 0,
            kept_start: false,
        };
        assert!(notes(&restored).is_empty());
        (restored.left_out, restored.waiting, restored.kept_start) = (2, 1, true);
        let notes = notes(&restored);
        assert_eq!(notes.len(), 3);
        assert!(notes[0].starts_with("2 ") && notes[1].starts_with("1 "));
        assert_eq!(
            (platform("macos"), platform("freebsd")),
            ("macOS", "freebsd")
        );
    }
}
