use ai_free_vpn_model::Snapshot;
use leptos::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
mod failures;
mod features;
mod flags;
mod geodata_ui;
mod globe;
mod home;
mod latency;
mod navigation;
mod swipe;
use features::{NetworkPane, SubscriptionsPane};
use navigation::go;
mod backup_ui;
mod diagnostics;
mod exit_ui;
use diagnostics::DiagnosticsPane;
mod virtual_ui;
use virtual_ui::VirtualPane;
mod nodes;
mod session_ui;
mod updates_ui;
use nodes::NodeBatch;

mod i18n;
use i18n::{LanguageSelector, tr};

#[derive(Clone, Copy)]
pub(crate) struct SubscriptionRefresh(RwSignal<u64>);
#[derive(Clone, Copy)]
struct ConnectionUi {
    pending: RwSignal<Option<(u64, &'static str, Value)>>,
    running: RwSignal<bool>,
    revision: RwSignal<u64>,
}
fn desktop(snapshot: &Snapshot) -> bool {
    !snapshot.platform.starts_with("android") && !snapshot.platform.starts_with("ios")
}
fn queue_connection(
    command: &'static str,
    args: Value,
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
) {
    let ui = use_context::<ConnectionUi>().expect("connection queue");
    snapshot.update(|s| {
        s.operation.phase = "queued".into();
        s.operation.verified = false;
        s.operation.error_code = None;
        s.operation.target_id = if command == "disconnect" {
            None
        } else {
            args["id"]
                .as_str()
                .map(str::to_owned)
                .or(s.selected_id.clone())
        };
        s.state = if command == "disconnect" {
            "disconnecting"
        } else {
            "connecting"
        }
        .into();
        s.error = None;
    });
    ui.revision.update(|n| *n += 1);
    let revision = ui.revision.get_untracked();
    ui.pending.set(Some((revision, command, args)));
    error.set(String::new());
    if ui.running.get_untracked() {
        return;
    }
    ui.running.set(true);
    spawn_local(async move {
        while let Some((revision, command, args)) = ui.pending.get_untracked() {
            ui.pending.set(None);
            let result = invoke(command, args).await;
            if ui.revision.get_untracked() == revision {
                match result {
                    Ok(value) => update_snapshot(snapshot, value),
                    Err(value) => error.set(value),
                }
            }
        }
        ui.running.set(false);
    });
}

async fn rpc_raw<T: serde::de::DeserializeOwned>(command: &str, args: Value) -> Result<T, String> {
    let window = web_sys::window().ok_or(tr("应用窗口不可用"))?;
    let internals = js_sys::Reflect::get(&window, &JsValue::from_str("__TAURI_INTERNALS__"))
        .map_err(|_| tr("应用桥接不可用"))?;
    let invoke = js_sys::Reflect::get(&internals, &JsValue::from_str("invoke"))
        .map_err(|_| tr("应用桥接不可用"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| tr("请在 OpenGodAI FreeVPN 应用中打开"))?;
    let args = args
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|_| tr("参数编码失败"))?;
    let result = invoke
        .call2(&internals, &JsValue::from_str(command), &args)
        .map_err(|_| tr("调用失败"))?;
    let value = JsFuture::from(js_sys::Promise::resolve(&result))
        .await
        .map_err(|error| {
            error
                .as_string()
                .or_else(|| {
                    js_sys::Reflect::get(&error, &JsValue::from_str("message"))
                        .ok()
                        .and_then(|v| v.as_string())
                })
                .unwrap_or_else(|| tr("操作失败").into())
        })?;
    serde_wasm_bindgen::from_value(value).map_err(|_| tr("状态解析失败").into())
}
pub(crate) async fn rpc<T: serde::de::DeserializeOwned>(
    command: &str,
    args: Value,
) -> Result<T, String> {
    let redactions = failures::secrets(&args);
    rpc_raw(command, args)
        .await
        .map_err(|cause| failures::record(command, &cause, &redactions))
}
async fn invoke(command: &str, args: Value) -> Result<Snapshot, String> {
    rpc(command, args).await
}
fn update_snapshot(snapshot: RwSignal<Snapshot>, mut value: Snapshot) {
    let current = snapshot.get_untracked();
    if value.operation.request_id > 0 && value.operation.request_id < current.operation.request_id {
        return;
    }
    if value.operation.request_id == 0 && current.operation.request_id > 0 {
        if current.operation.active() {
            return;
        }
        value.operation.request_id = current.operation.request_id;
    }
    snapshot.set(value);
}

fn action(
    command: &'static str,
    args: Value,
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
) {
    if matches!(command, "connect" | "disconnect") && desktop(&snapshot.get_untracked()) {
        queue_connection(command, args, snapshot, error);
        return;
    }
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    error.set(String::new());
    spawn_local(async move {
        match invoke(command, args).await {
            Ok(value) => update_snapshot(snapshot, value),
            Err(value) => error.set(value),
        }
        busy.set(false);
    });
}

/// Disconnects and waits until the system is on its own network again.
async fn stop(snapshot: RwSignal<Snapshot>) -> Result<(), String> {
    snapshot.set(invoke("disconnect", json!({})).await?);
    for _ in 0..40 {
        let value = invoke("get_snapshot", json!({})).await?;
        let stopped = ["disconnected", "error"].contains(&value.state.as_str())
            && !value.guard_active
            && !value.recovery_pending;
        snapshot.set(value);
        if stopped {
            return Ok(());
        }
        gloo_timers::future::TimeoutFuture::new(200).await;
    }
    Err("E_SWITCH_TIMEOUT".into())
}

fn activate_profile(
    id: String,
    page: RwSignal<&'static str>,
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
) {
    let current = snapshot.get_untracked();
    if current.state == "connected" && current.selected_id.as_deref() == Some(&id) {
        go(page, "connect");
        return;
    }
    if desktop(&current) {
        go(page, "connect");
        queue_connection("activate_profile", json!({"id":id}), snapshot, error);
        return;
    }
    if busy.get_untracked() {
        return;
    }
    busy.set(true);
    error.set(String::new());
    go(page, "connect");
    spawn_local(async move {
        let result: Result<(), String> = async {
            if !["disconnected", "error"].contains(&current.state.as_str())
                || current.guard_active
                || current.recovery_pending
            {
                stop(snapshot).await?;
            }
            snapshot.set(invoke("select_profile", json!({"id":id})).await?);
            snapshot.set(invoke("connect", json!({})).await?);
            Ok(())
        }
        .await;
        if let Err(value) = result {
            error.set(value);
        }
        busy.set(false);
    });
}

#[component]
fn Icon(#[prop(into)] name: String) -> impl IntoView {
    let path = match name.as_str() {
        "connect" => "M12 3v9m-6.4-6.4a9 9 0 1 0 12.8 0",
        "nodes" => "M4 5h16v5H4zm0 9h16v5H4zM7 7.5h.01M7 16.5h.01",
        "subscriptions" => "M5 3h10l4 4v14H5zM14 3v5h5M8 12h7M8 16h5M2 7v11",
        "routing" => "M4 4h5v5H4zM15 15h5v5h-5zM15 4h5v5h-5zM9 6.5h6M6.5 9v8.5H15",
        "diagnostics" => {
            "M3 12a9 9 0 1 1 18 0M3 12v6h18v-6M12 13l5-5M7 14h.01M12 6v2M5.5 8l1.5 1.5M18.5 8 17 9.5"
        }
        "devices" => "M3 4h13v11H3zM7 19h5M9.5 15v4M18 9h4v12h-8v-3M18 18h.01",
        "ai" => "M8 8h8v8H8zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3M19 9h3m-3 6h3M11 11h2v2h-2z",
        "clipboard" => "M8 5H5v16h14V5h-3M8 3h8v4H8zM8 12h8M8 16h5",
        "file" => "M5 3h9l5 5v13H5zM14 3v6h5M12 12v6m-3-3 3 3 3-3",
        "qr" => {
            "M3 3h6v6H3zM15 3h6v6h-6zM3 15h6v6H3zM15 15h2v2h-2zM19 13v4h2M13 19h4v2M19 20h2M12 4v6M4 12h6"
        }
        "tools" => "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
        "settings" => "M4 6h9m4 0h3M4 12h3m4 0h9M4 18h11m4 0h1M13 3v6M7 9v6M15 15v6",
        "logs" => "M5 3h14v18H5zM8 7h8M8 11h8M8 15h5",
        "code" => "m8 6-6 6 6 6m8-12 6 6-6 6m-3-15-2 18",
        "close" => "M6 6l12 12M18 6 6 18",
        "add" => "M12 5v14M5 12h14",
        "search" => "M10.5 3a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15M16 16l5 5",
        "network" => {
            "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c5 5 5 13 0 18M12 3c-5 5-5 13 0 18"
        }
        "about" => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 11v5M12 7.8h.01",
        "up" => "m6 14 6-6 6 6",
        "down" => "m6 10 6 6 6-6",
        "session" => "M4 20V11M10 20V4M16 20v-6M21 20H3",
        "lock" => "M6 10h12v11H6zM8.5 10V7a3.5 3.5 0 0 1 7 0v3M12 14.5v2.5",
        "terms" => "M6 3h9l4 4v14H6zM15 3v4h4M9.5 14l2 2 4-4",
        "developer" => "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8M4.5 20.5a7.5 7.5 0 0 1 15 0",
        "tunnel" => "M3 19V12a9 9 0 0 1 18 0v7M8 19v-7a4 4 0 0 1 8 0v7M3 19h18",
        "shield" => "M12 2 3 6v6c0 5 9 10 9 10s9-5 9-10V6zM8 12l3 3 5-6",
        "dns" => "M3 5h18v14H3zM3 9h18M8 9v10M6 7h.01M9 7h.01",
        "back" => "m15 5-7 7 7 7",
        "backup" => "M4 7h16v13H4zM6 3h12l2 4H4zM12 10v6m-3-3 3 3 3-3",
        "exit" => "M13 4h6v16h-6M4 12h10m-4-4 4 4-4 4",
        "appearance" => "M12 3a9 9 0 1 0 9 9c0-2-3-1-4-2s0-4-2-5zM7 9h.01M9 6h.01M6 13h.01",
        "updates" => "M20 8a8 8 0 0 0-14-3L3 8m0-5v5h5M4 16a8 8 0 0 0 14 3l3-3m0 5v-5h-5",
        "arrow" => "m9 5 7 7-7 7",
        _ => "M5 12h14",
    };
    view! { <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=path/></svg> }
}

#[component]
fn BrandMark() -> impl IntoView {
    view! {<img class="brand-image" src="/brand-dove-transparent.png" alt="OpenGodAI FreeVPN" width="40" height="40"/>}
}

#[component]
fn App() -> impl IntoView {
    i18n::initialize();
    let connection_ui = ConnectionUi {
        pending: RwSignal::new(None),
        running: RwSignal::new(false),
        revision: RwSignal::new(0),
    };
    provide_context(connection_ui);
    provide_context(home::DovePosition(RwSignal::new(None)));
    let subscription_refresh = RwSignal::new(0_u64);
    provide_context(SubscriptionRefresh(subscription_refresh));
    provide_context(features::SubscriptionWork::new());
    let snapshot = RwSignal::new(Snapshot::default());
    nodes::initialize_probes(snapshot);
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let page = RwSignal::new("connect");
    let settings_search = RwSignal::new(String::new());
    provide_context(navigation::SettingsSearch(settings_search));
    failures::initialize();
    let theme = RwSignal::new(navigation::initial_theme());
    let adding_subscription = RwSignal::new(false);
    let draft_guard = navigation::DraftGuard {
        dirty: RwSignal::new(Default::default()),
        pending: RwSignal::new(None),
        resets: RwSignal::new(Default::default()),
    };
    provide_context(draft_guard);
    navigation::initialize_guard(draft_guard);
    let query = RwSignal::new(String::new());
    let group_filter = RwSignal::new("all".to_string());
    let sort = RwSignal::new("default".to_string());
    let node_probes = use_context::<nodes::Probes>().unwrap();
    let visible_nodes =
        Memo::new(move |_| nodes::visible(snapshot, query, group_filter, sort, node_probes));
    let batch_selected = RwSignal::new(Vec::<String>::new());
    let choosing_nodes = RwSignal::new(false);
    let detail_id = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        let destination = page.get();
        error.set(String::new());
        if destination != "nodes" {
            choosing_nodes.set(false);
            batch_selected.set(vec![]);
        }
    });
    let groups = move || {
        snapshot
            .get()
            .profiles
            .into_iter()
            .map(|p| p.group)
            .filter(|s| !s.is_empty())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    };
    let importing = RwSignal::new(false);
    // Native system back (edge gesture or navigation button) shares page/draft logic.
    let back_listener = leptos::leptos_dom::helpers::window_event_listener_untyped(
        "opengodai-back",
        move |event| {
            let document = web_sys::window().and_then(|w| w.document());
            if let Some(modal) = document
                .as_ref()
                .and_then(|d| d.query_selector(".modal-backdrop").ok().flatten())
            {
                event.prevent_default();
                let options = web_sys::KeyboardEventInit::new();
                options.set_key("Escape");
                options.set_bubbles(true);
                if let Ok(key) =
                    web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &options)
                {
                    let _ = modal.dispatch_event(&key);
                }
                return;
            }
            let current = page.get_untracked();
            if current != "connect" {
                event.prevent_default();
                navigation::go(page, navigation::parent(current));
            }
        },
    );
    on_cleanup(move || back_listener.remove());

    let import_ref = NodeRef::<leptos::html::Section>::new();
    let import_previous_focus = StoredValue::new_local(None::<web_sys::HtmlElement>);
    Effect::new(move |_| {
        if importing.get() {
            if let Some(dialog) = import_ref.get() {
                let previous = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.active_element())
                    .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
                import_previous_focus.set_value(previous);
                if let Ok(Some(button)) = dialog.query_selector("button:not([disabled])") {
                    if let Ok(button) = button.dyn_into::<web_sys::HtmlElement>() {
                        let _ = button.focus();
                    }
                }
            }
        } else if let Some(element) = import_previous_focus.get_value() {
            if element.is_connected() {
                let _ = element.focus();
            }
            import_previous_focus.set_value(None);
        }
    });
    spawn_local(async move {
        let mut auto_attempted = false;
        loop {
            if !busy.get_untracked() {
                let connection_revision = connection_ui.revision.get_untracked();
                match invoke("get_snapshot", json!({})).await {
                    Ok(value) => {
                        if connection_ui.revision.get_untracked() != connection_revision {
                            continue;
                        }
                        let auto = !auto_attempted
                            && value.platform.starts_with("android")
                            && value.network.auto_connect
                            && value.selected_id.is_some()
                            && value.state == "disconnected";
                        auto_attempted = true;
                        update_snapshot(snapshot, value);
                        if auto {
                            busy.set(true);
                            match invoke("connect", json!({})).await {
                                Ok(value) => snapshot.set(value),
                                Err(value) => error.set(value),
                            }
                            busy.set(false);
                        }
                    }

                    Err(value) => error.set(value),
                }
            }
            gloo_timers::future::TimeoutFuture::new(1000).await;
        }
    });
    let selected = move || {
        let s = snapshot.get();
        let id = detail_id.get().or(s.selected_id);
        s.profiles.into_iter().find(|p| Some(&p.id) == id.as_ref())
    };
    let active = move || snapshot.get().state == "connected";
    // Every session leaves a record until it has ended completely. The notice is for one that ended
    // without that, not for the seconds of an ordinary disconnect.
    let interrupted = move || {
        snapshot.with(|s| {
            (s.guard_active || s.recovery_pending)
                && ["disconnected", "error", "blocked"].contains(&s.state.as_str())
                && !s.operation.active()
        })
    };
    let connecting =
        move || ["connecting", "reconnecting"].contains(&snapshot.get().state.as_str());
    let edit_name = RwSignal::new(String::new());
    navigation::reset_on_discard("node-name", move |_| edit_name.set(String::new()));
    navigation::track_draft("node-name", move || {
        !edit_name.get().trim().is_empty() && selected().is_some_and(|p| p.name != edit_name.get())
    });
    Effect::new(move |_| {
        if !["nodes", "node-detail"].contains(&page.get()) {
            edit_name.set(String::new());
        }
    });
    let selected_for_name = Memo::new(move |_| {
        detail_id
            .get()
            .or_else(|| snapshot.with(|s| s.selected_id.clone()))
    });
    Effect::new(move |_| {
        let id = selected_for_name.get();
        let editing = page.get() == "node-detail";
        edit_name.set(if editing {
            snapshot.with_untracked(|s| {
                s.profiles
                    .iter()
                    .find(|p| Some(&p.id) == id.as_ref())
                    .map(crate::nodes::title)
                    .unwrap_or_default()
            })
        } else {
            String::new()
        });
    });
    Effect::new(move |_| {
        if page.get() == "node-detail" {
            if let Some(id) = detail_id.get() {
                if !snapshot.with(|s| s.profiles.iter().any(|p| p.id == id)) {
                    detail_id.set(None);
                    edit_name.set(String::new());
                    go(page, "nodes");
                }
            }
        }
    });
    let perform_import = move |command: &'static str, args: Value| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        spawn_local(async move {
            match invoke(command, args).await {
                Ok(value) => {
                    snapshot.set(value);
                    importing.set(false);
                    go(page, "connect");
                }
                Err(value) => error.set(value),
            }
            subscription_refresh.update(|revision| *revision = revision.wrapping_add(1));
            busy.set(false);
        });
    };
    view! {
      <div class="app-shell" data-theme=move || theme.get() data-page=move || page.get() class:android=move||snapshot.get().platform.starts_with("android")>
        <nav class="rail" aria-label=move || tr("主导航")>
          <div class="brand-mark" title="OpenGodAI FreeVPN"><BrandMark/></div>
          <div class="rail-main">
            <button class="mobile-primary" aria-current=move || ["connect","nodes","node-detail","subscriptions","exit"].contains(&page.get()).then_some("page") class:chosen=move || ["connect","nodes","node-detail","subscriptions","exit"].contains(&page.get()) on:click=move |_|go(page,"connect") aria-label=move ||tr("连接")><Icon name="connect"/><span>{move ||tr("连接")}</span></button>
            <button class="mobile-primary" aria-current=move || (page.get()=="traffic").then_some("page") class:chosen=move || page.get()=="traffic" on:click=move |_|go(page,"traffic") aria-label=move ||tr("统计")><Icon name="session"/><span>{move ||tr("统计")}</span></button>
            <button class="mobile-primary" aria-current=move || ["tools","diagnostics","virtual"].contains(&page.get()).then_some("page") class:chosen=move || ["tools","diagnostics","virtual"].contains(&page.get()) on:click=move |_|go(page,"tools") aria-label=move ||tr("工作台")><Icon name="tools"/><span>{move ||tr("工作台")}</span></button>
          </div>
          <button class="rail-settings" aria-current=move || (["settings","network","dns","tunnel","behavior","routing","appearance","backup","about","privacy","terms","developer"].contains(&page.get())).then_some("page") class:chosen=move || ["settings","network","dns","tunnel","behavior","routing","appearance","backup","about","privacy","terms","developer"].contains(&page.get()) on:click=move |_| {settings_search.set(String::new());go(page, "settings")} aria-label=move || tr("设置")><Icon name="settings"/><span>{move || tr("设置")}</span></button>
          <div class="rail-avatar"><Icon name="shield"/></div>
        </nav>
        <aside class="node-sidebar" class:managing=move||choosing_nodes.get() class:node-pane-active=move || page.get()=="nodes" class:mobile-visible=move || page.get()=="nodes">
          <header class="sidebar-heading"><button class="back-button" aria-label=move || tr("返回") on:click=move |_|go(page,"connect")><Icon name="back"/></button><div><h1>{move || tr("节点与订阅")}</h1></div><button class="icon-button" aria-label=move || tr("导入节点") title=move || tr("导入节点") on:click=move |_| {error.set(String::new());importing.set(true)}><Icon name="add"/></button></header>
          <navigation::ResourceTabs page/>
          <label class="search-box"><Icon name="search"/><input placeholder=move || tr("搜索节点") aria-label=move || tr("搜索节点") prop:value=move || query.get() on:input=move |event| query.set(event_target_value(&event))/></label>
          <div class="node-toolbar">
          <label class="group-filter"><span>{move||tr("分组")}</span><select aria-label=move||tr("分组") prop:value=move||group_filter.get() on:change=move|e|group_filter.set(event_target_value(&e))><option value="all">{move||tr("全部分组")}</option><option value="none">{move||tr("未分组")}</option><For each=groups key=|g|g.clone() children=|g|view!{<option value=format!("g:{g}")>{g.clone()}</option>}/></select></label>
          <div class="node-list-actions"><nodes::ProbeControl snapshot error/><button class="node-edit-action" disabled=move||busy.get()||active()||connecting() on:click=move |_|{choosing_nodes.update(|v|*v=!*v);batch_selected.set(vec![]);}>{move||if choosing_nodes.get(){tr("完成")}else{tr("管理")}}</button></div>
          </div>
          <Show when=move||choosing_nodes.get()><NodeBatch snapshot error busy selected=batch_selected query group_filter/></Show><Show when=move||!error.get().is_empty()><div role="alert" class="error-banner">{move||failures::display(&error.get())}</div></Show><div class="group-heading"><span>{move || tr("我的节点")}</span><span>{move || format!("{}/{}",visible_nodes.get().len(),snapshot.get().profiles.len())}</span></div>
          <label class="group-filter node-sort"><span>{move||tr("排序")}</span><select aria-label=move||tr("排序") prop:value=move||sort.get() on:change=move|e|sort.set(event_target_value(&e))><option value="default">{move||tr("默认顺序")}</option><option value="name">{move||tr("节点别名")}</option><option value="protocol">{move||tr("协议")}</option><option value="latency">{move||tr("延迟")}</option></select></label>
          <div class="node-list">
            <For each={move || visible_nodes.get()} key=|p|(p.id.clone(),p.name.clone(),p.city.clone(),p.group.clone(),p.protocol.clone(),p.transport.clone(),p.country.clone(),p.full_config,p.automatic) children=move |profile| {
                let id=profile.id.clone(); let chosen_id=id.clone();
                let titled=profile.clone(); let captioned=profile.clone();
                let checkbox_id=StoredValue::new(id.clone());let changed_id=checkbox_id;
                let country=profile.country.clone(); let delete_id=StoredValue::new(id.clone());
                view! {<swipe::Surface action=move || view!{<navigation::ConfirmAction label="删除" disabled=Signal::derive(move || busy.get()||active()||connecting()) on_confirm=move |_|action("remove_profile",json!({"id":delete_id.get_value()}),snapshot,error,busy)/>}><div class="node-entry"><Show when=move||page.get()=="nodes" && choosing_nodes.get()><input class="batch-choice" type="checkbox" aria-label=move||tr("批量选择") prop:checked=move||batch_selected.get().contains(&checkbox_id.get_value()) on:change=move|e|{let checked=event_target_checked(&e);let changed_id=changed_id.get_value();batch_selected.update(|ids|{if checked{if !ids.contains(&changed_id){ids.push(changed_id.clone());}}else{ids.retain(|id|id!=&changed_id);}})}/></Show><button class="node-row" class:selected=move || snapshot.get().selected_id.as_deref()==Some(chosen_id.as_str()) disabled=move || (choosing_nodes.get() && busy.get()) || (snapshot.get().platform.starts_with("android") && (busy.get() || connecting())) on:click=move |_| { if choosing_nodes.get(){let key=id.clone();batch_selected.update(|ids|if ids.contains(&key){ids.retain(|v|v!=&key)}else{ids.push(key)});}else{activate_profile(id.clone(),page,snapshot,error,busy);} }>
                  <div class="flag"><flags::CountryFlag code=Signal::derive(move||country.clone())/></div>
                  <div class="node-text"><div class="node-title">{move||nodes::title(&titled)}</div><div class="node-caption">{move||snapshot.with(|s|nodes::caption(&captioned,s))}</div></div><nodes::ProbeValue id=chosen_id.clone()/><div class="selection-dot"/>
                </button><button class="icon-button node-detail-button" aria-label=move || tr("节点详情") on:click=move |_|{detail_id.set(Some(checkbox_id.get_value()));go(page,"node-detail")}><Icon name="arrow"/></button></div></swipe::Surface> }
            }/>
            <Show when=move||!snapshot.get().profiles.is_empty()&&visible_nodes.get().is_empty()><div class="empty-nodes">{move||tr("没有匹配的节点")}</div></Show>
            <Show when=move || snapshot.get().profiles.is_empty()><div class="empty-nodes">{move || tr("还没有节点")}<button on:click=move |_| {error.set(String::new());importing.set(true)}>{move || tr("导入 Xray 配置")}</button></div></Show>
          </div>

        </aside>
        <main class="workspace" class:mobile-hidden=move || page.get()=="nodes">
          <header class="workspace-heading" style="gap:12px;flex-wrap:wrap"><div><Show when=move || ["connect","traffic","tools","settings"].contains(&page.get())><span class="mobile-heading-brand"><BrandMark/></span></Show><Show when=move || ["subscriptions","node-detail","exit","diagnostics","virtual","tor","network","dns","tunnel","behavior","routing","appearance","backup","about","privacy","terms","developer"].contains(&page.get())><button class="back-button" aria-label=move || tr("返回") on:click=move |_| go(page, navigation::parent(page.get()))><Icon name="back"/></button></Show><span class="eyebrow">"AI://FREE-VPN"</span><h2>{move || match page.get() {"tools"=>tr("工作台"), "settings"=>tr("设置"), "network"=>tr("网络设置"), "dns"=>tr("DNS 设置"), "tunnel"=>tr("隧道设置"), "behavior"=>tr("连接行为"), "appearance"=>tr("外观与语言"), "about"=>tr("关于与更新"), "backup"=>tr("备份与恢复"), "privacy"=>tr("隐私协议"), "terms"=>tr("使用条款"),"developer"=>tr("开发者声明"), "routing"=>tr("分流规则"), "subscriptions"=>tr("节点与订阅"), "nodes"=>tr("节点"),"node-detail"=>tr("节点详情"), "exit"=>tr("最终出口"), "diagnostics"=>tr("网络诊断"), "traffic"=>tr("统计"), "virtual"=>tr("虚拟浏览器"), "tor"=>tr("Tor 浏览器"), _=>tr("连接")}}</h2></div><Show when=move || ["connect","subscriptions"].contains(&page.get())><button class="icon-button header-add" aria-label=move || if page.get()=="subscriptions" {tr("添加订阅")} else {tr("添加连接")} on:click=move |_| if page.get()=="subscriptions" {adding_subscription.update(|v|*v=!*v)} else {{error.set(String::new());importing.set(true)}}><Icon name="add"/></button></Show><div class="header-language"><LanguageSelector/></div></header>
          <Show when=move || !importing.get()&&(!error.get().is_empty() || page.get()=="connect"&&snapshot.get().error.is_some())><div role="alert" class="error-banner">{move || failures::display(&if !error.get().is_empty() {error.get()} else {snapshot.get().error.unwrap_or_default()})}</div></Show>
          <Show when=interrupted><div class="guard-banner"><span>{move||if snapshot.get().guard_active{tr("断网保护已保留。重试连接，或主动解除保护以恢复普通网络。")}else{tr("系统网络需要恢复，请重试连接或恢复普通网络。")}}</span><button class="danger-button" disabled=move||busy.get() on:click=move |_|action("disconnect",json!({}),snapshot,error,busy)>{move||if snapshot.get().guard_active{tr("解除断网保护")}else{tr("恢复系统网络")}}</button></div></Show>
          <Show when=move||page.get()=="tools"><navigation::ToolsMenu page/></Show>
          <Show when=move||page.get()=="settings"><navigation::SettingsMenu page snapshot theme/></Show>
          <Show when=move||page.get()=="appearance"><navigation::Appearance theme/></Show><Show when=move||page.get()=="about"><navigation::About page snapshot error/></Show><Show when=move||["privacy","terms","developer"].contains(&page.get())><navigation::Privacy kind=Signal::derive(move||page.get())/></Show>
          <Show when=move || page.get()=="connect"><home::Canvas page snapshot error busy importing/></Show>
          <Show when=move||page.get()=="backup"><backup_ui::Page snapshot error theme/></Show>
          <Show when=move||page.get()=="exit"><exit_ui::Page page snapshot error busy/></Show>
          <Show when=move||page.get()=="node-detail"><nodes::Detail snapshot error busy name=edit_name profile=Signal::derive(selected)/></Show>
          <Show when=move || page.get()=="network"><navigation::NetworkMenu page snapshot/></Show><Show when=move || ["dns","tunnel","behavior"].contains(&page.get())><NetworkPane snapshot=snapshot error=error section=Signal::derive(move || page.get())/></Show><Show when=move || page.get()=="routing"><NetworkPane snapshot=snapshot error=error routing=true/></Show><Show when=move || page.get()=="subscriptions"><navigation::ResourceTabs page/><SubscriptionsPane snapshot=snapshot error=error adding=adding_subscription/></Show>
          <Show when=move || page.get()=="diagnostics"><DiagnosticsPane snapshot=snapshot error=error/></Show><Show when=move||page.get()=="traffic"><session_ui::SessionPage snapshot/></Show><Show when=move || page.get()=="virtual"><VirtualPane snapshot=snapshot error=error/></Show>
          <footer class="workspace-footer"><span>"OpenGodAI FreeVPN"</span><span>{move || tr("为你的自由而构建")}</span></footer>
        </main>
        <navigation::UnsavedDialog page guard=draft_guard/>
        <Show when=move || importing.get()>
          <div class="modal-backdrop import-backdrop" on:click=move |e|{if e.target()==e.current_target()&&!busy.get_untracked(){importing.set(false);}} on:keydown=move |e| { if e.key()=="Escape" && !busy.get_untracked() { importing.set(false); } else { navigation::dialog_keys(e); } }><section class="import-dialog" node_ref=import_ref role="dialog" aria-modal="true" aria-labelledby="import-title"><header class="import-heading"><h2 id="import-title">{move || tr("添加连接")}</h2><button class="import-close" aria-label=move||tr("关闭") disabled=move||busy.get() on:click=move |_|importing.set(false)><Icon name="close"/></button></header>
          <div class="import-methods"><button disabled=move||busy.get() on:click=move |_|perform_import("import_clipboard",json!({}))><span class="import-symbol"><Icon name="clipboard"/></span><span>{move || tr("一键粘贴")}</span><Icon name="arrow"/></button><button disabled=move||busy.get() on:click=move |_|perform_import("import_file",json!({}))><span class="import-symbol"><Icon name="file"/></span><span>{move || tr("导入文件")}</span><Icon name="arrow"/></button><button disabled=move||busy.get() on:click=move |_|perform_import("import_qr",json!({}))><span class="import-symbol"><Icon name="qr"/></span><span>{move || tr("扫码连接")}</span><Icon name="arrow"/></button></div>

          <Show when=move||busy.get()><p role="status" aria-live="polite">{move||tr("正在处理")}</p></Show>
          <Show when=move||!error.get().is_empty()><p role="alert" class="import-error">{move||crate::failures::display(&error.get())}</p></Show>
          </section></div>
        </Show>
      </div>
    }
}

#[wasm_bindgen(start)]
pub fn main() {
    mount_to_body(App);
}
