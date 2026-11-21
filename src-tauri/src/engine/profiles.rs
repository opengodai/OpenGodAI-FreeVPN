//! Profile identity, validation and lossless graph preservation.
use super::*;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Profile {
    pub(super) summary: ProfileSummary,
    pub(super) outbound: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) import_metadata: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) subscription_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) full_config: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Store {
    pub(super) profiles: Vec<Profile>,
    pub(super) selected: Option<String>,
    pub(super) mode: String,
}

pub(super) fn profile(name: &str, mut outbound: Value) -> Result<Profile, String> {
    let protocol = outbound["protocol"].as_str().unwrap_or_default().to_owned();
    let protocol_label = match protocol.as_str() {
        "vless" => "VLESS",
        "vmess" => "VMess",
        "trojan" => "Trojan",
        "shadowsocks" => "Shadowsocks",
        "socks" => "SOCKS",
        "http" => "HTTP",
        "wireguard" => "WireGuard",
        _ => return Err("不支持的节点协议；请选择官方 Xray 支持的代理出站".into()),
    };
    let settings = &outbound["settings"];
    if !settings.is_object() {
        return Err("节点缺少 Xray settings 配置".into());
    }
    if protocol == "wireguard" {
        if settings["secretKey"].as_str().is_none_or(str::is_empty)
            || settings["peers"].as_array().is_none_or(|peers| {
                peers.is_empty()
                    || peers.iter().any(|peer| {
                        peer["publicKey"].as_str().is_none_or(str::is_empty)
                            || peer["endpoint"].as_str().is_none_or(str::is_empty)
                    })
            })
        {
            return Err("WireGuard 缺少私钥或有效 peer 配置".into());
        }
    } else {
        let endpoint = if settings["address"].is_string() {
            settings
        } else {
            let key = if ["vless", "vmess"].contains(&protocol.as_str()) {
                "vnext"
            } else {
                "servers"
            };
            let endpoints = settings[key].as_array().ok_or("节点缺少服务器配置")?;
            if endpoints.len() != 1 {
                return Err("一个节点必须包含一个服务器；请拆分为多个出站".into());
            }
            &endpoints[0]
        };
        if endpoint["address"]
            .as_str()
            .is_none_or(|address| address.trim().is_empty())
            || endpoint["port"]
                .as_u64()
                .is_none_or(|port| port == 0 || port > 65535)
        {
            return Err("节点服务器地址或端口无效".into());
        }
        if ["vless", "vmess"].contains(&protocol.as_str()) {
            let user = if settings["address"].is_string() {
                settings
            } else {
                &endpoint["users"][0]
            };
            if user["id"].as_str().is_none_or(str::is_empty) {
                return Err("节点缺少用户 ID".into());
            }
        }
        if ["trojan", "shadowsocks"].contains(&protocol.as_str())
            && endpoint["password"].as_str().is_none_or(str::is_empty)
        {
            return Err("节点缺少密码".into());
        }
        if protocol == "shadowsocks" && endpoint["method"].as_str().is_none_or(str::is_empty) {
            return Err("Shadowsocks 缺少加密方法".into());
        }
    }
    outbound["tag"] = json!("proxy");
    let encoded = serde_json::to_vec(&outbound).map_err(|_| "配置无法序列化")?;
    let id = format!("{:x}", Sha256::digest(encoded))[..16].to_string();
    let name = name.trim();
    let (city, country) = if name.contains("AKL") {
        ("奥克兰", "NZ")
    } else if name.contains("IAD") {
        ("阿什本", "US")
    } else if name.contains("LAX") {
        ("洛杉矶", "US")
    } else {
        ("自定义节点", "VPN")
    };
    Ok(Profile {
        summary: ProfileSummary {
            group: String::new(),
            full_config: false,
            id,
            name: if name.is_empty() {
                "自定义节点".into()
            } else {
                name.chars().take(120).collect()
            },
            city: city.into(),
            country: country.into(),
            protocol: protocol_label.into(),
            transport: outbound["streamSettings"]["network"]
                .as_str()
                .unwrap_or(if protocol == "wireguard" {
                    "udp"
                } else {
                    "tcp"
                })
                .to_uppercase(),
        },
        outbound,
        import_metadata: None,
        subscription_id: None,
        full_config: None,
    })
}

pub(super) fn full_profile(name: &str, source: &Value) -> Result<Profile, String> {
    let primary = crate::full_config::primary(source)?;
    let id = format!(
        "full-{:x}",
        Sha256::digest(serde_json::to_vec(source).map_err(|_| "配置无法序列化")?)
    );
    Ok(Profile {
        summary: ProfileSummary {
            id,
            name: if name.trim().is_empty() {
                "完整 Xray 配置".into()
            } else {
                name.chars().take(120).collect()
            },
            city: "完整配置".into(),
            country: "VPN".into(),
            protocol: primary["protocol"]
                .as_str()
                .unwrap_or("xray")
                .to_ascii_uppercase(),
            transport: primary["streamSettings"]["network"]
                .as_str()
                .unwrap_or("tcp")
                .to_owned(),
            group: String::new(),
            full_config: true,
        },
        outbound: primary,
        import_metadata: None,
        subscription_id: None,
        full_config: Some(source.clone()),
    })
}
