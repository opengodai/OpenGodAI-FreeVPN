//! A fixed, root-owned helper with tightly scoped sudo authorization, installed once.
//! No stored administrator password, shell command API or unrestricted sudo rule.
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const BUNDLE: &str = "/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app";
const RULE: &str = "/private/etc/sudoers.d/opengodai-freevpn";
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
    let stage = base.join(format!(".opengodai-{}", std::process::id()));
    fs::create_dir(&stage).map_err(|_| "E_HELPER_INSTALL")?;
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
        let _ = fs::remove_dir_all(stage);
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
        .open(&rule_stage)
        .map_err(|_| "E_HELPER_INSTALL")?;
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
    if Path::new(BUNDLE).exists() {
        if !protected(Path::new(BUNDLE)) {
            return Err("E_HELPER_INSTALL".into());
        }
        fs::remove_dir_all(BUNDLE).map_err(|_| "E_HELPER_INSTALL")?;
    }
    fs::rename(stage, BUNDLE).map_err(|_| "E_HELPER_INSTALL")?;
    fs::rename(rule_stage, RULE).map_err(|_| "E_HELPER_INSTALL")?;
    Ok(())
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
