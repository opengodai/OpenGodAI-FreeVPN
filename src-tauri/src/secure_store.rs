//! Authenticated configuration storage. OS credentials hold the only master key.
//! Legacy bytes are replaced only after their owner has parsed and validated them.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chacha20poly1305::{
    ChaCha20Poly1305, Nonce,
    aead::{AeadInOut, KeyInit},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
    sync::{Mutex, OnceLock},
};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 8] = b"OGVPN\0\x01\0";
const OVERHEAD: usize = 8 + 12 + 16;
const FILES: [&str; 5] = [
    "profiles.json",
    "sources.json",
    "network.json",
    "subscription-transaction.json",
    "runtime/endpoint-cache.json",
];
pub(crate) const SERVICE: &str = "ai.opengod.freevpn.configuration.v1";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    version: u8,
    key: String,
    migrated: bool,
}
impl Drop for Credential {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}
struct Master {
    key: Zeroizing<[u8; 32]>,
    migrated: bool,
}
static KEYS: OnceLock<Mutex<BTreeMap<String, Master>>> = OnceLock::new();
fn error(code: &'static str) -> io::Error {
    io::Error::other(code)
}
pub(crate) fn account(root: &Path) -> io::Result<String> {
    let root = fs::canonicalize(root)?;
    Ok(Sha256::digest(root.as_os_str().as_encoded_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}
fn allowed(name: &str) -> io::Result<()> {
    if FILES.contains(&name) {
        Ok(())
    } else {
        Err(error("E_STORE_PATH"))
    }
}
fn encrypted_exists(root: &Path) -> bool {
    FILES.iter().any(|name| {
        let Ok(mut f) = fs::File::open(root.join(name)) else {
            return false;
        };
        let mut header = [0; 8];
        f.read_exact(&mut header).is_ok() && &header == MAGIC
    })
}
fn encode(master: &Master) -> io::Result<Zeroizing<Vec<u8>>> {
    let record = Credential {
        version: 1,
        key: STANDARD.encode(&*master.key),
        migrated: master.migrated,
    };
    Ok(Zeroizing::new(
        serde_json::to_vec(&record).map_err(|_| error("E_STORE_KEY_FORMAT"))?,
    ))
}
fn with_master<T>(
    root: &Path,
    create: bool,
    f: impl FnOnce(&mut Master, &str) -> io::Result<T>,
) -> io::Result<T> {
    let id = account(root)?;
    let mut cache = KEYS
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| error("E_STORE_KEY_BUSY"))?;
    if !cache.contains_key(&id) {
        let master = match platform::load(&id)? {
            Some(bytes) => {
                let record: Credential =
                    serde_json::from_slice(&bytes).map_err(|_| error("E_STORE_KEY_FORMAT"))?;
                if record.version != 1 {
                    return Err(error("E_STORE_KEY_VERSION"));
                }
                let decoded = Zeroizing::new(
                    STANDARD
                        .decode(&record.key)
                        .map_err(|_| error("E_STORE_KEY_FORMAT"))?,
                );
                if decoded.len() != 32 {
                    return Err(error("E_STORE_KEY_FORMAT"));
                }
                let mut key = Zeroizing::new([0; 32]);
                key.copy_from_slice(&decoded);
                Master {
                    key,
                    migrated: record.migrated,
                }
            }
            None if create && !encrypted_exists(root) => {
                let mut key = Zeroizing::new([0; 32]);
                getrandom::fill(&mut *key).map_err(|_| error("E_STORE_RANDOM"))?;
                let master = Master {
                    key,
                    migrated: false,
                };
                platform::save(&id, &encode(&master)?)?;
                // Read back before replacing any plaintext; no memory-only key fallback.
                let saved = platform::load(&id)?.ok_or_else(|| error("E_STORE_KEY_SAVE"))?;
                if saved.as_slice() != encode(&master)?.as_slice() {
                    return Err(error("E_STORE_KEY_SAVE"));
                }
                master
            }
            None => return Err(error("E_STORE_KEY_MISSING")),
        };
        cache.insert(id.clone(), master);
    }
    f(cache.get_mut(&id).unwrap(), &id)
}
fn key(master: &Master) -> io::Result<ChaCha20Poly1305> {
    ChaCha20Poly1305::new_from_slice(&*master.key).map_err(|_| error("E_STORE_KEY_FORMAT"))
}
fn aad(id: &str, name: &str) -> Vec<u8> {
    format!("{SERVICE}\0{id}\0{name}").into_bytes()
}
fn seal(master: &Master, id: &str, name: &str, bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce).map_err(|_| error("E_STORE_RANDOM"))?;
    let mut body = Zeroizing::new(bytes.to_vec());
    key(master)?
        .encrypt_in_place(&Nonce::from(nonce), &aad(id, name), &mut *body)
        .map_err(|_| error("E_STORE_ENCRYPT"))?;
    let mut output = Vec::with_capacity(bytes.len() + OVERHEAD);
    output.extend_from_slice(MAGIC);
    output.extend_from_slice(&nonce);
    output.extend_from_slice(&body);
    Ok(output)
}
fn open(master: &Master, id: &str, name: &str, bytes: &[u8]) -> io::Result<Zeroizing<Vec<u8>>> {
    if bytes.len() < OVERHEAD || !bytes.starts_with(MAGIC) {
        return Err(error("E_STORE_FORMAT"));
    }
    let nonce: [u8; 12] = bytes[8..20]
        .try_into()
        .map_err(|_| error("E_STORE_FORMAT"))?;
    let mut body = Zeroizing::new(bytes[20..].to_vec());
    key(master)?
        .decrypt_in_place(&Nonce::from(nonce), &aad(id, name), &mut *body)
        .map_err(|_| error("E_STORE_AUTH"))?;
    Ok(body)
}
pub(crate) struct Record {
    pub bytes: Zeroizing<Vec<u8>>,
    legacy: bool,
    encoded: Zeroizing<Vec<u8>>,
}
/// Reads are bounded and never follow a symlink. Authentication errors never reset data.
pub(crate) fn read(root: &Path, name: &str, maximum: usize) -> io::Result<Option<Record>> {
    allowed(name)?;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    let file = match options.open(root.join(name)) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > maximum.saturating_add(OVERHEAD) as u64 {
        return Err(error("E_STORE_SIZE"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o077 != 0
            || metadata.nlink() != 1
        {
            return Err(error("E_STORE_PERMISSIONS"));
        }
    }
    let mut bytes = Zeroizing::new(Vec::new());
    file.take(maximum.saturating_add(OVERHEAD + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.starts_with(MAGIC) {
        if bytes.len() > maximum.saturating_add(OVERHEAD) {
            return Err(error("E_STORE_SIZE"));
        }
        let plain = with_master(root, false, |m, id| open(m, id, name, &bytes))?;
        Ok(Some(Record {
            bytes: plain,
            legacy: false,
            encoded: bytes,
        }))
    } else {
        if bytes.len() > maximum {
            return Err(error("E_STORE_SIZE"));
        }
        // Once migration completes, even valid JSON is a rejected format downgrade.
        let migrated = match with_master(root, false, |m, _| Ok(m.migrated)) {
            Ok(v) => v,
            Err(e) if e.to_string() == "E_STORE_KEY_MISSING" && !encrypted_exists(root) => false,
            Err(e) => return Err(e),
        };
        if migrated {
            return Err(error("E_STORE_DOWNGRADE"));
        }
        Ok(Some(Record {
            encoded: Zeroizing::new(bytes.to_vec()),
            bytes,
            legacy: true,
        }))
    }
}
/// Opens and authenticates every stored file without changing one.
#[cfg(target_os = "macos")]
pub(crate) fn check(root: &Path) -> io::Result<()> {
    for name in FILES {
        read(root, name, 96 * 1024 * 1024)?;
    }
    Ok(())
}
/// Transaction snapshots retain ciphertext exactly, after authenticating it.
pub(crate) fn snapshot(
    root: &Path,
    name: &str,
    maximum: usize,
) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
    read(root, name, maximum).map(|record| record.map(|r| r.encoded))
}
pub(crate) fn write(root: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    allowed(name)?;
    let encoded = with_master(root, true, |m, id| {
        let encoded = seal(m, id, name, bytes)?;
        if open(m, id, name, &encoded)?.as_slice() != bytes {
            return Err(error("E_STORE_AUTH"));
        }
        Ok(encoded)
    })?;
    crate::engine::private_write(&root.join(name), &encoded)
}
pub(crate) fn migrate(root: &Path, name: &str, record: &Record) -> io::Result<()> {
    if record.legacy {
        write(root, name, &record.bytes)?;
    }
    Ok(())
}
/// Restores an opaque transaction snapshot without ever writing legacy plaintext.
pub(crate) fn prepare_restore(root: &Path, name: &str, bytes: &[u8]) -> io::Result<Vec<u8>> {
    allowed(name)?;
    if bytes.starts_with(MAGIC) {
        with_master(root, false, |m, id| open(m, id, name, bytes).map(|_| ()))?;
        Ok(bytes.to_vec())
    } else {
        with_master(root, true, |m, id| seal(m, id, name, bytes))
    }
}
pub(crate) fn finish_migration(root: &Path) -> io::Result<()> {
    with_master(root, true, |m, id| {
        if m.migrated {
            return Ok(());
        }
        let record = Credential {
            version: 1,
            key: STANDARD.encode(&*m.key),
            migrated: true,
        };
        let bytes =
            Zeroizing::new(serde_json::to_vec(&record).map_err(|_| error("E_STORE_KEY_FORMAT"))?);
        platform::save(id, &bytes)?;
        let saved = platform::load(id)?.ok_or_else(|| error("E_STORE_KEY_SAVE"))?;
        if saved.as_slice() != bytes.as_slice() {
            return Err(error("E_STORE_KEY_SAVE"));
        }
        m.migrated = true;
        Ok(())
    })
}

#[cfg(all(not(test), any(target_os = "macos", target_os = "linux", windows)))]
mod platform {
    use super::*;
    fn entry(id: &str) -> io::Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, id).map_err(|_| error("E_STORE_KEY_SERVICE"))
    }
    pub fn load(id: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        match entry(id)?.get_secret() {
            Ok(v) => Ok(Some(Zeroizing::new(v))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(error("E_STORE_KEY_SERVICE")),
        }
    }
    pub fn save(id: &str, bytes: &[u8]) -> io::Result<()> {
        entry(id)?
            .set_secret(bytes)
            .map_err(|_| error("E_STORE_KEY_SERVICE"))
    }
}
#[cfg(all(not(test), target_os = "android"))]
mod platform {
    use super::*;
    pub fn load(id: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        crate::android::credential_read(id)
            .map(|v| v.map(|s| Zeroizing::new(s.into_bytes())))
            .map_err(|_| error("E_STORE_KEY_SERVICE"))
    }
    pub fn save(id: &str, bytes: &[u8]) -> io::Result<()> {
        let value = std::str::from_utf8(bytes).map_err(|_| error("E_STORE_KEY_FORMAT"))?;
        crate::android::credential_write(id, value).map_err(|_| error("E_STORE_KEY_SERVICE"))
    }
}
#[cfg(all(
    not(test),
    not(any(
        target_os = "macos",
        target_os = "linux",
        target_os = "android",
        windows
    ))
))]
mod platform {
    use super::*;
    pub fn load(_: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        Err(error("E_STORE_PLATFORM"))
    }
    pub fn save(_: &str, _: &[u8]) -> io::Result<()> {
        Err(error("E_STORE_PLATFORM"))
    }
}
#[cfg(test)]
mod platform {
    use super::*;
    // Unit tests never read or modify the developer's real OS credential store.
    static STORE: OnceLock<Mutex<BTreeMap<String, Vec<u8>>>> = OnceLock::new();
    static DENIED: OnceLock<Mutex<std::collections::BTreeSet<String>>> = OnceLock::new();
    pub fn deny(id: &str) {
        DENIED
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(id.into());
    }
    pub fn remove(id: &str) {
        STORE
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .remove(id);
    }
    fn available(id: &str) -> io::Result<()> {
        if DENIED
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .contains(id)
        {
            Err(error("E_STORE_KEY_SERVICE"))
        } else {
            Ok(())
        }
    }
    pub fn load(id: &str) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        available(id)?;
        Ok(STORE
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .map(Zeroizing::new))
    }
    pub fn save(id: &str, bytes: &[u8]) -> io::Result<()> {
        available(id)?;
        STORE
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(id.into(), bytes.to_vec());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root(label: &str) -> std::path::PathBuf {
        let p =
            std::env::temp_dir().join(format!("opengodai-vault-{label}-{}", std::process::id()));
        crate::engine::private_dir(&p).unwrap();
        p
    }
    fn forget(root: &Path) {
        KEYS.get_or_init(Default::default)
            .lock()
            .unwrap()
            .remove(&account(root).unwrap());
    }
    #[test]
    fn authenticated_ciphertext_is_randomized_and_bound_to_filename_and_root() {
        let root = root("aead");
        let plain = br#"{"token":"sensitive-subscription-token"}"#;
        write(&root, "profiles.json", plain).unwrap();
        let first = fs::read(root.join("profiles.json")).unwrap();
        assert!(first.starts_with(MAGIC));
        assert!(!first.windows(plain.len()).any(|w| w == plain));
        assert_eq!(
            read(&root, "profiles.json", 1024)
                .unwrap()
                .unwrap()
                .bytes
                .as_slice(),
            plain
        );
        write(&root, "profiles.json", plain).unwrap();
        assert_ne!(first, fs::read(root.join("profiles.json")).unwrap());
        crate::engine::private_write(&root.join("sources.json"), &first).unwrap();
        assert_eq!(
            read(&root, "sources.json", 1024).err().unwrap().to_string(),
            "E_STORE_AUTH"
        );
        let mut corrupt = first.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        crate::engine::private_write(&root.join("profiles.json"), &corrupt).unwrap();
        assert_eq!(
            read(&root, "profiles.json", 1024)
                .err()
                .unwrap()
                .to_string(),
            "E_STORE_AUTH"
        );
        assert_eq!(fs::read(root.join("profiles.json")).unwrap(), corrupt);
        let other = root.join("other");
        crate::engine::private_dir(&other).unwrap();
        write(&other, "profiles.json", plain).unwrap();
        crate::engine::private_write(&other.join("profiles.json"), &first).unwrap();
        assert!(read(&other, "profiles.json", 1024).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_migration_round_trips_after_restart_and_rejects_plaintext_downgrade() {
        let root = root("legacy");
        let plain = br#"{"sources":[{"url":"https://example.invalid/?token=private"}]}"#;
        crate::engine::private_write(&root.join("sources.json"), plain).unwrap();
        #[cfg(target_os = "macos")]
        {
            check(&root).unwrap();
            assert_eq!(fs::read(root.join("sources.json")).unwrap(), plain);
        }
        let old = read(&root, "sources.json", 1024).unwrap().unwrap();
        assert!(old.legacy);
        serde_json::from_slice::<serde_json::Value>(&old.bytes).unwrap();
        migrate(&root, "sources.json", &old).unwrap();
        finish_migration(&root).unwrap();
        forget(&root);
        assert_eq!(
            read(&root, "sources.json", 1024)
                .unwrap()
                .unwrap()
                .bytes
                .as_slice(),
            plain
        );
        crate::engine::private_write(&root.join("sources.json"), plain).unwrap();
        assert_eq!(
            read(&root, "sources.json", 1024).err().unwrap().to_string(),
            "E_STORE_DOWNGRADE"
        );
        assert_eq!(fs::read(root.join("sources.json")).unwrap(), plain);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn missing_or_unavailable_keys_never_reset_or_write_plaintext() {
        let root = root("missing");
        let plain = br#"{"password":"private"}"#;
        write(&root, "profiles.json", plain).unwrap();
        let original = fs::read(root.join("profiles.json")).unwrap();
        forget(&root);
        platform::remove(&account(&root).unwrap());
        assert_eq!(
            read(&root, "profiles.json", 1024)
                .err()
                .unwrap()
                .to_string(),
            "E_STORE_KEY_MISSING"
        );
        assert!(write(&root, "profiles.json", b"replacement").is_err());
        #[cfg(target_os = "macos")]
        assert_eq!(check(&root).unwrap_err().to_string(), "E_STORE_KEY_MISSING");
        assert_eq!(fs::read(root.join("profiles.json")).unwrap(), original);
        let legacy = root.join("legacy");
        crate::engine::private_dir(&legacy).unwrap();
        crate::engine::private_write(&legacy.join("profiles.json"), plain).unwrap();
        platform::deny(&account(&legacy).unwrap());
        assert!(read(&legacy, "profiles.json", 1024).is_err());
        assert!(write(&legacy, "profiles.json", plain).is_err());
        assert_eq!(fs::read(legacy.join("profiles.json")).unwrap(), plain);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn size_permissions_and_symlinks_are_rejected_without_changing_files() {
        let root = root("paths");
        write(&root, "profiles.json", b"larger than limit").unwrap();
        assert!(read(&root, "profiles.json", 1).is_err());
        assert!(write(&root, "../other", b"x").is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            symlink(root.join("profiles.json"), root.join("sources.json")).unwrap();
            assert!(read(&root, "sources.json", 1024).is_err());
            fs::set_permissions(
                root.join("profiles.json"),
                fs::Permissions::from_mode(0o644),
            )
            .unwrap();
            assert!(read(&root, "profiles.json", 1024).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }
}
