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
    /// The person chose this name; a subscription update keeps it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) renamed: bool,
}
impl Profile {
    /// Versions before 0.1.19 did not record a rename. The imported name still tells.
    pub(super) fn keeps_name(&self) -> bool {
        self.renamed
            || self.import_metadata.as_ref().is_some_and(|import| {
                import["name"].as_str().is_some_and(|given| {
                    let given = given.trim();
                    !given.is_empty()
                        && given.chars().take(120).collect::<String>() != self.summary.name
                })
            })
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Store {
    pub(super) profiles: Vec<Profile>,
    pub(super) selected: Option<String>,
    pub(super) mode: String,
}

/// A coded name such as `NZL-AKL-A1` states its own country and site. Plain names keep the
/// three older hints. The result is a label for the flag and the map, never an exit address.
fn location(name: &str) -> (&str, &'static str) {
    if let Some(found) = ai_free_vpn_model::node_code::locate(name) {
        found
    } else if name.contains("AKL") {
        ("奥克兰", "NZ")
    } else if name.contains("IAD") {
        ("阿什本", "US")
    } else if name.contains("LAX") {
        ("洛杉矶", "US")
    } else {
        ("自定义节点", "VPN")
    }
}

/// A coded name states the location, also for nodes saved before such names were understood and
/// for nodes renamed later. The stored profile is not rewritten.
pub(super) fn presented(summary: &ProfileSummary) -> ProfileSummary {
    let mut summary = summary.clone();
    if !summary.full_config {
        let located = ai_free_vpn_model::node_code::locate(&summary.name)
            .map(|(city, country)| (city.to_owned(), country));
        if let Some((city, country)) = located {
            summary.city = city;
            summary.country = country.into();
        }
    }
    summary
}

/// The node chosen when nothing is selected or the selection is gone. A person picks automatic
/// selection themselves; it is the default only when no single line is left.
pub(super) fn first_choice(profiles: &[Profile]) -> Option<String> {
    profiles
        .iter()
        .find(|p| !p.summary.automatic)
        .or_else(|| profiles.first())
        .map(|p| p.summary.id.clone())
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
    let id = crate::digest::hash(&encoded)[..16].to_string();
    let name = name.trim();
    let (city, country) = location(name);
    Ok(Profile {
        summary: ProfileSummary {
            group: String::new(),
            full_config: false,
            automatic: false,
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
        renamed: false,
    })
}

pub(super) fn full_profile(name: &str, source: &Value) -> Result<Profile, String> {
    let primary = crate::full_config::primary(source)?;
    let id = format!(
        "full-{}",
        crate::digest::hash(&serde_json::to_vec(source).map_err(|_| "配置无法序列化")?)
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
            automatic: false,
        },
        outbound: primary,
        import_metadata: None,
        subscription_id: None,
        full_config: Some(source.clone()),
        renamed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::{presented, profile};
    use serde_json::json;

    #[test]
    fn coded_names_locate_new_and_stored_profiles() {
        let outbound = json!({"protocol":"vless","settings":{"vnext":[{"address":"203.0.113.10","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"raw","security":"none"}});
        let located = |name: &str| {
            let summary = profile(name, outbound.clone()).unwrap().summary;
            (summary.city, summary.country)
        };
        assert_eq!(located("AUS-SYD-A1-Example"), ("悉尼".into(), "AU".into()));
        assert_eq!(located("tcp-GBR-LHR-A1"), ("伦敦".into(), "GB".into()));
        assert_eq!(located("DEU-XYZ-A1"), ("XYZ".into(), "DE".into()));
        // Plain names keep the older hints and the placeholder.
        assert_eq!(located("Home AKL"), ("奥克兰".into(), "NZ".into()));
        assert_eq!(located("My node"), ("自定义节点".into(), "VPN".into()));
        assert_eq!(located("XXX-SYD-A1"), ("自定义节点".into(), "VPN".into()));

        // A node saved earlier under the placeholder is presented by its coded name.
        let mut stored = profile("My node", outbound.clone()).unwrap().summary;
        assert_eq!(presented(&stored), stored);
        stored.name = "USA-IAD-A1".into();
        let shown = presented(&stored);
        assert_eq!(
            (shown.city.as_str(), shown.country.as_str()),
            ("阿什本", "US")
        );
        assert_eq!(
            (shown.id, shown.name),
            (stored.id.clone(), stored.name.clone())
        );
        // A later name that states another place moves the label with it.
        let mut renamed = profile("AUS-SYD-A1", outbound.clone()).unwrap().summary;
        renamed.name = "NZL-AKL-B1".into();
        assert_eq!(presented(&renamed).country, "NZ");
        // Complete configurations hold several nodes and keep their own label.
        stored.full_config = true;
        assert_eq!(presented(&stored), stored);
    }
}
