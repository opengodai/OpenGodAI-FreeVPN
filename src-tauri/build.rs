use std::{env, process::Command};
fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
fn main() {
    for name in [
        "OPENGODAI_BUILD_ID",
        "OPENGODAI_SOURCE_COMMIT",
        "OPENGODAI_BUILD_PROFILE",
        "SOURCE_DATE_EPOCH",
        "OPENGODAI_SIGNED_CORE_SHA256",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=../.git/HEAD");
    println!("cargo:rerun-if-changed=../.git/refs/heads/main");
    println!("cargo:rerun-if-changed=ipc/commands.json");
    println!("cargo:rerun-if-changed=../upstream/core-pins.json");
    let revision = env::var("OPENGODAI_SOURCE_COMMIT")
        .ok()
        .or_else(|| git(&["rev-parse", "HEAD"]))
        .unwrap_or_else(|| "unknown".into());
    let profile = env::var("OPENGODAI_BUILD_PROFILE").unwrap_or_else(|_| "development".into());
    assert!(
        ["development", "formal"].contains(&profile.as_str()),
        "Unknown build profile"
    );
    if profile == "formal"
        && ["macos", "windows"]
            .contains(&env::var("CARGO_CFG_TARGET_OS").unwrap_or_default().as_str())
    {
        let hash = env::var("OPENGODAI_SIGNED_CORE_SHA256")
            .expect("Formal native builds require a verified signed-core digest");
        assert!(
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
            "Invalid signed-core digest"
        );
        println!("cargo:rustc-env=OPENGODAI_SIGNED_CORE_SHA256={hash}");
    }
    let dirty = git(&["status", "--porcelain"]).is_some_and(|v| !v.is_empty());
    let id = env::var("OPENGODAI_BUILD_ID").unwrap_or_else(|_| {
        format!(
            "{}+{}{}",
            env::var("CARGO_PKG_VERSION").unwrap(),
            &revision[..revision.len().min(12)],
            if dirty { ".dirty" } else { "" }
        )
    });
    assert!(
        id.len() <= 160
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+_-".contains(&c)),
        "Invalid build ID"
    );
    let epoch = env::var("SOURCE_DATE_EPOCH")
        .ok()
        .or_else(|| git(&["show", "-s", "--format=%ct", "HEAD"]))
        .unwrap_or_else(|| "0".into());
    for (name, value) in [
        ("OPENGODAI_BUILD_ID", id),
        ("OPENGODAI_SOURCE_COMMIT", revision),
        ("OPENGODAI_BUILD_PROFILE", profile),
        ("OPENGODAI_BUILD_EPOCH", epoch),
    ] {
        println!("cargo:rustc-env={name}={value}");
    }
    let names: Vec<String> =
        serde_json::from_str(include_str!("ipc/commands.json")).expect("IPC contract");
    let names: &'static [&'static str] = Box::leak(
        names
            .into_iter()
            .map(|n| &*Box::leak(n.into_boxed_str()))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(names)),
    )
    .expect("Tauri build and IPC permissions");
}
