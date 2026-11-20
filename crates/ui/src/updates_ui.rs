use crate::{
    i18n::{self, tr},
    rpc,
};
use ai_free_vpn_model::{Snapshot, updates::Updates};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;
fn time(value: Option<u64>) -> String {
    value
        .map(|n| {
            js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(n as f64 * 1000.))
                .to_locale_string(i18n::current().web_locale(), &js_sys::Object::new())
                .as_string()
                .unwrap_or_default()
        })
        .unwrap_or_else(|| "—".into())
}
#[component]
pub fn UpdatesPane(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    view! {<Show when=move||!snapshot.get().capabilities.supports_component_update fallback=move||view!{<DesktopUpdatesPane snapshot error/>}><MobileUpdatesPane snapshot error/></Show>}
}
#[component]
fn MobileUpdatesPane(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    view! {<section class="updates-panel feature-pane">
        <div class="update-component"><h4>"Xray-core"</h4><div class="component-versions"><div><small>{move||tr("当前版本")}</small><strong>{move||snapshot.get().core_version}</strong></div></div></div>
        <div class="update-component"><h4>"GeoIP + GeoSite"</h4><div class="component-versions"><div><small>{move||tr("当前版本")}</small><strong>{move||tr("随应用更新")}</strong></div></div></div>
        <AppUpdateRow error/>
    </section>}
}
#[component]
fn DesktopUpdatesPane(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let alive = StoredValue::new(Arc::new(AtomicBool::new(true)));
    let cleanup = alive.get_value();
    on_cleanup(move || cleanup.store(false, Ordering::Release));
    let status = RwSignal::new(Updates::default());
    let busy = RwSignal::new(true);
    let loaded = RwSignal::new(false);
    let living = alive.get_value();
    spawn_local(async move {
        let result = rpc::<Updates>("get_updates", json!({})).await;
        if !living.load(Ordering::Acquire) {
            return;
        }
        match result {
            Ok(s) => {
                status.set(s);
                loaded.set(true)
            }
            Err(e) => error.set(e),
        }
        busy.set(false);
    });
    let run = move |command: &'static str, args: serde_json::Value| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        let living = alive.get_value();
        spawn_local(async move {
            let result = rpc::<Updates>(command, args).await;
            if !living.load(Ordering::Acquire) {
                return;
            }
            match result {
                Ok(s) => {
                    status.set(s);
                    loaded.set(true);
                    if let Ok(s) = rpc("get_snapshot", json!({})).await {
                        if living.load(Ordering::Acquire) {
                            snapshot.set(s);
                        }
                    }
                }
                Err(e) => error.set(e),
            }
            if living.load(Ordering::Acquire) {
                busy.set(false)
            }
        });
    };
    let locked = move || {
        busy.get()
            || snapshot.get().state != "disconnected"
            || snapshot.get().guard_active
            || snapshot.get().recovery_pending
    };
    view! {<section class="updates-panel feature-pane">
    <Show when=move||!loaded.get()&&!busy.get()><button class="secondary-button updates-retry" on:click=move |_|run("get_updates",json!({}))>{move||tr("重试")}</button></Show>
    <Show when=move||loaded.get()><For each=||vec!["core","data"] key=|kind|*kind children=move|kind|{
     let job=move||if kind=="core"{status.get().core}else{status.get().data};
     view!{<div class="update-component"><h4>{if kind=="core"{"XTLS / Xray-core"}else{"XTLS / GeoIP + GeoSite"}}</h4><div class="component-versions"><div><small>{move||tr("当前版本")}</small><strong>{move||{let v=job().installed;if v=="bundled"{tr("随核心内置")}else{v}}}</strong></div><div><small>{move||tr("最新版本")}</small><span>{move||job().latest.unwrap_or_else(||"—".into())}</span></div><Show when=move||job().last_check.is_some()><div><small>{move||tr("上次检查")}</small><span>{move||time(job().last_check)}</span></div></Show><Show when=move||job().next_update.is_some()><div><small>{move||tr("下次更新")}</small><span>{move||time(job().next_update)}</span></div></Show></div>
      <label>{move||tr("更新周期")}<select disabled=move||busy.get() prop:value=move||job().cadence on:change=move|e|run("set_update_schedule",json!({"component":kind,"schedule":event_target_value(&e)}))><option value="manual">{move||tr("手动")}</option><option value="daily">{move||tr("每日")}</option><option value="weekly">{move||tr("每周")}</option><option value="monthly">{move||tr("每月")}</option><option value="yearly">{move||tr("每年")}</option></select></label>
      <button class="secondary-button" disabled=locked on:click=move |_|run("update_component",json!({"component":kind}))>{move||if busy.get(){tr("处理中")}else if snapshot.get().state!="disconnected"{tr("断开后更新")}else if snapshot.get().guard_active||snapshot.get().recovery_pending{tr("恢复网络后更新")}else{tr("检查并更新")}}</button>
      <Show when=move||job().error.is_some()><p class="field-help">{move||crate::failures::display(&job().error.unwrap_or_default())}</p></Show>
     </div>}
    }/><Show when=move||status.get().rollback_available><button class="secondary-button" disabled=locked on:click=move |_|run("rollback_components",json!({}))>{move||tr("回退上一次组件更新")}</button></Show></Show><AppUpdateRow error/>
    </section>}
}

#[component]
fn AppUpdateRow(error: RwSignal<String>) -> impl IntoView {
    let opening = RwSignal::new(false);
    view! {<div class="update-component"><div class="component-versions"><div><small>{move||tr("应用版本")}</small><strong>{env!("CARGO_PKG_VERSION")}</strong></div></div><button class="secondary-button" disabled=move||opening.get() aria-busy=move||opening.get().to_string() on:click=move |_|{
        if opening.get_untracked(){return;}
        opening.set(true); error.set(String::new());
        spawn_local(async move{
            let result=rpc::<serde_json::Value>("open_releases",json!({})).await;
            if opening.try_set(false).is_some(){return;}
            if let Err(e)=result{error.set(e);}
        });
    }>{move||tr("更新应用")}</button></div>}
}
