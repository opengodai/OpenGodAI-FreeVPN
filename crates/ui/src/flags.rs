//! Pinned local SVG assets keep flag colors independent of emoji fonts and themes.
use leptos::prelude::*;
pub fn source(code: &str) -> Option<String> {
    let code = code.to_ascii_lowercase();
    include_str!("flag-codes.txt")
        .split_ascii_whitespace()
        .any(|c| c == code)
        .then(|| format!("/flags/{code}.svg"))
}
#[component]
pub fn CountryFlag(code: Signal<String>) -> impl IntoView {
    view! {<Show when=move||source(&code.get()).is_some() fallback=||view!{<span aria-hidden="true">"🌐"</span>}>
        <img class="country-flag" src=move||source(&code.get()).unwrap_or_default() alt=move||code.get() width="24" height="18" draggable="false"/>
    </Show>}
}
