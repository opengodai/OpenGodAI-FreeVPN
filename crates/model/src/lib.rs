use serde::{Deserialize, Serialize};
pub mod backup;
pub mod capabilities;
pub mod connection;
pub mod diagnostics;
pub mod geodata;
pub mod node_code;
pub mod node_list;
pub mod regions;
pub mod traffic;
pub mod virtual_device;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub full_config: bool,
    /// Stands for every plain line of one subscription; the core picks the line while connected.
    #[serde(default)]
    pub automatic: bool,
    pub id: String,
    pub name: String,
    pub city: String,
    pub country: String,
    pub protocol: String,
    pub transport: String,
}

/// The node traffic leaves through, reached by way of the selected one.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct FinalExit {
    pub id: String,
    pub name: String,
    /// False once the node is gone. Nothing connects until another one is chosen.
    pub available: bool,
    /// The selected node leads to it. False when that node already is the exit.
    pub behind: bool,
    /// The selected node cannot lead to it. Nothing connects with these two.
    pub unfit: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    #[serde(default)]
    pub capabilities: capabilities::Capabilities,
    #[serde(default)]
    pub operation: connection::Operation,
    #[serde(default)]
    pub traffic: traffic::Traffic,
    #[serde(default)]
    pub guard_active: bool,
    #[serde(default)]
    pub recovery_pending: bool,
    #[serde(default)]
    pub elapsed_seconds: u64,
    pub profiles: Vec<ProfileSummary>,
    pub selected_id: Option<String>,
    #[serde(default)]
    pub final_exit: Option<FinalExit>,
    pub state: String,
    pub mode: String,
    pub error: Option<String>,
    pub core_version: String,
    pub platform: String,
    #[serde(default)]
    pub network: NetworkSettings,
}

impl Snapshot {
    /// The guard keeps the network closed: after a crash, or while the line comes back. Only the
    /// person releases it. Choosing another node or another exit must not do that on the way.
    pub fn held(&self) -> bool {
        let interrupted = self.mode == "tun" && self.network.kill_switch && self.recovery_pending;
        match self.state.as_str() {
            "blocked" | "reconnecting" => self.guard_active || self.network.kill_switch,
            "disconnected" | "error" => interrupted,
            _ => false,
        }
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;
    #[test]
    fn the_guard_is_held_after_a_crash_and_while_the_line_comes_back() {
        let of = |state: &str, guard: bool, pending: bool, wanted: bool| Snapshot {
            state: state.into(),
            guard_active: guard,
            recovery_pending: pending,
            network: NetworkSettings {
                kill_switch: wanted,
                ..Default::default()
            },
            ..Default::default()
        };
        for held in [
            of("blocked", true, false, true),
            of("reconnecting", true, false, true),
            of("blocked", true, false, false),
            of("error", false, true, true),
            of("disconnected", false, true, true),
        ] {
            assert!(held.held(), "{}", held.state);
        }
        for free in [
            of("connected", true, true, true),
            of("connecting", true, true, true),
            of("disconnected", false, false, true),
            of("error", false, true, false),
            of("reconnecting", false, false, false),
        ] {
            assert!(!free.held(), "{}", free.state);
        }
        let mut proxy = of("error", false, true, true);
        proxy.mode = "socks".into();
        assert!(!proxy.held());
    }
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            capabilities: Default::default(),
            operation: Default::default(),
            traffic: Default::default(),
            guard_active: false,
            recovery_pending: false,
            elapsed_seconds: 0,
            profiles: vec![],
            selected_id: None,
            final_exit: None,
            state: "disconnected".into(),
            mode: "tun".into(),
            error: None,
            core_version: "尚未读取".into(),
            platform: String::new(),
            network: NetworkSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RouteRule {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_revision: Option<String>,
    pub name: String,
    pub domains: Vec<String>,
    pub ips: Vec<String>,
    pub port: String,
    pub network: String,
    pub action: String,
    pub enabled: bool,
}
impl Default for RouteRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            team_revision: None,
            domains: vec![],
            ips: vec![],
            port: String::new(),
            network: String::new(),
            action: "proxy".into(),
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RoutingAsset {
    pub file: String,
    pub sha256: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub kill_switch: bool,
    pub auto_reconnect: bool,
    pub finance_bypass: bool,
    pub bypass_add: Vec<String>,
    pub bypass_remove: Vec<String>,
    pub fragmentation: bool,
    pub start_at_login: bool,
    pub auto_connect: bool,
    pub disconnect_on_sleep: bool,
    pub exclude_apns: bool,
    pub routing_mode: String,
    pub bypass_lan: bool,
    /// Reject DNS lookups for the initial unconditional domain-block rules.
    pub dns_blocking: bool,
    pub dns_server: String,
    pub direct_dns_server: Option<String>,
    pub routing_assets: Vec<RoutingAsset>,
    pub dns_strategy: String,
    pub ipv6: bool,
    pub mtu: u16,
    pub socks_port: u16,
    pub sniffing: bool,
    pub domain_strategy: String,
    pub rules: Vec<RouteRule>,
}
impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            kill_switch: false,
            auto_reconnect: false,
            finance_bypass: false,
            bypass_add: vec![],
            bypass_remove: vec![],
            fragmentation: false,
            start_at_login: false,
            auto_connect: false,
            disconnect_on_sleep: false,
            exclude_apns: false,
            routing_mode: "global".into(),
            bypass_lan: true,
            dns_blocking: false,
            dns_server: "https://1.1.1.1/dns-query".into(),
            direct_dns_server: None,
            routing_assets: vec![],
            dns_strategy: "UseIP".into(),
            ipv6: true,
            mtu: 1500,
            socks_port: 10880,
            sniffing: true,
            domain_strategy: "AsIs".into(),
            rules: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VirtualProfile {
    pub device: String,
    pub model: String,
    pub os: String,
    pub os_version: String,
    pub browser_identity: String,
    pub locale: String,
    pub timezone: String,
    pub location_enabled: bool,
    pub latitude: f64,
    pub longitude: f64,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}
impl Default for VirtualProfile {
    fn default() -> Self {
        Self {
            device: "desktop".into(),
            model: "Desktop".into(),
            os: "macos".into(),
            os_version: "26.0".into(),
            browser_identity: "chrome".into(),
            locale: "en-US".into(),
            timezone: "Australia/Perth".into(),
            location_enabled: false,
            latitude: -31.9523,
            longitude: 115.8613,
            width: 1440,
            height: 900,
            scale: 1.,
        }
    }
}
