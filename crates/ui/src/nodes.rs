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
        .filter(|p| found(p, &query, &group))
        .collect::<Vec<_>>();
    let mode = sort.get();
    if mode == "latency" {
        let mut rows = probes.rows.get();
        if let Some(live) = probes.own().filter(|live| {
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
    /// An exit stands behind the selected node.
    chained: Memo<bool>,
}
impl Probes {
    /// The home page reading, where it says something about the node itself. With an exit behind
    /// it the reading covers both hops and cannot stand beside nodes measured alone.
    fn own(&self) -> Option<ai_free_vpn_model::diagnostics::LatencyReading> {
        self.live.get().filter(|_| !self.chained.get())
    }
}
pub(crate) fn initialize_probes(snapshot: RwSignal<Snapshot>) {
    let probes = Probes {
        live: RwSignal::new(None),
        clock: RwSignal::new(js_sys::Date::now() as u64),
        rows: RwSignal::new(vec![]),
        running: RwSignal::new(false),
        epoch: RwSignal::new(0),
        chained: Memo::new(move |_| {
            snapshot.with(|s| s.final_exit.as_ref().is_some_and(|exit| exit.behind))
        }),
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
                (s.selected_id.clone(), s.final_exit.clone()),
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
    view! {<span class="node-latency" title=move||{let reading=probes.own().filter(|r|r.profile_id==title_id).map(|r|r.measured_at_ms).or_else(||probes.rows.get().iter().find(|r|r.id==title_id).map(|r|r.measured_at_ms));format!("{} · {}",tr("HTTP 往返 · 3 次采样中位数"),reading.map(crate::latency::timestamp).unwrap_or_default())}>{move||{
    if let Some(r) = probes.own().filter(|r| r.profile_id == id && probes.clock.get().saturating_sub(r.measured_at_ms) < 30000) {
        return r.latency_ms.filter(|_| r.error_code.is_none()).map(|ms|format!("{ms:.0} ms")).unwrap_or_else(||tr("检测失败"));
    }
    probes.rows.with(|rows|rows.iter().find(|r|r.id==id && probes.clock.get().saturating_sub(r.measured_at_ms) < 30000).map(|r|r.latency_ms.map(|ms|format!("{ms:.0} ms")).unwrap_or_else(||match r.error_code.as_deref(){Some("E_CANCELLED")=>tr("已取消"),Some("E_NETWORK_ROUTE")=>tr("网络不可达"),Some("E_TIMEOUT")=>tr("检测超时"),Some(_)=>tr("检测失败"),None=>String::new()})).unwrap_or_default())}}</span>}
}
/// The automatic entry is stored under one fixed name. It follows the interface language until
/// the person gives it an alias of their own.
pub(crate) fn title(profile: &ProfileSummary) -> String {
    if profile.automatic && profile.name == "自动选线" {
        tr("自动选线")
    } else {
        profile.name.clone()
    }
}
/// What stands under a node name in the list: protocol and transport, or for automatic
/// selection what it does and, once traffic shows it, the line in use.
pub(crate) fn caption(profile: &ProfileSummary, snapshot: &Snapshot) -> String {
    if !profile.automatic {
        let text = format!("{} · {}", profile.protocol, profile.transport);
        let exit = snapshot.final_exit.as_ref();
        // A complete configuration goes its own way; then no node is the exit.
        let used = crate::exit_ui::offered(snapshot);
        return if used && exit.is_some_and(|exit| exit.id == profile.id) {
            format!("{text} · {}", tr("最终出口"))
        } else {
            text
        };
    }
    match line_in_use(snapshot) {
        Some(line) if snapshot.selected_id.as_deref() == Some(profile.id.as_str()) => {
            format!("{} · {line}", tr("在用线路"))
        }
        _ => tr("按延迟自动选择线路"),
    }
}
/// The line that carries the traffic of a connected automatic selection, once known.
pub(crate) fn line_in_use(snapshot: &Snapshot) -> Option<String> {
    (snapshot.state == "connected")
        .then(|| snapshot.traffic.active_line.clone())
        .flatten()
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
/// Search also accepts a name and a city as the interface language shows them.
pub(crate) fn found(profile: &ProfileSummary, query: &str, group: &str) -> bool {
    let shown = ProfileSummary {
        name: title(profile),
        city: city_label(&profile.city),
        ..profile.clone()
    };
    matches(profile, query, group) || matches(&shown, query, group)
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
        <header class="node-identity"><span class="flag"><crate::flags::CountryFlag code=Signal::derive(move||profile.get().map(|p|p.country).unwrap_or_default())/></span><div><h3>{move||profile.get().map(|p|title(&p)).unwrap_or_default()}</h3><p>{move||profile.get().map(|p|city_label(&p.city)).unwrap_or_default()}</p></div></header>
        <div class="node-property-list">
          <label class="node-name-field"><span>{move||tr("节点别名")}</span><input aria-label=move||tr("节点别名") disabled=locked prop:value=move||name.get() placeholder=move||profile.get().map(|p|title(&p)).unwrap_or_default() on:input=move|e|name.set(crate::event_target_value(&e))/><Show when=move||!name.get().trim().is_empty()&&profile.get().is_some_and(|p|title(&p)!=name.get())><button class="node-save" disabled=locked on:click=move |_|if let Some(p)=profile.get(){action("rename_profile",json!({"id":p.id,"name":name.get()}),snapshot,error,busy)}>{move||tr("保存名称")}</button></Show></label>
          <div class="node-meta-row"><span>{move||tr("协议")}</span><strong>{move||profile.get().map(|p|p.protocol).unwrap_or_default()}</strong></div>
          <div class="node-meta-row"><span>{move||tr("传输")}</span><strong>{move||profile.get().map(|p|p.transport).unwrap_or_default()}</strong></div>
          <div class="node-meta-row"><span>{move||tr("分组")}</span><strong>{move||profile.get().map(|p|if p.group.is_empty(){tr("未分组")}else{p.group}).unwrap_or_default()}</strong></div>
        </div>
        <Show when=move||profile.get().is_some_and(|p|p.automatic) fallback=move||view!{<crate::features::AdvancedNode snapshot error selected_id=Signal::derive(move||profile.get().map(|p|p.id))/>}><p class="field-help">{move||tr("自动选线会定期经由这个订阅的线路（最多 32 条）访问 Cloudflare 检测服务，新连接使用延迟最低的线路；线路不通时改用其他线路。")}</p></Show>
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
      <div class="card-actions"><button class="secondary-button" disabled=disabled on:click=move |_|selected.set(snapshot.get().profiles.into_iter().filter(|p|found(p,&query.get(),&group_filter.get())).map(|p|p.id).collect())>{move||tr("选择当前列表")}</button><button class="secondary-button" on:click=move |_|{selected.set(vec![]);confirm.set(false);}>{move||tr("清除选择")}</button><span class="value-tag">{move||tf("已选择 {} 个",&[selected.get().len().to_string()])}</span></div>
      <label>{move||tr("分组")}<input aria-label=move||tr("分组") placeholder=move||tr("未分组") prop:value=move||group.get() on:input=move|e|group.set(event_target_value(&e))/></label>
      <div class="card-actions"><button class="primary-button" disabled=move||disabled()||selected.get().is_empty() on:click=move |_|action("batch_profiles",json!({"ids":selected.get(),"group":group.get(),"remove":false}),snapshot,error,busy)>{move||tr("应用分组")}</button><button class="danger-button" disabled=move||disabled()||selected.get().is_empty() on:click=move |_|confirm.set(true)>{move||tr("批量删除")}</button></div>
      <Show when=move||confirm.get()><div class="inline-error"><p>{move||tf("确认永久删除所选 {} 个节点？",&[selected.get().len().to_string()])}</p><button class="danger-button" disabled=disabled on:click=move |_|{let ids=selected.get();selected.set(vec![]);confirm.set(false);action("batch_profiles",json!({"ids":ids,"group":null,"remove":true}),snapshot,error,busy)}>{move||tr("确认删除")}</button><button class="secondary-button" on:click=move |_|confirm.set(false)>{move||tr("取消")}</button></div></Show>
      <Show when=move||snapshot.get().profiles.iter().any(|p|Some(&p.id)==snapshot.get().selected_id.as_ref()&&p.full_config)><p class="field-help full-config-hint">{move||tr("完整配置保留原有 DNS、路由和出站关系；请通过完整参数编辑器修改。")}</p></Show>
    </section>}
}
#[cfg(test)]
mod tests {
    use super::*;
    fn node(id: &str, name: &str, automatic: bool) -> ProfileSummary {
        ProfileSummary {
            group: String::new(),
            full_config: false,
            automatic,
            id: id.into(),
            name: name.into(),
            city: String::new(),
            country: "VPN".into(),
            protocol: "VLESS".into(),
            transport: if automatic { "AUTO" } else { "RAW" }.into(),
        }
    }
    #[test]
    fn automatic_entry_says_what_it_does_and_then_names_the_line_in_use() {
        let entry = node("sub-auto", "自动选线", true);
        let line = node("sub-1", "NZL-AKL-A1", false);
        assert_eq!(title(&entry), "自动选线");
        assert_eq!(
            crate::i18n::translate(&title(&entry), crate::i18n::Language::English),
            "Automatic selection"
        );
        // An alias the person chose, and every ordinary node name, is shown as written.
        assert_eq!(title(&node("sub-auto", "Home", true)), "Home");
        assert_eq!(title(&line), "NZL-AKL-A1");

        let mut snapshot = Snapshot {
            selected_id: Some("sub-auto".into()),
            ..Default::default()
        };
        assert_eq!(caption(&line, &snapshot), "VLESS · RAW");
        assert_eq!(caption(&entry, &snapshot), "按延迟自动选择线路");
        // A reading left from an earlier connection is never shown as current.
        snapshot.traffic.active_line = Some("NZL-AKL-A1".into());
        assert_eq!(line_in_use(&snapshot), None);
        assert_eq!(caption(&entry, &snapshot), "按延迟自动选择线路");
        snapshot.state = "connected".into();
        assert_eq!(line_in_use(&snapshot).as_deref(), Some("NZL-AKL-A1"));
        assert_eq!(caption(&entry, &snapshot), "在用线路 · NZL-AKL-A1");
        assert_eq!(
            caption(&node("other-auto", "自动选线", true), &snapshot),
            "按延迟自动选择线路"
        );
        // The two messages the backend can answer with are application text in every language.
        for message in [
            "自动选线没有可用线路；请检查网络或刷新订阅",
            "自动选线由订阅里的线路组成，没有可查看、编辑或导出的单独配置",
        ] {
            assert!(crate::i18n::known(message));
            assert_eq!(crate::failures::display(message), message);
        }
    }
}
