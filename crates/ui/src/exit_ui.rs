//! Choosing the node behind the selected one.
use crate::{
    flags::CountryFlag,
    i18n::tr,
    invoke,
    navigation::{MenuRow, go},
    nodes, update_snapshot,
};
use ai_free_vpn_model::{ProfileSummary, Snapshot};
use leptos::prelude::*;
use serde_json::json;

/// A search box appears once the list no longer fits a screen.
const LONG: usize = 8;

fn selected(s: &Snapshot) -> Option<&ProfileSummary> {
    s.profiles
        .iter()
        .find(|p| Some(&p.id) == s.selected_id.as_ref())
}
/// A complete configuration brings its own ways out, so there is nothing to choose.
pub(crate) fn offered(s: &Snapshot) -> bool {
    !s.profiles.is_empty() && !selected(s).is_some_and(|p| p.full_config)
}
/// The exit as a node, while it exists.
fn node(s: &Snapshot) -> Option<&ProfileSummary> {
    let exit = s.final_exit.as_ref().filter(|exit| exit.available)?;
    s.profiles.iter().find(|p| p.id == exit.id)
}
fn country(node: Option<&ProfileSummary>) -> String {
    node.map(|p| p.country.clone()).unwrap_or_default()
}

/// The row on the home page, under the selected node.
#[component]
pub(crate) fn Row(page: RwSignal<&'static str>, snapshot: RwSignal<Snapshot>) -> impl IntoView {
    let name = move || snapshot.with(|s| node(s).map(nodes::title).unwrap_or_default());
    let state = move || {
        snapshot.with(|s| match &s.final_exit {
            None => tr("不使用"),
            Some(exit) if !exit.available => tr("不可用"),
            Some(_) => String::new(),
        })
    };
    view! {<Show when=move||snapshot.with(offered)><MenuRow page target="exit" icon="exit" label="最终出口"
    detail_flag=Signal::derive(move||snapshot.with(|s|country(node(s)))) detail=Signal::derive(name) value=Signal::derive(state)/></Show>}
}

/// Stops a running connection, changes the exit and connects again.
async fn choose(id: Option<String>, snapshot: RwSignal<Snapshot>) -> Result<(), String> {
    // Stopping first would release the guard.
    if snapshot.with_untracked(Snapshot::held) {
        return Err("E_GUARD_ACTIVE".into());
    }
    let running = snapshot.with_untracked(|s| {
        !["disconnected", "error"].contains(&s.state.as_str())
            || s.guard_active
            || s.recovery_pending
    });
    if running {
        crate::stop(snapshot).await?;
    }
    let result = invoke("set_final_exit", json!({"id":id})).await;
    if running {
        // A refused exit leaves the former one in place, and the person connected as before.
        update_snapshot(snapshot, invoke("connect", json!({})).await?);
        result.map(|_| ())
    } else {
        result.map(|value| snapshot.set(value))
    }
}

#[component]
pub(crate) fn Page(
    page: RwSignal<&'static str>,
    snapshot: RwSignal<Snapshot>,
    error: RwSignal<String>,
    busy: RwSignal<bool>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let pick = move |id: Option<String>| {
        let current = snapshot.with_untracked(|s| s.final_exit.as_ref().map(|e| e.id.clone()));
        if busy.get_untracked() || id == current {
            return;
        }
        busy.set(true);
        error.set(String::new());
        leptos::task::spawn_local(async move {
            match choose(id, snapshot).await {
                // The person may have gone elsewhere meanwhile.
                Ok(()) if page.get_untracked() == "exit" => go(page, "connect"),
                Ok(()) => (),
                Err(cause) => error.set(cause),
            }
            busy.set(false);
        });
    };
    let candidates = Memo::new(move |_| {
        let query = query.get();
        snapshot.with(|s| {
            s.profiles
                .iter()
                .filter(|p| !p.automatic && !p.full_config)
                .filter(|p| nodes::found(p, &query, "all"))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let chosen = Memo::new(move |_| snapshot.with(|s| s.final_exit.as_ref().map(|e| e.id.clone())));
    let entry = Memo::new(move |_| snapshot.with(|s| selected(s).cloned()));
    let exit = Memo::new(move |_| snapshot.with(|s| node(s).cloned()));
    let behind = Memo::new(move |_| {
        snapshot.with(|s| s.final_exit.as_ref().is_some_and(|exit| exit.behind))
    });
    let unfit =
        Memo::new(move |_| snapshot.with(|s| s.final_exit.as_ref().is_some_and(|exit| exit.unfit)));
    let hops = move || {
        let mut hops: Vec<ProfileSummary> = entry.get().into_iter().collect();
        let chained = behind.get() || unfit.get() || entry.with(Option::is_none);
        hops.extend(exit.get().filter(|_| chained));
        hops
    };
    let headless = move || entry.with(Option::is_none) && exit.with(Option::is_some);
    view! {<section class="menu-page exit-page">
        <p class="field-help">{move||tr("流量先到所选节点，再从最终出口访问网站，网站看到的是最终出口的地址。两个节点都要可用，延迟会增加。")}</p>
        <ol class="exit-path" aria-label=move||tr("流量路径")>
            <li>{move||tr("此设备")}</li>
            <Show when=headless><li><button class="secondary-button" on:click=move |_|crate::go(page,"nodes")>{move||tr("选择节点")}</button></li></Show>
            {move||hops().into_iter().map(|hop|{let country=hop.country.clone();view!{<li><CountryFlag code=Signal::derive(move||country.clone())/><span>{nodes::title(&hop)}</span></li>}}).collect_view()}
            <li>{move||tr("网站")}</li>
        </ol>
        <Show when=move||unfit.get()><p class="inline-error" role="status">{move||tr("此节点不能用作最终出口，请选择其他节点")}</p></Show>
        <Show when=move||snapshot.with(|s|s.final_exit.as_ref().is_some_and(|exit|!exit.available))><p class="inline-error" role="status">{move||tr("最终出口节点已不存在；请重新选择，或关闭最终出口")}</p></Show>
        <Show when=move||snapshot.with(|s|s.profiles.len()>LONG)><label class="search-box"><crate::Icon name="search"/><input placeholder=move||tr("搜索节点") aria-label=move||tr("搜索节点") prop:value=move||query.get() on:input=move|e|query.set(event_target_value(&e))/></label></Show>
        <div class="menu-group exit-options" role="radiogroup" aria-label=move||tr("最终出口")>
            <button class="node-row" role="radio" class:selected=move||chosen.get().is_none() aria-checked=move||chosen.get().is_none().to_string() disabled=move||busy.get() on:click=move |_|pick(None)>
                <div class="node-text"><div class="node-title">{move||tr("不使用最终出口")}</div></div><div class="selection-dot"/></button>
            <For each=move||candidates.get() key=|p|(p.id.clone(),p.name.clone(),p.country.clone(),p.protocol.clone(),p.transport.clone()) children=move|p|{
                let id=StoredValue::new(p.id.clone());let country=p.country.clone();let is=move||chosen.get().as_ref()==Some(&id.get_value());
                view!{<button class="node-row" role="radio" class:selected=is aria-checked=move||is().to_string() disabled=move||busy.get() on:click=move |_|pick(Some(id.get_value()))>
                    <div class="flag"><CountryFlag code=Signal::derive(move||country.clone())/></div>
                    <div class="node-text"><div class="node-title">{nodes::title(&p)}</div><div class="node-caption">{format!("{} · {}",p.protocol,p.transport)}</div></div><div class="selection-dot"/></button>}
            }/>
        </div>
        <Show when=move||candidates.get().is_empty()><p class="settings-empty" role="status">{move||tr("没有匹配的节点")}</p></Show>
        <Show when=move||busy.get()><p class="field-help" role="status">{move||tr("正在处理")}</p></Show>
    </section>}
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_free_vpn_model::FinalExit;

    #[test]
    fn the_exit_is_offered_beside_a_single_node_or_a_pool_but_not_a_complete_configuration() {
        let node = |id: &str| ProfileSummary {
            group: String::new(),
            full_config: false,
            automatic: false,
            id: id.into(),
            name: id.into(),
            city: String::new(),
            country: "NZ".into(),
            protocol: "VLESS".into(),
            transport: "RAW".into(),
        };
        let mut s = Snapshot::default();
        assert!(!offered(&s));
        s.profiles = vec![node("a"), node("b")];
        s.selected_id = Some("a".into());
        assert!(offered(&s));
        s.profiles[0].automatic = true;
        assert!(offered(&s));
        s.profiles[0].full_config = true;
        assert!(!offered(&s));
        // A lost node has a name to show and no flag to claim.
        s.final_exit = Some(FinalExit {
            id: "b".into(),
            name: "B".into(),
            available: true,
            behind: true,
            unfit: false,
        });
        assert_eq!(country(super::node(&s)), "NZ");
        s.final_exit.as_mut().unwrap().available = false;
        assert_eq!(country(super::node(&s)), "");
    }
}
