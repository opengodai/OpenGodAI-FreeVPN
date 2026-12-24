use crate::{
    Icon,
    i18n::{LanguageSelector, tr},
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

pub(crate) fn dialog_keys(event: web_sys::KeyboardEvent) {
    if event.key() != "Tab" {
        return;
    }
    let Some(root) = event
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Ok(nodes) = root.query_selector_all("button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex='0']") else { return; };
    let focusable: Vec<web_sys::HtmlElement> = (0..nodes.length())
        .filter_map(|i| nodes.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        .filter(|e| e.get_client_rects().length() > 0)
        .collect();
    let Some(first) = focusable.first() else {
        return;
    };
    let Some(last) = focusable.last() else {
        return;
    };
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    if event.shift_key() && active.as_ref().is_some_and(|a| a == first.as_ref()) {
        event.prevent_default();
        let _ = last.focus();
    } else if !event.shift_key() && active.as_ref().is_some_and(|a| a == last.as_ref()) {
        event.prevent_default();
        let _ = first.focus();
    }
}

#[component]
fn ConfirmPanel(
    title: &'static str,
    detail: &'static str,
    confirm_label: &'static str,
    cancel_label: &'static str,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let previous_focus = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    on_cleanup(move || {
        if let Some(element) = previous_focus {
            if element.is_connected() {
                let _ = element.focus();
            }
        }
    });
    let cancel_ref = NodeRef::<leptos::html::Button>::new();
    Effect::new(move |_| {
        if let Some(button) = cancel_ref.get() {
            let _ = button.focus();
        }
    });
    view! {
        <div class="modal-backdrop" on:keydown=move |e| { if e.key()=="Escape" { on_cancel.run(()); } else { dialog_keys(e); } }>
            <section class="confirm-dialog" role="dialog" aria-modal="true" aria-labelledby="confirm-action-title">
                <h2 id="confirm-action-title">{move || tr(title)}</h2><p>{move || tr(detail)}</p>
                <div class="dialog-actions"><button class="secondary-button" node_ref=cancel_ref on:click=move |_| on_cancel.run(())>{move || tr(cancel_label)}</button>
                <button class="danger-button" on:click=move |_| on_confirm.run(())>{move || tr(confirm_label)}</button></div>
            </section>
        </div>
    }
}

#[component]
pub(crate) fn ConfirmAction(
    label: &'static str,
    #[prop(default = "此操作无法撤销，是否继续？")] detail: &'static str,
    #[prop(default = "确认删除")] confirm: &'static str,
    #[prop(into)] on_confirm: Callback<()>,
    #[prop(default=Signal::derive(||false))] disabled: Signal<bool>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    view! {
        <button class="danger-button" disabled=move || disabled.get() on:click=move |_| open.set(true)>{move || tr(label)}</button>
        <Show when=move || open.get()><ConfirmPanel title=label detail=detail confirm_label=confirm cancel_label="取消"
            on_cancel=Callback::new(move |_| open.set(false)) on_confirm=Callback::new(move |_| { open.set(false); if !disabled.get_untracked() { on_confirm.run(()); } })/></Show>
    }
}

#[derive(Clone, Copy)]
pub(crate) struct DraftGuard {
    pub dirty: RwSignal<std::collections::BTreeSet<String>>,
    pub pending: RwSignal<Option<&'static str>>,
    pub resets: RwSignal<std::collections::BTreeMap<String, Callback<()>>>,
}
thread_local! { static GUARD: std::cell::RefCell<Option<DraftGuard>> = const { std::cell::RefCell::new(None) }; }
thread_local! { static SEARCH_ORIGINS: std::cell::RefCell<std::collections::BTreeSet<&'static str>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) }; }
#[derive(Clone, Copy)]
pub(crate) struct SettingsSearch(pub RwSignal<String>);

pub(crate) fn initialize_guard(guard: DraftGuard) {
    GUARD.with(|slot| *slot.borrow_mut() = Some(guard));
}

pub(crate) fn reset_on_discard(key: &'static str, reset: impl Fn(()) + Send + Sync + 'static) {
    if let Some(guard) = use_context::<DraftGuard>() {
        guard.resets.update(|resets| {
            resets.insert(key.into(), Callback::new(reset));
        });
        on_cleanup(move || {
            guard.resets.update(|resets| {
                resets.remove(key);
            })
        });
    }
}

pub(crate) fn track_draft(
    key: impl Into<String>,
    dirty: impl Fn() -> bool + Send + Sync + 'static,
) {
    let Some(guard) = use_context::<DraftGuard>() else {
        return;
    };
    let key = key.into();
    let effect_key = key.clone();
    Effect::new(move |_| {
        let changed = dirty();
        guard.dirty.update(|keys| {
            if changed {
                keys.insert(effect_key.clone());
            } else {
                keys.remove(&effect_key);
            }
        });
    });
    on_cleanup(move || {
        guard.dirty.update(|keys| {
            keys.remove(&key);
        })
    });
}

pub(crate) fn go(page: RwSignal<&'static str>, target: &'static str) {
    if target == page.get_untracked() {
        return;
    }
    if let Some(guard) = GUARD.with(|slot| *slot.borrow()) {
        if !guard.dirty.get_untracked().is_empty() {
            guard.pending.set(Some(target));
            return;
        }
    }
    SEARCH_ORIGINS.with(|origins| {
        origins.borrow_mut().remove(target);
    });
    page.set(target);
}
fn go_search(page: RwSignal<&'static str>, target: &'static str) {
    go(page, target);
    if page.get_untracked() == target {
        SEARCH_ORIGINS.with(|origins| {
            origins.borrow_mut().insert(target);
        });
    }
}

#[component]
pub(crate) fn UnsavedDialog(page: RwSignal<&'static str>, guard: DraftGuard) -> impl IntoView {
    view! {
        <Show when=move || guard.pending.get().is_some()>
            <ConfirmPanel title="离开当前页面？" detail="未保存的修改和当前页面内容将被丢弃。" confirm_label="放弃并离开" cancel_label="继续编辑"
                on_cancel=Callback::new(move |_| guard.pending.set(None)) on_confirm=Callback::new(move |_| {
                            let target = guard.pending.get_untracked();
                            let resets=guard.resets.get_untracked();
                            for key in guard.dirty.get_untracked() { if let Some(reset)=resets.get(&key) { reset.run(()); } }
                            guard.pending.set(None); guard.dirty.update(|keys| keys.clear());
                            if let Some(target)=target { page.set(target); }
                        })/>
        </Show>
    }
}

pub(crate) fn parent(page: &str) -> &'static str {
    if SEARCH_ORIGINS.with(|origins| origins.borrow().contains(page)) {
        return "settings";
    }
    match page {
        "dns" | "tunnel" | "behavior" => "network",
        "node-detail" => "nodes",
        "privacy" | "terms" | "developer" => "about",
        "nodes" | "subscriptions" | "exit" => "connect",
        "diagnostics" | "virtual" | "tor" | "logs" => "tools",
        "network" | "routing" | "appearance" | "backup" | "updates" | "about" => "settings",
        _ => "connect",
    }
}

#[component]
pub(crate) fn MenuRow(
    page: RwSignal<&'static str>,
    target: &'static str,
    icon: &'static str,
    label: &'static str,
    #[prop(optional)] description: &'static str,
    #[prop(default=Signal::derive(String::new))] value: Signal<String>,
    #[prop(default=Signal::derive(String::new))] detail: Signal<String>,
    #[prop(default=Signal::derive(String::new))] detail_flag: Signal<String>,
    #[prop(default = false)] search_result: bool,
) -> impl IntoView {
    let _ = description;
    view! {
        <button class="menu-row" data-destination=target on:click=move |_| if search_result {go_search(page,target)}else{go(page, target)}>
            <span class="tool-icon"><Icon name=icon/></span>
            <span class="menu-copy"><strong>{move || tr(label)}</strong><Show when=move||!detail.get().is_empty()><small class="menu-detail" title=move||detail.get()><span class="current-node-flag" aria-hidden="true"><crate::flags::CountryFlag code=detail_flag/></span><span class="current-node-name">{move||detail.get()}</span></small></Show></span>
            <Show when=move || !value.get().is_empty()><span class="menu-value" title=move || value.get()>{move || value.get()}</span></Show>
            <Icon name="arrow"/>
        </button>
    }
}

pub(crate) fn has_behavior(c: &ai_free_vpn_model::capabilities::Capabilities) -> bool {
    c.supports_kill_switch
        || c.supports_always_on
        || c.supports_background_reconnect
        || c.supports_start_at_login
        || c.supports_auto_connect
        || c.supports_disconnect_on_sleep
}
#[component]
pub(crate) fn NetworkMenu(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<ai_free_vpn_model::Snapshot>,
) -> impl IntoView {
    view! {
        <section class="menu-page">
            <div class="menu-group">
                <MenuRow page target="dns" icon="dns" label="DNS 设置" description="解析服务器与查询策略"/>
                <MenuRow page target="tunnel" icon="tunnel" label="隧道设置" description="MTU、IPv6、端口与嗅探"/>
                <Show when=move||snapshot.with(|s|has_behavior(&s.capabilities))><MenuRow page target="behavior" icon="shield" label="连接行为"/></Show>
            </div>
        </section>
    }
}

#[component]
pub(crate) fn ConnectionsMenu(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<ai_free_vpn_model::Snapshot>,
) -> impl IntoView {
    view! {
        <section class="connection-resources" aria-label=move ||tr("节点与订阅")>
            <div class="menu-group"><MenuRow page target="nodes" icon="nodes" label="节点与订阅" detail_flag=Signal::derive(move||snapshot.with(|s|{let target=s.operation.target_id.as_ref().filter(|_|s.operation.active()).or(s.selected_id.as_ref());s.profiles.iter().find(|p|Some(&p.id)==target).map(|p|p.country.clone()).unwrap_or_default()})) value=Signal::derive(move || snapshot.with(|s| s.profiles.len().to_string())) detail=Signal::derive(move||snapshot.with(|s|{let target=s.operation.target_id.as_ref().filter(|_|s.operation.active()).or(s.selected_id.as_ref());s.profiles.iter().find(|p|Some(&p.id)==target).map(crate::nodes::title).unwrap_or_else(||tr("选择节点"))})) /><crate::exit_ui::Row page snapshot/></div>
        </section>
    }
}

#[component]
pub(crate) fn ResourceTabs(page: RwSignal<&'static str>) -> impl IntoView {
    view! {<nav class="resource-tabs" aria-label=move||tr("节点与订阅")>
        <button class:chosen=move||page.get()=="nodes" aria-current=move||(page.get()=="nodes").then_some("page") on:click=move |_|go(page,"nodes")>{move||tr("节点")}</button>
        <button class:chosen=move||page.get()=="subscriptions" aria-current=move||(page.get()=="subscriptions").then_some("page") on:click=move |_|go(page,"subscriptions")>{move||tr("订阅")}</button>
    </nav>}
}
#[component]
pub(crate) fn ToolsMenu(page: RwSignal<&'static str>) -> impl IntoView {
    view! {<section class="menu-page workbench-page">
            <h3>{move || tr("网络工具")}</h3><div class="menu-group">
                <MenuRow page target="diagnostics" icon="diagnostics" label="网络诊断" description="出口信息与手动测速"/>
            </div>
            <h3>{move || tr("扩展工具")}</h3><div class="menu-group">
                <MenuRow page target="virtual" icon="devices" label="虚拟浏览器" description="独立浏览环境与位置设置"/>
            </div>
        </section>
    }
}

#[component]
pub(crate) fn SettingsMenu(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<ai_free_vpn_model::Snapshot>,
    theme: RwSignal<String>,
) -> impl IntoView {
    let query = use_context::<SettingsSearch>()
        .expect("settings search context")
        .0;
    let search = NodeRef::<leptos::html::Input>::new();
    let matches = move |labels: &[&str]| {
        let q = query.get().trim().to_lowercase();
        q.is_empty()
            || labels.iter().any(|label| {
                tr(label).to_lowercase().contains(&q) || label.to_lowercase().contains(&q)
            })
    };
    let network = move || matches(&["网络设置"]);
    let dns = move || {
        !query.get().trim().is_empty() && matches(&["DNS 设置", "远程 DNS / DoH", "DNS 查询策略"])
    };
    let tunnel = move || {
        !query.get().trim().is_empty()
            && matches(&[
                "隧道设置",
                "连接模式",
                "MTU",
                "IPv6",
                "SOCKS5",
                "TLS 握手分片",
                "域名嗅探 / 仅用于路由",
            ])
    };
    let behavior = move || {
        let c = snapshot.get().capabilities;
        !query.get().trim().is_empty()
            && has_behavior(&c)
            && (matches(&["连接行为"])
                || c.supports_background_reconnect
                    && matches(&["核心异常退出或线路没有响应时自动重连"])
                || c.supports_start_at_login && matches(&["登录时启动应用"])
                || c.supports_auto_connect && matches(&["应用启动时自动连接所选节点"])
                || c.supports_disconnect_on_sleep && matches(&["系统睡眠时断开连接"])
                || c.supports_kill_switch && matches(&["系统断网保护（macOS TUN）"])
                || c.supports_always_on && matches(&["打开系统 VPN 设置"]))
    };
    let routing = move || matches(&["分流规则", "默认路由", "代理", "直连"]);
    let appearance = move || matches(&["外观与语言", "主题", "深色", "浅色", "跟随系统"]);
    let backup = move || matches(&["备份与恢复", "备份密码"]);
    let updates = move || matches(&["应用更新", "应用版本", "GitHub", "获取更新"]);
    let about = move || {
        matches(&[
            "关于与更新",
            "关于",
            "隐私",
            "隐私协议",
            "使用条款",
            "开发者声明",
            "版权",
            "许可",
        ])
    };
    let repository = move || matches(&["GitHub"]);
    view! {
        <section class="menu-page settings-menu">
            <label class="settings-search"><Icon name="search"/><input node_ref=search type="search" aria-label=move || tr("搜索设置") placeholder=move || tr("搜索设置") prop:value=move || query.get() on:input=move |e|query.set(event_target_value(&e))/><Show when=move || !query.get().is_empty()><button type="button" aria-label=move ||tr("清除搜索") on:click=move |_|{query.set(String::new());if let Some(input)=search.get(){let _=input.focus();}}><Icon name="close"/></button></Show></label>
            <Show when=move || network() || routing() || dns() || tunnel() || behavior()><h3>{move || tr("连接设置")}</h3><div class="menu-group">
                <Show when=network><MenuRow page target="network" icon="network" label="网络设置" value=Signal::derive(move || snapshot.with(|s| if s.mode=="socks" {"SOCKS5".into()}else{"TUN".into()}))/></Show>
                <Show when=routing><MenuRow page target="routing" icon="routing" label="分流规则" value=Signal::derive(move || snapshot.with(|s|if s.profiles.iter().any(|p|p.full_config&&s.selected_id.as_ref()==Some(&p.id)){String::new()}else{tr(match s.network.routing_mode.as_str(){"bypass_cn"=>"绕过中国大陆","custom"=>"自定义规则，未匹配走代理","direct"=>"默认直连",_=>"默认代理"})})) /></Show>
                <Show when=dns><MenuRow page target="dns" icon="dns" label="DNS 设置" search_result=true/></Show>
                <Show when=tunnel><MenuRow page target="tunnel" icon="tunnel" label="隧道设置" search_result=true/></Show>
                <Show when=behavior><MenuRow page target="behavior" icon="shield" label="连接行为" search_result=true/></Show>
            </div></Show>
            <Show when=move || appearance() || backup() || updates() || about() || repository()><h3>{move || tr("通用设置")}</h3><div class="menu-group">
                <Show when=appearance><MenuRow page target="appearance" icon="appearance" label="外观与语言" value=Signal::derive(move ||tr(match theme.get().as_str(){"light"=>"浅色","system"=>"跟随系统",_=>"深色"}))/></Show>
                <Show when=backup><MenuRow page target="backup" icon="backup" label="备份与恢复"/></Show>
                <Show when=move||updates()||about()||repository()><MenuRow page target="about" icon="about" label="关于与更新" value=Signal::derive(||env!("CARGO_PKG_VERSION").into())/></Show>
            </div></Show>
            <Show when=move || !(network()||routing()||appearance()||backup()||updates()||about()||repository()||dns()||tunnel()||behavior())><p class="settings-empty" role="status">{move ||tr("没有匹配的设置")}</p></Show>
        </section>
    }
}

#[component]
pub(crate) fn About(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<ai_free_vpn_model::Snapshot>,
    error: RwSignal<String>,
) -> impl IntoView {
    view! {
        <section class="menu-page about-page">
            <div class="about-brand"><crate::BrandMark/><strong>"OpenGodAI FreeVPN"</strong></div>
            <div class="menu-group"><dl class="about-facts">
                <div><dt>{move || tr("应用版本")}</dt><dd>{env!("CARGO_PKG_VERSION")}</dd></div>
                <div><dt>{move || tr("内核版本")}</dt><dd>{move || snapshot.get().core_version.split_whitespace().take(2).collect::<Vec<_>>().join(" ")}</dd></div>
                <div><dt>{move || tr("运行平台")}</dt><dd>{move || snapshot.get().platform}</dd></div>
                <div><dt>{move||tr("开发者")}</dt><dd>"OpenGodAI"</dd></div>
                <div><dt>{move||tr("联系邮箱")}</dt><dd class="contact-email">"OpenGodAI@gmail.com"</dd></div>
                <div><dt>{move||tr("版权信息")}</dt><dd>"© 2026 OpenGodAI"</dd></div>
            </dl></div>
            <div class="menu-group about-links"><crate::updates_ui::UpdatesPane error/><MenuRow page target="privacy" icon="lock" label="隐私协议"/><MenuRow page target="terms" icon="terms" label="使用条款"/><MenuRow page target="developer" icon="developer" label="开发者声明"/></div>
        </section>
    }
}

pub(crate) fn initial_theme() -> String {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("ai-free-vpn.theme").ok().flatten())
        .filter(|s| ["dark", "light", "system"].contains(&s.as_str()))
        .unwrap_or_else(|| "dark".into())
}

/// Switches the theme and keeps it. False when it lasts only until the application closes.
pub(crate) fn use_theme(theme: RwSignal<String>, value: &str) -> bool {
    theme.set(value.into());
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .is_some_and(|s| s.set_item("ai-free-vpn.theme", value).is_ok())
}

#[component]
pub(crate) fn Appearance(theme: RwSignal<String>) -> impl IntoView {
    let notice = RwSignal::new(String::new());
    view! {
        <section class="menu-page appearance-page">
            <h3>{move || tr("主题")}</h3>
            <div class="menu-group theme-options" role="group" aria-label=move || tr("主题")>
                <For each=|| [("dark", "深色"), ("light", "浅色"), ("system", "跟随系统")]
                    key=|item| item.0 children=move |(value,label)| view! {
                    <button class="theme-option" aria-pressed=move || (theme.get()==value).to_string()
                        on:click=move |_| {
                            notice.set(String::new());
                            if !use_theme(theme, value) { notice.set(crate::failures::record("save_theme","无法保存偏好",&[])); }
                        }><span>{move || tr(label)}</span><span class="theme-check" aria-hidden="true">{move || if theme.get()==value {"✓"} else {""}}</span></button>
                }/>
            </div>
            <Show when=move || !notice.get().is_empty()><p role="status" class="field-help">{move || crate::failures::display(&notice.get())}</p></Show>
            <h3>{move || tr("语言")}</h3><div class="menu-group language-setting"><LanguageSelector/></div>
        </section>
    }
}

#[component]
pub(crate) fn Privacy(kind: Signal<&'static str>) -> impl IntoView {
    const DOCUMENTS: [&str; 9] = [
        include_str!("../../../docs/i18n/zh-CN/PRIVACY.md"),
        include_str!("../../../docs/i18n/zh-TW/PRIVACY.md"),
        include_str!("../../../docs/i18n/en/PRIVACY.md"),
        include_str!("../../../docs/i18n/fr/PRIVACY.md"),
        include_str!("../../../docs/i18n/de/PRIVACY.md"),
        include_str!("../../../docs/i18n/nl/PRIVACY.md"),
        include_str!("../../../docs/i18n/es/PRIVACY.md"),
        include_str!("../../../docs/i18n/vi/PRIVACY.md"),
        include_str!("../../../docs/i18n/ko/PRIVACY.md"),
    ];
    macro_rules! documents {
        ($name:literal) => {
            [
                include_str!(concat!("../../../docs/i18n/zh-CN/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/zh-TW/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/en/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/fr/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/de/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/nl/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/es/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/vi/", $name, ".md")),
                include_str!(concat!("../../../docs/i18n/ko/", $name, ".md")),
            ]
        };
    }
    const TERMS: [&str; 9] = documents!("TERMS");
    const AUTHORS: [&str; 9] = documents!("AUTHORS");
    view! {<section class="menu-page privacy-page">{move|| {
        let index=crate::i18n::current() as usize;
        let document=match kind.get(){"terms"=>TERMS[index],"developer"=>AUTHORS[index],_=>DOCUMENTS[index]};
        document.split("\n\n").filter(|p|!p.trim().is_empty()&&!p.starts_with("# ")&&!p.starts_with("[简体中文]")&&!(p.contains(" · ")&&p.contains("]("))).map(|block|{
            if let Some(title)=block.strip_prefix("## "){view!{<h3>{title.to_owned()}</h3>}.into_any()}else{view!{<p>{document_text(block)}</p>}.into_any()}
        }).collect_view()
    }}</section>}
}

// Plain text rendering preserves complete policy paragraphs, including provider URLs.
// It never inserts HTML or interprets remote content inside the application.
fn document_text(block: &str) -> String {
    let mut output = String::new();
    let mut rest = block;
    while let Some(start) = rest.find('[') {
        output.push_str(&rest[..start]);
        let value = &rest[start + 1..];
        let Some(middle) = value.find("](") else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let target = &value[middle + 2..];
        let Some(end) = target.find(')') else {
            output.push_str(&rest[start..]);
            rest = "";
            break;
        };
        output.push_str(&value[..middle]);
        if target[..end].starts_with("https://") {
            output.push_str(" (");
            output.push_str(&target[..end]);
            output.push(')');
        }
        rest = &target[end + 1..];
    }
    output.push_str(rest);
    output.replace("**", "")
}
