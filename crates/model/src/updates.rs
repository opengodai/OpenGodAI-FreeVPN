use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Component {
    pub cadence: String,
    pub installed: String,
    pub latest: Option<String>,
    pub last_check: Option<u64>,
    pub last_success: Option<u64>,
    pub next_update: Option<u64>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Updates {
    pub core: Component,
    pub data: Component,
    pub rollback_available: bool,
    pub app_version: String,
}
