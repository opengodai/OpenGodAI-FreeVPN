//! Privileged update trust: immutable snapshots, independent official metadata,
//! and root-owned attestations. A user manifest never authorizes an executable.
use crate::upstream;
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(unix)]
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::Path,
};
type Result<T> = std::result::Result<T, String>;
const LIMIT: u64 = 268_435_456;
const SCHEMA: u32 = 1;

struct Pins {
    version: String,
    core: String,
    geoip: String,
    geosite: String,
}
fn approved_core_pin(profile: &str, signed: Option<&str>, original: &str) -> Result<String> {
    if profile != "formal" {
        return Ok(original.into());
    }
    match signed {
        Some(hash) if hex(hash) => Ok(hash.into()),
        Some(_) => Err("Invalid compiled formal core pin.".into()),
        None => Ok(original.into()),
    }
}
fn pins() -> Result<Pins> {
    let pins: Value = serde_json::from_str(include_str!("../../upstream/core-pins.json"))
        .map_err(|_| "Invalid compiled upstream pins.")?;
    let key = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
    let original = pins["cores"][&key]
        .as_str()
        .filter(|s| hex(s))
        .ok_or("This architecture has no pinned official core.")?;
    let signed = if cfg!(any(target_os = "macos", windows)) {
        option_env!("OPENGODAI_SIGNED_CORE_SHA256")
    } else {
        None
    };
    let core = approved_core_pin(env!("OPENGODAI_BUILD_PROFILE"), signed, original)?;
    Ok(Pins {
        version: pins["version"]
            .as_str()
            .ok_or("Missing core version.")?
            .into(),
        core,
        geoip: pins["geoip"].as_str().ok_or("Missing GeoIP pin.")?.into(),
        geosite: pins["geosite"]
            .as_str()
            .ok_or("Missing GeoSite pin.")?
            .into(),
    })
}
#[cfg(test)]
mod formal_pin_tests {
    use super::*;
    #[test]
    fn runtime_environment_cannot_override_development_core_pins() {
        let original = "a".repeat(64);
        let signed = "b".repeat(64);
        assert_eq!(
            approved_core_pin("development", Some(&signed), &original).unwrap(),
            original
        );
        assert_eq!(
            approved_core_pin("formal", Some(&signed), &original).unwrap(),
            signed
        );
        assert!(approved_core_pin("formal", Some("invalid"), &original).is_err());
    }
}
fn hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|c| c.is_ascii_digit())
                && part.parse::<u32>().is_ok()
        })
}
struct Request {
    version: String,
    asset: String,
    archive: String,
    data_release: Option<String>,
}
impl Request {
    fn parse(manifest: &Value, expected_asset: &str) -> Result<Self> {
        let version_text = manifest["version"]
            .as_str()
            .filter(|v| version(v))
            .ok_or("Official core version is invalid.")?;
        let asset = manifest["asset"]
            .as_str()
            .filter(|v| *v == expected_asset)
            .ok_or("Official core asset does not match this platform.")?;
        let archive = manifest["archiveSha256"]
            .as_str()
            .map(str::to_ascii_lowercase)
            .filter(|v| hex(v))
            .ok_or("Official archive hash is invalid.")?;
        let data_release = match manifest.get("dataRelease").filter(|v| !v.is_null()) {
            None => None,
            Some(value) => Some(
                value
                    .as_str()
                    .filter(|tag| upstream::tag(tag))
                    .ok_or("Official data release tag is invalid.")?
                    .to_owned(),
            ),
        };
        Ok(Self {
            version: version_text.into(),
            asset: asset.into(),
            archive,
            data_release,
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoreRecord {
    schema: u32,
    version: String,
    asset: String,
    archive: String,
    core: String,
    geoip: String,
    geosite: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DataRecord {
    schema: u32,
    tag: String,
    geoip: String,
    geosite: String,
}
trait Authority {
    fn release(&mut self, repo: &str, tag: &str) -> Result<upstream::Release>;
}
struct Official;
impl Authority for Official {
    fn release(&mut self, repo: &str, tag: &str) -> Result<upstream::Release> {
        // No inherited proxy, GUI-selected URL, or user-provided digest.
        upstream::release(repo, Some(tag), None)
    }
}
pub(super) trait Cache {
    fn load(&mut self, name: &str) -> Result<Option<Vec<u8>>>;
    fn save(&mut self, name: &str, bytes: &[u8]) -> Result<()>;
}
#[cfg(unix)]
struct RootCache<'a>(&'a Path);
#[cfg(unix)]
fn read_snapshot(path: &Path, limit: u64, private: bool) -> Result<Option<Vec<u8>>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("Cannot open a verified update snapshot.".into()),
    };
    let metadata = file
        .metadata()
        .map_err(|_| "Cannot inspect an update snapshot.")?;
    if !metadata.is_file()
        || metadata.len() > limit
        || (private
            && (metadata.uid() != 0 || metadata.mode() & 0o7777 != 0o600 || metadata.nlink() != 1))
    {
        return Err("Update snapshot ownership, permissions, or size is invalid.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read an update snapshot.")?;
    if bytes.len() as u64 > limit {
        return Err("Update snapshot exceeds its limit.".into());
    }
    Ok(Some(bytes))
}
fn cache_name(kind: &str, key: &str) -> Result<String> {
    if !matches!(kind, "core" | "data") || !hex(key) {
        return Err("Invalid private update cache key.".into());
    }
    Ok(format!("verified-{kind}-{key}.json"))
}
pub(super) fn valid_cache_name(name: &str) -> bool {
    name.strip_prefix("verified-core-")
        .or_else(|| name.strip_prefix("verified-data-"))
        .and_then(|value| value.strip_suffix(".json"))
        .is_some_and(hex)
}
#[cfg(unix)]
impl Cache for RootCache<'_> {
    fn load(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        if !valid_cache_name(name) {
            return Err("Invalid private update cache name.".into());
        }
        read_snapshot(&self.0.join(name), 8192, true)
    }
    fn save(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        if !valid_cache_name(name) {
            return Err("Invalid private update cache name.".into());
        }
        if bytes.len() > 8192 {
            return Err("Update attestation is too large.".into());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "System time is invalid.")?
            .as_nanos();
        let temporary = self
            .0
            .join(format!("{name}.{}-{stamp}.new", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&temporary)
            .map_err(|_| "Cannot create a root update attestation.")?;
        let result = (|| {
            file.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|_| "Cannot protect a root update attestation.")?;
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .map_err(|_| "Cannot save a root update attestation.")?;
            fs::rename(&temporary, self.0.join(name))
                .map_err(|_| "Cannot commit a root update attestation.")?;
            File::open(self.0)
                .and_then(|f| f.sync_all())
                .map_err(|_| "Cannot sync the root update cache.")?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}
fn core_record(
    request: &Request,
    core_hash: &str,
    authority: &mut impl Authority,
    cache: &mut impl Cache,
    archive: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<CoreRecord> {
    let name = cache_name("core", &request.archive)?;
    if let Some(bytes) = cache.load(&name)? {
        let saved: CoreRecord =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid root core attestation.")?;
        if saved.schema != SCHEMA
            || saved.version != request.version
            || saved.asset != request.asset
            || saved.archive != request.archive
            || saved.core != core_hash
            || ![&saved.core, &saved.geoip, &saved.geosite, &saved.archive]
                .iter()
                .all(|value| hex(value))
        {
            return Err("The executable does not match its root-verified official release.".into());
        }
        return Ok(saved);
    }
    let bytes = archive()?;
    if bytes.len() as u64 > LIMIT || upstream::hash(&bytes) != request.archive {
        return Err("The release archive snapshot does not match its declared hash.".into());
    }
    let release = authority.release(upstream::CORE, &format!("v{}", request.version))?;
    let asset = upstream::select(&release, upstream::CORE, &request.asset)?;
    if upstream::digest(asset)? != request.archive || asset.size != bytes.len() as u64 {
        return Err(
            "The release archive does not match the independently verified official digest.".into(),
        );
    }
    let files = upstream::unpack(&bytes)?;
    let executable = files
        .get(if cfg!(windows) { "xray.exe" } else { "xray" })
        .ok_or("Official archive is missing its native executable.")?;
    if upstream::hash(executable) != core_hash {
        return Err("The executable is not the one in the official archive.".into());
    }
    let saved = CoreRecord {
        schema: SCHEMA,
        version: request.version.clone(),
        asset: request.asset.clone(),
        archive: request.archive.clone(),
        core: core_hash.into(),
        geoip: upstream::hash(
            files
                .get("geoip.dat")
                .ok_or("Official archive is missing geographic data.")?,
        ),
        geosite: upstream::hash(
            files
                .get("geosite.dat")
                .ok_or("Official archive is missing geographic data.")?,
        ),
    };
    cache.save(
        &name,
        &serde_json::to_vec(&saved).map_err(|_| "Cannot encode a root core attestation.")?,
    )?;
    Ok(saved)
}
fn data_record(
    tag: &str,
    geoip: &[u8],
    geosite: &[u8],
    authority: &mut impl Authority,
    cache: &mut impl Cache,
) -> Result<()> {
    let name = cache_name("data", &upstream::hash(tag.as_bytes()))?;
    let ip_hash = upstream::hash(geoip);
    let site_hash = upstream::hash(geosite);
    if let Some(bytes) = cache.load(&name)? {
        let saved: DataRecord =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid root data attestation.")?;
        if saved.schema != SCHEMA
            || saved.tag != tag
            || saved.geoip != ip_hash
            || saved.geosite != site_hash
            || !hex(&saved.geoip)
            || !hex(&saved.geosite)
        {
            return Err(
                "Geographic data does not match its root-verified official release.".into(),
            );
        }
        return Ok(());
    }
    let release = authority.release(upstream::DATA, tag)?;
    for (name, data, actual) in [
        ("geoip-lite.dat", geoip, &ip_hash),
        ("geosite.dat", geosite, &site_hash),
    ] {
        let asset = upstream::select(&release, upstream::DATA, name)?;
        if upstream::digest(asset)? != actual || asset.size != data.len() as u64 {
            return Err(
                "Geographic data does not match the independently verified official digest.".into(),
            );
        }
    }
    let saved = DataRecord {
        schema: SCHEMA,
        tag: tag.into(),
        geoip: ip_hash,
        geosite: site_hash,
    };
    cache.save(
        &name,
        &serde_json::to_vec(&saved).map_err(|_| "Cannot encode a root data attestation.")?,
    )
}
fn verify_with(
    core_bytes: &[u8],
    manifest: &Value,
    assets: &[(String, Vec<u8>)],
    expected_asset: &str,
    pins: &Pins,
    authority: &mut impl Authority,
    cache: &mut impl Cache,
    archive: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<()> {
    if core_bytes.is_empty() || core_bytes.len() > 134_217_728 || assets.len() != 2 {
        return Err("Incomplete or oversized official update snapshot.".into());
    }
    let data = |name: &str| -> Result<&[u8]> {
        let matches: Vec<_> = assets.iter().filter(|(key, _)| key == name).collect();
        if matches.len() != 1 || matches[0].1.is_empty() || matches[0].1.len() > 67_108_864 {
            return Err("Invalid official geographic data snapshot.".into());
        }
        Ok(matches[0].1.as_slice())
    };
    let geoip = data("geoip.dat")?;
    let geosite = data("geosite.dat")?;
    let core_hash = upstream::hash(core_bytes);
    let ip_hash = upstream::hash(geoip);
    let site_hash = upstream::hash(geosite);
    if core_hash == pins.core && ip_hash == pins.geoip && site_hash == pins.geosite {
        return Ok(());
    }
    let request = Request::parse(manifest, expected_asset)?;
    // A standalone data update need not redownload/re-authorize the known core.
    // The embedded pins authorize these bytes, not a user manifest's sha256.
    if core_hash == pins.core && request.data_release.is_some() {
        if request.version != pins.version {
            return Err("The manifest version does not identify the pinned executable.".into());
        }
    } else {
        let record = core_record(&request, &core_hash, authority, cache, archive)?;
        if request.data_release.is_none()
            && (record.geoip != ip_hash || record.geosite != site_hash)
        {
            return Err(
                "Geographic data differs from the independently verified core archive.".into(),
            );
        }
    }
    if let Some(tag) = request.data_release.as_deref() {
        data_record(tag, geoip, geosite, authority, cache)?;
    }
    Ok(())
}

/// The caller holds the root supervisor lock. Snapshot bytes are subsequently
/// copied into its root-only run directory; mutable GUI files are never executed.
#[cfg(unix)]
pub(super) fn verify(
    root: &Path,
    core: &Path,
    core_bytes: &[u8],
    manifest: &Value,
    assets: &[(String, Vec<u8>)],
) -> Result<()> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("Root update attestation requires administrator authorization.".into());
    }
    let metadata =
        fs::symlink_metadata(root).map_err(|_| "Root update directory is unavailable.")?;
    if !metadata.is_dir() || metadata.uid() != 0 || metadata.mode() & 0o077 != 0 {
        return Err("Update attestations require a root-private directory.".into());
    }
    verify_snapshots(core_bytes, manifest, assets, &mut RootCache(root), || {
        read_snapshot(&core.with_file_name("release.zip"), LIMIT, false)?
            .ok_or("The official release.zip snapshot is missing.".into())
    })
}

/// Platform adapter must already hold the privileged supervisor lock and must
/// enforce root-only Unix metadata or protected Administrator/SYSTEM ACLs.
pub(super) fn verify_snapshots(
    core_bytes: &[u8],
    manifest: &Value,
    assets: &[(String, Vec<u8>)],
    cache: &mut impl Cache,
    archive: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<()> {
    verify_with(
        core_bytes,
        manifest,
        assets,
        upstream::core_asset()?,
        &pins()?,
        &mut Official,
        cache,
        archive,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        collections::BTreeMap,
        io::{Cursor, Write},
    };
    const ASSET: &str = "Xray-macos-arm64-v8a.zip";
    #[derive(Default)]
    struct Memory(BTreeMap<String, Vec<u8>>);
    impl Cache for Memory {
        fn load(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.0.get(name).cloned())
        }
        fn save(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
            self.0.insert(name.into(), bytes.into());
            Ok(())
        }
    }
    #[derive(Default)]
    struct Catalog {
        releases: BTreeMap<(String, String), upstream::Release>,
        calls: usize,
    }
    impl Authority for Catalog {
        fn release(&mut self, repo: &str, tag: &str) -> Result<upstream::Release> {
            self.calls += 1;
            self.releases
                .get(&(repo.into(), tag.into()))
                .cloned()
                .ok_or("Offline fixture".into())
        }
    }
    fn fixture_pins() -> Pins {
        Pins {
            version: "26.12.22".into(),
            core: upstream::hash(b"pinned-core"),
            geoip: upstream::hash(b"pinned-ip"),
            geosite: upstream::hash(b"pinned-site"),
        }
    }
    fn assets(ip: &[u8], site: &[u8]) -> Vec<(String, Vec<u8>)> {
        vec![
            ("geoip.dat".into(), ip.into()),
            ("geosite.dat".into(), site.into()),
        ]
    }
    fn zip(core: &[u8], ip: &[u8], site: &[u8]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            (if cfg!(windows) { "xray.exe" } else { "xray" }, core),
            ("geoip.dat", ip),
            ("geosite.dat", site),
        ] {
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }
    fn release(repo: &str, tag: &str, files: &[(&str, &[u8])]) -> upstream::Release {
        upstream::Release {
            tag: tag.into(),
            draft: false,
            prerelease: false,
            assets: files
                .iter()
                .map(|(name, data)| upstream::Asset {
                    name: (*name).into(),
                    url: format!("https://github.com/XTLS/{repo}/releases/download/{tag}/{name}"),
                    digest: Some(format!("sha256:{}", upstream::hash(data))),
                    size: data.len() as u64,
                })
                .collect(),
        }
    }
    fn fixture() -> (Vec<u8>, Value, Catalog) {
        let zip = zip(b"updated-core", b"updated-ip", b"updated-site");
        let manifest = json!({"version":"26.11.10","asset":ASSET,"archiveSha256":upstream::hash(&zip),"sha256":"ignored-untrusted-manifest-field"});
        let mut catalog = Catalog::default();
        catalog.releases.insert(
            (upstream::CORE.into(), "v26.11.10".into()),
            release(upstream::CORE, "v26.11.10", &[(ASSET, &zip)]),
        );
        (zip, manifest, catalog)
    }
    #[test]
    fn embedded_pins_need_neither_network_nor_a_user_manifest() {
        let mut catalog = Catalog::default();
        let mut cache = Memory::default();
        verify_with(
            b"pinned-core",
            &Value::Null,
            &assets(b"pinned-ip", b"pinned-site"),
            ASSET,
            &fixture_pins(),
            &mut catalog,
            &mut cache,
            || panic!("must not read archive"),
        )
        .unwrap();
        assert_eq!(catalog.calls, 0);
        assert!(cache.0.is_empty());
    }
    #[test]
    fn official_core_digest_authorizes_bytes_then_root_cache_works_offline() {
        let (zip, manifest, mut catalog) = fixture();
        let mut cache = Memory::default();
        verify_with(
            b"updated-core",
            &manifest,
            &assets(b"updated-ip", b"updated-site"),
            ASSET,
            &fixture_pins(),
            &mut catalog,
            &mut cache,
            || Ok(zip),
        )
        .unwrap();
        assert_eq!(catalog.calls, 1);
        assert_eq!(cache.0.len(), 1);
        let mut offline = Catalog::default();
        verify_with(
            b"updated-core",
            &manifest,
            &assets(b"updated-ip", b"updated-site"),
            ASSET,
            &fixture_pins(),
            &mut offline,
            &mut cache,
            || panic!("cache must not read GUI archive"),
        )
        .unwrap();
        assert_eq!(offline.calls, 0);
        assert!(
            verify_with(
                b"substituted-core",
                &manifest,
                &assets(b"updated-ip", b"updated-site"),
                ASSET,
                &fixture_pins(),
                &mut offline,
                &mut cache,
                || panic!("bad cached core must fail")
            )
            .is_err()
        );
    }
    #[test]
    fn manifest_cannot_authorize_replaced_core_or_changed_geographic_data() {
        let (zip, mut manifest, mut catalog) = fixture();
        manifest["sha256"] = json!(upstream::hash(b"untrusted-core"));
        let mut cache = Memory::default();
        assert!(
            verify_with(
                b"untrusted-core",
                &manifest,
                &assets(b"updated-ip", b"updated-site"),
                ASSET,
                &fixture_pins(),
                &mut catalog,
                &mut cache,
                || Ok(zip.clone())
            )
            .is_err()
        );
        assert!(cache.0.is_empty());
        assert!(
            verify_with(
                b"updated-core",
                &manifest,
                &assets(b"substituted-data", b"updated-site"),
                ASSET,
                &fixture_pins(),
                &mut catalog,
                &mut cache,
                || Ok(zip)
            )
            .is_err()
        );
    }
    #[test]
    fn self_consistent_user_archive_requires_an_independent_official_digest() {
        let (zip, mut manifest, mut catalog) = fixture();
        let forged = zip
            .as_slice()
            .iter()
            .copied()
            .chain([0])
            .collect::<Vec<_>>();
        manifest["archiveSha256"] = json!(upstream::hash(&forged));
        assert!(
            verify_with(
                b"updated-core",
                &manifest,
                &assets(b"updated-ip", b"updated-site"),
                ASSET,
                &fixture_pins(),
                &mut catalog,
                &mut Memory::default(),
                || Ok(forged)
            )
            .is_err()
        );
        manifest["archiveSha256"] = json!(upstream::hash(&zip));
        catalog.releases.values_mut().next().unwrap().assets[0].digest = None;
        assert!(
            verify_with(
                b"updated-core",
                &manifest,
                &assets(b"updated-ip", b"updated-site"),
                ASSET,
                &fixture_pins(),
                &mut catalog,
                &mut Memory::default(),
                || Ok(zip)
            )
            .is_err()
        );
    }
    #[test]
    fn independent_data_update_uses_official_lite_asset_and_separate_cache() {
        let mut manifest = json!({"version":"26.12.22","asset":ASSET,"archiveSha256":"0".repeat(64),"dataRelease":"20261117"});
        let mut catalog = Catalog::default();
        catalog.releases.insert(
            (upstream::DATA.into(), "20261117".into()),
            release(
                upstream::DATA,
                "20261117",
                &[("geoip-lite.dat", b"new-ip"), ("geosite.dat", b"new-site")],
            ),
        );
        let mut cache = Memory::default();
        verify_with(
            b"pinned-core",
            &manifest,
            &assets(b"new-ip", b"new-site"),
            ASSET,
            &fixture_pins(),
            &mut catalog,
            &mut cache,
            || panic!("pinned core requires no archive"),
        )
        .unwrap();
        assert_eq!(catalog.calls, 1);
        assert!(
            cache
                .0
                .keys()
                .all(|name| name.starts_with("verified-data-"))
        );
        let mut offline = Catalog::default();
        verify_with(
            b"pinned-core",
            &manifest,
            &assets(b"new-ip", b"new-site"),
            ASSET,
            &fixture_pins(),
            &mut offline,
            &mut cache,
            || panic!("offline data cache"),
        )
        .unwrap();
        assert!(
            verify_with(
                b"pinned-core",
                &manifest,
                &assets(b"forged-ip", b"new-site"),
                ASSET,
                &fixture_pins(),
                &mut offline,
                &mut cache,
                || panic!("forged data")
            )
            .is_err()
        );
        manifest["dataRelease"] = json!("../outside");
        assert!(
            verify_with(
                b"pinned-core",
                &manifest,
                &assets(b"new-ip", b"new-site"),
                ASSET,
                &fixture_pins(),
                &mut offline,
                &mut cache,
                || panic!("invalid tag")
            )
            .is_err()
        );
    }
    #[test]
    fn metadata_paths_platform_and_version_cannot_change_root_scope() {
        for (key, value) in [
            ("version", "../../run"),
            ("version", "v26.11.10"),
            ("asset", "../../xray"),
            ("asset", "Xray-linux-64.zip"),
            ("archiveSha256", "../record"),
        ] {
            let (_, mut manifest, mut catalog) = fixture();
            manifest[key] = json!(value);
            assert!(
                verify_with(
                    b"updated-core",
                    &manifest,
                    &assets(b"updated-ip", b"updated-site"),
                    ASSET,
                    &fixture_pins(),
                    &mut catalog,
                    &mut Memory::default(),
                    || panic!("invalid metadata must not read archive")
                )
                .is_err()
            );
            assert_eq!(catalog.calls, 0);
        }
        assert!(cache_name("core", "../outside").is_err());
        assert!(cache_name("../outside", &"0".repeat(64)).is_err());
    }
    #[cfg(unix)]
    #[test]
    fn user_files_and_symlinks_cannot_become_root_attestations() {
        let root = std::env::temp_dir().join(format!(
            "aifreevpn-attestation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let file = root.join("record");
        fs::write(&file, b"{}").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(read_snapshot(&file, 8192, false).unwrap().unwrap(), b"{}");
        if unsafe { libc::geteuid() } != 0 {
            assert!(read_snapshot(&file, 8192, true).is_err());
        }
        let link = root.join("symlink");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(read_snapshot(&link, 8192, false).is_err());
        fs::hard_link(&file, root.join("hardlink")).unwrap();
        assert!(read_snapshot(&file, 8192, true).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
