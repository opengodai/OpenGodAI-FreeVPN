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
    view! {<Show when=move||source(&code.get()).is_some() fallback=||view!{<svg class="country-flag country-flag-placeholder" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/></svg>}>
        <img class="country-flag" src=move||source(&code.get()).unwrap_or_default() alt=move||code.get() width="24" height="18" draggable="false"/>
    </Show>}
}
