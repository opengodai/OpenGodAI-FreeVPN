use crate::{
    i18n::{self, tr},
    rpc,
};
use ai_free_vpn_model::{Snapshot, traffic::Session};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;
fn bytes(n: f64) -> String {
    if n >= 1073741824. {
        format!("{:.2} GiB", n / 1073741824.)
    } else if n >= 1048576. {
        format!("{:.2} MiB", n / 1048576.)
    } else if n >= 1024. {
        format!("{:.1} KiB", n / 1024.)
    } else {
        format!("{n:.0} B")
    }
}
fn time(n: u64) -> String {
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(n as f64 * 1000.))
        .to_locale_string(i18n::current().web_locale(), &js_sys::Object::new())
        .as_string()
        .unwrap_or_default()
}
#[component]
pub fn TrafficPanel(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let rows = RwSignal::new(Vec::<Session>::new());
    let show = RwSignal::new(false);
    let alive = StoredValue::new(Arc::new(AtomicBool::new(true)));
    let cleanup = alive.get_value();
    on_cleanup(move || cleanup.store(false, Ordering::Release));
    let points = move |up: bool| {
        let s = snapshot.get().traffic.samples;
        let max = s
            .iter()
            .map(|s| s.upload_bps.max(s.download_bps))
            .fold(1.0, f64::max);
        let width = (s.len().saturating_sub(1)).max(1) as f64;
        s.iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{:.1},{:.1}",
                    i as f64 / width * 600.,
                    96. - (if up { s.upload_bps } else { s.download_bps }) / max * 90.
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    view! {<section class="traffic-panel">
      <div class="metric-grid"><div><small>{move||tr("本次下载")}</small><span>{move||bytes(snapshot.get().traffic.downloaded as f64)}</span></div><div><small>{move||tr("本次上传")}</small><span>{move||bytes(snapshot.get().traffic.uploaded as f64)}</span></div></div>
      <Show when=move||!snapshot.get().traffic.samples.is_empty()><svg class="traffic-chart" viewBox="0 0 600 100" role="img" aria-label=move||tr("最近 60 次流量采样")><path d="M0 96H600M0 48H600" stroke="#15391d"/><polyline points=move||points(false) fill="none" stroke="#00ff41" stroke-width="2"/><polyline points=move||points(true) fill="none" stroke="#ffd60a" stroke-width="2"/></svg></Show>
      <Show when=move||snapshot.get().traffic.error.is_some()><p class="field-help">{move||crate::failures::display(&snapshot.get().traffic.error.unwrap_or_default())}</p></Show>
      <button class="secondary-button" on:click=move |_|{let living=alive.get_value();spawn_local(async move{let result=rpc::<Vec<Session>>("get_traffic_history",json!({})).await;if !living.load(Ordering::Acquire){return;}match result{Ok(history)=>{rows.set(history);show.set(true)},Err(e)=>error.set(e)}})}>{move||tr("查看流量历史")}</button>
      <Show when=move||show.get()><div class="traffic-history"><h4>{move||tr("最近的核心会话")}</h4><Show when=move||rows.get().is_empty()><p>{move||tr("暂无已结束会话")}</p></Show><For each={move||rows.get().into_iter().rev().take(20).collect::<Vec<_>>()} key=|r|(r.started,r.ended,r.profile_name.clone()) children=|r|view!{<div class="history-row"><strong>{r.profile_name}</strong><small>{format!("{} — {}",time(r.started),time(r.ended))}</small><span>{format!("↓ {} · ↑ {}",bytes(r.downloaded as f64),bytes(r.uploaded as f64))}</span></div>}/></div></Show>
    </section>}
}
