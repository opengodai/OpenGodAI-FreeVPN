use crate::{AppState, engine::private_write};
use ai_free_vpn_model::{NetworkSettings, RouteRule, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{Manager, State};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub routing_mode: String,
    pub bypass_lan: bool,
    pub domain_strategy: String,
    pub rules: Vec<RouteRule>,
}
fn load(app: &tauri::AppHandle) -> Result<Vec<Preset>, String> {
    let file = app
        .path()
        .app_data_dir()
        .map_err(|_| "无法读取应用目录")?
        .join("routing-presets.json");
    if !file.exists() {
        return Ok(vec![]);
    }
    let bytes = std::fs::read(file).map_err(|_| "无法读取路由预设")?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("路由预设文件过大".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "路由预设格式无效".into())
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
    load(&app)
}
#[tauri::command]
pub fn save_route_preset(
    app: tauri::AppHandle,
    name: String,
    state: State<'_, AppState>,
) -> Result<Vec<Preset>, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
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
        routing_mode: s.routing_mode,
        bypass_lan: s.bypass_lan,
        domain_strategy: s.domain_strategy,
        rules: s.rules,
    });
    save(&app, &presets)?;
    Ok(presets)
}
#[tauri::command]
pub fn remove_route_preset(app: tauri::AppHandle, name: String) -> Result<Vec<Preset>, String> {
    let mut presets = load(&app)?;
    presets.retain(|p| p.name != name);
    save(&app, &presets)?;
    Ok(presets)
}
#[tauri::command]
pub async fn apply_route_preset(
    app: tauri::AppHandle,
    name: String,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let presets = load(&app)?;
    let preset = presets
        .into_iter()
        .find(|p| p.name == name)
        .ok_or("路由预设不存在")?;
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut e = engine.lock().map_err(|_| "状态锁不可用")?;
        let mut n = e.snapshot().network;
        n.routing_mode = preset.routing_mode;
        n.domain_strategy = preset.domain_strategy;
        n.bypass_lan = preset.bypass_lan;
        n.rules = preset.rules;
        e.save_network(n)?;
        Ok(e.snapshot())
    })
    .await
    .map_err(|_| "路由预设应用失败")?
}
fn parse(text: &str, mut network: NetworkSettings) -> Result<NetworkSettings, String> {
    if text.len() > 1024 * 1024 {
        return Err("路由配置不得超过 1 MB".into());
    }
    let value: Value = serde_json::from_str(text).map_err(|_| "路由 JSON 格式无效")?;
    if value["schema"] == "ai-free-vpn.routing.v1" {
        let preset: Preset = serde_json::from_value(value).map_err(|_| "路由预设格式无效")?;
        network.routing_mode = preset.routing_mode;
        network.bypass_lan = preset.bypass_lan;
        network.domain_strategy = preset.domain_strategy;
        network.rules = preset.rules;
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
        let mut parsed = vec![];
        for r in rules {
            let object = r.as_object().ok_or("路由规则必须为对象")?;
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
#[tauri::command]
pub async fn import_routes_clipboard(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    #[cfg(target_os = "android")]
    let text = super::mobile_call(app, "clipboard", json!({})).await?["text"]
        .as_str()
        .ok_or("剪贴板没有路由配置")?
        .to_owned();
    #[cfg(not(target_os = "android"))]
    let _ = app;
    let engine = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(not(target_os = "android"))]
        let text = arboard::Clipboard::new()
            .map_err(|_| "无法访问剪贴板")?
            .get_text()
            .map_err(|_| "剪贴板没有路由配置")?;
        let mut e = engine.lock().map_err(|_| "状态锁不可用")?;
        let settings = parse(&text, e.snapshot().network)?;
        e.save_network(settings)?;
        Ok(e.snapshot())
    })
    .await
    .map_err(|_| "路由导入任务失败")?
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
    let value = json!({"schema":"ai-free-vpn.routing.v1","name":"Shared routing","routingMode":n.routing_mode,"domainStrategy":n.domain_strategy,"bypassLan":n.bypass_lan,"rules":n.rules});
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
