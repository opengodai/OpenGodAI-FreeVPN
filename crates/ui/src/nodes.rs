use crate::{
    action,
    i18n::{tf, tr},
};
pub use ai_free_vpn_model::node_list::matches;
use ai_free_vpn_model::{ProfileSummary, Snapshot};
use leptos::prelude::*;
use serde_json::json;
pub(crate) fn visible(
    snapshot: RwSignal<Snapshot>,
    query: RwSignal<String>,
    group: RwSignal<String>,
    sort: RwSignal<String>,
    probes: Probes,
) -> Vec<ProfileSummary> {
    let query = query.get();
    let group = group.get();
    let mut profiles = snapshot
        .get()
        .profiles
        .into_iter()
        .filter(|p| matches(p, &query, &group))
        .collect::<Vec<_>>();
    let mode = sort.get();
    if mode == "latency" {
        let mut rows = probes.rows.get();
        if let Some(live) = probes.live.get().filter(|live| {
            !rows
                .iter()
                .any(|r| r.id == live.profile_id && r.measured_at_ms > live.measured_at_ms)
        }) {
            use ai_free_vpn_model::connection::NodeProbe;
            rows.retain(|r| r.id != live.profile_id);
            rows.push(NodeProbe {
                id: live.profile_id,
                measured_at_ms: live.measured_at_ms,
                method: String::new(),
                latency_ms: live.latency_ms,
                error_code: live.error_code,
            });
        }
        ai_free_vpn_model::node_list::order(&mut profiles, &mode, &rows, probes.clock.get());
    } else {
        ai_free_vpn_model::node_list::order(&mut profiles, &mode, &[], 0);
    }
    profiles
}
#[derive(Clone, Copy)]
pub(crate) struct Probes {
    pub(crate) live: RwSignal<Option<ai_free_vpn_model::diagnostics::LatencyReading>>,
    rows: RwSignal<Vec<ai_free_vpn_model::connection::NodeProbe>>,
    clock: RwSignal<u64>,
    running: RwSignal<bool>,
    epoch: RwSignal<u64>,
}
pub(crate) fn initialize_probes(snapshot: RwSignal<Snapshot>) {
    let probes = Probes {
        live: RwSignal::new(None),
        clock: RwSignal::new(js_sys::Date::now() as u64),
        rows: RwSignal::new(vec![]),
        running: RwSignal::new(false),
        epoch: RwSignal::new(0),
    };
    provide_context(probes);
    let alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let cleanup = alive.clone();
    on_cleanup(move || cleanup.store(false, std::sync::atomic::Ordering::Release));
    leptos::task::spawn_local(async move {
        while alive.load(std::sync::atomic::Ordering::Acquire) {
            gloo_timers::future::TimeoutFuture::new(1000).await;
            if alive.load(std::sync::atomic::Ordering::Acquire) {
                probes.clock.set(js_sys::Date::now() as u64);
            }
        }
    });
    let scope = Memo::new(move |_| {
        snapshot.with(|s| {
            (
                s.selected_id.clone(),
                s.state.clone(),
                s.operation.request_id,
                s.mode.clone(),
                s.network.clone(),
                s.profiles.clone(),
            )
        })
    });
    Effect::new(move |_| {
        let _ = scope.get();
        probes.live.set(None);
        probes.rows.set(vec![]);
        if probes.running.get_untracked() {
            probes.epoch.update(|v| *v += 1);
            probes.running.set(false);
            leptos::task::spawn_local(async {
                let _ = crate::rpc::<()>("cancel_node_probes", json!({})).await;
            });
        }
    });
}
#[component]
pub(crate) fn ProbeControl(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let probes = use_context::<Probes>().unwrap();
    view! {<Show when=move||!snapshot.get().platform.starts_with("android")><button class="node-probe-action" disabled=move||snapshot.get().profiles.is_empty() on:click=move |_|{
        if probes.running.get_untracked(){probes.epoch.update(|v|*v+=1);probes.running.set(false);leptos::task::spawn_local(async{let _=crate::rpc::<()>("cancel_node_probes",json!({})).await;});return;}
        probes.epoch.update(|v|*v+=1);let epoch=probes.epoch.get_untracked();probes.running.set(true);probes.rows.set(vec![]);error.set(String::new());
        leptos::task::spawn_local(async move{let result=crate::rpc("probe_profiles",json!({})).await;if probes.epoch.get_untracked()!=epoch{return;}match result{Ok(rows)=>probes.rows.set(rows),Err(e)=>error.set(e)}probes.running.set(false);});
    }>{move||if probes.running.get(){tr("取消检测")}else{tr("检测全部延迟")}}</button></Show>}
}
#[component]
pub(crate) fn ProbeValue(id: String) -> impl IntoView {
    let probes = use_context::<Probes>().unwrap();
    let title_id = id.clone();
    view! {<span class="node-latency" title=move||{let reading=probes.live.get().filter(|r|r.profile_id==title_id).map(|r|r.measured_at_ms).or_else(||probes.rows.get().iter().find(|r|r.id==title_id).map(|r|r.measured_at_ms));format!("{} · {}",tr("HTTP 往返 · 3 次采样中位数"),reading.map(crate::latency::timestamp).unwrap_or_default())}>{move||{
    if let Some(r) = probes.live.get().filter(|r| r.profile_id == id && probes.clock.get().saturating_sub(r.measured_at_ms) < 30000) {
        return r.latency_ms.filter(|_| r.error_code.is_none()).map(|ms|format!("{ms:.0} ms")).unwrap_or_else(||tr("检测失败"));
    }
    probes.rows.with(|rows|rows.iter().find(|r|r.id==id && probes.clock.get().saturating_sub(r.measured_at_ms) < 30000).map(|r|r.latency_ms.map(|ms|format!("{ms:.0} ms")).unwrap_or_else(||match r.error_code.as_deref(){Some("E_CANCELLED")=>tr("已取消"),Some("E_NETWORK_ROUTE")=>tr("网络不可达"),Some("E_TIMEOUT")=>tr("检测超时"),Some(_)=>tr("检测失败"),None=>String::new()})).unwrap_or_default())}}</span>}
}
/// Cities named by the application are catalog keys in zh-CN and follow the interface language.
/// Anything else, such as a site code taken from a node name, is shown exactly as written.
fn city_label(city: &str) -> String {
    if city.is_ascii() {
        city.into()
    } else {
        tr(city)
    }
}
#[component]
pub fn Detail(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
    name: RwSignal<String>,
    profile: Signal<Option<ProfileSummary>>,
) -> impl IntoView {
    let locked = move || {
        busy.get()
            || !["disconnected", "error"].contains(&snapshot.get().state.as_str())
            || snapshot.get().guard_active
    };
    view! {
      <section class="node-editor node-details">
        <header class="node-identity"><span class="flag"><crate::flags::CountryFlag code=Signal::derive(move||profile.get().map(|p|p.country).unwrap_or_default())/></span><div><h3>{move||profile.get().map(|p|p.name).unwrap_or_default()}</h3><p>{move||profile.get().map(|p|city_label(&p.city)).unwrap_or_default()}</p></div></header>
        <div class="node-property-list">
          <label class="node-name-field"><span>{move||tr("节点别名")}</span><input aria-label=move||tr("节点别名") disabled=locked prop:value=move||name.get() placeholder=move||profile.get().map(|p|p.name).unwrap_or_default() on:input=move|e|name.set(crate::event_target_value(&e))/><Show when=move||!name.get().trim().is_empty()&&profile.get().is_some_and(|p|p.name!=name.get())><button class="node-save" disabled=locked on:click=move |_|if let Some(p)=profile.get(){action("rename_profile",json!({"id":p.id,"name":name.get()}),snapshot,error,busy)}>{move||tr("保存名称")}</button></Show></label>
          <div class="node-meta-row"><span>{move||tr("协议")}</span><strong>{move||profile.get().map(|p|p.protocol).unwrap_or_default()}</strong></div>
          <div class="node-meta-row"><span>{move||tr("传输")}</span><strong>{move||profile.get().map(|p|p.transport).unwrap_or_default()}</strong></div>
          <div class="node-meta-row"><span>{move||tr("分组")}</span><strong>{move||profile.get().map(|p|if p.group.is_empty(){tr("未分组")}else{p.group}).unwrap_or_default()}</strong></div>
        </div>
        <crate::features::AdvancedNode snapshot error selected_id=Signal::derive(move||profile.get().map(|p|p.id))/>
        <div class="node-delete-row"><crate::navigation::ConfirmAction label="删除选中节点" disabled=Signal::derive(move||locked()||profile.get().is_none()) on_confirm=move |_|if let Some(p)=profile.get(){action("remove_profile",json!({"id":p.id}),snapshot,error,busy)}/></div>
      </section>
    }
}
#[component]
pub fn NodeBatch(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
    selected: RwSignal<Vec<String>>,
    query: RwSignal<String>,
    group_filter: RwSignal<String>,
) -> impl IntoView {
    let group = RwSignal::new(String::new());
    let confirm = RwSignal::new(false);
    let disabled = move || {
        busy.get()
            || [
                "connected",
                "connecting",
                "reconnecting",
                "blocked",
                "disconnecting",
            ]
            .contains(&snapshot.get().state.as_str())
            || snapshot.get().guard_active
    };
    view! {<section class="batch-tools" aria-label=move||tr("分组与批量管理")>
      <div class="card-actions"><button class="secondary-button" disabled=disabled on:click=move |_|selected.set(snapshot.get().profiles.into_iter().filter(|p|matches(p,&query.get(),&group_filter.get())).map(|p|p.id).collect())>{move||tr("选择当前列表")}</button><button class="secondary-button" on:click=move |_|{selected.set(vec![]);confirm.set(false);}>{move||tr("清除选择")}</button><span class="value-tag">{move||tf("已选择 {} 个",&[selected.get().len().to_string()])}</span></div>
      <label>{move||tr("分组")}<input aria-label=move||tr("分组") placeholder=move||tr("未分组") prop:value=move||group.get() on:input=move|e|group.set(event_target_value(&e))/></label>
      <div class="card-actions"><button class="primary-button" disabled=move||disabled()||selected.get().is_empty() on:click=move |_|action("batch_profiles",json!({"ids":selected.get(),"group":group.get(),"remove":false}),snapshot,error,busy)>{move||tr("应用分组")}</button><button class="danger-button" disabled=move||disabled()||selected.get().is_empty() on:click=move |_|confirm.set(true)>{move||tr("批量删除")}</button></div>
      <Show when=move||confirm.get()><div class="inline-error"><p>{move||tf("确认永久删除所选 {} 个节点？",&[selected.get().len().to_string()])}</p><button class="danger-button" disabled=disabled on:click=move |_|{let ids=selected.get();selected.set(vec![]);confirm.set(false);action("batch_profiles",json!({"ids":ids,"group":null,"remove":true}),snapshot,error,busy)}>{move||tr("确认删除")}</button><button class="secondary-button" on:click=move |_|confirm.set(false)>{move||tr("取消")}</button></div></Show>
      <Show when=move||snapshot.get().profiles.iter().any(|p|Some(&p.id)==snapshot.get().selected_id.as_ref()&&p.full_config)><p class="field-help full-config-hint">{move||tr("完整配置保留原有 DNS、路由和出站关系；请通过完整参数编辑器修改。")}</p></Show>
    </section>}
}
