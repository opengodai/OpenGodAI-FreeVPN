use crate::i18n::{tf, tr};
use crate::{invoke, rpc};
use ai_free_vpn_model::{NetworkSettings, RouteRule, Snapshot, node_list};
use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Subscription {
    #[serde(default)]
    request_options: SubscriptionOptions,
    id: String,
    name: String,
    count: usize,
    last_updated: Option<u64>,
    error: Option<String>,
    traffic: Traffic,
    update_interval_hours: Option<u32>,
    #[serde(default)]
    cadence: String,
    #[serde(default)]
    next_update: Option<u64>,
}
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SubscriptionOptions {
    user_agent: String,
    allow_insecure: bool,
}
#[derive(Clone, Serialize, Deserialize, Default)]
struct Traffic {
    upload: Option<u64>,
    download: Option<u64>,
    total: Option<u64>,
    expire: Option<u64>,
}
fn time(value: Option<u64>) -> String {
    value
        .map(|v| {
            js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(v as f64 * 1000.))
                .to_iso_string()
                .as_string()
                .unwrap_or_default()
                .replace('T', " ")
                .trim_end_matches(".000Z")
                .to_owned()
                + " UTC"
        })
        .unwrap_or("—".into())
}
fn bytes(v: Option<u64>) -> String {
    v.map(|n| format!("{:.2} GB", n as f64 / 1_073_741_824.))
        .unwrap_or("—".into())
}
/// Days since a subscription last brought new nodes, once that is worth mentioning.
fn days_old(updated: Option<u64>, now: u64) -> Option<u64> {
    let days = now.saturating_sub(updated?) / 86400;
    (days >= 7).then_some(days)
}
/// What the backend answers when an update would change the line in use.
const IN_USE: &str = "正在使用的线路有变化，断开连接后再更新此订阅";
/// The result of updating all subscriptions, without the parts that did not occur.
fn outcome(done: usize, failed: usize, in_use: usize) -> String {
    let parts = [
        (done, "已更新 {} 条订阅"),
        (failed, "{} 条更新失败，原有节点已保留"),
        (in_use, "{} 条正在使用，断开连接后再更新"),
    ];
    let parts = parts.iter().filter(|(count, _)| *count > 0);
    let parts: Vec<_> = parts
        .map(|(count, text)| tf(text, &[count.to_string()]))
        .collect();
    parts.join(" · ")
}
fn cadence(value: &str) -> String {
    match value {
        "daily" => tr("每日"),
        "weekly" => tr("每周"),
        "monthly" => tr("每月"),
        "yearly" => tr("每年"),
        _ => tr("手动"),
    }
}

/// What the subscription page is doing. It belongs to the application, so that leaving the page
/// loses neither the progress nor the result.
#[derive(Clone, Copy)]
pub(crate) struct SubscriptionWork {
    running: RwSignal<bool>,
    progress: RwSignal<Option<(usize, usize)>>,
    notice: RwSignal<String>,
}
impl SubscriptionWork {
    pub(crate) fn new() -> Self {
        Self {
            running: RwSignal::new(false),
            progress: RwSignal::new(None),
            notice: RwSignal::new(String::new()),
        }
    }
}

#[component]
pub fn SubscriptionsPane(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    adding: RwSignal<bool>,
) -> impl IntoView {
    let sources = RwSignal::new(Vec::<Subscription>::new());
    let expanded = RwSignal::new(std::collections::BTreeSet::<String>::new());
    let SubscriptionWork {
        running: working,
        progress,
        notice,
    } = expect_context();
    // A result goes with the page that showed it. One that comes later waits for the next visit.
    on_cleanup(move || {
        if !working.get_untracked() {
            notice.set(String::new());
        }
    });
    let url = RwSignal::new(String::new());

    let name = RwSignal::new(String::new());
    crate::navigation::track_draft("subscription", move || {
        !url.get().is_empty() || !name.get().is_empty()
    });
    // Reading the list again drops request options that are typed but not saved.
    let drafts = use_context::<crate::navigation::DraftGuard>();
    let unsaved = Memo::new(move |_| {
        drafts.is_some_and(|drafts| {
            drafts.dirty.with(|keys| {
                let mut keys = keys.iter();
                keys.any(|key| key.starts_with("subscription-options:"))
            })
        })
    });
    // Sources of complete configurations lead this list too, as those entries do among the nodes.
    let leading = Memo::new(move |_| {
        let ids = sources.with(|list| list.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
        snapshot.with(|s| {
            ids.into_iter()
                .filter(|id| node_list::supplies_complete(&s.profiles, id))
                .collect::<Vec<_>>()
        })
    });
    let listed = move || {
        let mut list = sources.get();
        leading.with(|first| list.sort_by_key(|s| !first.contains(&s.id)));
        list
    };
    let refresh = use_context::<crate::SubscriptionRefresh>()
        .expect("subscription refresh context")
        .0;
    Effect::new(move |_| {
        let _ = refresh.get();
        spawn_local(async move {
            match rpc::<Vec<Subscription>>("get_subscriptions", json!({})).await {
                Ok(v) => {
                    sources.try_set(v);
                }
                Err(e) => {
                    error.try_set(e);
                }
            }
        });
    });
    let operation = move |command: &'static str, args: serde_json::Value| {
        if working.get_untracked() {
            return;
        }
        working.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            match rpc::<Vec<Subscription>>(command, args).await {
                Ok(v) => {
                    sources.set(v);
                    if command == "add_subscription" {
                        url.set(String::new());
                        name.set(String::new());
                        adding.set(false);
                    }
                    notice.set(tr("订阅信息已更新").into());
                    if let Ok(s) = invoke("get_snapshot", json!({})).await {
                        snapshot.set(s)
                    }
                }
                Err(e) => {
                    error.set(e);
                    refresh.update(|n| *n += 1);
                }
            }
            working.set(false);
        });
    };
    // One plan for all, while they agree; a single subscription can still have its own.
    let shared = Memo::new(move |_| {
        sources.with(|list| {
            let first = list.first().map(|s| s.cadence.clone())?;
            list.iter().all(|s| s.cadence == first).then_some(first)
        })
    });
    let update_all = move |_| {
        if working.get_untracked() {
            return;
        }
        let ids: Vec<String> =
            sources.with_untracked(|list| list.iter().map(|s| s.id.clone()).collect());
        working.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            let (mut done, mut failed, mut in_use) = (0, 0, 0);
            for (index, id) in ids.iter().enumerate() {
                progress.set(Some((index + 1, ids.len())));
                match rpc::<Vec<Subscription>>("refresh_subscription", json!({"id":id})).await {
                    Ok(_) => done += 1,
                    Err(cause) if cause == IN_USE => in_use += 1,
                    Err(_) => failed += 1,
                }
                // For whichever visit of the page is open by now.
                refresh.update(|n| *n += 1);
            }
            if let Ok(value) = invoke("get_snapshot", json!({})).await {
                snapshot.set(value);
            }
            notice.set(outcome(done, failed, in_use));
            progress.set(None);
            working.set(false);
        });
    };
    view! {<section class="feature-pane subscription-pane">
          <Show when=move||!sources.get().is_empty()><div class="feature-card subscription-all"><label class="inline-label">{move||tr("自动更新全部订阅")}<select prop:value=move||shared.get().unwrap_or("mixed".into()) disabled=move||working.get()||unsaved.get() on:change=move|e|operation("set_all_subscription_schedules",json!({"cadence":event_target_value(&e)}))><option value="mixed" disabled hidden=move||shared.get().is_some()>{move||tr("分别设置")}</option><option value="manual">{move || tr("手动")}</option><option value="daily">{move || tr("每日")}</option><option value="weekly">{move || tr("每周")}</option><option value="monthly">{move || tr("每月")}</option><option value="yearly">{move || tr("每年")}</option></select></label>
          <p class="field-help">{move||if crate::desktop(&snapshot.get()){tr("按上面的周期自动更新，连接期间也会进行。正在使用的线路有变化时，等断开连接后再更新。")}else{tr("应用打开时按上面的周期更新，连接期间也会进行。正在使用的线路有变化时，等断开连接后再更新。")}}</p>
          <Show when=move||unsaved.get()><p class="field-help">{move||tr("请求设置有未保存的修改，请先保存或撤销。")}</p></Show>
          <button class="secondary-button" disabled=move||working.get()||unsaved.get() on:click=update_all>{move||match progress.get(){Some((at,all))=>tf("正在更新 {}/{}",&[at.to_string(),all.to_string()]),None=>tr("全部更新")}}</button></div></Show>
          <Show when=move || adding.get()><div class="feature-card subscription-create"><div class="card-title"><h4>{move || tr("添加订阅")}</h4><button class="secondary-button" disabled=move || working.get() on:click=move |_| adding.set(false)>{move || tr("收起")}</button></div><div class="form-grid"><label>{move || tr("订阅名称")}<input placeholder=move || tr("可选，优先读取服务商名称") prop:value=move||name.get() on:input=move|e|name.set(event_target_value(&e))/></label><label>{move || tr("订阅链接")}<input type="password" autocomplete="off" placeholder="https://…" prop:value=move||url.get() on:input=move|e|url.set(event_target_value(&e))/></label></div><button class="primary-button" disabled=move||working.get()||url.get().trim().is_empty() on:click=move |_|operation("add_subscription",json!({"url":url.get(),"name":name.get()}))>{move||if working.get(){tr("处理中…")}else{tr("添加订阅")}}</button></div></Show>
          <Show when=move||!notice.get().is_empty()><p class="success-message">{move||crate::i18n::status(&notice.get())}</p></Show>
          <Show when=move||sources.get().is_empty()&&!adding.get()><div class="feature-card empty-state"><button class="primary-button" on:click=move |_| adding.set(true)>{move || tr("添加订阅")}</button></div></Show>
          <For each=listed key=|s|serde_json::to_string(s).unwrap_or_else(|_|s.id.clone()) children=move|s|{
            let expansion = StoredValue::new(s.id.clone()); let swipe_id=expansion;
            let refresh=s.id.clone();let schedule=s.id.clone();let remove=s.id.clone();let detach=s.id.clone();let options_id=s.id.clone();let user_agent=RwSignal::new(s.request_options.user_agent.clone());let allow_insecure=RwSignal::new(s.request_options.allow_insecure);
            let original_agent=StoredValue::new(s.request_options.user_agent.clone()); let original_insecure=s.request_options.allow_insecure;
            let options_dirty=move || user_agent.get()!=original_agent.get_value() || allow_insecure.get()!=original_insecure;
            crate::navigation::track_draft(format!("subscription-options:{}",s.id), options_dirty);
            let count=s.count;let next=s.next_update;let cadence_label=s.cadence.clone();let cadence_help=s.cadence.clone();let interval=s.update_interval_hours;
            let used=match(s.traffic.upload,s.traffic.download){(Some(a),Some(b))=>Some(a.saturating_add(b)),_=>None};
            view!{<crate::swipe::Surface action=move || view!{<crate::navigation::ConfirmAction label="删除" disabled=Signal::derive(move || working.get()||snapshot.get().state!="disconnected") on_confirm=move |_|operation("remove_subscription",json!({"id":swipe_id.get_value(),"removeNodes":true}))/>}><details class="disclosure subscription-card" open=move || expanded.get().contains(&expansion.get_value()) on:toggle=move |event| { use wasm_bindgen::JsCast; if let Some(element)=event.current_target().and_then(|e|e.dyn_into::<web_sys::Element>().ok()) { let open=element.has_attribute("open"); expanded.update(|ids| { if open { ids.insert(expansion.get_value()); } else { ids.remove(&expansion.get_value()); } }); } }><summary><span class="menu-copy"><strong>{s.name}</strong><small>{move||tf("{} 节点",&[count.to_string()])}" · "{format!("{} / {}",bytes(used),bytes(s.traffic.total))}{move||days_old(s.last_updated,(js_sys::Date::now()/1000.) as u64).map(|days|format!(" · {}",tf("{} 天未更新",&[days.to_string()])))}{s.error.is_some().then(||view!{<span class="subscription-failed">" · "{move||tr("更新失败")}</span>})}</small><Show when=move || used.is_some() && s.traffic.total.is_some_and(|v|v>0)><progress class="subscription-progress" aria-label=move || tr("已用 / 总流量") max=s.traffic.total.unwrap_or(1) as f64 value=used.unwrap_or(0) as f64/></Show></span></summary><div class="subscription-body">
              <div class="metric-grid"><div><small>{move || tr("已用 / 总流量")}</small><span>{format!("{} / {}",bytes(used),bytes(s.traffic.total))}</span></div><div><small>{move || tr("到期时间")}</small><span>{time(s.traffic.expire)}</span></div><div><small>{move || tr("上次更新")}</small><span>{time(s.last_updated)}</span></div><div><small>{move || tr("下次更新")}</small><span>{move||if cadence_label=="manual"||cadence_label.is_empty(){tr("手动更新").into()}else{time(next)}}</span></div></div>
              {s.error.map(|e|view!{<p class="inline-error">{move||crate::failures::display(&e)}</p>})}
              <div class="card-actions"><label class="inline-label">{move || tr("更新周期")}<select prop:value=s.cadence.clone() disabled=move||working.get()||options_dirty() on:change=move|e|operation("set_subscription_schedule",json!({"id":schedule,"cadence":event_target_value(&e)}))><option value="manual">{move || tr("手动")}</option><option value="daily">{move || tr("每日")}</option><option value="weekly">{move || tr("每周")}</option><option value="monthly">{move || tr("每月")}</option><option value="yearly">{move || tr("每年")}</option></select></label><button class="secondary-button" disabled=move||working.get()||options_dirty() on:click=move |_|operation("refresh_subscription",json!({"id":refresh}))>{move || tr("立即更新")}</button></div>
              <details class="disclosure"><summary>{move || tr("请求设置")}</summary><div class="form-grid"><label>{move||tr("订阅 User-Agent")}<input disabled=move||working.get() autocomplete="off" maxlength="512" placeholder=concat!("OpenGodAI-FreeVPN/", env!("CARGO_PKG_VERSION")) prop:value=move||user_agent.get() on:input=move|e|user_agent.set(event_target_value(&e))/></label></div>
    <label class="check-row"><input disabled=move||working.get() type="checkbox" prop:checked=move||allow_insecure.get() on:change=move|e|allow_insecure.set(event_target_checked(&e))/><span>{move||tr("允许此订阅使用不安全 TLS")}</span></label>
    <p class="field-help">{move||tr("默认验证证书。仅在你主动勾选后跳过此订阅的证书验证；仍禁止 HTTPS 降级。不验证证书时不采信服务商流量和到期信息。")}</p>
    <button class="secondary-button" disabled=move||working.get() on:click=move |_|operation("set_subscription_options",json!({"id":options_id,"options":{"userAgent":user_agent.get(),"allowInsecure":allow_insecure.get()}}))>{move||tr("保存请求选项")}</button><button class="secondary-button" disabled=move || working.get()||!options_dirty() on:click=move |_| { user_agent.set(original_agent.get_value()); allow_insecure.set(original_insecure); }>{move || tr("撤销修改")}</button><p class="field-help">{move||tr("留空使用默认 User-Agent。保存不会发起请求；下次手动或定时更新使用新选项。")}</p>
    <p class="field-help">{move||tf("当前：{}更新。服务商建议：{}。",&[cadence(&cadence_help),interval.map(|v|tr("每 {v} 小时").replace("{v}",&v.to_string())).unwrap_or(tr("未提供"))])}</p>
            </details><details class="disclosure"><summary>{move || tr("管理订阅")}</summary><div class="card-actions"><crate::navigation::ConfirmAction label="移除来源，保留节点" disabled=Signal::derive(move || working.get()) on_confirm=move |_|operation("remove_subscription",json!({"id":detach,"removeNodes":false}))/><crate::navigation::ConfirmAction label="删除来源及节点" disabled=Signal::derive(move || working.get()) on_confirm=move |_|operation("remove_subscription",json!({"id":remove,"removeNodes":true}))/></div></details></div></details></crate::swipe::Surface>}
          }/>
        </section>}
}

#[component]
pub fn NetworkPane(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    #[prop(default = false)] routing: bool,
    #[prop(optional)] section: Option<Signal<&'static str>>,
) -> impl IntoView {
    let draft = RwSignal::new(snapshot.get_untracked().network);
    let working = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let scope = move || section.map(|s| s.get()).unwrap_or("all");
    let geodata = crate::geodata_ui::watch(snapshot, working);
    // Another page can have started the download that is running now.
    let busy = Memo::new(move |_| working.get() || geodata.with(|d| !d.progress.phase.is_empty()));
    // What it brings lands in the stored settings. A form nobody touched follows them.
    let saved = Memo::new(move |_| snapshot.with(|s| s.network.clone()));
    Effect::new(move |before: Option<NetworkSettings>| {
        let now = saved.get();
        if before.is_some_and(|before| draft.with_untracked(|d| *d == before)) {
            draft.set(now.clone());
        }
        now
    });

    let editing_rule = RwSignal::new(None::<usize>);
    let rule_name = RwSignal::new(String::new());
    let rule_kind = RwSignal::new("domain".to_owned());
    let rule_values = RwSignal::new(String::new());
    let rule_action = RwSignal::new("proxy".to_owned());
    crate::navigation::track_draft("network", move || {
        draft.get() != snapshot.get().network
            || editing_rule.get().is_some()
            || !rule_values.get().is_empty()
            || !rule_name.get().is_empty()
    });
    crate::navigation::reset_on_discard("network", move |_| {
        draft.set(snapshot.get_untracked().network);
        editing_rule.set(None);
        rule_name.set(String::new());
        rule_values.set(String::new());
    });
    let full = move || {
        let s = snapshot.get();
        s.profiles
            .iter()
            .any(|p| p.full_config && Some(&p.id) == s.selected_id.as_ref())
    };
    let active = move || {
        [
            "connected",
            "connecting",
            "reconnecting",
            "blocked",
            "disconnecting",
        ]
        .contains(&snapshot.get().state.as_str())
            || snapshot.get().guard_active
    };
    // What was saved is no longer all there is once something else has been changed.
    const SAVED: &str = "已保存并通过官方 Xray 校验，下次连接生效";
    Effect::new(move |_| {
        let changed = draft.with(|draft| snapshot.with(|s| *draft != s.network));
        if changed && message.with_untracked(|text| *text == tr(SAVED)) {
            message.set(String::new());
        }
    });
    let save = move |_| {
        if working.get_untracked() {
            return;
        }
        working.set(true);
        error.set(String::new());
        message.set(String::new());
        spawn_local(async move {
            match invoke("save_network", json!({"settings":draft.get_untracked()})).await {
                Ok(s) => {
                    draft.set(s.network.clone());
                    snapshot.set(s);
                    message.set(tr(SAVED).into())
                }
                Err(e) => error.set(e),
            }
            working.set(false);
        });
    };
    view! {<section class="feature-pane network-settings"><details class="page-help"><summary>{move || tr("功能说明")}</summary><p>{move || tr("设置会生成官方 Xray 配置，保存前执行本地配置校验。请先断开连接再修改。")}</p><Show when=full><p class="field-help">{move||tr("完整配置使用自身 DNS 与路由，请在节点完整参数编辑器中修改")}</p></Show></details><fieldset style="border:0;padding:0;margin:0;min-width:0" disabled=move||busy.get()||editing_rule.get().is_some()||(routing&&full())>
      <Show when=move||!routing><Show when=move || ["all","behavior"].contains(&scope())><TunnelOptions draft=draft capabilities=Signal::derive(move||snapshot.get().capabilities)/></Show><Show when=move || ["all","dns"].contains(&scope())><div class="feature-card"><h4>{move || tr("解析选项")}</h4><div class="form-grid"><label>{move || tr("远程 DNS / DoH")}<input disabled=full prop:value=move||draft.get().dns_server on:input=move|e|draft.update(|s|s.dns_server=event_target_value(&e))/></label><label>{move || tr("直连 DNS（可选）")}<input disabled=full prop:value=move||draft.get().direct_dns_server.unwrap_or_default() on:input=move|e|draft.update(|s|s.direct_dns_server=Some(event_target_value(&e)).filter(|v|!v.trim().is_empty()))/></label><label>{move || tr("DNS 查询策略")}<select disabled=full prop:value=move||draft.get().dns_strategy on:change=move|e|draft.update(|s|s.dns_strategy=event_target_value(&e))><option value="UseIP">"IPv4 + IPv6"</option><option value="UseIPv4">{move || tr("仅 IPv4")}</option><option value="UseIPv6">{move || tr("仅 IPv6")}</option></select></label></div><p class="field-help">{move || tr("支持 IP 或 HTTPS DoH。DNS 请求交给 Xray；代理服务器域名会在接管网络前解析。")}</p></div></Show>
      <Show when=move || ["all","tunnel"].contains(&scope())><div class="feature-card"><h4>{move || tr("基础参数")}</h4>
      <label>{move||tr("连接模式")}<select class="connection-mode" disabled=move||working.get()||active()||draft.get()!=snapshot.get().network||!crate::desktop(&snapshot.get())||snapshot.get().platform.is_empty() prop:value=move||{let _=working.get();snapshot.get().mode} on:change=move|e|{
        if working.get_untracked()||active()||draft.get_untracked()!=snapshot.get_untracked().network||!crate::desktop(&snapshot.get_untracked()){return;}
        let mode=event_target_value(&e);working.set(true);error.set(String::new());
        spawn_local(async move{let result=invoke("set_mode",json!({"mode":mode})).await;if working.try_set(false).is_some(){return;}match result{Ok(s)=>{draft.set(s.network.clone());snapshot.set(s);},Err(e)=>error.set(e)}});
      }><option value="tun">"TUN"</option><Show when=move||crate::desktop(&snapshot.get())><option value="socks" disabled=move||snapshot.get().network.kill_switch||snapshot.get().network.auto_reconnect>"SOCKS5"</option></Show></select></label>
      <div class="form-grid"><label>"MTU"<input type="number" min="1280" max="9000" prop:value=move||draft.get().mtu on:input=move|e|{if let Ok(v)=event_target_value(&e).parse(){draft.update(|s|s.mtu=v)}}/></label><label>{move || tr("本地 SOCKS5 端口")}<input type="number" min="1024" max="65535" prop:value=move||draft.get().socks_port on:input=move|e|{if let Ok(v)=event_target_value(&e).parse(){draft.update(|s|s.socks_port=v)}}/></label></div><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().ipv6 on:change=move|e|draft.update(|s|s.ipv6=event_target_checked(&e))/><span>{move || tr("允许 IPv6 流量")}</span></label><p class="field-help">{move || tr("关闭时，IPv6 仍进入隧道后被阻断，避免绕过隧道直连。")}</p><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().sniffing on:change=move|e|draft.update(|s|s.sniffing=event_target_checked(&e))/><span>{move || tr("域名嗅探 / 仅用于路由")}</span></label>
      <label class="check-row"><input type="checkbox" disabled=full prop:checked=move||draft.get().fragmentation on:change=move|e|draft.update(|s|s.fragmentation=event_target_checked(&e))/><span>{move||tr("TLS 握手分片")}</span></label>
      </div></Show></Show>
      <Show when=move||routing><div class="feature-card"><h4>{move || tr("流量模式")}</h4><div class="form-grid"><label>{move || tr("默认路由")}<select prop:value=move||draft.get().routing_mode on:change=move|e|draft.update(|s|s.routing_mode=event_target_value(&e))><option value="global">{move || tr("默认代理")}</option><option value="bypass_cn">{move || tr("绕过中国大陆")}</option><option value="custom">{move || tr("自定义规则，未匹配走代理")}</option><option value="direct">{move || tr("默认直连")}</option></select></label><label>{move || tr("域名匹配策略")}<select prop:value=move||draft.get().domain_strategy on:change=move|e|draft.update(|s|s.domain_strategy=event_target_value(&e))><option value="AsIs">{move || tr("按域名匹配 / AsIs")}</option><option value="IPIfNonMatch">{move || tr("未匹配时解析 IP")}</option><option value="IPOnDemand">{move || tr("按需解析 IP")}</option></select></label></div><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().bypass_lan on:change=move|e|draft.update(|s|s.bypass_lan=event_target_checked(&e))/><span>{move || tr("绕过局域网与私有地址")}</span></label><p class="field-help">{move || tr("顺序：DNS 劫持 → IPv6 策略 → 局域网 → 自定义规则 → 地区规则 → 默认路由。")}</p><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().dns_blocking on:change=move|e|draft.update(|s|s.dns_blocking=event_target_checked(&e))/><span>{move || tr("DNS 提前阻断")}</span></label><p class="field-help">{move || tr("对最前面的纯域名阻断规则提前拒绝 DNS 查询，优先于 IP 直连；启用 Apple 推送直连时不应用。应用自带加密 DNS 或系统严格私人 DNS 可能绕过此过滤。")}</p></div>

      <Show when=move||!snapshot.get().platform.starts_with("android")><div class="feature-card"><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().exclude_apns on:change=move|e|draft.update(|s|s.exclude_apns=event_target_checked(&e))/><span>{move||tr("Apple 推送直连规则")}</span></label></div></Show>
      <div class="feature-card"><h4>{move || tr("规则顺序")}</h4><p class="field-help">{move || tr("从上向下匹配，第一条命中生效。规则修改后点击保存。")}</p>{move||{let rules=draft.get().rules;let count=rules.len();rules.into_iter().enumerate().map(move|(index,r)|{
        let title=if r.name.is_empty(){tf("规则 {}",&[(index+1).to_string()])}else{r.name.clone()};let items=r.domains.iter().chain(r.ips.iter()).cloned().chain([r.port.clone(),r.network.clone()]).filter(|v|!v.is_empty()).collect::<Vec<_>>();let mut values=items.iter().take(4).cloned().collect::<Vec<_>>().join(", ");if items.len()>4{values.push_str(&format!(" … (+{})",items.len()-4));}
        let action=r.action.clone();let label=title.clone();
        view!{<div class="route-row" class:off=!r.enabled><div class="route-text"><strong>{title}{r.team_revision.as_ref().map(|v|format!(" · {v}"))}</strong><code>{values}</code></div><span class="value-tag" data-action=action.clone()>{match action.as_str(){"direct"=>tr("直连"),"block"=>tr("阻断"),_=>tr("代理")}}</span><input type="checkbox" class="route-switch" aria-label=label prop:checked=r.enabled on:change=move|e|draft.update(|s|if let Some(r)=s.rules.get_mut(index){r.enabled=event_target_checked(&e)})/><div class="row-actions"><button on:click=move |_|editing_rule.set(Some(index))>{move||tr("编辑")}</button><button on:click=move |_|draft.update(|s|{
            if let Some(mut copy)=s.rules.get(index).cloned(){copy.team_revision=None;s.rules.insert(index+1,copy);}
        })>{move||tr("复制")}</button><button class="danger-button" on:click=move |_|draft.update(|s|{s.rules.remove(index);})>{move || tr("删除")}</button><span class="route-order"><button title=move || tr("上移") aria-label=move||tr("上移") disabled=index==0 on:click=move |_|draft.update(|s|{if index>0{s.rules.swap(index,index-1)}})><crate::Icon name="up"/></button><button title=move || tr("下移") aria-label=move||tr("下移") disabled=index+1==count on:click=move |_|draft.update(|s|{if index+1<s.rules.len(){s.rules.swap(index,index+1)}})><crate::Icon name="down"/></button></span></div></div>}
      }).collect_view()}}</div><DirectRegions draft=draft/><details class="disclosure"><summary>{move || tr("添加规则")}</summary><div class="form-grid"><label>{move || tr("规则名称")}<input placeholder=move || tr("可选") prop:value=move||rule_name.get() on:input=move|e|rule_name.set(event_target_value(&e))/></label><label>{move || tr("匹配类型")}<select prop:value=move||rule_kind.get() on:change=move|e|rule_kind.set(event_target_value(&e))><option value="domain">{move || tr("域名")}</option><option value="ip">"IP / CIDR"</option><option value="port">{move || tr("端口")}</option><option value="network">{move || tr("网络类型")}</option></select></label><label>{move || tr("匹配值")}<textarea spellcheck="false" autocapitalize="none" class="short-textarea" placeholder=move || tr("域名/IP 每行一项；端口如 80,443；网络 tcp 或 udp") prop:value=move||rule_values.get() on:input=move|e|rule_values.set(event_target_value(&e))/></label><label>{move || tr("动作")}<select prop:value=move||rule_action.get() on:change=move|e|rule_action.set(event_target_value(&e))><option value="proxy">{move || tr("代理")}</option><option value="direct">{move || tr("直连")}</option><option value="block">{move || tr("阻断")}</option></select></label></div><button class="secondary-button" disabled=move||rule_values.get().trim().is_empty() on:click=move |_|{
        let values=rule_values.get();let entries=values.lines().map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect();
        let mut rule=RouteRule{name:rule_name.get(),action:rule_action.get(),..Default::default()};match rule_kind.get().as_str(){"domain"=>rule.domains=entries,"ip"=>rule.ips=entries,"port"=>rule.port=values.trim().into(),_=>rule.network=values.trim().into()};draft.update(|s|s.rules.push(rule));rule_values.set(String::new());rule_name.set(String::new());message.set(tr("规则已加入草稿，请保存应用").into());
      }>{move || tr("加入规则")}</button></details><details class="disclosure"><summary>{move || tr("路由预设与剪贴板")}</summary><RoutePresets snapshot=snapshot draft=draft error=error working=working/></details><crate::geodata_ui::Card data=geodata snapshot draft error working blocked=Signal::derive(move||active()||draft.get()!=snapshot.get().network)/></Show>
      <Show when=move||!message.get().is_empty()><p class="success-message">{move||crate::i18n::status(&message.get())}</p></Show><div class="sticky-actions"><button class="secondary-button" disabled=move||working.get()||(draft.get()==snapshot.get().network&&rule_values.get().is_empty()&&rule_name.get().is_empty()) on:click=move |_|{draft.set(snapshot.get().network);rule_values.set(String::new());rule_name.set(String::new());message.set(String::new());}>{move || tr("撤销修改")}</button><button class="primary-button" disabled=move||working.get()||active()||draft.get()==snapshot.get().network on:click=save>{move||if working.get(){tr("正在校验…")}else{tr("保存设置")}}</button></div>
    </fieldset><crate::geodata_ui::Transfer data=geodata/>{move || editing_rule.get().and_then(|index| draft.get_untracked().rules.get(index).cloned().map(|original|view! {
        <RouteEditor original=original index=index draft=draft editing=editing_rule/>
    }))}</section>}
}

/// The region's name in the interface language, as the system writes it.
fn region_name(code: &str) -> String {
    use js_sys::Intl::{DisplayNames, DisplayNamesOptions, DisplayNamesType};
    let options = DisplayNamesOptions::new();
    options.set_type(DisplayNamesType::Region);
    let locale = js_sys::Array::of1(&crate::i18n::current().code().into());
    DisplayNames::new(&locale, &options)
        .of(code)
        .map_or_else(|| code.to_owned(), String::from)
}

/// Adds the rules of one region after another; they stay editable like any other rule.
#[component]
fn DirectRegions(draft: RwSignal<NetworkSettings>) -> impl IntoView {
    use ai_free_vpn_model::regions::{REGIONS, direct, listed};
    let add = move |event| {
        let code = event_target_value(&event);
        if REGIONS.contains(&code.as_str()) {
            draft.update(|s| {
                if !listed(&s.rules, &code) {
                    s.rules.extend(direct(&code, &region_name(&code)));
                }
            });
        }
    };
    let options = move || {
        let rules = draft.with(|s| s.rules.clone());
        let mut regions = REGIONS
            .iter()
            .filter(|code| !listed(&rules, code))
            .map(|code| (region_name(code), *code))
            .collect::<Vec<_>>();
        regions.sort();
        regions
            .into_iter()
            .map(|(name, code)| view! {<option value=code>{name}</option>})
            .collect_view()
    };
    let left =
        Memo::new(move |_| draft.with(|s| REGIONS.iter().any(|code| !listed(&s.rules, code))));
    view! {<Show when=move || left.get()><div class="feature-card direct-regions"><h4>{move || tr("直连地区")}</h4>
    <p class="field-help">{move || tr("所选地区的网站和 IP 不经过代理，可添加多个。规则加入上面的列表，保存后生效。")}</p>
    <select aria-label=move || tr("添加地区") prop:value=move || {draft.track(); ""} on:change=add>
        <option value="">{move || tr("添加地区")}</option>{options}
    </select></div></Show>}
}

fn replace_edited_rule(
    rules: &mut [RouteRule],
    index: usize,
    original: &RouteRule,
    mut updated: RouteRule,
) {
    if updated != *original && rules.get(index) == Some(original) {
        updated.team_revision = None;
        rules[index] = updated;
    }
}

#[cfg(test)]
mod route_edit_tests {
    use super::*;

    #[test]
    fn an_old_subscription_is_mentioned_after_a_week() {
        let day = 86400;
        assert_eq!(days_old(None, 100 * day), None);
        assert_eq!(days_old(Some(94 * day), 100 * day), None);
        assert_eq!(days_old(Some(93 * day), 100 * day), Some(7));
        // A clock that was set back claims nothing.
        assert_eq!(days_old(Some(200 * day), 100 * day), None);
    }

    #[test]
    fn edit_keeps_position_and_detaches_only_changed_team_rules() {
        let managed = RouteRule {
            team_revision: Some("bf0e252".into()),
            enabled: false,
            domains: vec!["domain:example.org".into()],
            port: "443".into(),
            network: "tcp".into(),
            ..Default::default()
        };
        let mut rules = vec![RouteRule::default(), managed.clone()];
        replace_edited_rule(&mut rules, 1, &managed, managed.clone());
        assert_eq!(rules[1], managed);
        let mut edit = managed.clone();
        edit.action = "block".into();
        replace_edited_rule(&mut rules, 0, &managed, edit.clone());
        assert_eq!(rules[0], RouteRule::default());
        replace_edited_rule(&mut rules, 1, &managed, edit.clone());
        edit.team_revision = None;
        assert_eq!(rules[1], edit);
    }
}

#[component]
fn RouteEditor(
    original: RouteRule,
    index: usize,
    draft: RwSignal<NetworkSettings>,
    editing: RwSignal<Option<usize>>,
) -> impl IntoView {
    let name = RwSignal::new(original.name.clone());
    let domains = RwSignal::new(original.domains.join("\n"));
    let ips = RwSignal::new(original.ips.join("\n"));
    let port = RwSignal::new(original.port.clone());
    let network = RwSignal::new(original.network.clone());
    let action = RwSignal::new(original.action.clone());
    let apply = move |_| {
        let mut updated = original.clone();
        updated.name = name.get_untracked().trim().to_owned();
        updated.domains = domains
            .get_untracked()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        updated.ips = ips
            .get_untracked()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        updated.port = port.get_untracked().trim().to_owned();
        updated.network = network.get_untracked();
        updated.action = action.get_untracked();
        draft.update(|s| replace_edited_rule(&mut s.rules, index, &original, updated));
        editing.set(None);
    };
    view! {<div class="feature-card"><h4>{move||tr("编辑规则")}</h4><div class="form-grid">
    <label>{move||tr("规则名称")}<input autofocus prop:value=name on:input=move|e|name.set(event_target_value(&e))/></label>
    <label>{move||tr("域名")}<textarea spellcheck="false" autocapitalize="none" prop:value=domains on:input=move|e|domains.set(event_target_value(&e))/></label>
    <label>"IP / CIDR"<textarea spellcheck="false" autocapitalize="none" prop:value=ips on:input=move|e|ips.set(event_target_value(&e))/></label>
    <label>{move||tr("端口")}<input prop:value=port on:input=move|e|port.set(event_target_value(&e))/></label>
    <label>{move||tr("网络类型")}<select prop:value=network on:change=move|e|network.set(event_target_value(&e))>
        <option value="">"—"</option><option value="tcp">"TCP"</option><option value="udp">"UDP"</option><option value="tcp,udp">"TCP + UDP"</option>
    </select></label>
    <label>{move||tr("动作")}<select prop:value=action on:change=move|e|action.set(event_target_value(&e))>
        <option value="proxy">{move||tr("代理")}</option><option value="direct">{move||tr("直连")}</option><option value="block">{move||tr("阻断")}</option>
    </select></label></div><div class="card-actions">
    <button class="secondary-button" on:click=move |_|editing.set(None)>{move||tr("取消")}</button>
    <button class="primary-button" on:click=apply>{move||tr("应用到草稿")}</button>
    </div></div>}
}

#[component]
pub fn AdvancedNode(
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    selected_id: Signal<Option<String>>,
) -> impl IntoView {
    let original = RwSignal::new(String::new());
    let source = RwSignal::new(String::new());
    let editing = RwSignal::new(false);
    let editing_id = RwSignal::new(None::<String>);
    let working = RwSignal::new(false);
    let notice = RwSignal::new(String::new());
    crate::navigation::track_draft("node-json", move || {
        editing.get() && source.get() != original.get()
    });
    let selected = move || selected_id.get();
    Effect::new(move |_| {
        let chosen = selected();
        if editing_id.get().is_some() && editing_id.get() != chosen {
            editing.set(false);
            editing_id.set(None);
            source.set(String::new());
        }
    });
    let load = move |_| {
        if let Some(id) = selected() {
            working.set(true);
            editing_id.set(Some(id.clone()));
            spawn_local(async move {
                match rpc::<String>("get_profile_config", json!({"id":id})).await {
                    Ok(v) => {
                        if editing_id.get_untracked().as_ref() == Some(&id)
                            && selected_id.get_untracked().as_ref() == Some(&id)
                        {
                            original.set(v.clone());
                            source.set(v);
                            editing.set(true);
                        }
                    }
                    Err(e) => error.set(e),
                }
                working.set(false);
            });
        }
    };
    let export = move |format: &'static str| {
        if let Some(id) = selected() {
            working.set(true);
            spawn_local(async move {
                match rpc::<String>("export_profile", json!({"id":id,"format":format})).await {
                    Ok(v) => notice.set(v),
                    Err(e) => error.set(e),
                }
                working.set(false);
            });
        }
    };
    view! {<div class="advanced-node"><div class="node-actions node-property-actions"><button class="secondary-button" disabled=move||working.get()||selected().is_none() on:click=load>{move || tr("编辑完整参数")}</button><button class="secondary-button" disabled=move||working.get()||selected().is_none() on:click=move |_|export("auto")>{move || tr("复制分享配置")}</button><button class="secondary-button" disabled=move||working.get()||selected().is_none() on:click=move |_|export("json")>{move || tr("复制 Xray JSON")}</button></div><Show when=move||!notice.get().is_empty()><p class="success-message">{move||crate::i18n::status(&notice.get())}</p></Show><Show when=move||editing.get()><label>{move || tr("官方 Xray 出站配置")}<textarea class="config-editor" spellcheck="false" prop:value=move||source.get() on:input=move|e|source.set(event_target_value(&e))/></label><button class="primary-button" disabled=move||working.get()||!["disconnected","error"].contains(&snapshot.get().state.as_str())||snapshot.get().guard_active on:click=move |_|{if let Some(id)=editing_id.get(){if selected_id.get_untracked().as_ref()!=Some(&id){editing.set(false);source.set(String::new());return}let edited=source.get_untracked();working.set(true);spawn_local(async move{match invoke("update_profile_config",json!({"id":id,"configJson":edited,"name":""})).await{Ok(s)=>{snapshot.set(s);notice.set(tr("节点参数已保存").into());editing.set(false);editing_id.set(None);source.set(String::new())},Err(e)=>error.set(e)}working.set(false);});}}>{move || tr("校验并保存参数")}</button><button class="secondary-button" disabled=move||working.get() on:click=move |_|{editing.set(false);editing_id.set(None);source.set(String::new());}>{move || tr("取消编辑")}</button></Show></div>}
}

#[component]
fn TunnelOptions(
    draft: RwSignal<NetworkSettings>,
    capabilities: Signal<ai_free_vpn_model::capabilities::Capabilities>,
) -> impl IntoView {
    let applied = RwSignal::new(None::<Result<Vec<String>, String>>);
    view! {<div class="feature-card"><h4>{move||tr("连接选项")}</h4>
            <Show when=move||capabilities.get().supports_kill_switch>        <label class="check-row"><input type="checkbox" prop:checked=move||draft.get().kill_switch on:change=move|e|draft.update(|s|s.kill_switch=event_target_checked(&e))/><span>{move||tr("系统断网保护（macOS TUN）")}</span></label>
            <p class="field-help">{move||tr("代理核心异常退出后保持阻断，主动断开才解除。防火墙环境无法确证安全时拒绝连接，不清空其他组件的状态。")}</p>
    </Show>
            <Show when=move||capabilities.get().supports_always_on><button class="secondary-button" on:click=move |_|spawn_local(async move {
                let result = rpc::<Vec<String>>("applied_bypass",json!({})).await;
                applied.try_set(Some(result));
            })>{move||tr("读取当前会话直连包名")}</button>{move||applied.get().map(|result|match result {
                Ok(packages) => format!("{}: {}", packages.len(), packages.join(", ")),
                Err(e) => crate::i18n::status(&e),
            })}<label class="check-row"><input type="checkbox" prop:checked=move||draft.get().finance_bypass on:change=move|e|draft.update(|s|s.finance_bypass=event_target_checked(&e))/><span>{move||tr("金融应用绕过 VPN（下次连接生效）")}</span></label><Show when=move||draft.get().finance_bypass><label>{move||tr("额外直连包名（每行一项）")}<textarea prop:value=move||draft.get().bypass_add.join("\n") on:change=move|e|draft.update(|s|s.bypass_add=event_target_value(&e).split_whitespace().map(str::to_owned).collect())/></label><label>{move||tr("强制经过 VPN 的包名（优先）")}<textarea prop:value=move||draft.get().bypass_remove.join("\n") on:change=move|e|draft.update(|s|s.bypass_remove=event_target_value(&e).split_whitespace().map(str::to_owned).collect())/></label></Show><p class="field-help">{move||tr("Android 断网保护请在系统 VPN 设置中启用始终开启与阻止未使用 VPN 的连接。")}</p><button class="secondary-button" on:click=move |_|spawn_local(async move{let _=rpc::<()>("system_vpn_settings",json!({})).await;})>{move||tr("打开系统 VPN 设置")}</button></Show>
            <Show when=move||capabilities.get().supports_background_reconnect><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().auto_reconnect on:change=move|e|draft.update(|s|s.auto_reconnect=event_target_checked(&e))/><span>{move||tr("核心异常退出或线路没有响应时自动重连")}</span></label>
            <p class="field-help">{move||tr("最多尝试 8 次，逐步延长等待。主动断开或退出不会触发重连。")}</p></Show>
            <Show when=move||capabilities.get().supports_start_at_login>        <label class="check-row"><input type="checkbox" prop:checked=move||draft.get().start_at_login on:change=move|e|draft.update(|s|s.start_at_login=event_target_checked(&e))/><span>{move||tr("登录时启动应用")}</span></label>
    </Show>        <Show when=move||capabilities.get().supports_auto_connect><label class="check-row"><input type="checkbox" prop:checked=move||draft.get().auto_connect on:change=move|e|draft.update(|s|s.auto_connect=event_target_checked(&e))/><span>{move||tr("应用启动时自动连接所选节点")}</span></label>
            <p class="field-help">{move||tr("自动连接仅在应用启动时尝试，仍遵守系统权限及其他 VPN 冲突检查。")}</p></Show>
            <Show when=move||capabilities.get().supports_disconnect_on_sleep>        <label class="check-row"><input type="checkbox" prop:checked=move||draft.get().disconnect_on_sleep on:change=move|e|draft.update(|s|s.disconnect_on_sleep=event_target_checked(&e))/><span>{move||tr("系统睡眠时断开连接")}</span></label>
            </Show></div>}
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RoutePreset {
    name: String,
    #[serde(default)]
    display_name: String,
}

#[component]
fn RoutePresets(
    snapshot: RwSignal<Snapshot>,
    draft: RwSignal<NetworkSettings>,
    error: RwSignal<String>,
    working: RwSignal<bool>,
) -> impl IntoView {
    let presets = RwSignal::new(Vec::<RoutePreset>::new());
    let selected = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());
    let notice = RwSignal::new(String::new());
    let dirty = move || draft.get() != snapshot.get().network;
    let active = move || {
        [
            "connected",
            "connecting",
            "reconnecting",
            "blocked",
            "disconnecting",
        ]
        .contains(&snapshot.get().state.as_str())
            || snapshot.get().guard_active
    };
    spawn_local(async move {
        match rpc::<Vec<RoutePreset>>("get_route_presets", json!({})).await {
            Ok(v) => {
                presets.try_set(v);
            }
            Err(e) => {
                error.try_set(e);
            }
        }
    });
    let list_action = move |command: &'static str, chosen: String| {
        if working.get_untracked() {
            return;
        }
        working.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            match rpc::<Vec<RoutePreset>>(command, json!({"name":chosen})).await {
                Ok(v) => {
                    if command == "save_route_preset" {
                        selected.set(chosen);
                        name.set(String::new());
                    } else if selected.get_untracked() == chosen {
                        selected.set(String::new());
                    }
                    presets.set(v);
                    notice.set("路由预设列表已更新".into());
                }
                Err(e) => error.set(e),
            }
            working.set(false);
        });
    };
    let apply = move |command: &'static str| {
        if working.get_untracked() || dirty() || active() {
            return;
        }
        working.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            match invoke(command, json!({"name":selected.get_untracked()})).await {
                Ok(s) => {
                    draft.set(s.network.clone());
                    snapshot.set(s);
                    notice.set("路由已应用并保存".into());
                }
                Err(e) => error.set(e),
            }
            working.set(false);
        });
    };
    let preview = move |command: &'static str, previous: bool| {
        working.set(true);
        error.set(String::new());
        notice.set(String::new());
        spawn_local(async move {
            match rpc::<NetworkSettings>(command, json!({"previous":previous})).await {
                Ok(network) => draft.set(network),
                Err(message) => error.set(message),
            }
            working.set(false);
        });
    };
    view! {<div class="feature-card"><p class="field-help">{move||tr("预设只保存已保存的路由。请先保存或撤销草稿，再应用预设或从剪贴板导入。")}</p>
        <div class="form-grid"><label>{move||tr("预设名称")}<input maxlength="80" prop:value=move||name.get() on:input=move|e|name.set(event_target_value(&e))/></label><label>{move||tr("选择路由预设")}<select prop:value=move||selected.get() on:change=move|e|selected.set(event_target_value(&e))><option value="">{move||tr("请选择预设")}</option><For each=move||presets.get() key=|p|p.name.clone() children=move|p|view!{<option value=p.name.clone()>{if p.display_name.is_empty(){p.name.clone()}else{tr(&p.display_name)}}</option>}/></select></label></div>
        <div class="card-actions"><button class="secondary-button" disabled=move||working.get()||dirty()||name.get().trim().is_empty() on:click=move |_|list_action("save_route_preset",name.get())>{move||tr("保存当前路由为预设")}</button><button class="primary-button" disabled=move||working.get()||dirty()||active()||selected.get().is_empty() on:click=move |_|apply("apply_route_preset")>{move||tr("应用所选预设")}</button><crate::navigation::ConfirmAction label="删除所选预设" disabled=Signal::derive(move || working.get()||selected.get().is_empty()||selected.get().starts_with("region:")) on_confirm=move |_|list_action("remove_route_preset",selected.get())/></div>
        <div class="card-actions"><button class="secondary-button" disabled=move||working.get()||dirty()||active() on:click=move |_|preview("preview_team_routes", false)>{move||tr("团队广告过滤与国内直连")}</button><button class="secondary-button" disabled=move||working.get()||dirty()||active() on:click=move |_|preview("preview_team_routes", true)>{move||tr("预览上一版团队规则")}</button><button class="secondary-button" disabled=move||working.get()||dirty()||active() on:click=move |_|preview("preview_route_qr", false)>{move||tr("从二维码合并路由到草稿")}</button><button class="secondary-button" disabled=move||working.get()||dirty()||active() on:click=move |_|apply("import_routes_clipboard")>{move||tr("从剪贴板导入路由")}</button><button class="secondary-button" disabled=move||working.get()||dirty() on:click=move |_|{
            working.set(true);error.set(String::new());notice.set(String::new());spawn_local(async move{match rpc::<String>("export_routes_clipboard",json!({})).await{Ok(v)=>notice.set(v),Err(e)=>error.set(e)}working.set(false);});
        }>{move||tr("复制已保存的路由")}</button></div><Show when=move||!notice.get().is_empty()><p class="success-message">{move||crate::i18n::status(&notice.get())}</p></Show>
    </div>}
}

#[component]
pub fn ConnectionElapsed(snapshot: RwSignal<Snapshot>) -> impl IntoView {
    view! {<Show when=move||snapshot.get().state=="connected"><p class="connection-subtitle"><span>{move||tr("连接时长")}</span>" · "<span>{move||{let seconds=snapshot.get().elapsed_seconds;format!("{:02}:{:02}:{:02}",seconds/3600,(seconds/60)%60,seconds%60)}}</span></p><Show when=move||snapshot.with(|s|crate::nodes::line_in_use(s).is_some())><p class="connection-subtitle"><span>{move||tr("在用线路")}</span>" · "<span>{move||snapshot.with(|s|crate::nodes::line_in_use(s).unwrap_or_default())}</span></p></Show></Show>}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_result_of_updating_all_names_only_what_occurred() {
        assert_eq!(outcome(12, 0, 0), "已更新 12 条订阅");
        assert_eq!(
            crate::i18n::translate("已更新 {} 条订阅", crate::i18n::Language::English),
            "Subscriptions updated: {}"
        );
        assert_eq!(
            outcome(9, 2, 1),
            "已更新 9 条订阅 · 2 条更新失败，原有节点已保留 · 1 条正在使用，断开连接后再更新"
        );
    }
}
