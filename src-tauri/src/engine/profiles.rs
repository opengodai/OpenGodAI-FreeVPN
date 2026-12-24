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
        self.renamed || self.given_name() != self.summary.name
    }
    /// The outbound to run without any other outbound of its source.
    pub(super) fn standalone(&self) -> Result<Value, String> {
        if exit::dependent(self) {
            return Err(exit::CHAINED.into());
        }
        Ok(self.outbound.clone())
    }
    /// The name the provider gave this node, whatever the person calls it.
    fn given_name(&self) -> String {
        self.import_metadata
            .as_ref()
            .and_then(|import| import["name"].as_str())
            .map(str::trim)
            .filter(|given| !given.is_empty())
            .map_or_else(
                || self.summary.name.clone(),
                |given| given.chars().take(120).collect(),
            )
    }
    /// The same line of a subscription after the provider changed its parameters: the only one
    /// that carries the name this node was given.
    pub(super) fn successor<'a>(&self, lines: &'a [Profile]) -> Option<&'a Profile> {
        let name = self.given_name();
        let mut found = lines
            .iter()
            .filter(|line| !line.summary.automatic && line.given_name() == name);
        found.next().filter(|_| found.next().is_none())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Store {
    pub(super) profiles: Vec<Profile>,
    pub(super) selected: Option<String>,
    /// The node behind the selected one. A missing node stays recorded, so that its loss is
    /// noticed instead of traffic leaving somewhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) exit: Option<exit::Exit>,
    pub(super) mode: String,
}
impl Store {
    pub(super) fn node(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.summary.id == id)
    }
    /// What a connection is made of now: the choice, the node or the lines of its pool, and the
    /// exit, each with its content.
    pub(super) fn in_use(&self) -> (Option<&str>, Vec<(&str, &Value, Option<&Value>)>) {
        let selected = self.selected.as_deref();
        let entry = selected.and_then(|id| self.node(id));
        let mut nodes = match entry {
            Some(entry) if entry.summary.automatic => auto::lines(self, entry),
            entry => entry.into_iter().collect(),
        };
        // A complete configuration brings its own ways out and does not lead to the exit.
        let used = entry.is_some_and(|entry| !matches!(self.exit_behind(entry), Ok(None)));
        let exit = self.exit.as_ref().filter(|_| used);
        nodes.extend(exit.and_then(|exit| self.node(&exit.id)));
        let nodes = nodes.into_iter().map(|node| {
            let id = node.summary.id.as_str();
            (id, &node.outbound, node.full_config.as_ref())
        });
        (selected, nodes.collect())
    }
    /// The node to put behind `entry`: none when no exit is chosen, when `entry` is the exit, or
    /// when `entry` is a complete configuration, which brings its own ways out.
    pub(super) fn exit_behind(&self, entry: &Profile) -> Result<Option<&Profile>, String> {
        let Some(exit) = self.exit.as_ref().filter(|_| entry.full_config.is_none()) else {
            return Ok(None);
        };
        if exit.id == entry.summary.id {
            return Ok(None);
        }
        let node = self.node(&exit.id).filter(|node| exit::usable(node));
        let node = node.ok_or(exit::GONE)?;
        // Two sources can bring the same server. Behind itself it would only take a detour.
        let same = !entry.summary.automatic && exit::same(node, entry);
        // A pool leaves out the lines that cannot lead there.
        if !same && !entry.summary.automatic && !exit::reaches(entry, node) {
            return Err(exit::UNFIT.into());
        }
        Ok((!same).then_some(node))
    }
}

/// Nodes from a backup, and how many were left out. Every node passes the checks of an import;
/// the core and the privileged helper judge the rest when a connection starts, as always.
pub(super) fn restored(nodes: Value) -> Result<(Store, usize), String> {
    const DAMAGED: &str = "备份内容无效，未修改当前数据";
    let mut store: Store = serde_json::from_value(nodes).map_err(|_| DAMAGED)?;
    if !["tun", "socks"].contains(&store.mode.as_str()) {
        return Err(DAMAGED.into());
    }
    if cfg!(any(target_os = "android", target_os = "ios")) {
        store.mode = "tun".into();
    }
    if store.profiles.iter().any(|p| p.summary.id.is_empty()) {
        return Err(DAMAGED.into());
    }
    // Up to 0.1.18 a source removed without its nodes and added again stored every line twice.
    // The first copy is the one that was selected, renamed, edited and run; the later one belongs
    // to the subscription.
    let mut places = std::collections::HashMap::new();
    let mut lines: Vec<Profile> = Vec::with_capacity(store.profiles.len());
    for line in std::mem::take(&mut store.profiles) {
        if let Some(place) = places.get(&line.summary.id) {
            let first: &mut Profile = &mut lines[*place];
            first.subscription_id = first.subscription_id.take().or(line.subscription_id);
        } else {
            places.insert(line.summary.id.clone(), lines.len());
            lines.push(line);
        }
    }
    store.profiles = lines;
    let before = store.profiles.len();
    store.profiles.retain_mut(|p| {
        let made = match &p.full_config {
            Some(source) if p.summary.full_config && !p.summary.automatic => {
                full_profile(&p.summary.name, source)
            }
            None if !p.summary.full_config => profile(&p.summary.name, p.outbound.clone()),
            _ => return false,
        };
        let Ok(made) = made else { return false };
        // What the interface says about a node is read from its configuration, not from the file.
        p.summary.protocol = made.summary.protocol;
        if !p.summary.automatic {
            p.summary.transport = made.summary.transport;
            p.summary.city = made.summary.city;
            p.summary.country = made.summary.country;
        }
        true
    });
    for p in &mut store.profiles {
        p.summary.name = p.summary.name.chars().take(120).collect();
        p.summary.group = p.summary.group.chars().take(120).collect();
    }
    let unusable = before - store.profiles.len();
    Ok((store, unusable))
}

/// How many nodes of a backup would be left out.
pub(crate) fn unusable(nodes: Value) -> Result<usize, String> {
    restored(nodes).map(|(_, unusable)| unusable)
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
