//! Client privacy boundary: no persistent connection, traffic, DNS or event history.
use std::path::Path;

/// Remove only known historical log files, never configuration or recovery journals.
/// remove_file unlinks a symlink itself, so migration cannot follow it outside root.
pub(crate) fn purge_legacy(root: &Path) -> Result<(), String> {
    for relative in [
        "runtime/core.log",
        "traffic-history.json",
        "traffic-active.json",
    ] {
        match std::fs::remove_file(root.join(relative)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("E_PRIVACY_MIGRATION".into()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_removes_history_but_preserves_configuration_and_recovery() {
        let root = std::env::temp_dir().join(format!("opengodai-privacy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir(root.join("runtime")).unwrap();
        for file in [
            "runtime/core.log",
            "traffic-history.json",
            "traffic-active.json",
            "profiles.json",
            "runtime/ready.json",
        ] {
            std::fs::write(root.join(file), "private").unwrap();
        }
        purge_legacy(&root).unwrap();
        purge_legacy(&root).unwrap();
        assert!(root.join("profiles.json").exists());
        assert!(root.join("runtime/ready.json").exists());
        assert!(!root.join("runtime/core.log").exists());
        assert!(!root.join("traffic-history.json").exists());
        assert!(!root.join("traffic-active.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod config_tests {
    use super::*;
    #[test]
    fn imported_logging_cannot_enable_history_or_file_output() {
        let mut config = serde_json::json!({"log":{"access":"/tmp/private-access.log","error":"/tmp/private-error.log","dnsLog":true,"loglevel":"debug"},"inbounds":[{"protocol":"socks","settings":{}}],"outbounds":[]});
        let mut settings = ai_free_vpn_model::NetworkSettings::default();
        settings.log_level = "debug".into(); // Legacy preferences must not re-enable logging.
        crate::network::apply(&mut config, &settings);
        assert_eq!(config["log"], serde_json::json!({"loglevel":"none"}));
        let root = std::env::temp_dir().join(format!("opengodai-policy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        purge_legacy(&root).unwrap();
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        std::fs::remove_dir(root).unwrap();
    }
}
