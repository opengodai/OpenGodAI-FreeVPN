use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Sample {
    pub time: u64,
    pub upload_bps: f64,
    pub download_bps: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Traffic {
    pub available: bool,
    pub uploaded: u64,
    pub downloaded: u64,
    pub upload_bps: f64,
    pub download_bps: f64,
    pub samples: Vec<Sample>,
    pub error: Option<String>,
    /// Name of the line that carried most of the latest traffic under automatic selection.
    pub active_line: Option<String>,
}
/// What the running connection did so far. Held in memory only and gone when it ends.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub available: bool,
    /// False when the routing can send a connection on without any rule naming it.
    pub complete: bool,
    pub connections: u64,
    pub blocked: u64,
    pub dns_queries: u64,
    pub dns_servers: Vec<String>,
    /// Used rules, the busiest first.
    pub rules: Vec<RuleUse>,
    /// Contacted hosts, the busiest first.
    pub hosts: Vec<HostUse>,
    /// Bytes per way out, the largest first.
    pub policies: Vec<PolicyUse>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct RuleUse {
    /// `rule`, or one of the built-in kinds `lan`, `ipv6` and `final`.
    pub kind: String,
    pub label: String,
    pub policy: String,
    pub count: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct HostUse {
    pub host: String,
    pub policy: String,
    pub count: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PolicyUse {
    pub name: String,
    pub bytes: u64,
}
