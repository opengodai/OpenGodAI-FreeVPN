//! A fixed, root-owned helper with tightly scoped sudo authorization, installed once.
//! No stored administrator password, shell command API or unrestricted sudo rule.
use std::{
    fs::{self, File, OpenOptions},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const BUNDLE: &str = "/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app";
const RULE: &str = "/private/etc/sudoers.d/opengodai-freevpn";
// Only paths created by this installation are owned by this guard. A failed
// rollback keeps the previous bundle available for recovery rather than deleting it.
struct StagedArtifact {
    path: PathBuf,
    directory: bool,
    retain: bool,
}
impl StagedArtifact {
    fn new(path: PathBuf, directory: bool) -> Self {
        Self {
            path,
            directory,
            retain: false,
        }
    }
}
impl Drop for StagedArtifact {
    fn drop(&mut self) {
        if !self.retain {
            if self.directory {
                let _ = fs::remove_dir_all(&self.path);
            } else {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}
fn swap_bundles(a: &Path, b: &Path) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let a = std::ffi::CString::new(a.as_os_str().as_bytes()).map_err(|_| "E_HELPER_INSTALL")?;
    let b = std::ffi::CString::new(b.as_os_str().as_bytes()).map_err(|_| "E_HELPER_INSTALL")?;
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err("E_HELPER_INSTALL".into());
    }
    Ok(())
}
fn activate_bundle(
    stage: &mut StagedArtifact,
    target: &Path,
    commit_rule: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let previous = target.symlink_metadata().is_ok();
    if previous {
        swap_bundles(&stage.path, target)?;
    } else {
        fs::rename(&stage.path, target).map_err(|_| "E_HELPER_INSTALL")?;
    }
    if let Err(error) = commit_rule() {
        let rollback = if previous {
            swap_bundles(&stage.path, target)
        } else {
            fs::rename(target, &stage.path).map_err(|_| "E_HELPER_INSTALL".to_owned())
        };
        if rollback.is_err() {
            stage.retain = true;
            return Err("E_HELPER_ROLLBACK".into());
        }
        return Err(error);
    }
    Ok(())
}
fn installation_lock(path: &Path, owner: u32) -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| "E_HELPER_INSTALL")?;
    let meta = file.metadata().map_err(|_| "E_HELPER_INSTALL")?;
    if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
        return Err("E_HELPER_INSTALL".into());
    }
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("E_HELPER_INSTALL_BUSY".into());
    }
    Ok(file)
}
fn executable() -> PathBuf {
    Path::new(BUNDLE).join("Contents/MacOS/ai-free-vpn")
}
fn code_hash(pid: u32) -> Result<[u8; 20], String> {
    unsafe extern "C" {
        fn csops(pid: libc::pid_t, ops: u32, data: *mut libc::c_void, size: usize) -> libc::c_int;
    }
    let mut hash = [0u8; 20];
    if unsafe { csops(pid as i32, 5, hash.as_mut_ptr().cast(), hash.len()) } != 0 || hash == [0; 20]
    {
        return Err("E_HELPER_IDENTITY".into());
    }
    Ok(hash)
}
pub(crate) fn verify_parent(pid: u32) -> Result<(), String> {
    if pid < 2 || pid > i32::MAX as u32 || code_hash(pid)? != code_hash(std::process::id())? {
        return Err("E_HELPER_IDENTITY".into());
    }
    Ok(())
}
fn display_hash(path: &Path) -> Result<String, String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["-d", "--verbose=4"])
        .arg(path)
        .output()
        .map_err(|_| "E_HELPER_IDENTITY")?;
    if !output.status.success() {
        return Err("E_HELPER_IDENTITY".into());
    }
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .find_map(|l| l.strip_prefix("CDHash=").map(str::to_owned))
        .ok_or("E_HELPER_IDENTITY".into())
}
fn protected(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|m| !m.file_type().is_symlink() && m.uid() == 0 && m.mode() & 0o022 == 0)
}
fn installed() -> bool {
    [
        Path::new("/Library/PrivilegedHelperTools"),
        Path::new(BUNDLE),
        Path::new(BUNDLE).join("Contents").as_path(),
        Path::new(BUNDLE).join("Contents/MacOS").as_path(),
        executable().as_path(),
        Path::new(RULE),
    ]
    .iter()
    .all(|p| protected(p))
        && display_hash(&executable()).is_ok_and(|hash| {
            code_hash(std::process::id())
                .is_ok_and(|own| hash == own.iter().map(|b| format!("{b:02x}")).collect::<String>())
        })
}
pub(crate) fn command(action: &str, args: &[&std::ffi::OsStr]) -> Result<Command, String> {
    if !["--vpn-helper", "--vpn-helper-release"].contains(&action) {
        return Err("E_HELPER_ACTION".into());
    }
    if !installed() {
        let exe = std::env::current_exe().map_err(|_| "E_HELPER_INSTALL")?;
        let uid = unsafe { libc::getuid() };
        let shell = format!(
            "'{}' --install-system-helper {}",
            exe.to_string_lossy().replace('\'', "'\\''"),
            uid
        );
        let script = format!(
            "do shell script {} with administrator privileges",
            serde_json::to_string(&shell).map_err(|_| "E_HELPER_INSTALL")?
        );
        let status = Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "E_HELPER_INSTALL")?;
        if !status.success() || !installed() {
            return Err("E_HELPER_INSTALL".into());
        }
    }
    let mut cmd = Command::new("/usr/bin/sudo");
    cmd.args(["-n", "--"])
        .arg(executable())
        .arg(action)
        .args(args);
    Ok(cmd)
}
fn checked_run(cmd: &mut Command) -> Result<(), String> {
    if !cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "E_HELPER_INSTALL")?
        .success()
    {
        return Err("E_HELPER_INSTALL".into());
    }
    Ok(())
}
pub(crate) fn install(uid: u32) -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 || uid < 501 {
        return Err("E_HELPER_INSTALL".into());
    }
    let name = unsafe {
        let p = libc::getpwuid(uid);
        if p.is_null() {
            return Err("E_HELPER_INSTALL".into());
        }
        std::ffi::CStr::from_ptr((*p).pw_name)
            .to_string_lossy()
            .into_owned()
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err("E_HELPER_INSTALL".into());
    }
    let exe = std::env::current_exe().map_err(|_| "E_HELPER_INSTALL")?;
    let source = exe
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or("E_HELPER_INSTALL")?;
    checked_run(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(source),
    )?;
    let base = Path::new("/Library/PrivilegedHelperTools");
    if !base.exists() {
        fs::create_dir(base).map_err(|_| "E_HELPER_INSTALL")?;
        fs::set_permissions(base, fs::Permissions::from_mode(0o755))
            .map_err(|_| "E_HELPER_INSTALL")?;
    }
    if !protected(base) {
        return Err("E_HELPER_INSTALL".into());
    }
    let _lock = installation_lock(&base.join(".opengodai-install.lock"), 0)?;
    let stage = base.join(format!(".opengodai-{}", std::process::id()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&stage)
        .map_err(|_| "E_HELPER_INSTALL")?;
    let mut staged_bundle = StagedArtifact::new(stage.clone(), true);
    checked_run(Command::new("/usr/bin/ditto").arg(source).arg(&stage))?;
    checked_run(
        Command::new("/usr/sbin/chown")
            .args(["-R", "-P", "root:wheel"])
            .arg(&stage),
    )?;
    checked_run(Command::new("/bin/chmod").args(["-R", "go-w"]).arg(&stage))?;
    checked_run(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&stage),
    )?;
    let hash = code_hash(std::process::id())?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if display_hash(&stage.join("Contents/MacOS/ai-free-vpn"))? != hash {
        return Err("E_HELPER_IDENTITY".into());
    }
    let rule = format!(
        "# Fixed OpenGodAI helper only. No shell, SETENV or wildcard executable.\n{name} ALL=(root) NOPASSWD: {} --vpn-helper *, {} --vpn-helper-release *\n",
        executable().display(),
        executable().display()
    );
    let rule_stage =
        Path::new("/private/etc/sudoers.d").join(format!(".opengodai-{}", std::process::id()));
    if !protected(Path::new("/private/etc/sudoers.d")) {
        return Err("E_HELPER_INSTALL".into());
    }
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o440)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&rule_stage)
        .map_err(|_| "E_HELPER_INSTALL")?;
    let _staged_rule = StagedArtifact::new(rule_stage.clone(), false);
    file.write_all(rule.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|_| "E_HELPER_INSTALL")?;
    fs::set_permissions(&rule_stage, fs::Permissions::from_mode(0o440))
        .map_err(|_| "E_HELPER_INSTALL")?;
    checked_run(
        Command::new("/usr/sbin/visudo")
            .args(["-c", "-f"])
            .arg(&rule_stage),
    )?;
    if Path::new(BUNDLE).symlink_metadata().is_ok() {
        if !protected(Path::new(BUNDLE)) {
            return Err("E_HELPER_INSTALL".into());
        }
    }
    // Staging starts private. The installed, root-owned code must be readable
    // by the GUI so it can verify the helper identity without reauthorizing.
    fs::set_permissions(&stage, fs::Permissions::from_mode(0o755))
        .map_err(|_| "E_HELPER_INSTALL")?;
    activate_bundle(&mut staged_bundle, Path::new(BUNDLE), || {
        fs::rename(&rule_stage, RULE).map_err(|_| "E_HELPER_INSTALL".into())
    })
}
pub(crate) fn entry() -> bool {
    let args = std::env::args().collect::<Vec<_>>();
    if args.get(1).map(String::as_str) != Some("--install-system-helper") {
        return false;
    }
    let result = if args.len() == 3 {
        install(args[2].parse().unwrap_or(0))
    } else {
        Err("E_HELPER_INSTALL".into())
    };
    if result.is_err() {
        std::process::exit(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    fn fixture() -> StagedArtifact {
        let sequence = FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "opengodai-mac-helper-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            sequence
        ));
        fs::create_dir(&path).unwrap();
        StagedArtifact::new(path, true)
    }
    #[test]
    fn bundle_exchange_keeps_previous_helper_until_authorization_commit() {
        let root = fixture();
        let target = root.path.join("helper.app");
        let stage_path = root.path.join("new.app");
        fs::create_dir(&target).unwrap();
        fs::create_dir(&stage_path).unwrap();
        fs::write(target.join("binary"), b"old").unwrap();
        fs::write(stage_path.join("binary"), b"new").unwrap();
        let mut stage = StagedArtifact::new(stage_path.clone(), true);
        activate_bundle(&mut stage, &target, || {
            assert_eq!(fs::read(target.join("binary")).unwrap(), b"new");
            assert_eq!(fs::read(stage_path.join("binary")).unwrap(), b"old");
            Ok(())
        })
        .unwrap();
        drop(stage);
        assert!(!stage_path.exists());
        assert_eq!(fs::read(target.join("binary")).unwrap(), b"new");
    }
    #[test]
    fn authorization_failure_restores_existing_helper_and_cleans_stage() {
        for previous in [false, true] {
            let root = fixture();
            let target = root.path.join("helper.app");
            let stage_path = root.path.join("new.app");
            if previous {
                fs::create_dir(&target).unwrap();
                fs::write(target.join("binary"), b"old").unwrap();
            }
            fs::create_dir(&stage_path).unwrap();
            fs::write(stage_path.join("binary"), b"new").unwrap();
            let mut stage = StagedArtifact::new(stage_path.clone(), true);
            assert_eq!(
                activate_bundle(&mut stage, &target, || {
                    fs::rename(root.path.join("missing-rule"), root.path.join("rule"))
                        .map_err(|_| "E_HELPER_INSTALL".to_owned())
                })
                .unwrap_err(),
                "E_HELPER_INSTALL"
            );
            assert_eq!(target.exists(), previous);
            if previous {
                assert_eq!(fs::read(target.join("binary")).unwrap(), b"old");
            }
            drop(stage);
            assert!(!stage_path.exists());
        }
    }
    #[test]
    fn failed_rollback_preserves_previous_bundle_for_recovery() {
        let root = fixture();
        let target = root.path.join("helper.app");
        let stage_path = root.path.join("new.app");
        fs::create_dir(&target).unwrap();
        fs::create_dir(&stage_path).unwrap();
        fs::write(target.join("binary"), b"old").unwrap();
        let mut stage = StagedArtifact::new(stage_path.clone(), true);
        assert_eq!(
            activate_bundle(&mut stage, &target, || {
                // A filesystem failure also makes the reverse exchange impossible.
                fs::remove_dir(&target).unwrap();
                Err("E_HELPER_INSTALL".into())
            })
            .unwrap_err(),
            "E_HELPER_ROLLBACK"
        );
        drop(stage);
        assert_eq!(fs::read(stage_path.join("binary")).unwrap(), b"old");
    }
    #[test]
    fn install_lock_serializes_and_rejects_unsafe_files() {
        use std::os::unix::fs::symlink;
        let root = fixture();
        let path = root.path.join("install.lock");
        let uid = unsafe { libc::geteuid() };
        let held = installation_lock(&path, uid).unwrap();
        assert!(installation_lock(&path, uid).is_err());
        drop(held);
        drop(installation_lock(&path, uid).unwrap());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
        assert!(installation_lock(&path, uid).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let alias = root.path.join("alias");
        symlink(&path, &alias).unwrap();
        assert!(installation_lock(&alias, uid).is_err());
        fs::remove_file(&alias).unwrap();
        fs::hard_link(&path, &alias).unwrap();
        assert!(installation_lock(&path, uid).is_err());
    }
    #[test]
    fn helper_rejects_unknown_actions_and_invalid_process_identity() {
        assert!(command("--arbitrary-shell", &[]).is_err());
        assert!(verify_parent(0).is_err());
        assert!(verify_parent(u32::MAX).is_err());
        if unsafe { libc::geteuid() } != 0 {
            assert!(install(501).is_err());
        }
    }
}
