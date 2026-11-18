use crate::{BrandMark, Icon, action, i18n::tr, navigation::go};
use ai_free_vpn_model::Snapshot;
use leptos::prelude::*;
use serde_json::json;
fn rate(bytes: f64) -> (String, &'static str) {
    let (scale, unit) = if bytes >= 1073741824. {
        (1073741824., "GB/s")
    } else if bytes >= 1048576. {
        (1048576., "MB/s")
    } else {
        (1024., "KB/s")
    };
    (format!("{:.1}", bytes / scale), unit)
}
#[component]
pub(crate) fn Canvas(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
    importing: RwSignal<bool>,
) -> impl IntoView {
    crate::globe::initialize();
    let connected = move || snapshot.get().state == "connected";
    let pending = move || {
        snapshot.with(|s| {
            s.operation.active()
                || ["connecting", "reconnecting", "disconnecting"].contains(&s.state.as_str())
        })
    };
    let visual_stage = RwSignal::new("egg");
    let visual_epoch = RwSignal::new(0_u64);
    let state = Memo::new(move |_| snapshot.with(|s| s.state.clone()));
    Effect::new(move |_| {
        let next = match state.get().as_str() {
            "connected" => "dove",
            "disconnecting" => "closing",
            "connecting" | "reconnecting" => "hatching",
            _ => "egg",
        };
        visual_epoch.update(|v| *v += 1);
        let epoch = visual_epoch.get_untracked();
        if next == "egg" && visual_stage.get_untracked() != "egg" {
            visual_stage.set("closing");
            leptos::task::spawn_local(async move {
                gloo_timers::future::TimeoutFuture::new(650).await;
                if visual_epoch.try_get_untracked() == Some(epoch) {
                    visual_stage.set("egg");
                }
            });
        } else {
            visual_stage.set(next);
        }
    });
    let toggle = move || {
        if !busy.get_untracked() || crate::desktop(&snapshot.get_untracked()) {
            let current = snapshot.get_untracked();
            if ["disconnected", "error"].contains(&current.state.as_str())
                && !current.recovery_pending
            {
                if current.profiles.is_empty() {
                    error.set(String::new());
                    importing.set(true);
                    return;
                }
                if current.selected_id.is_none() {
                    go(page, "nodes");
                    return;
                }
            }
            action(
                if ["disconnected", "error"].contains(&snapshot.get_untracked().state.as_str())
                    && !snapshot.get_untracked().recovery_pending
                {
                    "connect"
                } else {
                    "disconnect"
                },
                json!({}),
                snapshot,
                error,
                busy,
            );
        }
    };
    let selected = move || {
        let s = snapshot.get();
        s.profiles.into_iter().find(|p| {
            Some(&p.id)
                == s.operation
                    .target_id
                    .as_ref()
                    .filter(|_| s.operation.active())
                    .or(s.selected_id.as_ref())
        })
    };
    view! {
        <section class="intent-home" class:online=connected class:pending=pending>
            <div class="network-aura">
                <crate::globe::Earth snapshot/>
                <button type="button" class="dove-control" aria-label=move||if connected()||pending(){tr("断开或取消连接")}else{tr("连接 VPN")}
                    aria-pressed=move||connected().to_string() aria-disabled=move||busy.get().to_string() aria-busy=move||(busy.get()||pending()).to_string() on:click=move |_|toggle()>
                    <span class="dove-lifecycle" data-stage=move||visual_stage.get() aria-hidden="true">
                      <span class="dove-egg">
                        <svg viewBox="0 0 100 128" class="egg-shell">
                          <defs><radialGradient id="egg-pearl" gradientUnits="userSpaceOnUse" cx="34" cy="32" r="100"><stop offset="0" stop-color="#fffefb"/><stop offset=".45" stop-color="#eeedf3"/><stop offset=".82" stop-color="#b6bfd0"/><stop offset="1" stop-color="#8491ab"/></radialGradient><radialGradient id="egg-inner"><stop offset="0" stop-color="#e3e9ff"/><stop offset=".5" stop-color="#98b8ff" stop-opacity=".5"/><stop offset="1" stop-color="#98b8ff" stop-opacity="0"/></radialGradient></defs>
                          <ellipse class="egg-light" cx="50" cy="69" rx="48" ry="56" fill="url(#egg-inner)"/>
                          <path class="egg-base" d="M12 66 L25 61 L36 69 L48 59 L62 68 L75 60 L88 66 C97 96 80 120 50 120 C20 120 3 96 12 66Z" fill="url(#egg-pearl)"/>
                          <path class="egg-cap" d="M12 66 C16 32 33 8 50 8 C67 8 84 32 88 66 L75 60 L62 68 L48 59 L36 69 L25 61Z" fill="url(#egg-pearl)"/>
                          <path class="egg-crack" d="M12 66 L25 61 L36 69 L48 59 L62 68 L75 60 L88 66" fill="none" stroke="#b9cfff" stroke-width="1.1"/>
                          <ellipse class="egg-highlight" cx="35" cy="43" rx="9" ry="18" fill="#fff" opacity=".35" transform="rotate(22 35 43)"/>
                        </svg>
                      </span>
                      <span class="dove-born"><BrandMark/></span>
                    </span>
                </button>
            </div>

            <crate::features::ConnectionElapsed snapshot/>
            <div class="route-ribbon"><span class="ribbon-dot"/><span>{move||tr("当前线路")}</span><button on:click=move |_|go(page,"nodes")>{move||selected().map(|p|p.name).unwrap_or(tr("选择节点"))}<Icon name="arrow"/></button></div>
            <div class="ambient-metrics"><div><span>{move||tr("下载速率")}</span><strong>{move||rate(snapshot.get().traffic.download_bps).0}<small>{move||format!(" {}",rate(snapshot.get().traffic.download_bps).1)}</small></strong></div><crate::latency::Metric snapshot/><div><span>{move||tr("上传速率")}</span><strong>{move||rate(snapshot.get().traffic.upload_bps).0}<small>{move||format!(" {}",rate(snapshot.get().traffic.upload_bps).1)}</small></strong></div></div>
            <details class="native-telemetry"><summary>{move||tr("实时流量")}</summary><crate::traffic_ui::TrafficPanel snapshot error/></details>
        </section>
    }
}
