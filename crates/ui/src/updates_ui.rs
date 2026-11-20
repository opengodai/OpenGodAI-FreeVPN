//! Whole-application updates open the fixed GitHub release page on every platform.
use crate::{i18n::tr, rpc};
use leptos::prelude::*;
use serde_json::json;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn UpdatesPane(error: RwSignal<String>) -> impl IntoView {
    let opening = RwSignal::new(false);
    let repository_opening = RwSignal::new(false);
    view! {<section class="updates-panel feature-pane">
        <div class="app-update"><button class="primary-button" disabled=move||opening.get() aria-busy=move||opening.get().to_string() on:click=move |_|{
            if opening.get_untracked(){return;}
            opening.set(true); error.set(String::new());
            spawn_local(async move{
                let result=rpc::<serde_json::Value>("open_releases",json!({})).await;
                if opening.try_set(false).is_some(){return;}
                if let Err(e)=result{error.set(e);}
            });
        }>{move||tr("从 GitHub 下载更新")}</button><button class="secondary-button" disabled=move||repository_opening.get() aria-busy=move||repository_opening.get().to_string() on:click=move |_|{if repository_opening.get_untracked(){return;} repository_opening.set(true);error.set(String::new());spawn_local(async move {let result=rpc::<serde_json::Value>("open_repository",json!({})).await;if repository_opening.try_set(false).is_some(){return;}if let Err(e)=result{error.set(e);}});}>"GitHub"</button></div>
    </section>}
}
