//! Imported routing data: what is on this device, and how far a download is.
use crate::{i18n::tf, i18n::tr, invoke, rpc, session_ui::bytes};
use ai_free_vpn_model::{NetworkSettings, Snapshot, geodata::GeoData, geodata::Progress};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;

/// Said wherever rules need data that is not on this device.
pub(crate) const WAITING: &str = "{} 条分流规则需要的地理数据不在此设备上。请在分流规则中更新地理数据，或停用这些规则，然后才能连接。";

/// Reads the state with every snapshot, about once a second, and more often while this page
/// itself runs something. A download goes on when its page is left, and another page shows it.
pub(crate) fn watch(snapshot: RwSignal<Snapshot>, working: RwSignal<bool>) -> RwSignal<GeoData> {
    let data = RwSignal::new(GeoData::default());
    let read = move || async move {
        if let Ok(value) = rpc::<GeoData>("get_routing_data", json!({})).await {
            data.try_set(value);
        }
    };
    Effect::new(move |_| {
        snapshot.track();
        working.track();
        spawn_local(read());
    });
    let living = Arc::new(AtomicBool::new(true));
    let alive = living.clone();
    on_cleanup(move || living.store(false, Ordering::Release));
    spawn_local(async move {
        while alive.load(Ordering::Acquire) {
            gloo_timers::future::TimeoutFuture::new(400).await;
            if working.try_get_untracked() == Some(true) {
                read().await;
            }
        }
    });
    data
}

/// `Downloading 1/2 · 3.2 MB / 18.4 MB · 1.1 MB/s`
fn status(p: &Progress) -> String {
    if p.phase != "download" {
        return tr("正在校验…");
    }
    let mut text = tf(
        "正在下载 {}/{}",
        &[p.file.to_string(), p.files.max(p.file).to_string()],
    );
    text.push_str(" · ");
    text.push_str(&bytes(p.received as f64));
    if let Some(total) = p.total {
        text.push_str(&format!(" / {}", bytes(total as f64)));
    }
    if p.bytes_per_second > 0. {
        text.push_str(&format!(" · {}/s", bytes(p.bytes_per_second)));
    }
    text
}
/// How much of the current file has arrived; None while its size is unknown.
fn share(p: &Progress) -> Option<f64> {
    if p.phase != "download" {
        return Some(1.);
    }
    let total = p.total.filter(|total| *total > 0)?;
    Some((p.received as f64 / total as f64).min(1.))
}

/// Stands outside the form, which is locked while something runs, and stays in view.
#[component]
pub(crate) fn Transfer(data: RwSignal<GeoData>) -> impl IntoView {
    let cancelling = RwSignal::new(false);
    let running = Memo::new(move |_| data.with(|d| !d.progress.phase.is_empty()));
    Effect::new(move |_| {
        if !running.get() {
            cancelling.set(false);
        }
    });
    let cancel = move |_| {
        cancelling.set(true);
        spawn_local(async {
            let _ = rpc::<()>("cancel_routing_download", json!({})).await;
        });
    };
    view! {<Show when=move||running.get()><div class="geodata-transfer">
        <progress max="1" value=move||data.with(|d|share(&d.progress)).map(|v|v.to_string()) aria-label=move||tr("地理数据")/>
        <div><span role="status" aria-live="off">{move||data.with(|d|status(&d.progress))}</span>
        <button class="secondary-button" disabled=move||cancelling.get()||data.with(|d|d.progress.phase!="download") on:click=cancel>{move||if cancelling.get(){tr("正在取消")}else{tr("取消")}}</button></div>
    </div></Show>}
}

#[component]
pub(crate) fn Card(
    data: RwSignal<GeoData>,
    snapshot: RwSignal<Snapshot>,
    draft: RwSignal<NetworkSettings>,
    error: RwSignal<String>,
    working: RwSignal<bool>,
    #[prop(into)] blocked: Signal<bool>,
) -> impl IntoView {
    let notice = RwSignal::new("");
    let run = move |command: &'static str, arguments: serde_json::Value| {
        if working.get_untracked() || blocked.get_untracked() {
            return;
        }
        working.set(true);
        error.set(String::new());
        notice.set("");
        spawn_local(async move {
            let before = snapshot.with_untracked(|s| s.network.clone());
            match invoke(command, arguments).await {
                Ok(value) => {
                    if command == "update_routing_data" {
                        notice.set(if value.network == before {
                            "地理数据已是最新"
                        } else {
                            "地理数据已更新"
                        });
                    }
                    draft.set(value.network.clone());
                    snapshot.set(value);
                }
                Err(cause) => error.set(cause),
            }
            working.set(false);
        });
    };
    let update = move |_| run("update_routing_data", json!({}));
    let waiting = Memo::new(move |_| data.with(|d| d.waiting.clone()));
    // The way out when the data cannot be fetched before a connection exists.
    let switch_off = move |_| {
        let mut settings = snapshot.with_untracked(|s| s.network.clone());
        waiting.with_untracked(|rules| {
            for index in rules {
                if let Some(rule) = settings.rules.get_mut(*index) {
                    rule.enabled = false;
                }
            }
        });
        run("save_network", json!({"settings":settings}));
    };
    let imported = move || data.with(|d| !d.items.is_empty());
    view! {<div class="feature-card geodata-card"><h4>{move||tr("地理数据")}</h4>
        <ul><li><span>"geoip.dat · geosite.dat"</span><small>{move||tr("内置，随应用更新")}</small></li>
        {move||data.with(|d|d.items.iter().map(|item|{let (name,host,size)=(item.name.clone(),item.host.clone(),item.bytes);view!{<li><span>{name}</span><small>{host}" · "{move||size.map_or_else(||tr("未下载"),|n|bytes(n as f64))}</small></li>}}).collect_view())}</ul>
        <Show when=move||!waiting.get().is_empty()><p class="inline-error" role="status">{move||tf(WAITING,&[waiting.with(Vec::len).to_string()])}</p></Show>
        <Show when=imported><div class="geodata-actions"><button class="secondary-button" disabled=move||working.get()||blocked.get() on:click=update>{move||tr("更新地理数据")}</button>
        <Show when=move||!waiting.get().is_empty()><button class="secondary-button" disabled=move||working.get()||blocked.get() on:click=switch_off>{move||tr("停用这些规则")}</button></Show></div></Show>
        <Show when=move||!notice.get().is_empty()><p class="success-message" role="status">{move||tr(notice.get())}</p></Show>
    </div>}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_names_the_file_the_amount_and_the_speed_it_knows() {
        let mut p = Progress {
            phase: "download".into(),
            file: 1,
            files: 2,
            received: 3 * 1024 * 1024,
            ..Default::default()
        };
        assert_eq!(status(&p), "正在下载 1/2 · 3.0 MB");
        assert_eq!(share(&p), None);
        p.total = Some(12 * 1024 * 1024);
        p.bytes_per_second = 1536. * 1024.;
        assert_eq!(status(&p), "正在下载 1/2 · 3.0 MB / 12.0 MB · 1.5 MB/s");
        assert_eq!(share(&p), Some(0.25));
        // A server that sends more than it announced never draws past the end.
        p.received = 13 * 1024 * 1024;
        assert_eq!(share(&p), Some(1.));
        p.phase = "verify".into();
        assert_eq!(status(&p), "正在校验…");
    }
}
