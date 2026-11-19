//! Explicit integration fixture for an isolated OS credential-service session.
//! No GUI, VPN engine, user profiles, or network connections are started.
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn main() {
    eprintln!("Use the native Android instrumentation fixture on mobile platforms.");
    std::process::exit(2);
}
#[path = "../src/private_fs.rs"]
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod private_fs;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod engine {
    pub use crate::private_fs::private_write;
}
#[path = "../src/secure_store.rs"]
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
mod secure_store;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("OPENGODAI_CREDENTIAL_PROBE").as_deref() != Ok("isolated") {
        return Err("E_EXPLICIT_ISOLATED_FIXTURE_REQUIRED".into());
    }
    if let Some(path) = std::env::args_os().nth(1) {
        let root = std::path::PathBuf::from(path);
        if root.parent() != Some(std::env::temp_dir().as_path())
            || !root.file_name().is_some_and(|n| {
                n.to_string_lossy()
                    .starts_with("opengodai-native-credential-")
            })
        {
            return Err("E_FIXTURE_PATH".into());
        }
        let record =
            secure_store::read(&root, "profiles.json", 4096)?.ok_or("missing restart fixture")?;
        let value: serde_json::Value = serde_json::from_slice(&record.bytes)?;
        assert_eq!(value["profiles"][0]["testCredential"], "synthetic-secret");
        println!("Fresh-process OS credential reload passed.");
        return Ok(());
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "opengodai-native-credential-{}-{nonce}",
        std::process::id()
    ));
    private_fs::private_dir(&root)?;
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let original = br#"{"profiles":[{"testCredential":"synthetic-secret"}]}"#;
        private_fs::private_write(&root.join("profiles.json"), original)?;
        let legacy = secure_store::read(&root, "profiles.json", 4096)?.ok_or("missing fixture")?;
        let _: serde_json::Value = serde_json::from_slice(&legacy.bytes)?;
        secure_store::migrate(&root, "profiles.json", &legacy)?;
        secure_store::finish_migration(&root)?;
        let record =
            secure_store::read(&root, "profiles.json", 4096)?.ok_or("missing ciphertext")?;
        assert_eq!(record.bytes.as_slice(), original);
        let status = std::process::Command::new(std::env::current_exe()?)
            .arg(&root)
            .status()?;
        assert!(status.success());
        let ciphertext = std::fs::read(root.join("profiles.json"))?;
        assert!(
            !ciphertext
                .windows(b"synthetic-secret".len())
                .any(|w| w == b"synthetic-secret")
        );
        private_fs::private_write(&root.join("sources.json"), &ciphertext)?;
        assert!(secure_store::read(&root, "sources.json", 4096).is_err());
        println!(
            "Native credential service: migration, encrypted round trip and context authentication passed."
        );
        Ok(())
    })();
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    {
        if let Ok(id) = secure_store::account(&root) {
            let _ =
                keyring::Entry::new(secure_store::SERVICE, &id).and_then(|e| e.delete_credential());
        }
    }
    let _ = std::fs::remove_dir_all(root);
    result
}
