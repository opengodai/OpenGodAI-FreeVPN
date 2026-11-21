use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Operation {
    pub request_id: u64,
    pub phase: String,
    pub target_id: Option<String>,
    pub error_code: Option<String>,
    pub verified: bool,
}
impl Operation {
    pub fn active(&self) -> bool {
        matches!(
            self.phase.as_str(),
            "queued" | "disconnecting" | "connecting" | "verifying"
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NodeProbe {
    #[serde(default)]
    pub measured_at_ms: u64,
    #[serde(default)]
    pub method: String,
    pub id: String,
    pub latency_ms: Option<f64>,
    pub error_code: Option<String>,
}
