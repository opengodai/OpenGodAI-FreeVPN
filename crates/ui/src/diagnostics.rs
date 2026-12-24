use crate::i18n::{tf, tr};
use crate::rpc;
use ai_free_vpn_model::{
    Snapshot,
    diagnostics::{IpInfo, SpeedProgress, SpeedResult},
};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;

fn present(value: Option<String>) -> String {
    value.unwrap_or_else(|| tr("未知").into())
}
fn flag(value: Option<bool>) -> String {
    match value {
        Some(true) => tr("已识别"),
        Some(false) => tr("未识别"),
        None => tr("未知"),
    }
}
pub(crate) fn time(value: Option<u64>) -> String {
    value
        .map(|v| {
            js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(v as f64 * 1000.0))
                .to_locale_string(crate::i18n::current().web_locale(), &js_sys::Object::new())
                .as_string()
                .unwrap_or_default()
        })
        .unwrap_or_else(|| tr("未查询").into())
}
fn phase(value: &str) -> String {
    match value {
        "latency" => tr("测量 HTTP 延迟"),
        "download" => tr("下载中"),
        "upload" => tr("上传中"),
        "cancelling" => tr("正在取消"),
        "cancelled" => tr("已取消"),
        "completed" => tr("已完成"),
        "error" => tr("已停止"),
        _ => tr("等待开始"),
    }
}
fn active(value: &str) -> bool {
    matches!(value, "latency" | "download" | "upload" | "cancelling")
}

#[component]
pub fn DiagnosticsPane(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let info = RwSignal::new(None::<IpInfo>);
    let loading = RwSignal::new(false);
    let running = RwSignal::new(false);
    let progress = RwSignal::new(SpeedProgress::default());
    let result = RwSignal::new(None::<SpeedResult>);
    let size = RwSignal::new(5_u32);
    let notice = RwSignal::new(String::new());
    let alive = Arc::new(AtomicBool::new(true));
    let poll_alive = alive.clone();
    spawn_local(async move {
        while poll_alive.load(Ordering::Acquire) {
            if let Ok(status) = rpc::<SpeedProgress>("get_speed_status", json!({})).await {
                if !poll_alive.load(Ordering::Acquire) {
                    break;
                }
                if !running.get_untracked() {
                    if let Some(value) = status.result.clone() {
                        result.set(Some(value));
                    }
                }
                progress.set(status);
            }
            gloo_timers::future::TimeoutFuture::new(500).await;
        }
    });
    let cleanup_alive = alive.clone();
    on_cleanup(move || {
        cleanup_alive.store(false, Ordering::Release);
        if progress
            .try_get_untracked()
            .is_some_and(|p| active(&p.phase))
        {
            spawn_local(async {
                let _ = rpc::<SpeedProgress>("cancel_speed_test", json!({})).await;
            });
        }
    });
    let query_alive = alive.clone();
    let query = move |_| {
        if loading.get_untracked() || running.get_untracked() {
            return;
        }
        loading.set(true);
        error.set(String::new());
        notice.set(String::new());
        let alive = query_alive.clone();
        spawn_local(async move {
            let response = rpc::<IpInfo>("get_ip_info", json!({})).await;
            if !alive.load(Ordering::Acquire) {
                return;
            }
            match response {
                Ok(value) => info.set(Some(value)),
                Err(message) => error.set(message),
            }
            loading.set(false);
        });
    };
    let test_alive = alive.clone();
    let test = move |_| {
        if running.get_untracked() || loading.get_untracked() {
            return;
        }
        running.set(true);
        error.set(String::new());
        notice.set(String::new());
        result.set(None);
        progress.set(SpeedProgress {
            phase: "latency".into(),
            ..SpeedProgress::default()
        });
        let size_mb = size.get_untracked();
        let alive = test_alive.clone();
        spawn_local(async move {
            let response = rpc::<SpeedResult>("run_speed_test", json!({"sizeMb":size_mb})).await;
            if !alive.load(Ordering::Acquire) {
                return;
            }
            match response {
                Ok(value) => result.set(Some(value)),
                Err(message) => {
                    if message == "测速已取消" {
                        notice.set(message)
                    } else {
                        error.set(message)
                    }
                }
            }
            if let Ok(status) = rpc::<SpeedProgress>("get_speed_status", json!({})).await {
                if alive.load(Ordering::Acquire) {
                    progress.set(status);
                }
            }
            if alive.load(Ordering::Acquire) {
                running.set(false);
            }
        });
    };
    let cancel_alive = alive;
    let cancel = move |_| {
        let alive = cancel_alive.clone();
        spawn_local(async move {
            match rpc::<SpeedProgress>("cancel_speed_test", json!({})).await {
                Ok(status) => {
                    if alive.load(Ordering::Acquire) {
                        progress.set(status);
                    }
                }
                Err(message) => {
                    if alive.load(Ordering::Acquire) {
                        error.set(message);
                    }
                }
            }
        });
    };
    let connected = move || snapshot.get().state == "connected";
    let busy = move || running.get() || active(&progress.get().phase);
    view! {<section class="feature-pane diagnostics-pane">

      <Show when=move||!connected()><p class="diagnostic-status">{move || tr("连接 VPN 后可查询和测速")}</p></Show>
      <div class="feature-card measurement-section"><div class="card-title"><h4>{move || tr("出口 IP 与网络归属")}</h4><button class="secondary-button" disabled=move||!connected()||loading.get()||busy() on:click=query>{move||if loading.get(){tr("查询中…")}else{tr("查询当前出口")}}</button></div>
        <Show when=move || info.get().is_none()><div class="measurement-empty"><strong>"—"</strong><span>{move || tr("尚未查询出口")}</span></div></Show>
        {move||info.get().map(|value|{
            let stale=Some(value.profile_id.clone())!=snapshot.get().selected_id||value.connection_mode!=snapshot.get().mode||!connected();
            view!{<div class="ip-result">
              <Show when=move||stale><p class="inline-error">{move || tr("这是之前连接的查询结果，请重新查询当前出口。")}</p></Show>
              <div class="metric-grid"><div><small>{move || tr("出口地址")}</small><strong>{value.ip}</strong><span>{value.family}</span></div>
                <div><small>{move || tr("国家 / 地区")}</small><span>{format!("{} · {}",present(value.country.or(value.country_code)),present(value.region))}</span></div>
                <div><small>{move || tr("城市")}</small><span>{present(value.city)}</span></div><div><small>"ASN"</small><span>{present(value.asn)}</span></div>
                <div><small>{move || tr("ISP / 网络服务商")}</small><span>{present(value.isp)}</span></div><div><small>{move || tr("IP 所属机构")}</small><span>{present(value.organisation)}</span></div>
                <div><small>{move || tr("网络类型")}</small><span>{present(value.network_type)}</span></div><div><small>{move || tr("Cloudflare 测量边缘")}</small><span>{present(value.cloudflare_edge)}</span></div></div>
              <p class="field-help">{move || tr("测量边缘是 Cloudflare 接入点，不代表代理服务器机房地址。城市与网络归属为数据库判断。")}</p>
              <div class="metric-grid"><div><small>{move || tr("机房 / Hosting")}</small><span>{flag(value.hosting)}</span></div><div><small>"VPN"</small><span>{flag(value.vpn)}</span></div>
                <div><small>{move || tr("代理")}</small><span>{flag(value.proxy)}</span></div><div><small>{move || tr("Tor 出口")}</small><span>{flag(value.tor)}</span></div>
                <div><small>{move || tr("受侵害地址")}</small><span>{flag(value.compromised)}</span></div><div><small>{move || tr("数据源风险评分")}</small><span>{value.risk_score.map(|v|format!("{v} / 100")).unwrap_or_else(||tr("未知").into())}</span></div></div>
              <p class="field-help">{move || tr("风险评分由数据源提供，不是纯净度百分比，也不能保证访问网站不受限制。未提供的数据保持未知。")}</p>
              <p class="field-help">{tf("IP：{} · {}。风险：{} · {}{}",&[value.ip_source,time(Some(value.observed_at)),value.risk_source,time(value.risk_queried_at),if value.risk_cached{tr("（10 分钟内缓存）")}else{String::new()}])}</p>
              {value.warning.map(|message|view!{<p class="inline-error">{move||crate::failures::display(&message)}</p>})}
            </div>}
        })}
        <details class="measurement-help"><summary>{move || tr("数据来源与说明")}</summary><p class="field-help">{move || tr("查询会向 Cloudflare 与 Proxycheck.io 请求出口信息；匿名风险查询受服务商每日配额限制。")}</p></details>
      </div>
      <div class="feature-card measurement-section"><div class="card-title"><h4>{move || tr("当前节点测速")}</h4><span class="value-tag">{move||phase(&progress.get().phase)}</span></div>
        <div class="card-actions diagnostic-options"><label class="inline-label">{move || tr("单向数据量")}<select prop:value=move||size.get().to_string() disabled=move||busy() on:change=move|event|{if let Ok(value)=event_target_value(&event).parse::<u32>(){size.set(value)}}><option value="5">"5 MB"</option><option value="20">"20 MB"</option><option value="50">"50 MB"</option></select></label>
          <button class="primary-button" disabled=move||!connected()||busy()||loading.get() on:click=test>{move || tr("开始测速")}</button><Show when=busy><button class="secondary-button" on:click=cancel.clone()>{move || tr("取消测速")}</button></Show></div>
        <p class="measurement-caption">{move||tf("上传、下载各 {} MB",&[size.get().to_string()])}</p>
        <Show when=move || busy() || (progress.get().total_bytes>0)><progress max="100" value=move||{let p=progress.get();if p.total_bytes==0{0.0}else{p.completed_bytes as f64/p.total_bytes as f64*100.0}} style="width:100%;height:10px"></progress>
        <div class="metric-grid"><div><small>{move || tr("已传输 / 提交")}</small><span>{move||format!("{:.1} / {:.1} MB",progress.get().completed_bytes as f64/1_000_000.0,progress.get().total_bytes as f64/1_000_000.0)}</span></div>
          <div><small>{move || tr("当前传输速率")}</small><span>{move||progress.get().current_mbps.map(|v|format!("{v:.2} Mbps")).unwrap_or_else(||"—".into())}</span></div>
          <div><small>{move || tr("已用时间")}</small><span>{move||format!("{:.1} s",progress.get().elapsed_ms as f64/1000.0)}</span></div></div></Show>
        <Show when=move || result.get().is_none() && !busy()><div class="measurement-preview"><div><span>{move || tr("下载")}</span><strong>"—"</strong></div><div><span>{move || tr("上传")}</span><strong>"—"</strong></div></div></Show>
        {move||result.get().map(|value|view!{<div class="speed-result"><div class="metric-grid"><div><small>{move || tr("下载")}</small><strong>{format!("{:.2} Mbps",value.download_mbps)}</strong></div><div><small>{move || tr("上传")}</small><strong>{format!("{:.2} Mbps",value.upload_mbps)}</strong></div><div><small>{move || tr("HTTP 延迟")}</small><strong>{format!("{:.1} ms",value.latency_ms)}</strong></div><div><small>{move || tr("HTTP 延迟变化")}</small><span>{format!("{:.1} ms",value.jitter_ms)}</span></div></div><p class="field-help">{format!("{} · {} · {}",tr(&value.source),value.connection_mode,time(Some(value.completed_at)))}</p></div>})}
        <Show when=move||!notice.get().is_empty()><p class="field-help">{move||crate::i18n::status(&notice.get())}</p></Show>
        {move||progress.get().error.filter(|_|!busy()).map(|message|view!{<p class="inline-error">{move||crate::failures::display(&message)}</p>})}
        <details class="measurement-help"><summary>{move || tr("测量说明")}</summary><p class="field-help">{move || tr("结果是当前线路到 Cloudflare 的单连接 HTTPS 测量，不代表所有网站的最高速度；上传进度为已提交字节，完成响应后才生成最终结果。连接中断或切换节点会停止测量。")}</p></details>
      </div>
    </section>}
}
