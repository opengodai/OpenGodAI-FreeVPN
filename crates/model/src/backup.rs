//! What the interface shows about a backup file. Never its content.
use serde::{Deserialize, Serialize};

/// The shortest password a new backup accepts.
pub const PASSWORD: usize = 8;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    /// Unix seconds.
    pub created: u64,
    pub app: String,
    pub platform: String,
    pub nodes: usize,
    pub subscriptions: usize,
    pub rules: usize,
    pub presets: usize,
    /// Nodes whose content is unusable. A restore leaves them out.
    pub left_out: usize,
    /// Switched-on rules whose routing data is not on this device.
    pub waiting: usize,
}

/// What a finished restore leaves to the interface.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    pub snapshot: crate::Snapshot,
    pub language: Option<String>,
    pub theme: Option<String>,
    /// Nodes whose content was unusable.
    pub left_out: usize,
    /// Switched-on rules whose routing data is not on this device. They are not switched off,
    /// which would route differently; nothing connects until the data is there.
    pub waiting: usize,
    /// Starting at login and connecting at the start are set per device. The backup wanted
    /// something else than this device.
    pub kept_start: bool,
}
