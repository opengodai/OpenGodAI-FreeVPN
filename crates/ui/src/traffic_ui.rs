use crate::i18n::tr;
use ai_free_vpn_model::Snapshot;
use leptos::prelude::*;
fn bytes(n: f64) -> String {
    if n >= 1073741824. {
        format!("{:.2} GiB", n / 1073741824.)
    } else if n >= 1048576. {
        format!("{:.2} MiB", n / 1048576.)
    } else if n >= 1024. {
        format!("{:.1} KiB", n / 1024.)
    } else {
        format!("{n:.0} B")
    }
}
#[component]
pub fn TrafficPanel(snapshot: RwSignal<Snapshot>, error: RwSignal<String>) -> impl IntoView {
    let _ = error;
    let points = move |up: bool| {
        let s = snapshot.get().traffic.samples;
        let max = s
            .iter()
            .map(|s| s.upload_bps.max(s.download_bps))
            .fold(1.0, f64::max);
        let width = (s.len().saturating_sub(1)).max(1) as f64;
        s.iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{:.1},{:.1}",
                    i as f64 / width * 600.,
                    96. - (if up { s.upload_bps } else { s.download_bps }) / max * 90.
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    view! {<section class="traffic-panel">
      <div class="metric-grid"><div><small>{move||tr("本次下载")}</small><span>{move||bytes(snapshot.get().traffic.downloaded as f64)}</span></div><div><small>{move||tr("本次上传")}</small><span>{move||bytes(snapshot.get().traffic.uploaded as f64)}</span></div></div>
      <Show when=move||!snapshot.get().traffic.samples.is_empty()><svg class="traffic-chart" viewBox="0 0 600 100" role="img" aria-label=move||tr("最近 60 次流量采样")><path d="M0 96H600M0 48H600" stroke="#15391d"/><polyline points=move||points(false) fill="none" stroke="#00ff41" stroke-width="2"/><polyline points=move||points(true) fill="none" stroke="#ffd60a" stroke-width="2"/></svg></Show>
      <Show when=move||snapshot.get().traffic.error.is_some()><p class="field-help">{move||crate::failures::display(&snapshot.get().traffic.error.unwrap_or_default())}</p></Show>
    </section>}
}
