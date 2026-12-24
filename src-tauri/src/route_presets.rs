use crate::{AppState, engine::private_write, geodata::Download, routing_assets::Source};
use ai_free_vpn_model::{NetworkSettings, RouteRule, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{Manager, State};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub built_in: bool,
    pub routing_mode: String,
    pub bypass_lan: bool,
    #[serde(default)]
    pub dns_blocking: bool,
    pub domain_strategy: String,
    pub rules: Vec<RouteRule>,
    #[serde(default)]
    pub direct_dns_server: Option<String>,
    #[serde(default)]
    pub routing_assets: Vec<ai_free_vpn_model::RoutingAsset>,
}
impl Preset {
    fn apply(&self, network: &mut NetworkSettings) {
        let preset = self.clone();
        network.routing_mode = preset.routing_mode;
        network.domain_strategy = preset.domain_strategy;
        network.bypass_lan = preset.bypass_lan;
        network.dns_blocking = preset.dns_blocking;
        network.rules = preset.rules;
        network.direct_dns_server = preset.direct_dns_server;
        network.routing_assets = preset.routing_assets;
    }
}
fn builtins() -> Vec<Preset> {
    vec![Preset {
        name: "region:cn".into(),
        display_name: "中国大陆 · 本地直连".into(),
        built_in: true,
        routing_mode: "custom".into(),
        bypass_lan: true,
        dns_blocking: false,
        domain_strategy: "IPIfNonMatch".into(),
        direct_dns_server: None,
        routing_assets: vec![],
        rules: vec![
            RouteRule {
                name: "中国大陆 · 本地直连".into(),
                domains: vec!["geosite:cn".into()],
                action: "direct".into(),
                ..Default::default()
            },
            RouteRule {
                name: "中国大陆 · 本地直连".into(),
                ips: vec!["geoip:cn".into()],
                action: "direct".into(),
                ..Default::default()
            },
        ],
    }]
}
fn available(app: &tauri::AppHandle) -> Result<Vec<Preset>, String> {
    let mut presets = builtins();
    presets.extend(
        load(app)?
            .into_iter()
            .filter(|p| !p.name.starts_with("region:")),
    );
    Ok(presets)
}
fn load(app: &tauri::AppHandle) -> Result<Vec<Preset>, String> {
    stored(&app.path().app_data_dir().map_err(|_| "无法读取应用目录")?)
}
/// The presets the person saved.
pub(crate) fn stored(root: &std::path::Path) -> Result<Vec<Preset>, String> {
    let file = root.join("routing-presets.json");
    if !file.exists() {
        return Ok(vec![]);
    }
    let bytes = std::fs::read(file).map_err(|_| "无法读取路由预设")?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("路由预设文件过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "路由预设格式无效".into())
}
/// Presets from a backup in the stored form. None when one of them could not be applied.
pub(crate) fn checked(presets: &[Preset]) -> Option<Vec<u8>> {
    let sound = |preset: &Preset| {
        let mut network = NetworkSettings::default();
        preset.apply(&mut network);
        !preset.name.trim().is_empty()
            && !preset.name.starts_with("region:")
            && preset.name.chars().count() <= 80
            && crate::network::validate_stored(&network).is_ok()
    };
    let names: std::collections::BTreeSet<_> = presets.iter().map(|p| &p.name).collect();
    (presets.len() <= 64 && names.len() == presets.len() && presets.iter().all(sound))
        .then(|| serde_json::to_vec_pretty(presets).ok())
        .flatten()
}
fn save(app: &tauri::AppHandle, presets: &[Preset]) -> Result<(), String> {
    private_write(
        &app.path()
            .app_data_dir()
            .map_err(|_| "无法读取应用目录")?
            .join("routing-presets.json"),
        &serde_json::to_vec_pretty(presets).map_err(|_| "路由预设编码失败")?,
    )
    .map_err(|_| "路由预设保存失败".into())
}
#[tauri::command]
pub fn get_route_presets(app: tauri::AppHandle) -> Result<Vec<Preset>, String> {
    available(&app)
}
#[tauri::command]
pub fn save_route_preset(
    app: tauri::AppHandle,
    name: String,
    state: State<'_, AppState>,
) -> Result<Vec<Preset>, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.starts_with("region:") {
        return Err("预设名称应为 1–80 个字符".into());
    }
    let s = state
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot()
        .network;
    let mut presets = load(&app)?;
    presets.retain(|p| p.name != name);
    if presets.len() >= 64 {
        return Err("最多保存 64 个路由预设".into());
    }
    presets.push(Preset {
        name: name.into(),
        display_name: name.into(),
        built_in: false,
        routing_mode: s.routing_mode,
        bypass_lan: s.bypass_lan,
        dns_blocking: s.dns_blocking,
        domain_strategy: s.domain_strategy,
        rules: s.rules,
        direct_dns_server: s.direct_dns_server,
        routing_assets: s.routing_assets,
    });
    save(&app, &presets)?;
    available(&app)
}
#[tauri::command]
pub fn remove_route_preset(app: tauri::AppHandle, name: String) -> Result<Vec<Preset>, String> {
    if name.starts_with("region:") {
        return Err("E_ROUTE_BUILTIN".into());
    }
    let mut presets = load(&app)?;
    presets.retain(|p| p.name != name);
    save(&app, &presets)?;
    available(&app)
}
#[tauri::command]
pub async fn apply_route_preset(
    app: tauri::AppHandle,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let presets = available(&app)?;
    let preset = presets
        .into_iter()
        .find(|p| p.name == name)
        .ok_or("路由预设不存在")?;
    let engine = state.0.clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let (original, root) = editable(&engine)?;
        let mut n = original.clone();
        preset.apply(&mut n);
        // Providers replace their files about daily. A preset from another device therefore takes
        // the present file, as an update does, instead of looking for the one it was saved with.
        let absent = |asset: &ai_free_vpn_model::RoutingAsset| {
            crate::routing_assets::present(&root, asset).is_none()
        };
        if n.routing_assets.iter().any(absent) {
            n = renewed(&root, n)?;
        }
        commit(&engine, &original, n)
    })
    .await
    .map_err(|_| "路由预设应用失败")??;
    crate::forget_outcome(&app);
    Ok(snapshot)
}
fn parse(text: &str, mut network: NetworkSettings) -> Result<NetworkSettings, String> {
    if text.len() > ai_free_vpn_parser::routing::MAX_EXPANDED {
        return Err("路由配置不得超过 4 MB".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|_| "路由 JSON 格式无效")?;
    if value["schema"] == "ai-free-vpn.routing.v1" {
        let preset: Preset = serde_json::from_value(value).map_err(|_| "路由预设格式无效")?;
        preset.apply(&mut network);
    } else {
        let routing = if value["routing"].is_object() {
            &value["routing"]
        } else {
            &value
        };
        let rules = if routing.is_array() {
            routing.as_array()
        } else {
            routing["rules"].as_array()
        }
        .ok_or("没有找到 Xray 路由规则")?;
        if routing.as_object().is_some_and(|o| {
            o.keys()
                .any(|k| !["rules", "domainStrategy"].contains(&k.as_str()))
        }) {
            return Err("规则包含当前编辑器尚不支持的字段，未修改现有路由".into());
        }
        let mut parsed = vec![];
        for r in rules {
            let object = r.as_object().ok_or("路由规则必须为对象")?;
            if object.get("type").is_some_and(|v| v != "field")
                || object
                    .get("port")
                    .is_some_and(|v| !v.is_string() && !v.is_u64())
                || ["network", "remarks", "name"]
                    .iter()
                    .any(|key| object.get(*key).is_some_and(|v| !v.is_string()))
                || object.get("enabled").is_some_and(|v| !v.is_boolean())
            {
                return Err("E_ROUTE_RULE".into());
            }
            if object.keys().any(|k| {
                ![
                    "type",
                    "domain",
                    "ip",
                    "port",
                    "network",
                    "outboundTag",
                    "enabled",
                    "remarks",
                    "name",
                    "inboundTag",
                ]
                .contains(&k.as_str())
            }) {
                return Err("规则包含当前编辑器尚不支持的字段，未修改现有路由".into());
            }
            let list = |key: &str| -> Result<Vec<String>, String> {
                if r[key].is_null() {
                    return Ok(vec![]);
                }
                r[key]
                    .as_array()
                    .ok_or_else(|| format!("{key} 必须为数组"))?
                    .iter()
                    .map(|v| {
                        v.as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| "规则数组必须包含字符串".into())
                    })
                    .collect()
            };
            let inbound = list("inboundTag")?;
            if !inbound.is_empty()
                && !(inbound.iter().any(|s| s == "vpn-in")
                    && inbound.iter().any(|s| s == "proxy-in")
                    && inbound
                        .iter()
                        .all(|s| ["vpn-in", "proxy-in"].contains(&s.as_str())))
            {
                return Err("当前路由编辑器无法无损保留单入口或其他入站标签；请通过完整 Xray 配置导入，现有路由未修改".into());
            }
            let action = r["outboundTag"].as_str().ok_or("缺少 outboundTag")?;
            let action = match action {
                "proxy" => "proxy",
                "direct" | "freedom" => "direct",
                "block" | "blackhole" => "block",
                _ => return Err("路由动作仅支持 proxy / direct / block".into()),
            };
            parsed.push(RouteRule {
                team_revision: None,
                name: r["remarks"]
                    .as_str()
                    .or_else(|| r["name"].as_str())
                    .unwrap_or("")
                    .into(),
                domains: list("domain")?,
                ips: list("ip")?,
                port: if let Some(s) = r["port"].as_str() {
                    s.into()
                } else if let Some(p) = r["port"].as_u64() {
                    p.to_string()
                } else {
                    String::new()
                },
                network: r["network"].as_str().unwrap_or("").into(),
                action: action.into(),
                enabled: r["enabled"].as_bool().unwrap_or(true),
            });
        }
        network.rules = parsed;
        network.routing_mode = "custom".into();
        if let Some(s) = routing["domainStrategy"].as_str() {
            network.domain_strategy = s.into();
        }
    }
    crate::network::validate(&network)?;
    Ok(network)
}
/// The present settings and the data folder. Nothing is downloaded for a change that a running
/// connection would refuse in the end.
pub(crate) fn editable(
    engine: &std::sync::Mutex<crate::engine::Engine>,
) -> Result<(NetworkSettings, std::path::PathBuf), String> {
    let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
    engine.ensure_stopped()?;
    Ok((engine.snapshot().network, engine.routing_root()))
}
/// `settings` on the present content of every address they name.
pub(crate) fn renewed(
    root: &std::path::Path,
    settings: NetworkSettings,
) -> Result<NetworkSettings, String> {
    let download = Download::begin()?;
    download.expect(settings.routing_assets.len());
    crate::routing_assets::renew(root, settings, &download)
}
/// Saves settings made from `original`, unless they changed in the meantime.
pub(crate) fn commit(
    engine: &std::sync::Arc<std::sync::Mutex<crate::engine::Engine>>,
    original: &NetworkSettings,
    settings: NetworkSettings,
) -> Result<Snapshot, String> {
    let mut engine = engine.lock().map_err(|_| "状态锁不可用")?;
    // `editable` found it stopped, so somebody connected in the meantime.
    if engine.ensure_stopped().is_err() {
        return Err("下载期间已开始连接，修改未保存；请断开连接后重试".into());
    }
    if engine.snapshot().network != *original {
        return Err("E_CHANGED".into());
    }
    engine.save_network(settings)?;
    Ok(engine.snapshot())
}
fn prepare_template(
    text: &str,
    mut network: NetworkSettings,
    root: &std::path::Path,
    download: &Download,
) -> Result<NetworkSettings, String> {
    download.expect(ai_free_vpn_parser::routing::sources(text));
    let prepared = ai_free_vpn_parser::routing::prepare(text, &|url| download.fetch(url))?;
    network.routing_assets = prepared
        .assets
        .iter()
        .map(|a| ai_free_vpn_model::RoutingAsset {
            file: a.file.clone(),
            sha256: a.sha256.clone(),
            url: a.url.clone(),
        })
        .collect();
    network = parse(&prepared.routing.to_string(), network)?;
    network.direct_dns_server = Some(prepared.direct_dns);
    network.bypass_lan = false;
    crate::network::validate(&network)?;
    crate::routing_assets::install(root, &prepared.assets)?;
    Ok(network)
}
fn merge_route_qr(text: &str, network: NetworkSettings) -> Result<NetworkSettings, String> {
    // Accept only inline rules. QR imports never fetch assets or import nodes.
    if text.len() > 4096 {
        return Err("E_ROUTE_RULE".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|_| "E_ROUTE_RULE")?;
    if !value.as_array().is_some_and(|r| !r.is_empty()) {
        return Err("E_ROUTE_RULE".into());
    }
    let mut merged = parse(text, network.clone())?;
    let releases = [
        ("bf0e252", TEAM_ROUTING),
        ("847d193", PREVIOUS_TEAM_ROUTING),
    ];
    let mut retained = network.rules;
    if let Some((revision, _)) = releases
        .iter()
        .find(|(_, payload)| serde_json::from_str::<Value>(payload).ok().as_ref() == Some(&value))
    {
        // Applying the reviewed team ad policy also enables early DNS refusal.
        merged.dns_blocking = true;
        // Before ownership metadata existed the stock rules were inserted as a
        // contiguous prefix. Migrate only a complete, unchanged known prefix.
        for (_, payload) in releases {
            let legacy = parse(payload, NetworkSettings::default())?.rules;
            if retained.starts_with(&legacy) {
                retained.drain(..legacy.len());
                break;
            }
        }
        retained.retain(|rule| rule.team_revision.is_none());
        for rule in &mut merged.rules {
            rule.team_revision = Some((*revision).to_owned());
        }
    }
    for existing in retained {
        if !merged.rules.contains(&existing) {
            merged.rules.push(existing);
        }
    }
    merged.domain_strategy = "IPIfNonMatch".into();
    crate::network::validate(&merged)?;
    Ok(merged)
}

// Opt-in team data, reviewed in ActiveInAI/motorola at bf0e252.
const PREVIOUS_TEAM_ROUTING: &str = include_str!("../resources/team-routing-847d193.json");
const TEAM_ROUTING: &str = include_str!("../resources/team-routing.json");

#[tauri::command]
pub fn preview_team_routes(
    previous: Option<bool>,
    state: State<'_, AppState>,
) -> Result<NetworkSettings, String> {
    let network = state
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot()
        .network;
    merge_route_qr(
        if previous.unwrap_or(false) {
            PREVIOUS_TEAM_ROUTING
        } else {
            TEAM_ROUTING
        },
        network,
    )
}

#[tauri::command]
pub async fn preview_route_qr(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<NetworkSettings, String> {
    let original = state
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot()
        .network;
    #[cfg(target_os = "android")]
    let text = super::mobile_call(app, "scanQr", json!({})).await?["text"]
        .as_str()
        .ok_or("E_ROUTE_RULE")?
        .to_owned();
    #[cfg(not(target_os = "android"))]
    let text = {
        let _ = app;
        crate::importer::qr_image().await?
    };
    if state
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot()
        .network
        != original
    {
        return Err("E_CHANGED".into());
    }
    merge_route_qr(&text, original)
}

#[tauri::command]
pub async fn import_routes_clipboard(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    let text = super::mobile_call(app.clone(), "clipboard", json!({})).await?["text"]
        .as_str()
        .ok_or("剪贴板没有路由配置")?
        .to_owned();
    let engine = state.0.clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(not(target_os = "android"))]
        let text = arboard::Clipboard::new()
            .map_err(|_| "无法访问剪贴板")?
            .get_text()
            .map_err(|_| "剪贴板没有路由配置")?;
        let (original, root) = editable(&engine)?;
        let value: Value = serde_json::from_str(&text).map_err(|_| "路由 JSON 格式无效")?;
        let download = Download::begin()?;
        let settings = if value.get("geodata").is_some()
            || (value.get("dns").is_some() && value.get("outbounds").is_some())
        {
            prepare_template(&text, original.clone(), &root, &download)?
        } else {
            parse(&text, original.clone())?
        };
        crate::routing_assets::ensure(&root, &settings.routing_assets, &download)?;
        commit(&engine, &original, settings)
    })
    .await
    .map_err(|_| "路由导入任务失败")??;
    crate::forget_outcome(&app);
    Ok(snapshot)
}
/// Fetches the imported routing data again. Rules move to the new files only when every file
/// arrived, still has the categories they use, and the core accepts the result.
#[tauri::command]
pub async fn update_routing_data(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let engine = state.0.clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let (original, root) = editable(&engine)?;
        let updated = renewed(&root, original.clone())
            .and_then(|settings| commit(&engine, &original, settings));
        if updated.is_err() {
            crate::routing_assets::prune(&root, &original.routing_assets);
        }
        updated
    })
    .await
    .map_err(|_| "路由导入任务失败")??;
    crate::forget_outcome(&app);
    Ok(snapshot)
}
#[tauri::command]
pub fn cancel_routing_download() {
    crate::geodata::cancel();
}
#[tauri::command]
pub async fn get_routing_data(
    state: State<'_, AppState>,
) -> Result<ai_free_vpn_model::geodata::GeoData, String> {
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Saving holds the engine for as long as the core checks the settings.
        let known = engine.try_lock().ok().map(|mut engine| {
            let snapshot = engine.snapshot();
            let mut network = snapshot.network;
            // A complete configuration brings its own rules, so these keep nobody waiting.
            let own = snapshot
                .profiles
                .iter()
                .any(|p| p.full_config && Some(&p.id) == snapshot.selected_id.as_ref());
            if own {
                network.rules.clear();
            }
            (engine.routing_root(), network)
        });
        crate::geodata::state(known)
    })
    .await
    .map_err(|_| "E_STATE_BUSY".into())
}
#[tauri::command]
pub async fn export_routes_clipboard(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let n = state
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot()
        .network;
    let value = json!({"schema":"ai-free-vpn.routing.v1","name":"Shared routing","routingMode":n.routing_mode,"domainStrategy":n.domain_strategy,"bypassLan":n.bypass_lan,"dnsBlocking":n.dns_blocking,"rules":n.rules,"directDnsServer":n.direct_dns_server,"routingAssets":n.routing_assets});
    let text = serde_json::to_string_pretty(&value).map_err(|_| "路由编码失败")?;
    #[cfg(target_os = "android")]
    {
        super::mobile_call(app, "writeClipboard", json!({"text":text})).await?;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        arboard::Clipboard::new()
            .map_err(|_| "无法访问剪贴板")?
            .set_text(text)
            .map_err(|_| "无法复制路由配置")?;
    }
    Ok("路由配置已复制到剪贴板".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    #[test]
    #[ignore = "Requires a caller-supplied team rule QR image"]
    fn decode_team_routing_image() {
        let file = std::env::var("TEAM_RULE_QR").expect("set TEAM_RULE_QR");
        let text = crate::importer::decode_qr(image::open(file).unwrap().to_luma8()).unwrap();
        let network = merge_route_qr(&text, NetworkSettings::default()).unwrap();
        assert_eq!(network.rules.first().unwrap().action, "block");
        assert!(
            network.rules[0]
                .domains
                .contains(&"geosite:category-ads-all".into())
        );
        assert!(
            network
                .rules
                .iter()
                .any(|r| r.ips.contains(&"geoip:cn".into()))
        );
    }

    #[test]
    fn team_upgrade_and_rollback_remove_retired_hosts_and_keep_user_rules() {
        let mut legacy = parse(PREVIOUS_TEAM_ROUTING, NetworkSettings::default()).unwrap();
        let custom = RouteRule {
            name: "AdBlock".into(),
            domains: vec!["full:custom.invalid".into()],
            ..Default::default()
        };
        legacy.rules.push(custom.clone());
        let upgraded = merge_route_qr(TEAM_ROUTING, legacy).unwrap();
        assert_eq!(upgraded.rules.len(), 5);
        assert_eq!(upgraded.rules[0].team_revision.as_deref(), Some("bf0e252"));
        let rolled = merge_route_qr(PREVIOUS_TEAM_ROUTING, upgraded).unwrap();
        assert_eq!(rolled.rules.len(), 5);
        assert_eq!(rolled.rules[4], custom);
        assert_eq!(rolled.rules[0].domains.len(), 92);
        assert!(
            !rolled
                .rules
                .iter()
                .any(|r| r.domains.iter().any(|s| s == "full:adshow.58.com"))
        );
    }

    #[test]
    fn bundled_team_routes_match_the_reviewed_policy() {
        let network = merge_route_qr(TEAM_ROUTING, NetworkSettings::default()).unwrap();
        assert!(network.dns_blocking);
        assert_eq!(network.domain_strategy, "IPIfNonMatch");
        assert_eq!(network.rules.len(), 4);
        let ad = &network.rules[0];
        assert!(ad.enabled);
        assert_eq!(ad.action, "block");
        assert_eq!(ad.domains[0], "geosite:category-ads-all");
        assert_eq!(ad.domains.len(), 96);
        assert!(ad.domains[1..].iter().all(|s| s.starts_with("full:")));
        assert_eq!(network.rules[1].action, "proxy");
        assert_eq!(network.rules[2].action, "direct");
        assert_eq!(network.rules[3].action, "direct");
        assert_eq!(
            merge_route_qr(TEAM_ROUTING, network.clone()).unwrap(),
            network
        );
    }

    #[test]
    fn route_qr_preserves_custom_rules_and_is_repeatable() {
        let mut original = NetworkSettings::default();
        original.rules = builtins().remove(0).rules;
        let qr = r#"[{"remarks":"AdBlock","domain":["full:ad.example.org"],"outboundTag":"block","enabled":true}]"#;
        let result = merge_route_qr(qr, original.clone()).unwrap();
        assert!(!result.dns_blocking);
        assert_eq!(result.rules[1..], original.rules);
        assert_eq!(result.rules[0].action, "block");
        assert_eq!(merge_route_qr(qr, result.clone()).unwrap(), result);
        assert!(merge_route_qr("https://example.org", original.clone()).is_err());
        assert!(merge_route_qr("[]", original).is_err());
    }

    #[test]
    fn shared_route_dns_blocking_is_backward_compatible() {
        let old = json!({
            "schema":"ai-free-vpn.routing.v1",
            "name":"fixture",
            "routingMode":"custom",
            "domainStrategy":"IPIfNonMatch",
            "bypassLan":true,
            "rules":[{"action":"block","domains":["full:ads.example"]}]
        });
        assert!(
            !parse(&old.to_string(), NetworkSettings::default())
                .unwrap()
                .dns_blocking
        );
        let mut shared = old;
        shared["dnsBlocking"] = json!(true);
        assert!(
            parse(&shared.to_string(), NetworkSettings::default())
                .unwrap()
                .dns_blocking
        );
    }

    #[test]
    fn built_in_regions_are_valid_and_do_not_use_missing_geosite_categories() {
        for preset in builtins() {
            let mut network = NetworkSettings::default();
            network.rules = preset.rules;
            network.domain_strategy = preset.domain_strategy;
            crate::network::validate(&network).unwrap();
        }
        assert_eq!(builtins().len(), 1);
        assert_eq!(builtins()[0].name, "region:cn");
    }
    #[test]
    #[ignore = "Explicit public template/GeoData download and isolated official-core config validation"]
    fn public_regional_templates_pass_official_core_validation() {
        use std::process::{Command, Stdio};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let directory =
            std::env::temp_dir().join(format!("opengodai-routing-review-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        for country in ["cn"] {
            let text = reqwest::blocking::get(format!(
                "https://raw.githubusercontent.com/YuanDevTeam/Routing/main/{country}.json"
            ))
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .unwrap();
            let network = prepare_template(
                &text,
                NetworkSettings::default(),
                &directory,
                &Download::begin().unwrap(),
            )
            .unwrap();
            let mut config =
                crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
            crate::network::apply(&mut config, &network);
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            {
                let mut tun =
                    crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), true);
                crate::network::apply(&mut tun, &network);
                crate::helper::validate_owned_tun(&serde_json::to_vec(&tun).unwrap()).unwrap();
            }
            let assets = crate::routing_assets::prepare(
                &directory,
                &root.join("artifacts/core/xray"),
                &config,
                &directory.join("runtime"),
            )
            .unwrap();
            let file = directory.join(format!("{country}.json"));
            std::fs::write(&file, serde_json::to_vec(&config).unwrap()).unwrap();
            let result = Command::new(root.join("artifacts/core/xray"))
                .args(["run", "-test", "-config"])
                .arg(&file)
                .env("XRAY_LOCATION_ASSET", assets)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{country}: {}",
                String::from_utf8_lossy(&result.stderr)
            );
            println!(
                "{country}: {} compact rules, official core validated",
                network.rules.len()
            );
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn a_change_that_a_connection_overtook_is_named_and_not_saved() {
        let root = std::env::temp_dir().join(format!("freevpn-overtaken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let engine = std::sync::Arc::new(std::sync::Mutex::new(
            crate::engine::Engine::new(root.join("no-resource"), root.clone()).unwrap(),
        ));
        let (original, _) = editable(&engine).unwrap();
        let mut changed = original.clone();
        changed.mtu = 1400;
        engine.lock().unwrap().pretend("connected");
        let answer = commit(&engine, &original, changed.clone()).err().unwrap();
        assert!(answer.starts_with("下载期间已开始连接") && crate::preferences::known(&answer));
        engine.lock().unwrap().pretend("disconnected");
        let snapshot = commit(&engine, &original, changed.clone()).unwrap();
        assert_eq!(snapshot.network.mtu, 1400);
        changed.mtu = 1300;
        let answer = commit(&engine, &original, changed).err().unwrap();
        assert_eq!(answer, "E_CHANGED");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn validates_import_and_keeps_dns() {
        let mut s = NetworkSettings::default();
        s.dns_server = "9.9.9.9".into();
        let n = parse(
            r#"{"rules":[{"domain":["domain:example.com"],"outboundTag":"direct"}]}"#,
            s,
        )
        .unwrap();
        assert_eq!(n.dns_server, "9.9.9.9");
        assert_eq!(n.rules[0].action, "direct");
    }
    #[test]
    fn unsupported_fields_never_silently_disappear() {
        assert!(parse(r#"{"rules":[{"inboundTag":["vpn-in"],"domain":["example.com"],"outboundTag":"proxy"}]}"#,NetworkSettings::default()).is_err());
        assert!(parse(r#"{"rules":[{"inboundTag":["vpn-in","proxy-in"],"domain":["example.com"],"outboundTag":"proxy"}]}"#,NetworkSettings::default()).is_ok());
        assert!(
            parse(
                r#"{"rules":[{"source":["10.0.0.1"],"outboundTag":"proxy"}]}"#,
                NetworkSettings::default()
            )
            .is_err()
        );
    }
}
