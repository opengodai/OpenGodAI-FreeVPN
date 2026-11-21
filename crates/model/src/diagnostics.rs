use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LatencyReading {
    #[serde(default)]
    pub measured_at_ms: u64,
    #[serde(default)]
    pub method: String,
    pub latency_ms: Option<f64>,
    pub error_code: Option<String>,
    pub profile_id: String,
    pub connection_mode: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IpInfo {
    pub ip: String,
    pub family: String,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub asn: Option<String>,
    pub isp: Option<String>,
    pub organisation: Option<String>,
    pub network_type: Option<String>,
    pub hostname: Option<String>,
    pub hosting: Option<bool>,
    pub proxy: Option<bool>,
    pub vpn: Option<bool>,
    pub tor: Option<bool>,
    pub compromised: Option<bool>,
    pub anonymous: Option<bool>,
    pub risk_score: Option<u8>,
    pub confidence: Option<u8>,
    pub provider_updated_at: Option<String>,
    pub observed_at: u64,
    pub risk_queried_at: Option<u64>,
    pub risk_cached: bool,
    pub ip_source: String,
    pub risk_source: String,
    /// The Cloudflare edge serving the query, not the proxy server's data center.
    pub cloudflare_edge: Option<String>,
    pub connection_mode: String,
    pub profile_id: String,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpeedResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub download_bytes: u64,
    pub upload_bytes: u64,
    pub requested_mb: u32,
    pub started_at: u64,
    pub completed_at: u64,
    pub source: String,
    pub connection_mode: String,
    pub profile_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpeedProgress {
    pub id: u64,
    pub phase: String,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub current_mbps: Option<f64>,
    pub elapsed_ms: u64,
    pub error: Option<String>,
    pub result: Option<SpeedResult>,
}
impl Default for SpeedProgress {
    fn default() -> Self {
        Self {
            id: 0,
            phase: "idle".into(),
            completed_bytes: 0,
            total_bytes: 0,
            current_mbps: None,
            elapsed_ms: 0,
            error: None,
            result: None,
        }
    }
}
