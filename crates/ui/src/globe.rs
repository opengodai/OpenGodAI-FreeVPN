//! Offline orthographic earth. City anchors are approximate, never inferred IP locations.
use crate::i18n::tr;
use ai_free_vpn_model::{ProfileSummary, Snapshot};
use leptos::prelude::*;
use std::{
    collections::BTreeMap,
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

type CityRow = (String, Option<String>, Option<String>, [f64; 2]);
static CITIES: LazyLock<Vec<CityRow>> =
    LazyLock::new(|| serde_json::from_str(include_str!("earth-cities.json")).expect("city data"));
static COAST: LazyLock<Vec<Vec<[f64; 2]>>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("earth-coastlines.json")).expect("coast data")
});
#[derive(Clone, Debug, PartialEq)]
struct Anchor {
    name: String,
    lat: f64,
    lon: f64,
}
static CITY_INDEX: LazyLock<BTreeMap<String, Vec<(String, Anchor)>>> = LazyLock::new(|| {
    let mut index: BTreeMap<String, Vec<(String, Anchor)>> = BTreeMap::new();
    for (name, ascii, country, xy) in CITIES.iter() {
        let a = Anchor {
            name: name.clone(),
            lat: xy[1],
            lon: xy[0],
        };
        let mut keys = vec![normalized(name)];
        if let Some(ascii) = ascii {
            let key = normalized(ascii);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        for key in keys {
            index
                .entry(key)
                .or_default()
                .push((country.clone().unwrap_or_default(), a.clone()));
        }
    }
    index
});
fn normalized(s: &str) -> String {
    s.trim().to_lowercase().replace(['·', '_', '-'], " ")
}
#[cfg(test)]
fn resolve(s: &str) -> Option<Anchor> {
    resolve_in(s, None)
}
fn resolve_in(s: &str, country: Option<&str>) -> Option<Anchor> {
    lookup(s, country, false)
}
/// A coded node name states its own country, so a same-named city elsewhere is never a match.
fn resolve_site(site: &str, country: &str) -> Option<Anchor> {
    lookup(site, Some(country), true)
}
fn lookup(s: &str, country: Option<&str>, strict: bool) -> Option<Anchor> {
    let s = s
        .trim()
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim();
    let q = normalized(s);
    if q.is_empty() {
        return None;
    }
    let aliases = [
        ("奥克兰", "Auckland"),
        ("akl", "Auckland"),
        ("阿什本", "Ashburn"),
        ("iad", "Ashburn"),
        ("华盛顿", "Washington, D.C."),
        ("washington", "Washington, D.C."),
        ("洛杉矶", "Los Angeles"),
        ("lax", "Los Angeles"),
        ("东京", "Tokyo"),
        ("tyo", "Tokyo"),
        ("nrt", "Tokyo"),
        ("大阪", "Osaka"),
        ("kix", "Osaka"),
        ("香港", "Hong Kong"),
        ("hkg", "Hong Kong"),
        ("新加坡", "Singapore"),
        ("sin", "Singapore"),
        ("台北", "Taipei"),
        ("tpe", "Taipei"),
        ("首尔", "Seoul"),
        ("icn", "Seoul"),
        ("悉尼", "Sydney"),
        ("syd", "Sydney"),
        ("墨尔本", "Melbourne"),
        ("mel", "Melbourne"),
        ("珀斯", "Perth"),
        ("per", "Perth"),
        ("伦敦", "London"),
        ("lhr", "London"),
        ("法兰克福", "Frankfurt"),
        ("fra", "Frankfurt"),
        ("阿姆斯特丹", "Amsterdam"),
        ("ams", "Amsterdam"),
        ("巴黎", "Paris"),
        ("cdg", "Paris"),
        ("纽约", "New York"),
        ("nyc", "New York"),
        ("西雅图", "Seattle"),
        ("sea", "Seattle"),
        ("圣何塞", "San Jose"),
        ("sjc", "San Jose"),
        ("旧金山", "San Francisco"),
        ("sfo", "San Francisco"),
        ("芝加哥", "Chicago"),
        ("ord", "Chicago"),
        ("达拉斯", "Dallas"),
        ("dfw", "Dallas"),
        ("多伦多", "Toronto"),
        ("yyz", "Toronto"),
        ("温哥华", "Vancouver"),
        ("yvr", "Vancouver"),
        ("苏黎世", "Zurich"),
        ("zrh", "Zurich"),
        ("赫尔辛基", "Helsinki"),
        ("hel", "Helsinki"),
        ("迪拜", "Dubai"),
        ("dxb", "Dubai"),
        ("孟买", "Mumbai"),
        ("bom", "Mumbai"),
        ("曼谷", "Bangkok"),
        ("bkk", "Bangkok"),
    ];
    let target = aliases
        .iter()
        .find(|(alias, _)| q == *alias)
        .map(|(_, city)| *city)
        .unwrap_or(s.trim());
    if target == "Ashburn" {
        if strict && country != Some("US") {
            return None;
        }
        return Some(Anchor {
            name: "Ashburn".into(),
            lat: 39.04,
            lon: -77.49,
        });
    }
    let cities = CITY_INDEX.get(&normalized(target))?;
    let exact = cities
        .iter()
        .find(|(c, _)| country.is_none_or(|country| c == country));
    if strict {
        exact
    } else {
        exact.or_else(|| cities.first())
    }
    .map(|(_, a)| a.clone())
}
/// Cities with a short name of their own, their country and their time zone.
const ZONES: [(&str, &str, &str); 29] = [
    ("Auckland", "NZ", "Pacific/Auckland"),
    ("Ashburn", "US", "America/New_York"),
    ("Los Angeles", "US", "America/Los_Angeles"),
    ("Tokyo", "JP", "Asia/Tokyo"),
    ("Osaka", "JP", "Asia/Tokyo"),
    ("Hong Kong", "HK", "Asia/Hong_Kong"),
    ("Singapore", "SG", "Asia/Singapore"),
    ("Taipei", "TW", "Asia/Taipei"),
    ("Seoul", "KR", "Asia/Seoul"),
    ("Sydney", "AU", "Australia/Sydney"),
    ("Melbourne", "AU", "Australia/Melbourne"),
    ("Perth", "AU", "Australia/Perth"),
    ("London", "GB", "Europe/London"),
    ("Frankfurt", "DE", "Europe/Berlin"),
    ("Amsterdam", "NL", "Europe/Amsterdam"),
    ("Paris", "FR", "Europe/Paris"),
    ("New York", "US", "America/New_York"),
    ("Seattle", "US", "America/Los_Angeles"),
    ("San Jose", "US", "America/Los_Angeles"),
    ("San Francisco", "US", "America/Los_Angeles"),
    ("Chicago", "US", "America/Chicago"),
    ("Dallas", "US", "America/Chicago"),
    ("Toronto", "CA", "America/Toronto"),
    ("Vancouver", "CA", "America/Vancouver"),
    ("Zurich", "CH", "Europe/Zurich"),
    ("Helsinki", "FI", "Europe/Helsinki"),
    ("Dubai", "AE", "Asia/Dubai"),
    ("Mumbai", "IN", "Asia/Kolkata"),
    ("Bangkok", "TH", "Asia/Bangkok"),
];
/// Latitude, longitude and time zone of the city a node names. None when one of them is unknown,
/// so that a position never comes with the time of another place.
pub(crate) fn place(p: &ProfileSummary, chosen: &Cities) -> Option<(f64, f64, &'static str)> {
    let at = anchor(p, chosen)?;
    let (_, _, zone) = ZONES
        .iter()
        .find(|(city, country, _)| resolve_in(city, Some(country)).as_ref() == Some(&at))?;
    Some((at.lat, at.lon, zone))
}
/// Cities a person chose for nodes, by the node's id.
pub(crate) type Cities = BTreeMap<String, String>;
pub(crate) fn cities() -> Option<RwSignal<Cities>> {
    use_context::<GlobeState>().map(|globe| globe.cities)
}
fn anchor(p: &ProfileSummary, overrides: &Cities) -> Option<Anchor> {
    if let Some(city) = overrides.get(&p.id) {
        return resolve_in(city, Some(&p.country));
    }
    if let Some(code) = ai_free_vpn_model::node_code::parse(&p.name) {
        // The country part of a coded name is never read as a city (`FRA` is France here).
        if let Some(country) = code.country {
            return resolve_site(code.site, country);
        }
    }
    resolve_in(&p.city, Some(&p.country))
        .or_else(|| resolve_in(&p.name, Some(&p.country)))
        .or_else(|| {
            // Match whole words / Chinese city phrases, never country codes or endpoint hosts.
            p.name
                .split(|c: char| !c.is_alphanumeric())
                .find_map(|s| resolve_in(s, Some(&p.country)))
                .or_else(|| {
                    let words = p.name.split_whitespace().collect::<Vec<_>>();
                    (2..=4).find_map(|n| {
                        words
                            .windows(n.min(words.len().max(1)))
                            .find_map(|w| resolve_in(&w.join(" "), Some(&p.country)))
                    })
                })
        })
}
/// Unit quaternions rotate the camera without pole clamps or Euler-angle flips.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rotation([f64; 4]);
impl Rotation {
    fn axis(x: f64, y: f64, z: f64, degrees: f64) -> Self {
        let h = degrees.to_radians() / 2.;
        let n = (x * x + y * y + z * z).sqrt();
        if n < 1e-12 {
            return Self([1., 0., 0., 0.]);
        }
        Self([h.cos(), x / n * h.sin(), y / n * h.sin(), z / n * h.sin()])
    }
    fn compose(self, b: Self) -> Self {
        let [w, x, y, z] = self.0;
        let [v, i, j, k] = b.0;
        let q = [
            w * v - x * i - y * j - z * k,
            w * i + x * v + y * k - z * j,
            w * j - x * k + y * v + z * i,
            w * k + x * j - y * i + z * v,
        ];
        let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
        Self(q.map(|v| v / n))
    }
    fn view(lon: f64, lat: f64) -> Self {
        Self::axis(1., 0., 0., lat).compose(Self::axis(0., 1., 0., -lon))
    }
    fn drag(self, dx: f64, dy: f64) -> Self {
        Self::axis(dy, dx, 0., dx.hypot(dy) * 0.6).compose(self)
    }
    fn point(self, v: [f64; 3]) -> [f64; 3] {
        let [w, x, y, z] = self.0;
        let [a, b, c] = v;
        let t = [
            2. * (y * c - z * b),
            2. * (z * a - x * c),
            2. * (x * b - y * a),
        ];
        [
            a + w * t[0] + y * t[2] - z * t[1],
            b + w * t[1] + z * t[0] - x * t[2],
            c + w * t[2] + x * t[1] - y * t[0],
        ]
    }
}
fn project(lat: f64, lon: f64, rotation: Rotation) -> (f64, f64, f64) {
    let lat = lat.to_radians();
    let lon = lon.to_radians();
    let [x, y, z] = rotation.point([lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos()]);
    (160. + 132. * x, 148. - 132. * y, z)
}
fn path(points: impl IntoIterator<Item = [f64; 2]>, yaw: Rotation) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let mut pen = false;
    for [lon, lat] in points {
        let (x, y, z) = project(lat, lon, yaw);
        if z >= 0. {
            let _ = write!(out, "{}{x:.1},{y:.1}", if pen { "L" } else { "M" });
            pen = true;
        } else {
            pen = false;
        }
    }
    out
}
#[derive(Clone, Copy)]
struct GlobeState {
    rotation: RwSignal<Rotation>,
    cities: RwSignal<Cities>,
    paused: RwSignal<bool>,
}
pub(crate) fn initialize() {
    let cities = web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|s| s.get_item("ai-free-vpn.node-cities").ok().flatten())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    provide_context(GlobeState {
        rotation: RwSignal::new(Rotation::view(135., 18.)),
        cities: RwSignal::new(cities),
        paused: RwSignal::new(false),
    });
}
fn node_state(s: &Snapshot, id: &str) -> &'static str {
    let target = if s.operation.active() {
        s.operation.target_id.as_deref()
    } else {
        s.selected_id.as_deref()
    };
    if target != Some(id) {
        ""
    } else {
        match s.state.as_str() {
            "connected" => "connected",
            "connecting" | "reconnecting" => "connecting",
            "disconnected" => "",
            "error" | "failed" | "blocked" => "failed",
            _ => "",
        }
    }
}
fn status(state: &str) -> String {
    tr(match state {
        "connected" => "已连接",
        "connecting" => "正在连接",
        "failed" => "连接异常",
        _ => return String::new(),
    })
}
fn focus(g: GlobeState, p: &ProfileSummary) {
    if let Some(a) = anchor(p, &g.cities.get_untracked()) {
        g.rotation.set(Rotation::view(a.lon - 48., a.lat));
    }
    g.paused.set(true);
}
#[component]
pub(crate) fn Earth(snapshot: RwSignal<Snapshot>) -> impl IntoView {
    let g = use_context::<GlobeState>().expect("globe");
    let dragging = RwSignal::new(false);
    let origin = StoredValue::new((0., 0., Rotation::view(135., 18.)));
    let selected = Memo::new(move |_| {
        let s = snapshot.get();
        (
            if s.operation.active() {
                s.operation.target_id
            } else {
                s.selected_id
            },
            s.state,
        )
    });
    Effect::new(move |_| {
        let (id, _) = selected.get();
        if let Some(p) = snapshot
            .get_untracked()
            .profiles
            .iter()
            .find(|p| Some(&p.id) == id.as_ref())
        {
            focus(g, p);
            g.paused.set(false);
        }
    });
    let alive = Arc::new(AtomicBool::new(true));
    let live = alive.clone();
    on_cleanup(move || alive.store(false, Ordering::Release));
    spawn_local(async move {
        while live.load(Ordering::Acquire) {
            gloo_timers::future::TimeoutFuture::new(33).await;
            if !live.load(Ordering::Acquire) {
                break;
            }
            let reduced = web_sys::window()
                .and_then(|w| {
                    w.match_media("(prefers-reduced-motion: reduce)")
                        .ok()
                        .flatten()
                })
                .is_some_and(|m| m.matches());
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            if !reduced && !hidden && !g.paused.get_untracked() && !dragging.get_untracked() {
                g.rotation
                    .update(|r| *r = Rotation::axis(0., 1., 0., 0.066 * 5.).compose(*r));
            }
        }
    });
    let grid = Memo::new(move |_| {
        let yaw = g.rotation.get();
        let mut d = String::new();
        for lat in [-60, -30, 0, 30, 60] {
            d.push_str(&path(
                (-180..=180).step_by(3).map(|lon| [lon as f64, lat as f64]),
                yaw,
            ));
        }
        for lon in (-180..180).step_by(30) {
            d.push_str(&path(
                (-90..=90).step_by(3).map(|lat| [lon as f64, lat as f64]),
                yaw,
            ));
        }
        d
    });
    let coast = Memo::new(move |_| {
        let yaw = g.rotation.get();
        COAST
            .iter()
            .map(|r| path(r.iter().copied(), yaw))
            .collect::<String>()
    });
    let markers = Memo::new(move |_| {
        let s = snapshot.get();
        let cities = g.cities.get();
        let mut groups: BTreeMap<String, (Anchor, Vec<ProfileSummary>)> = BTreeMap::new();
        for p in s.profiles {
            if let Some(a) = anchor(&p, &cities) {
                groups
                    .entry(format!("{}:{}:{}", a.name, a.lat, a.lon))
                    .or_insert_with(|| (a, vec![]))
                    .1
                    .push(p);
            }
        }
        groups.into_values().collect::<Vec<_>>()
    });
    view! {
      <div class="earth-stage" tabindex="0" on:keydown=move |e|{let d=match e.key().as_str(){"ArrowLeft"=>Some((-24.,0.)),"ArrowRight"=>Some((24.,0.)),"ArrowUp"=>Some((0.,-24.)),"ArrowDown"=>Some((0.,24.)),_=>None};if let Some((x,y))=d{e.prevent_default();g.rotation.update(|r|*r=r.drag(x,y));}} class:rotating=move||!g.paused.get() on:pointerdown=move|e|{origin.set_value((e.client_x() as f64,e.client_y() as f64,g.rotation.get_untracked()));dragging.set(true);g.paused.set(true);if let Some(el)=e.current_target().and_then(|t|t.dyn_into::<web_sys::Element>().ok()){let _=el.set_pointer_capture(e.pointer_id());}} on:pointermove=move|e|{if dragging.get_untracked(){let(x,y,r)=origin.get_value();g.rotation.set(r.drag(e.client_x() as f64-x,e.client_y() as f64-y));}} on:pointerup=move |_|{dragging.set(false);g.paused.set(false);} on:pointercancel=move |_|{dragging.set(false);g.paused.set(false);}>
       <svg class="earth-globe" viewBox="0 0 320 310" aria-label=move||tr("节点地球") role="img">
        <defs><radialGradient id="earth-ocean" cx="32%" cy="25%" r="80%"><stop offset="0%" class="ocean-light"/><stop offset="66%" class="ocean-mid"/><stop offset="100%" class="ocean-dark"/></radialGradient><radialGradient id="earth-atmosphere"><stop offset="77%" stop-color="#6d9cfe" stop-opacity="0"/><stop offset="88%" stop-color="#6d9cfe" stop-opacity=".12"/><stop offset="100%" stop-color="#6d9cfe" stop-opacity="0"/></radialGradient></defs>
        <circle cx="160" cy="148" r="148" fill="url(#earth-atmosphere)"/>
        <circle class="earth-sphere" cx="160" cy="148" r="132" fill="url(#earth-ocean)"/>
        <path class="earth-grid" d=move||grid.get()/><path class="earth-land" d=move||coast.get()/></svg><svg class="earth-points" viewBox="0 0 320 310" aria-hidden="true">
        <For each=move||markers.get() key=|(a,ps)|format!("{}:{}:{}:{}",a.name,a.lat,a.lon,ps.iter().map(|p|p.id.as_str()).collect::<Vec<_>>().join(",")) children=move |(a,profiles)|{
          let profiles=StoredValue::new(profiles);let lat=a.lat;let lon=a.lon;let name=a.name.clone();
          let state=move||{let s=snapshot.get();let id=if s.operation.active(){s.operation.target_id.as_deref()}else{s.selected_id.as_deref()};profiles.with_value(|ps|ps.iter().find(|p|id==Some(&p.id)).map(|p|node_state(&s,&p.id)).unwrap_or(""))};
          view!{<g class=move||format!("earth-city {}",state()) data-city=name.clone() data-state=state transform=move||{let(x,y,_)=project(lat,lon,g.rotation.get());format!("translate({x:.1},{y:.1})")} opacity=move||{let(_,_,z)=project(lat,lon,g.rotation.get());if z>=0.{1.}else{0.}} aria-hidden=move|| (project(lat,lon,g.rotation.get()).2<0.).to_string()>
            <title>{name.clone()}" · "{profiles.with_value(|ps|ps.len())}" · "{move||status(state())}</title><circle class="city-wave" r="10"/><circle class="city-halo" r="7"/><circle class="city-core" r="3"/><text class="city-label" x={move||if project(lat,lon,g.rotation.get()).0>240.{-10}else{10}} y="-9" text-anchor={move||if project(lat,lon,g.rotation.get()).0>240.{"end"}else{"start"}}>{name.clone()}{profiles.with_value(|ps|if ps.len()>1{format!(" ×{}",ps.len())}else{String::new()})}</text>
          </g>}
        }/>
       </svg>
      </div>
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_aliases_and_unknowns() {
        assert_eq!(resolve("AKL").unwrap().name, "Auckland");
        assert_eq!(resolve("东京").unwrap().name, "Tokyo");
        assert_eq!(resolve("IAD").unwrap().lon, -77.49);
        assert!(resolve("自定义节点").is_none());
        assert!(resolve("VPN").is_none());
    }
    fn node(name: &str, city: &str, country: &str) -> ProfileSummary {
        ProfileSummary {
            group: String::new(),
            full_config: false,
            automatic: false,
            id: "node".into(),
            name: name.into(),
            city: city.into(),
            country: country.into(),
            protocol: "VLESS".into(),
            transport: "RAW".into(),
        }
    }
    #[test]
    fn a_position_comes_with_its_own_time_zone_or_not_at_all() {
        for (city, country, _) in ZONES {
            assert!(resolve_in(city, Some(country)).is_some(), "{city}");
        }
        let place = |name: &str| place(&node(name, "自定义节点", "VPN"), &Cities::new());
        for (name, zone, lat) in [
            ("NZL-AKL-A1", "Pacific/Auckland", -37.),
            ("USA-IAD-A1", "America/New_York", 39.),
            ("USA-LAX-A1-首席专用-001", "America/Los_Angeles", 34.),
            ("JPN-TYO-A1", "Asia/Tokyo", 36.),
            ("USA-SJC-A1", "America/Los_Angeles", 37.),
            ("CHE-ZRH-A1", "Europe/Zurich", 47.),
            ("香港 01", "Asia/Hong_Kong", 22.),
        ] {
            let found = place(name).unwrap();
            assert_eq!(found.2, zone, "{name}");
            assert!((found.0 - lat).abs() < 1.5, "{name}: {}", found.0);
        }
        for unknown in ["我的节点", "FRA-XYZ-A1", "ISL-KEF-A1"] {
            assert!(place(unknown).is_none(), "{unknown}");
        }
    }
    #[test]
    fn coded_names_pin_the_site_inside_their_own_country() {
        let none = BTreeMap::new();
        // Profiles stored before codes were understood still carry the placeholder location.
        for (name, city, lon) in [
            ("AUS-SYD-A1", "Sydney", 151.),
            ("AUS-MEL-A1", "Melbourne", 145.),
            ("GBR-LHR-A1", "London", 0.),
            ("FRA-CDG-A1-Example", "Paris", 2.),
            ("USA-SJC-A1", "San Jose", -122.),
            ("USA-SFO-A1", "San Francisco", -122.),
            ("CAN-YVR-A1", "Vancouver", -123.),
            ("tcp-USA-IAD-A1", "Ashburn", -77.),
            ("NZL-AKL-A1", "Auckland", 175.),
        ] {
            let found = anchor(&node(name, "自定义节点", "VPN"), &none).unwrap();
            assert_eq!(found.name, city, "{name}");
            assert!((found.lon - lon).abs() < 2., "{name}: {}", found.lon);
        }
        // A site outside the stated country, or an unlisted site, gets no pin instead of a guess.
        assert!(anchor(&node("DEU-SYD-A1", "自定义节点", "VPN"), &none).is_none());
        assert!(anchor(&node("GBR-IAD-A1", "自定义节点", "VPN"), &none).is_none());
        assert!(anchor(&node("FRA-XYZ-A1", "自定义节点", "VPN"), &none).is_none());
        // Ordinary names keep the existing behaviour.
        assert_eq!(
            anchor(&node("我的节点", "Auckland", "NZ"), &none)
                .unwrap()
                .name,
            "Auckland"
        );
        let mut chosen = BTreeMap::new();
        chosen.insert("node".to_owned(), "Tokyo".to_owned());
        assert_eq!(
            anchor(&node("AUS-SYD-A1", "悉尼", "AU"), &chosen)
                .unwrap()
                .name,
            "Tokyo"
        );
    }
    #[test]
    fn every_named_site_has_a_flag_a_pin_and_a_translation() {
        use ai_free_vpn_model::node_code::{COUNTRIES, SITES};
        for (_, alpha2) in COUNTRIES {
            assert!(crate::flags::source(alpha2).is_some(), "{alpha2}");
        }
        for (site, city) in SITES {
            let by_code = resolve(site).unwrap_or_else(|| panic!("{site}"));
            assert_eq!(resolve(city), Some(by_code), "{site} {city}");
            assert!(crate::i18n::known(city), "{city}");
        }
    }
    #[test]
    fn projection_hides_opposite_hemisphere() {
        assert!(project(18., 130., Rotation::view(130., 18.)).2 > 0.99);
        assert!(project(-18., -50., Rotation::view(130., 18.)).2 < -0.99);
        for lat in [-90., 0., 90.] {
            let (x, y, _) = project(lat, 20., Rotation::view(80., 18.));
            assert!((x - 160.).hypot(y - 148.) <= 132.0001);
        }
    }
    #[test]
    fn free_rotation_crosses_poles_and_preserves_sphere() {
        let start = Rotation::view(0., 0.);
        let vertical = start.drag(0., 150.);
        assert!(project(0., 0., vertical).1 > 270.);
        let past_pole = start.drag(0., 300.);
        assert!(project(0., 0., past_pole).2 < -0.999);
        let mut r = start;
        for _ in 0..1000 {
            r = r.drag(17., -23.);
        }
        let p = r.point([0., 0., 1.]);
        assert!((p.iter().map(|v| v * v).sum::<f64>() - 1.).abs() < 1e-10);
    }
    #[test]
    fn connection_state_requires_selected_id() {
        let mut s = Snapshot::default();
        s.selected_id = Some("a".into());
        assert_eq!(node_state(&s, "a"), "");
        s.state = "connecting".into();
        assert_eq!(node_state(&s, "a"), "connecting");
        s.state = "connected".into();
        assert_eq!(node_state(&s, "a"), "connected");
        assert_eq!(node_state(&s, "b"), "");
    }
}
