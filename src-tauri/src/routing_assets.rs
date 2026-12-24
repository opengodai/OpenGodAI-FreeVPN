//! Application-owned immutable GeoData. Content identities, never arbitrary paths,
//! cross the privileged boundary. Existing active sessions keep their own copies.
use ai_free_vpn_model::{NetworkSettings, RoutingAsset};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::Read,
    path::{Path, PathBuf},
};

pub const MAX_ASSET: u64 = 32 * 1024 * 1024;
/// The largest import twice: an update stores the new files before it gives up the old ones.
const MAX_CACHE: u64 = 128 * 1024 * 1024;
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
        || name != format!("route-{}.dat", crate::digest::hash(bytes))
    {
        return Err("E_ROUTE_ASSET_DIGEST".into());
    }
    Ok(())
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    std::fs::File::open(path)
        .map_err(|_| "E_ROUTE_ASSET_ABSENT")?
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
/// Where missing data comes from.
pub trait Source {
    /// How many files are about to be fetched.
    fn expect(&self, _files: usize) {}
    fn fetch(&self, url: &str) -> Result<Vec<u8>, String>;
}
/// Data that switched-on rules use and that is not on this device.
pub fn missing(root: &Path, settings: &NetworkSettings) -> Vec<RoutingAsset> {
    let used: BTreeSet<&str> = settings
        .rules
        .iter()
        .filter(|rule| rule.enabled)
        .flat_map(|rule| rule.domains.iter().chain(&rule.ips))
        .filter_map(|entry| reference_name(entry))
        .collect();
    let mut assets = settings.routing_assets.clone();
    assets.retain(|asset| used.contains(asset.file.as_str()) && present(root, asset).is_none());
    assets
}
/// Positions of the switched-on rules that use such data.
pub fn waiting(root: &Path, settings: &NetworkSettings) -> Vec<usize> {
    let missing = missing(root, settings);
    let absent = |entry: &String| {
        reference_name(entry).is_some_and(|name| missing.iter().any(|asset| asset.file == name))
    };
    let mut rules: Vec<usize> = (0..settings.rules.len()).collect();
    rules.retain(|index| {
        let rule = &settings.rules[*index];
        rule.enabled && rule.domains.iter().chain(&rule.ips).any(absent)
    });
    rules
}
/// Size of a file that is on this device.
pub fn present(root: &Path, asset: &RoutingAsset) -> Option<u64> {
    let file = std::fs::metadata(root.join("routing-data").join(&asset.file)).ok()?;
    (valid_name(&asset.file) && file.is_file()).then_some(file.len())
}
pub fn ensure(root: &Path, assets: &[RoutingAsset], source: &dyn Source) -> Result<(), String> {
    let cache = root.join("routing-data");
    directory(&cache)?;
    source.expect(assets.iter().filter(|a| present(root, a).is_none()).count());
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
        let bytes = source.fetch(&asset.url)?;
        verify(&asset.file, &bytes)?;
        // Serialize cache mutations only after the network transfer completes.
        let _guard = CACHE.lock().map_err(|_| "E_STATE_BUSY")?;
        quota(&cache, &asset.file, bytes.len())?;
        crate::private_fs::private_write(&file, &bytes).map_err(|_| "E_ROUTE_ASSET_STORAGE")?;
    }
    Ok(())
}
/// The same settings on the present content of every address. Data no rule uses any more is
/// left out.
pub fn renew(
    root: &Path,
    mut settings: NetworkSettings,
    source: &dyn Source,
) -> Result<NetworkSettings, String> {
    use ai_free_vpn_parser::routing::{ResolvedAsset, validate_asset};
    let mut renewed: Vec<ResolvedAsset> = vec![];
    for asset in std::mem::take(&mut settings.routing_assets) {
        let mark = format!("ext:{}:", asset.file);
        let entries = || {
            settings
                .rules
                .iter()
                .flat_map(|rule| rule.domains.iter().chain(&rule.ips))
        };
        let codes: Vec<&str> = entries().filter_map(|e| e.strip_prefix(&mark)).collect();
        if codes.is_empty() {
            continue;
        }
        let bytes = source.fetch(&asset.url)?;
        validate_asset(&bytes, &codes)?;
        let sha256 = crate::digest::hash(&bytes);
        let file = format!("route-{sha256}.dat");
        for rule in &mut settings.rules {
            for entry in rule.domains.iter_mut().chain(&mut rule.ips) {
                if let Some(code) = entry.strip_prefix(&mark) {
                    *entry = format!("ext:{file}:{code}");
                }
            }
        }
        // Two addresses can serve the same content.
        if renewed.iter().all(|other| other.file != file) {
            renewed.push(ResolvedAsset {
                file,
                sha256,
                url: asset.url,
                bytes,
            });
        }
    }
    install(root, &renewed)?;
    settings.routing_assets = renewed
        .into_iter()
        .map(|asset| RoutingAsset {
            file: asset.file,
            sha256: asset.sha256,
            url: asset.url,
        })
        .collect();
    Ok(settings)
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
    // Everything is read before the folder is made, so none is left without its files.
    let mut files = vec![];
    let mut total = 0;
    for name in names {
        let bytes = read(&root.join("routing-data").join(&name))?;
        verify(&name, &bytes)?;
        total += bytes.len();
        if total > 64 * 1024 * 1024 {
            return Err("E_ROUTE_ASSET_SIZE".into());
        }
        files.push((name, bytes));
    }
    #[cfg(not(target_os = "android"))]
    for name in ["geoip.dat", "geosite.dat"] {
        files.push((name.into(), read(&core.with_file_name(name))?));
    }
    let directory_path = parent.join("routing-data");
    directory(&directory_path)?;
    for (name, bytes) in files {
        provide(&directory_path.join(name), &bytes)?;
    }
    Ok(directory_path)
}
/// A file that is there already stays: another core may be reading it.
fn provide(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if read(path).is_ok_and(|present| present == bytes) {
        return Ok(());
    }
    crate::private_fs::private_write(path, bytes).map_err(|_| "E_ROUTE_ASSET_STORAGE".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_that_is_not_here_leaves_no_folder_behind() {
        let root = std::env::temp_dir().join(format!("routing-absent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let runtime = root.join("runtime");
        std::fs::create_dir_all(&runtime).unwrap();
        let name = format!("route-{}.dat", crate::digest::hash(b"elsewhere"));
        let config = |site: &str| serde_json::json!({"routing":{"rules":[{"domain":[site]}]}});
        let core = root.join("core/xray");
        let answer = prepare(&root, &core, &config(&format!("ext:{name}:AD")), &runtime);
        assert_eq!(answer.unwrap_err(), "E_ROUTE_ASSET_ABSENT");
        assert!(!runtime.join("routing-data").exists());
        // Without such a rule the core uses the data it comes with.
        let answer = prepare(&root, &core, &config("geosite:cn"), &runtime);
        assert_eq!(answer.unwrap(), root.join("core"));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn pruning_keeps_current_and_saved_presets_without_touching_other_files() {
        let root = std::env::temp_dir().join(format!(
            "routing-cache-{}-{}",
            std::process::id(),
            crate::http_latency::now_ms()
        ));
        directory(&root.join("routing-data")).unwrap();
        let asset = |bytes: &[u8]| {
            let sha256 = crate::digest::hash(bytes);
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
        struct Unused;
        impl Source for Unused {
            fn fetch(&self, _: &str) -> Result<Vec<u8>, String> {
                panic!("verified data must be reused")
            }
        }
        ensure(&root, &[current], &Unused).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn renewed_data_moves_every_rule_or_none() {
        // One category, in the wire format of the core: field 1 of entry field 1.
        let data = |code: &str, extra: u8| {
            let mut entry = vec![10, code.len() as u8];
            entry.extend_from_slice(code.as_bytes());
            entry.extend_from_slice(&[18, 1, extra]);
            let mut file = vec![10, entry.len() as u8];
            file.extend(entry);
            file
        };
        struct Site(std::collections::HashMap<&'static str, Vec<u8>>);
        impl Source for Site {
            fn fetch(&self, url: &str) -> Result<Vec<u8>, String> {
                self.0
                    .get(url)
                    .cloned()
                    .ok_or("E_ROUTE_ASSET_DOWNLOAD".into())
            }
        }
        const FIRST: &str = "https://example.invalid/first.dat";
        const SECOND: &str = "https://example.invalid/second.dat";
        let root = std::env::temp_dir().join(format!("routing-renew-{}", std::process::id()));
        directory(&root.join("routing-data")).unwrap();
        let asset = |url: &str, bytes: &[u8]| {
            let sha256 = crate::digest::hash(bytes);
            RoutingAsset {
                file: format!("route-{sha256}.dat"),
                sha256,
                url: url.into(),
            }
        };
        let (first, second) = (asset(FIRST, &data("AA", 1)), asset(SECOND, &data("BB", 1)));
        let settings = NetworkSettings {
            rules: vec![ai_free_vpn_model::RouteRule {
                domains: vec![format!("ext:{}:aa", first.file), "full:own.invalid".into()],
                ips: vec![format!("ext:{}:BB", second.file)],
                enabled: false,
                ..Default::default()
            }],
            routing_assets: vec![first, second, asset("https://example.invalid/unused", b"x")],
            ..Default::default()
        };
        let site = |second: Vec<u8>| Site([(FIRST, data("AA", 2)), (SECOND, second)].into());
        let renewed = renew(&root, settings.clone(), &site(data("BB", 1))).unwrap();
        assert_eq!(renewed.routing_assets.len(), 2);
        assert_ne!(renewed.routing_assets[0], settings.routing_assets[0]);
        assert_eq!(renewed.routing_assets[1], settings.routing_assets[1]);
        let rule = &renewed.rules[0];
        assert_eq!(
            rule.domains,
            [
                format!("ext:{}:aa", renewed.routing_assets[0].file),
                "full:own.invalid".into()
            ]
        );
        assert_eq!(rule.ips, settings.rules[0].ips);
        assert!(!rule.enabled);
        for asset in &renewed.routing_assets {
            assert!(present(&root, asset).is_some());
        }
        crate::network::validate(&renewed).unwrap();
        // Nothing new: the same settings come back, without the file no rule uses.
        assert_eq!(
            renew(&root, renewed.clone(), &site(data("BB", 1))).unwrap(),
            renewed
        );
        // A provider that dropped a category in use, or does not answer, changes nothing.
        assert_eq!(
            renew(&root, settings.clone(), &site(data("CC", 1))).unwrap_err(),
            "E_ROUTE_CATEGORY_MISSING"
        );
        assert!(renew(&root, settings, &Site([(FIRST, data("AA", 2))].into())).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn only_hash_addressed_data_can_cross_the_boundary() {
        let bytes = b"test data";
        let name = format!("route-{}.dat", crate::digest::hash(bytes));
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
