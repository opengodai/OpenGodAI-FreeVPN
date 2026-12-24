//! What the running connection does right now. Read from the app's memory, never stored.
use crate::{Icon, i18n::tf, i18n::tr, rpc};
use ai_free_vpn_model::{
    Snapshot,
    traffic::{HostUse, PolicyUse, RuleUse, Sample, Session},
};
use leptos::prelude::*;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wasm_bindgen_futures::spawn_local;

const HOSTS_FIRST: usize = 5;
/// Ways out with a colour of their own; the rest are drawn together.
const POLICIES: usize = 4;
const WIDTH: f64 = 600.;
const HEIGHT: f64 = 120.;

pub(crate) fn bytes(n: f64) -> String {
    for (size, unit) in [(1073741824., "GB"), (1048576., "MB"), (1024., "KB")] {
        if n >= size {
            let value = n / size;
            return if value >= 100. {
                format!("{value:.0} {unit}")
            } else {
                format!("{value:.1} {unit}")
            };
        }
    }
    format!("{n:.0} B")
}
fn rate(n: f64) -> String {
    format!("{}/s", bytes(n))
}
/// 950, 2.5K, 12K, 3.1M: short enough for a small ring.
fn compact(n: u64) -> String {
    let (value, unit) = match n {
        0..1000 => return n.to_string(),
        1000..999_500 => (n as f64 / 1e3, "K"),
        _ => (n as f64 / 1e6, "M"),
    };
    let text = if value < 9.95 {
        format!("{value:.1}")
    } else {
        format!("{value:.0}")
    };
    format!("{}{unit}", text.trim_end_matches(".0"))
}
/// The built-in ways out have translated names; every other name is shown as written.
fn policy(name: &str) -> String {
    match name {
        "direct" => tr("直连"),
        "proxy" => tr("代理"),
        "block" => tr("阻断"),
        _ => name.to_owned(),
    }
}
fn rule_name(rule: &RuleUse) -> String {
    match rule.kind.as_str() {
        "lan" => tr("局域网"),
        "ipv6" => "IPv6".into(),
        "final" => tr("其余连接"),
        _ if rule.label.is_empty() => tr("自定义规则"),
        _ => rule.label.clone(),
    }
}
/// The largest ways out, and the sum of all others.
fn leading(policies: &[PolicyUse]) -> (Vec<PolicyUse>, u64) {
    let first = policies.iter().take(POLICIES).cloned().collect();
    let rest = policies.iter().skip(POLICIES).map(|p| p.bytes).sum();
    (first, rest)
}
fn peak(samples: &[Sample]) -> f64 {
    samples
        .iter()
        .map(|s| s.upload_bps.max(s.download_bps))
        .fold(1024., f64::max)
}
fn line(samples: &[Sample], value: impl Fn(&Sample) -> f64) -> String {
    let top = peak(samples);
    let step = WIDTH / samples.len().saturating_sub(1).max(1) as f64;
    samples
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let height = HEIGHT - 2. - value(s) / top * (HEIGHT - 8.);
            format!("{:.1},{height:.1}", i as f64 * step)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[component]
pub fn SessionPage(snapshot: RwSignal<Snapshot>) -> impl IntoView {
    let session = RwSignal::new(Session::default());
    let living = Arc::new(AtomicBool::new(true));
    let alive = living.clone();
    on_cleanup(move || living.store(false, Ordering::Release));
    spawn_local(async move {
        while alive.load(Ordering::Acquire) {
            if snapshot.with_untracked(|s| s.state == "connected") {
                // A failed reading keeps the last one; the next follows in two seconds.
                if let Ok(value) = rpc::<Session>("get_session_stats", json!({})).await {
                    session.try_set(value);
                }
            } else {
                session.try_set(Session::default());
            }
            gloo_timers::future::TimeoutFuture::new(2000).await;
        }
    });
    let connected = Memo::new(move |_| snapshot.with(|s| s.state == "connected"));
    view! {<section class="session-page">
        <Show when=move||connected.get() fallback=||view!{<div class="card session-empty"><Icon name="session"/><p>{move||tr("连接后显示本次会话的统计")}</p><small>{move||tr("统计只保存在内存中，断开后清除。")}</small></div>}>
            <div class="stat-tiles">
                <Tile label="连接数" value=Signal::derive(move||session.with(|s|compact(s.connections)))/>
                <Tile label="已拦截" value=Signal::derive(move||session.with(|s|compact(s.blocked)))/>
                <Tile label="DNS 查询" value=Signal::derive(move||session.with(|s|compact(s.dns_queries)))/>
            </div>
            <Network snapshot/>
            <Policies session/>
            <Rules session/>
            <Hosts session/>
            <Show when=move||session.with(|s|!s.dns_servers.is_empty())><section class="card"><h3>{move||tr("DNS 服务器")}</h3>
                <ul class="dns-servers">{move||session.with(|s|s.dns_servers.iter().map(|name|view!{<li>{name.clone()}</li>}).collect_view())}</ul></section></Show>
            <p class="field-help session-note">{move||tr("统计只保存在内存中，断开后清除。")}<Show when=move||session.with(|s|s.available&&!s.complete)>" "{move||tr("没有命中任何规则的连接不计入连接数和域名。")}</Show></p>
        </Show>
    </section>}
}

#[component]
fn Tile(label: &'static str, value: Signal<String>) -> impl IntoView {
    view! {<div class="card stat-tile"><span>{move||tr(label)}</span><strong>{move||value.get()}</strong></div>}
}

#[component]
fn Network(snapshot: RwSignal<Snapshot>) -> impl IntoView {
    let hovered = RwSignal::new(None::<usize>);
    let samples = Memo::new(move |_| snapshot.with(|s| s.traffic.samples.clone()));
    // The chart moves on by itself, so a reading under the pointer is looked up again.
    let shown = move || {
        samples.with(|s| {
            let index = hovered
                .get()
                .unwrap_or(usize::MAX)
                .min(s.len().checked_sub(1)?);
            Some((index, s[index].clone(), s.len()))
        })
    };
    let point = move |event: web_sys::PointerEvent| {
        use wasm_bindgen::JsCast;
        let Some(area) = event
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.get_bounding_client_rect())
        else {
            return;
        };
        let last = samples.with_untracked(|s| s.len().saturating_sub(1)) as f64;
        let at = (event.client_x() as f64 - area.left()) / area.width().max(1.);
        hovered.set(Some((at.clamp(0., 1.) * last).round() as usize));
    };
    view! {<section class="card">
        <header class="card-head"><h3>{move||tr("网络")}</h3><span class="card-note">{move||samples.with(|s|(!s.is_empty()).then(||format!("{} {}",tr("峰值"),rate(peak(s)))))}</span></header>
        <div class="legend network-legend">
            <span class="series-1"><i/>{move||tr("下载")}<strong>{move||shown().map_or("—".into(),|(_,s,_)|rate(s.download_bps))}</strong></span>
            <span class="series-3"><i/>{move||tr("上传")}<strong>{move||shown().map_or("—".into(),|(_,s,_)|rate(s.upload_bps))}</strong></span>
        </div>
        <svg class="speed-chart" viewBox=format!("0 0 {WIDTH} {HEIGHT}") preserveAspectRatio="none" role="img" aria-label=move||tr("最近三分钟的下载和上传速度") on:pointermove=point on:pointerdown=point on:pointerleave=move |_|hovered.set(None)>
            <path class="grid" d=format!("M0 {0}H{WIDTH}M0 {1}H{WIDTH}",HEIGHT-1.,HEIGHT/2.)/>
            <polygon class="area" points=move||samples.with(|s|if s.len()<2{String::new()}else{format!("0,{HEIGHT} {} {WIDTH},{HEIGHT}",line(s,|s|s.download_bps))})/>
            <polyline class="down" points=move||samples.with(|s|line(s,|s|s.download_bps))/>
            <polyline class="up" points=move||samples.with(|s|line(s,|s|s.upload_bps))/>
            {move||hovered.get().and_then(|_|shown()).map(|(index,_,len)|{let x=index as f64*WIDTH/(len.saturating_sub(1).max(1)) as f64;view!{<path class="cursor" d=format!("M{x:.1} 0V{HEIGHT}")/>}})}
        </svg>
        <dl class="totals"><div><dt>{move||tr("本次下载")}</dt><dd>{move||bytes(snapshot.with(|s|s.traffic.downloaded) as f64)}</dd></div><div><dt>{move||tr("本次上传")}</dt><dd>{move||bytes(snapshot.with(|s|s.traffic.uploaded) as f64)}</dd></div></dl>
        <Show when=move||snapshot.with(|s|s.traffic.error.is_some())><p class="field-help">{move||crate::failures::display(&snapshot.with(|s|s.traffic.error.clone()).unwrap_or_default())}</p></Show>
    </section>}
}

#[component]
fn Policies(session: RwSignal<Session>) -> impl IntoView {
    // A way out keeps its colour while the order by size changes.
    let seats = StoredValue::new(Vec::<String>::new());
    let rows = move || {
        let (first, rest) = session.with(|s| leading(&s.policies));
        let total = first.iter().map(|p| p.bytes).sum::<u64>() + rest;
        let mut rows: Vec<(String, u64, String)> = first
            .into_iter()
            .map(|p| {
                let mut seat = 0;
                seats.update_value(|seats| {
                    seat = seats.iter().position(|s| *s == p.name).unwrap_or_else(|| {
                        seats.push(p.name.clone());
                        seats.len() - 1
                    });
                });
                let class = if seat < 5 {
                    format!("series-{}", seat + 1)
                } else {
                    "series-rest".into()
                };
                (policy(&p.name), p.bytes, class)
            })
            .collect();
        if rest > 0 {
            rows.push((tr("其他"), rest, "series-rest".into()));
        }
        (rows, total)
    };
    view! {<Show when=move||session.with(|s|!s.policies.is_empty())><section class="card">
        <header class="card-head"><h3>{move||tr("策略")}</h3><span class="card-note">{move||bytes(rows().1 as f64)}</span></header>
        <div class="share-bar" aria-hidden="true">{move||rows().0.into_iter().map(|(_,n,class)|view!{<i class=class style=format!("flex-grow:{n}")/>}).collect_view()}</div>
        <ul class="legend">{move||{let (rows,total)=rows();rows.into_iter().map(|(name,n,class)|view!{<li class=class><i/><span title=name.clone()>{name.clone()}</span><strong>{bytes(n as f64)}</strong><small>{format!("{:.0}%",n as f64*100./total.max(1) as f64)}</small></li>}).collect_view()}}</ul>
    </section></Show>}
}

#[component]
fn ViewAll(open: RwSignal<bool>, controls: &'static str) -> impl IntoView {
    view! {<button class="view-all" aria-expanded=move||open.get().to_string() aria-controls=controls on:click=move |_|open.update(|v|*v=!*v)>{move||if open.get(){tr("收起")}else{tr("查看全部")}}</button>}
}

#[component]
fn Rules(session: RwSignal<Session>) -> impl IntoView {
    let all = RwSignal::new(false);
    let strip = NodeRef::<leptos::html::Ul>::new();
    let rules = Memo::new(move |_| session.with(|s| (s.rules.clone(), s.connections)));
    let turn = move |way: f64| {
        if let Some(strip) = strip.get_untracked() {
            let options = web_sys::ScrollToOptions::new();
            options.set_left(way * f64::from(strip.client_width()));
            options.set_behavior(web_sys::ScrollBehavior::Smooth);
            strip.scroll_by_with_scroll_to_options(&options);
        }
    };
    let ring = |rule: RuleUse, total: u64| {
        // A circle of radius 15.9155 has a circumference of 100.
        let share = (rule.count as f64 * 100. / total.max(1) as f64).clamp(0., 100.);
        let (name, way) = (rule_name(&rule), policy(&rule.policy));
        let hint = format!("{name} · {way} · {} · {share:.0}%", rule.count);
        view! {<li class="rule-card" title=hint.clone() aria-label=hint>
        <svg viewBox="0 0 36 36" aria-hidden="true"><circle class="track" cx="18" cy="18" r="15.9155"/><circle class="share" cx="18" cy="18" r="15.9155" stroke-dasharray=format!("{share:.1} 100")/><text x="18" y="18">{compact(rule.count)}</text></svg>
        <strong>{name}</strong><small>{way}</small></li>}
    };
    view! {<Show when=move||rules.with(|r|!r.0.is_empty())><section class="card">
        <header class="card-head"><h3>{move||tr("规则")}</h3>
            <Show when=move||rules.with(|r|r.0.len()>5)&&!all.get()><span class="strip-turns"><button aria-label=move||tr("向前") on:click=move |_|turn(-1.)><Icon name="back"/></button><button aria-label=move||tr("向后") on:click=move |_|turn(1.)><Icon name="arrow"/></button></span></Show>
            <ViewAll open=all controls="session-rules"/></header>
        <div id="session-rules"><Show when=move||all.get() fallback=move||view!{<ul class="rule-strip" node_ref=strip tabindex="0" aria-label=move||tr("规则")>{move||{let (rules,total)=rules.get();rules.into_iter().map(|rule|ring(rule,total)).collect_view()}}</ul>}>
            <ul class="use-list">{move||{let (rules,_)=rules.get();let top=rules.first().map_or(1,|r|r.count);rules.into_iter().map(|rule|view!{<Use name=rule_name(&rule) way=policy(&rule.policy) count=rule.count top=top/>}).collect_view()}}</ul>
        </Show></div>
    </section></Show>}
}

#[component]
fn Hosts(session: RwSignal<Session>) -> impl IntoView {
    let all = RwSignal::new(false);
    let hosts = Memo::new(move |_| session.with(|s| s.hosts.clone()));
    let shown = move || {
        let hosts = hosts.get();
        let top = hosts.first().map_or(1, |h| h.count);
        let limit = if all.get() { hosts.len() } else { HOSTS_FIRST };
        hosts
            .into_iter()
            .take(limit)
            .map(
                |HostUse {
                     host,
                     policy: way,
                     count,
                 }| {
                    view! {<Use name=host way=policy(&way) count=count top=top/>}
                },
            )
            .collect_view()
    };
    view! {<Show when=move||hosts.with(|h|!h.is_empty())><section class="card">
        <header class="card-head"><h3>{move||tr("域名")}</h3><Show when=move||hosts.with(|h|h.len()>HOSTS_FIRST)><ViewAll open=all controls="session-hosts"/></Show></header>
        <ul class="use-list" id="session-hosts">{shown}</ul>
    </section></Show>}
}

#[component]
fn Use(name: String, way: String, count: u64, top: u64) -> impl IntoView {
    let share = count as f64 * 100. / top.max(1) as f64;
    view! {<li><span class="use-name" title=name.clone()>{name.clone()}</span><small>{way}</small><strong>{move||tf("{} 次",&[count.to_string()])}</strong><i style=format!("width:{share:.1}%")/></li>}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_fit_a_small_ring() {
        let texts = [
            0, 999, 1000, 2511, 9949, 9950, 12_400, 999_499, 999_500, 3_100_000,
        ]
        .map(compact);
        assert_eq!(
            texts,
            [
                "0", "999", "1K", "2.5K", "9.9K", "10K", "12K", "999K", "1M", "3.1M"
            ]
        );
        assert_eq!(bytes(1536.), "1.5 KB");
        assert_eq!(bytes(200. * 1048576.), "200 MB");
    }
    #[test]
    fn small_ways_out_are_summed_and_the_chart_stays_inside() {
        let policies: Vec<PolicyUse> = (1..=6)
            .map(|n| PolicyUse {
                name: format!("p{n}"),
                bytes: 10 * n,
            })
            .collect();
        let (first, rest) = leading(&policies);
        assert_eq!((first.len(), rest), (4, 110));
        assert_eq!(leading(&[]), (vec![], 0));
        let samples: Vec<Sample> = [0., 5e6, 1.]
            .map(|download_bps| Sample {
                download_bps,
                ..Default::default()
            })
            .into();
        assert_eq!(
            line(&samples, |s| s.download_bps),
            "0.0,118.0 300.0,6.0 600.0,118.0"
        );
        assert_eq!(line(&[], |s| s.download_bps), "");
    }
}
