//! Native-reported platform abilities. Missing/unknown data is fail-closed.
use crate::NetworkSettings;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Capabilities {
    pub supports_tun: bool,
    pub supports_kill_switch: bool,
    pub supports_always_on: bool,
    pub supports_background_reconnect: bool,
    pub supports_auto_connect: bool,
    pub supports_start_at_login: bool,
    pub supports_disconnect_on_sleep: bool,
    pub supports_component_update: bool,
    pub supports_app_update: bool,
}
impl Capabilities {
    pub fn for_mode(mut self, mode: &str) -> Self {
        if mode == "socks" {
            self.supports_kill_switch = false;
            self.supports_background_reconnect = false;
            self.supports_always_on = false;
        } else if mode != "tun" {
            return Self::default();
        }
        self
    }
    pub fn for_platform(platform: &str) -> Self {
        let mac = platform == "macos";
        let android = platform == "android";
        let linux = platform == "linux";
        let desktop = mac || linux || platform == "windows";
        Self {
            supports_tun: desktop || android,
            supports_kill_switch: mac,
            supports_always_on: android,
            supports_background_reconnect: desktop || android,
            supports_auto_connect: desktop || android,
            supports_start_at_login: mac,
            supports_disconnect_on_sleep: mac,
            supports_component_update: false,
            supports_app_update: desktop || android,
        }
    }
    pub fn validate_network(&self, settings: &NetworkSettings) -> Result<(), String> {
        for (requested, supported, code) in [
            (
                settings.kill_switch,
                self.supports_kill_switch,
                "E_CAPABILITY_KILL_SWITCH",
            ),
            (
                settings.auto_reconnect,
                self.supports_background_reconnect,
                "E_CAPABILITY_RECONNECT",
            ),
            (
                settings.auto_connect,
                self.supports_auto_connect,
                "E_CAPABILITY_AUTO_CONNECT",
            ),
            (
                settings.start_at_login,
                self.supports_start_at_login,
                "E_CAPABILITY_LOGIN",
            ),
            (
                settings.disconnect_on_sleep,
                self.supports_disconnect_on_sleep,
                "E_CAPABILITY_SLEEP",
            ),
        ] {
            if requested && !supported {
                return Err(code.into());
            }
        }
        Ok(())
    }
    /// Old versions exposed desktop controls even where there was no native handler.
    /// Drop only such no-op flags, keeping implemented protection unchanged.
    pub fn normalize_legacy(&self, settings: &mut NetworkSettings) {
        settings.kill_switch &= self.supports_kill_switch;
        settings.auto_reconnect &= self.supports_background_reconnect;
        settings.auto_connect &= self.supports_auto_connect;
        settings.start_at_login &= self.supports_start_at_login;
        settings.disconnect_on_sleep &= self.supports_disconnect_on_sleep;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_and_old_snapshots_never_advertise_protection() {
        assert_eq!(
            Capabilities::for_platform("future-os"),
            Capabilities::default()
        );
        let snapshot: crate::Snapshot = serde_json::from_value(
            serde_json::to_value(crate::Snapshot::default())
                .unwrap()
                .as_object()
                .map(|m| {
                    let mut m = m.clone();
                    m.remove("capabilities");
                    serde_json::Value::Object(m)
                })
                .unwrap(),
        )
        .unwrap();
        assert!(!snapshot.capabilities.supports_kill_switch);
    }
    #[test]
    fn platform_contract_rejects_unsupported_options_and_preserves_mac() {
        let settings = NetworkSettings {
            kill_switch: true,
            auto_reconnect: true,
            auto_connect: true,
            start_at_login: true,
            disconnect_on_sleep: true,
            ..Default::default()
        };
        assert!(
            Capabilities::for_platform("macos")
                .validate_network(&settings)
                .is_ok()
        );
        for platform in ["windows", "linux", "android", "ios"] {
            let caps = Capabilities::for_platform(platform);
            assert!(caps.validate_network(&settings).is_err());
            let mut old = settings.clone();
            caps.normalize_legacy(&mut old);
            assert!(caps.validate_network(&old).is_ok());
            assert!(!old.kill_switch);
        }
        for platform in ["macos", "windows", "linux", "android", "ios"] {
            assert!(!Capabilities::for_platform(platform).supports_component_update);
        }
        assert!(!Capabilities::for_platform("android").supports_component_update);
        assert!(Capabilities::for_platform("android").supports_app_update);
        assert!(Capabilities::for_platform("android").supports_always_on);
        for platform in ["macos", "windows", "linux", "android"] {
            assert!(Capabilities::for_platform(platform).supports_auto_connect);
        }
        assert!(Capabilities::for_platform("linux").supports_background_reconnect);
        assert!(Capabilities::for_platform("windows").supports_background_reconnect);
        assert!(
            !Capabilities::for_platform("windows")
                .for_mode("socks")
                .supports_background_reconnect
        );
        let socks = Capabilities::for_platform("macos").for_mode("socks");
        assert!(!socks.supports_kill_switch);
        assert!(!socks.supports_background_reconnect);
        assert_eq!(
            Capabilities::for_platform("macos").for_mode("unknown"),
            Capabilities::default()
        );
    }
}
