use crate::{failures, i18n::tr, rpc};
use ai_free_vpn_model::{Snapshot, diagnostics::LatencyReading};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;

#[component]
pub(crate) fn Metric(snapshot: RwSignal<Snapshot>) -> impl IntoView {
    let shared = use_context::<crate::nodes::Probes>().unwrap();
    let reading = shared.live;
    let measuring = RwSignal::new(false);
    let generation = RwSignal::new(0_u64);
    let alive = Arc::new(AtomicBool::new(true));
    let cleanup = alive.clone();
    on_cleanup(move || cleanup.store(false, Ordering::Release));
    let measuring_alive = alive.clone();
    let scope = Memo::new(move |_| {
        snapshot.with(|s| (s.state.clone(), s.selected_id.clone(), s.mode.clone()))
    });
    Effect::new(move |_| {
        let (state, id, mode) = scope.get();
        generation.update(|n| *n += 1);
        reading.set(None);
        if state != "connected" || id.is_none() {
            return;
        }
        let id = id.unwrap();
        let token = generation.get_untracked();
        let living = alive.clone();
        spawn_local(async move {
            while living.load(Ordering::Acquire) && generation.get_untracked() == token {
                let started = js_sys::Date::now();
                let result = rpc::<LatencyReading>("get_latency", json!({})).await;
                if !living.load(Ordering::Acquire) || generation.get_untracked() != token {
                    break;
                }
                match result {
                    Ok(value) if value.profile_id == id && value.connection_mode == mode => {
                        if let Some(code) = value.error_code.as_deref() {
                            failures::record("get_latency", code, &[]);
                        }
                        reading.set(Some(value));
                    }
                    Ok(_) => reading.set(None),
                    Err(code) => reading.set(Some(LatencyReading {
                        measured_at_ms: 0,
                        method: String::new(),
                        profile_id: id.clone(),
                        connection_mode: mode.clone(),
                        latency_ms: None,
                        error_code: Some(code),
                    })),
                }
                // Read only the local cache; polling does not contact a measurement service.
                let remaining = (6000. - (js_sys::Date::now() - started)).clamp(0., 6000.) as u32;
                gloo_timers::future::TimeoutFuture::new(remaining).await;
            }
        });
    });
    let current = move || {
        reading.get().filter(|r| {
            snapshot.with(|s| {
                s.state == "connected"
                    && s.selected_id.as_deref() == Some(&r.profile_id)
                    && s.mode == r.connection_mode
            })
        })
    };
    let measure = move |_| {
        if measuring.get_untracked() || snapshot.get_untracked().state != "connected" {
            return;
        }
        measuring.set(true);
        let token = generation.get_untracked();
        let living = measuring_alive.clone();
        spawn_local(async move {
            let result = rpc::<LatencyReading>("measure_latency", json!({})).await;
            if !living.load(Ordering::Acquire) {
                return;
            }
            if generation.get_untracked() == token {
                match result {
                    Ok(value) => reading.set(Some(value)),
                    Err(code) => reading.set(Some(LatencyReading {
                        profile_id: snapshot.get_untracked().selected_id.unwrap_or_default(),
                        connection_mode: snapshot.get_untracked().mode,
                        error_code: Some(code),
                        ..Default::default()
                    })),
                }
            }
            measuring.set(false);
        });
    };
    view! {<div class="latency-metric" data-state=move||if current().is_some_and(|r|r.error_code.is_some()){"failed"}else if current().is_some_and(|r|r.latency_ms.is_some()){ "ready" }else{"idle"} title=move||format!("{} · {}",tr("HTTP 往返 · 3 次采样中位数"), current().map(|r|timestamp(r.measured_at_ms)).unwrap_or_default())>
    <button class="latency-refresh" aria-label=move||tr("检测延迟") title=move||tr("检测延迟") disabled=move||measuring.get()||snapshot.get().state!="connected" on:click=measure>"↻"</button>
    <span>{move||tr("延迟")}</span><strong>{move||match current(){Some(r)if r.error_code.is_some()=>"—".into(),Some(r)if r.latency_ms.is_some_and(|ms|ms.is_finite()&&ms>=0.)=>format!("{:.0}",r.latency_ms.unwrap()),_=>"—".into()}}<small>{move||if current().is_some_and(|r|r.latency_ms.is_some()&&r.error_code.is_none()){" ms"}else{""}}</small></strong>
    <Show when=move||current().is_some_and(|r|r.error_code.is_some())><small class="latency-code">{move||current().and_then(|r|r.error_code).unwrap_or_default()}</small></Show>
    </div>}
}

pub(crate) fn timestamp(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms as f64))
        .to_iso_string()
        .as_string()
        .unwrap_or_default()
}
