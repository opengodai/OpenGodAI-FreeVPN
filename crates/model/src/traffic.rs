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
