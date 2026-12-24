//! Imported routing data, as the interface shows it.
use serde::{Deserialize, Serialize};

/// What a running download is doing.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    /// Empty while nothing runs, then `download`, and `verify` once every file has arrived.
    pub phase: String,
    /// The file on its way, counted from one, and how many there are.
    pub file: usize,
    pub files: usize,
    pub received: u64,
    /// Unknown when the server does not say.
    pub total: Option<u64>,
    pub bytes_per_second: f64,
}
/// One imported file.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub name: String,
    pub host: String,
    /// None while the file is not on this device.
    pub bytes: Option<u64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GeoData {
    pub items: Vec<Item>,
    /// Positions of the switched-on rules that need a file this device does not have.
    pub waiting: Vec<usize>,
    pub progress: Progress,
}
