use crate::{BrandMark, action, i18n::tr, navigation::go};
use ai_free_vpn_model::Snapshot;
use leptos::prelude::*;
use serde_json::json;
#[derive(Clone, Copy)]
pub(crate) struct DovePosition(pub RwSignal<Option<(f64, f64)>>);
fn clamp_position(x: f64, y: f64, button: &web_sys::Element) -> (f64, f64) {
    let size = button.get_bounding_client_rect();
    let bounds = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".workspace").ok().flatten())
        .map(|e| e.get_bounding_client_rect());
    if let Some(r) = bounds {
        let left = r.left() + size.width() / 2.0 + 8.0;
        let right = (r.right() - size.width() / 2.0 - 8.0).max(left);
        let top = r.top() + size.height() / 2.0 + 8.0;
        let bottom = (r.bottom() - size.height() / 2.0 - 8.0).max(top);
        (x.clamp(left, right), y.clamp(top, bottom))
    } else {
        (x, y)
    }
}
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
    let position = use_context::<DovePosition>()
        .expect("dove position context")
        .0;
    let control = NodeRef::<leptos::html::Button>::new();
    let drag = StoredValue::new(None::<(i32, f64, f64, f64, f64)>);
    let moved = StoredValue::new(false);
    let moving = RwSignal::new(false);
    let reposition = move || {
        if let (Some((x, y)), Some(button)) = (position.get_untracked(), control.get()) {
            position.set(Some(clamp_position(x, y, &button)));
        }
    };
    let resize =
        leptos::leptos_dom::helpers::window_event_listener_untyped("resize", move |_| reposition());
    on_cleanup(move || resize.remove());
    Effect::new(move |_| {
        if control.get().is_some() {
            reposition();
        }
    });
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
    view! {
           <section class="intent-home" class:online=connected class:pending=pending>
               <div class="network-aura">
                   <crate::globe::Earth snapshot/>
                   <button type="button" class="dove-control" node_ref=control class:dragging=move||moving.get() style=move||position.get().map(|(x,y)|format!("position:fixed;left:{x}px;top:{y}px;z-index:5")).unwrap_or_default() aria-label=move||if connected()||pending(){tr("断开或取消连接")}else{tr("连接 VPN")}
                       aria-pressed=move||connected().to_string() aria-disabled=move||busy.get().to_string() aria-busy=move||(busy.get()||pending()).to_string() on:pointerdown=move|event|{if !event.is_primary()||event.button()!=0{return;}if let Some(button)=control.get(){let r=button.get_bounding_client_rect();drag.set_value(Some((event.pointer_id(),event.client_x() as f64,event.client_y() as f64,r.x()+r.width()/2.0,r.y()+r.height()/2.0)));moved.set_value(false);let _=button.set_pointer_capture(event.pointer_id());}}
    on:pointermove=move|event|{if let Some((id,x,y,ox,oy))=drag.get_value(){if id!=event.pointer_id(){return;}let dx=event.client_x() as f64-x;let dy=event.client_y() as f64-y;if moved.get_value()||dx.hypot(dy)>6.0{event.prevent_default();moved.set_value(true);moving.set(true);if let Some(button)=control.get(){position.set(Some(clamp_position(ox+dx,oy+dy,&button)));}}}}
    on:pointerup=move|event|{if drag.get_value().is_some_and(|d|d.0==event.pointer_id()){drag.set_value(None);moving.set(false);if let Some(button)=control.get(){let _=button.release_pointer_capture(event.pointer_id());}}}
    on:pointercancel=move |_|{drag.set_value(None);moving.set(false);moved.set_value(true);}
    on:lostpointercapture=move |_|{drag.set_value(None);moving.set(false);}
    on:click=move |event|{if moved.get_value()&&event.detail()!=0{event.prevent_default();moved.set_value(false);return;}moved.set_value(false);toggle();}>
                       <span class="dove-lifecycle" data-stage=move||visual_stage.get() aria-hidden="true">
                         <span class="dove-egg">
                           <svg viewBox="0 0 100 128" class="egg-shell">
                             <defs><mask id="egg-off-cutout"><rect width="100" height="128" fill="white"/><text x="50" y="87" text-anchor="middle" font-family="Figtree,sans-serif" font-size="25" font-weight="800" fill=move||if visual_stage.get()=="egg"{"black"}else{"white"}>"OFF"</text></mask><radialGradient id="egg-pearl" gradientUnits="userSpaceOnUse" cx="34" cy="32" r="100"><stop offset="0" stop-color="#fffefb"/><stop offset=".45" stop-color="#eeedf3"/><stop offset=".82" stop-color="#b6bfd0"/><stop offset="1" stop-color="#8491ab"/></radialGradient><radialGradient id="egg-inner"><stop offset="0" stop-color="#e3e9ff"/><stop offset=".5" stop-color="#98b8ff" stop-opacity=".5"/><stop offset="1" stop-color="#98b8ff" stop-opacity="0"/></radialGradient></defs>
                             <ellipse class="egg-light" cx="50" cy="69" rx="48" ry="56" fill="url(#egg-inner)"/>
                             <g mask="url(#egg-off-cutout)"><path class="egg-base" d="M12 66 L25 61 L36 69 L48 59 L62 68 L75 60 L88 66 C97 96 80 120 50 120 C20 120 3 96 12 66Z" fill="url(#egg-pearl)"/>
                             <path class="egg-cap" d="M12 66 C16 32 33 8 50 8 C67 8 84 32 88 66 L75 60 L62 68 L48 59 L36 69 L25 61Z" fill="url(#egg-pearl)"/>
                             <path class="egg-crack" d="M12 66 L25 61 L36 69 L48 59 L62 68 L75 60 L88 66" fill="none" stroke="#b9cfff" stroke-width="1.1"/>
                             <ellipse class="egg-highlight" cx="35" cy="43" rx="9" ry="18" fill="#fff" opacity=".35" transform="rotate(22 35 43)"/></g>
                           </svg>
                         </span>
                         <span class="dove-born"><BrandMark/></span>
                       </span>
                   </button>
               </div>

               <crate::features::ConnectionElapsed snapshot/>
               <crate::navigation::ConnectionsMenu page snapshot/>
               <div class="ambient-metrics"><div><span>{move||tr("下载速率")}</span><strong>{move||rate(snapshot.get().traffic.download_bps).0}<small>{move||format!(" {}",rate(snapshot.get().traffic.download_bps).1)}</small></strong></div><crate::latency::Metric snapshot/><div><span>{move||tr("上传速率")}</span><strong>{move||rate(snapshot.get().traffic.upload_bps).0}<small>{move||format!(" {}",rate(snapshot.get().traffic.upload_bps).1)}</small></strong></div></div>
               <details class="native-telemetry"><summary>{move||tr("实时流量")}</summary><crate::traffic_ui::TrafficPanel snapshot error/></details>
           </section>
       }
}
