//! Application-owned immutable GeoData. Content identities, never arbitrary paths,
//! cross the privileged boundary. Existing active sessions keep their own copies.
use ai_free_vpn_model::RoutingAsset;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    io::Read,
    path::{Path, PathBuf},
};

pub const MAX_ASSET: u64 = 32 * 1024 * 1024;
const MAX_CACHE: u64 = 96 * 1024 * 1024;
static CACHE: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn quota(cache: &Path, name: &str, bytes: usize) -> Result<(), String> {
    let mut total = bytes as u64;
    for item in std::fs::read_dir(cache).map_err(|_| "E_ROUTE_ASSET_STORAGE")? {
        let item = item.map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
        let filename = item.file_name().to_string_lossy().into_owned();
        if valid_name(&filename) && filename != name {
            total =
                total.saturating_add(item.metadata().map_err(|_| "E_ROUTE_ASSET_STORAGE")?.len());
        }
    }
    if total > MAX_CACHE {
        return Err("E_ROUTE_ASSET_QUOTA".into());
    }
    Ok(())
}
pub fn prune(root: &Path, current: &[RoutingAsset]) {
    let Ok(_guard) = CACHE.lock() else { return };
    let mut keep: BTreeSet<_> = current.iter().map(|asset| asset.file.clone()).collect();
    let presets = root.join("routing-presets.json");
    if presets.exists() {
        let Ok(bytes) = read(&presets) else { return };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            return;
        };
        if let Some(rows) = value.as_array() {
            for row in rows {
                if let Some(assets) = row["routingAssets"].as_array() {
                    for asset in assets {
                        if let Some(name) = asset["file"].as_str() {
                            keep.insert(name.into());
                        }
                    }
                }
            }
        } else {
            return;
        }
    }
    for cache in [root.join("routing-data"), root.join("runtime/routing-data")] {
        let Ok(items) = std::fs::read_dir(cache) else {
            continue;
        };
        for item in items.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if valid_name(&name)
                && !keep.contains(&name)
                && item.file_type().is_ok_and(|t| t.is_file())
            {
                let _ = std::fs::remove_file(item.path());
            }
        }
    }
}
pub fn valid_name(name: &str) -> bool {
    name.strip_prefix("route-")
        .and_then(|s| s.strip_suffix(".dat"))
        .is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}
pub fn reference_name(value: &str) -> Option<&str> {
    let value = value.strip_prefix("ext:")?;
    let (name, code) = value.split_once(':')?;
    (valid_name(name)
        && !code.is_empty()
        && code.len() <= 80
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
    .then_some(name)
}
pub fn references(value: &Value) -> BTreeSet<String> {
    fn visit(value: &Value, names: &mut BTreeSet<String>) {
        match value {
            Value::String(s) => {
                if let Some(name) = reference_name(s) {
                    names.insert(name.into());
                }
            }
            Value::Array(a) => {
                for v in a {
                    visit(v, names);
                }
            }
            Value::Object(o) => {
                for v in o.values() {
                    visit(v, names);
                }
            }
            _ => {}
        }
    }
    let mut names = BTreeSet::new();
    visit(value, &mut names);
    names
}
pub fn verify(name: &str, bytes: &[u8]) -> Result<(), String> {
    if !valid_name(name)
        || bytes.is_empty()
        || bytes.len() as u64 > MAX_ASSET
        || name != format!("route-{}.dat", crate::upstream::hash(bytes))
    {
        return Err("E_ROUTE_ASSET_DIGEST".into());
    }
    Ok(())
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(|_| "E_ROUTE_ASSET_MISSING")?
        .take(MAX_ASSET + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "E_ROUTE_ASSET_READ")?;
    if bytes.len() as u64 > MAX_ASSET {
        return Err("E_ROUTE_ASSET_SIZE".into());
    }
    Ok(bytes)
}
fn directory(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    Ok(())
}
pub fn ensure(
    root: &Path,
    assets: &[RoutingAsset],
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let cache = root.join("routing-data");
    directory(&cache)?;
    for asset in assets {
        if asset.file != format!("route-{}.dat", asset.sha256) || !valid_name(&asset.file) {
            return Err("E_ROUTE_ASSET_DIGEST".into());
        }
        let file = cache.join(&asset.file);
        if let Ok(bytes) = read(&file) {
            verify(&asset.file, &bytes)?;
            continue;
        }
        let url = url::Url::parse(&asset.url).map_err(|_| "E_ROUTE_ASSET_URL")?;
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
            return Err("E_ROUTE_ASSET_URL".into());
        }
        let bytes = fetch(&asset.url)?;
        verify(&asset.file, &bytes)?;
        // Serialize cache mutations only after the network transfer completes.
        let _guard = CACHE.lock().map_err(|_| "E_STATE_BUSY")?;
        quota(&cache, &asset.file, bytes.len())?;
        crate::private_fs::private_write(&file, &bytes).map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    Ok(())
}
pub fn install(
    root: &Path,
    assets: &[ai_free_vpn_parser::routing::ResolvedAsset],
) -> Result<(), String> {
    let _guard = CACHE.lock().map_err(|_| "E_STATE_BUSY")?;
    let cache = root.join("routing-data");
    directory(&cache)?;
    for asset in assets {
        verify(&asset.file, &asset.bytes)?;
        quota(&cache, &asset.file, asset.bytes.len())?;
        crate::private_fs::private_write(&cache.join(&asset.file), &asset.bytes)
            .map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    Ok(())
}
pub fn prepare(root: &Path, core: &Path, config: &Value, parent: &Path) -> Result<PathBuf, String> {
    let names = references(config);
    if names.len() > 8 {
        return Err("E_ROUTE_ASSET_MANIFEST".into());
    }
    if names.is_empty() {
        return Ok(core.parent().ok_or("E_CORE")?.to_path_buf());
    }
    let directory_path = parent.join("routing-data");
    directory(&directory_path)?;
    let mut total = 0;
    for name in names {
        let bytes = read(&root.join("routing-data").join(&name))?;
        verify(&name, &bytes)?;
        total += bytes.len();
        if total > 64 * 1024 * 1024 {
            return Err("E_ROUTE_ASSET_SIZE".into());
        }
        crate::private_fs::private_write(&directory_path.join(name), &bytes)
            .map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    #[cfg(not(target_os = "android"))]
    for name in ["geoip.dat", "geosite.dat"] {
        let bytes = read(&core.with_file_name(name))?;
        crate::private_fs::private_write(&directory_path.join(name), &bytes)
            .map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    Ok(directory_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pruning_keeps_current_and_saved_presets_without_touching_other_files() {
        let root = std::env::temp_dir().join(format!(
            "routing-cache-{}-{}",
            std::process::id(),
            crate::http_latency::now_ms()
        ));
        directory(&root.join("routing-data")).unwrap();
        let asset = |bytes: &[u8]| {
            let sha256 = crate::upstream::hash(bytes);
            RoutingAsset {
                file: format!("route-{sha256}.dat"),
                sha256,
                url: "https://example.invalid/data".into(),
            }
        };
        let current = asset(b"current");
        let saved = asset(b"saved");
        let old = asset(b"old");
        for (a, bytes) in [
            (&current, &b"current"[..]),
            (&saved, &b"saved"[..]),
            (&old, &b"old"[..]),
        ] {
            std::fs::write(root.join("routing-data").join(&a.file), bytes).unwrap();
        }
        std::fs::write(root.join("routing-data/keep.txt"), b"unrelated").unwrap();
        std::fs::write(
            root.join("routing-presets.json"),
            serde_json::to_vec(&serde_json::json!([{"routingAssets":[saved]}])).unwrap(),
        )
        .unwrap();
        prune(&root, &[current.clone()]);
        assert!(root.join("routing-data").join(&current.file).exists());
        assert!(root.join("routing-data").join(saved.file).exists());
        assert!(!root.join("routing-data").join(old.file).exists());
        assert!(root.join("routing-data/keep.txt").exists());
        ensure(&root, &[current], &|_| {
            panic!("verified data must be reused")
        })
        .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn only_hash_addressed_data_can_cross_the_boundary() {
        let bytes = b"test data";
        let name = format!("route-{}.dat", crate::upstream::hash(bytes));
        assert!(verify(&name, bytes).is_ok());
        assert!(verify(&name, b"modified").is_err());
        assert_eq!(
            reference_name(&format!("ext:{name}:CN")),
            Some(name.as_str())
        );
        for input in [
            "ext:/etc/passwd:CN",
            "ext:../geoip.dat:CN",
            "ext:route-short.dat:CN",
            "ext:geosite.dat:CN",
        ] {
            assert_eq!(reference_name(input), None);
        }
    }
}
