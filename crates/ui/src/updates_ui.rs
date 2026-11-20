//! Application updates use the fixed GitHub release page on every platform.
use crate::{i18n::tr, rpc};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn UpdatesPane(error: RwSignal<String>) -> impl IntoView {
    let opening = RwSignal::new(false);
    view! {<a class="menu-row update-link" href="https://github.com/opengodai/OpenGodAI-FreeVPN/releases" target="_blank" rel="noopener noreferrer" aria-disabled=move||opening.get().to_string() aria-busy=move||opening.get().to_string() on:click=move |event|{
        event.prevent_default();
        if opening.get_untracked(){return;}
        opening.set(true); error.set(String::new());
        spawn_local(async move{
            let result=rpc::<serde_json::Value>("open_releases",json!({})).await;
            if opening.try_set(false).is_some(){return;}
            if let Err(e)=result{error.set(e);}
        });
    }><span class="tool-icon"><crate::Icon name="updates"/></span><span class="menu-copy"><strong>{move||tr("从 GitHub 下载更新")}</strong></span><crate::Icon name="arrow"/></a>}
}
