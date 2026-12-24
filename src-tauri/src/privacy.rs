//! Client privacy boundary: no persistent connection, traffic, DNS or event history.
use std::path::Path;

pub(crate) struct TransientInput(Option<std::path::PathBuf>);
impl TransientInput {
    pub(crate) fn new(path: &Path) -> Self {
        Self(Some(path.to_owned()))
    }
    pub(crate) fn retain(mut self) {
        self.0.take();
    }
}
impl Drop for TransientInput {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Give the local core a read-only handle. No named plaintext input should
/// remain while the proxy runs, including when its supervisor exits abruptly.
pub(crate) fn take_input(path: &Path) -> std::io::Result<std::fs::File> {
    let input = std::fs::File::open(path)?;
    std::fs::remove_file(path)?;
    Ok(input)
}

/// Decrypted inputs are transient. The supervisor owns a separate protected
/// snapshot, so orphaned GUI inputs are unnecessary after restart/disconnect.
pub(crate) fn purge_runtime_configs(root: &Path) -> Result<(), String> {
    let entries = match std::fs::read_dir(root.join("runtime")) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("E_PRIVACY_RUNTIME".into()),
    };
    for entry in entries {
        let entry = entry.map_err(|_| "E_PRIVACY_RUNTIME")?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let generated = ["config-", "validate-"]
            .iter()
            .find_map(|kind| name.strip_prefix(kind))
            .and_then(|v| v.strip_suffix(".json"))
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
        // Up to 0.1.18 every check used the same name.
        if generated || name == "validate.json" {
            match std::fs::remove_file(entry.path()) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(_) => return Err("E_PRIVACY_RUNTIME".into()),
            }
        }
    }
    Ok(())
}

/// Remove only known leftovers of older versions: log files, and a core input with node data in
/// the clear. Never touch a stored configuration or a recovery journal.
/// remove_file unlinks a symlink itself, so migration cannot follow it outside root.
pub(crate) fn purge_legacy(root: &Path) -> Result<(), String> {
    for relative in [
        "runtime/core.log",
        "runtime/config.json",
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
    fn detached_config_is_readable_only_through_the_owned_handle() {
        use std::io::Read;
        let root = std::env::temp_dir().join(format!("opengodai-stdin-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("config-1.json");
        crate::private_fs::private_write(&path, b"temporary").unwrap();
        let mut input = take_input(&path).unwrap();
        assert!(std::fs::File::open(&path).is_err());
        let mut data = Vec::new();
        input.read_to_end(&mut data).unwrap();
        assert_eq!(data, b"temporary");
        drop(input);
        assert!(!path.exists());
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn transient_inputs_are_removed_without_touching_recovery_or_address_cache() {
        let root = std::env::temp_dir().join(format!("opengodai-transient-{}", std::process::id()));
        let runtime = root.join("runtime");
        std::fs::create_dir_all(&runtime).unwrap();
        for name in [
            "config-1.json",
            "validate-0.json",
            "validate.json",
            "ready.json",
            "endpoint-cache.json",
            "network-guard.json",
            "config-user.json",
        ] {
            std::fs::write(runtime.join(name), b"fixture").unwrap();
        }
        let path = runtime.join("config-2.json");
        std::fs::write(&path, b"temporary").unwrap();
        {
            let _guard = TransientInput::new(&path);
        }
        assert!(!path.exists());
        purge_runtime_configs(&root).unwrap();
        assert!(!runtime.join("config-1.json").exists());
        assert!(!runtime.join("validate-0.json").exists());
        assert!(!runtime.join("validate.json").exists());
        for name in [
            "ready.json",
            "endpoint-cache.json",
            "network-guard.json",
            "config-user.json",
        ] {
            assert!(runtime.join(name).exists());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn migration_removes_history_but_preserves_configuration_and_recovery() {
        let root = std::env::temp_dir().join(format!("opengodai-privacy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir(root.join("runtime")).unwrap();
        for file in [
            "runtime/core.log",
            "runtime/config.json",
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
        let settings: ai_free_vpn_model::NetworkSettings =
            serde_json::from_value(serde_json::json!({"logLevel":"debug"})).unwrap();
        assert!(
            serde_json::to_value(&settings)
                .unwrap()
                .get("logLevel")
                .is_none()
        );
        crate::network::apply(&mut config, &settings);
        assert_eq!(config["log"], serde_json::json!({"loglevel":"none"}));
        let root = std::env::temp_dir().join(format!("opengodai-policy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        purge_legacy(&root).unwrap();
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        std::fs::remove_dir(root).unwrap();
    }
}
