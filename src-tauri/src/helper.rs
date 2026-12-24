//! Short-lived privileged supervisor. Only verified, private snapshots run as root.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
use std::path::Path;

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
#[path = "helper_updates.rs"]
mod updates;
#[cfg(target_os = "windows")]
#[path = "helper_windows.rs"]
mod windows_supervisor;

// Match the Unix supervisor's backoff policy. A healthy session resets
// the budget. Intentional stops take precedence over any pending retry.
#[cfg(any(windows, test))]
fn restart_delay(
    enabled: bool,
    attempts: &mut u32,
    healthy_for: std::time::Duration,
) -> Option<std::time::Duration> {
    if !enabled {
        return None;
    }
    if healthy_for > std::time::Duration::from_secs(30) {
        *attempts = 0;
    }
    if *attempts >= 8 {
        return None;
    }
    let seconds = (1u64 << *attempts).min(30);
    *attempts += 1;
    Some(std::time::Duration::from_secs(seconds))
}
/// Consumes the application's request for a new core. Removing the entry never follows a link,
/// and its content is never read.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
fn take_restart(runtime: &Path) -> bool {
    // An entry that cannot be removed yet, because it is still being written, is tried again on
    // the next pass. A request must never end a running session.
    std::fs::remove_file(runtime.join("restart")).is_ok()
}
#[test]
fn restart_request_is_consumed_once_and_never_follows_a_link() {
    let root = std::env::temp_dir().join(format!("freevpn-restart-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    assert!(!take_restart(&root));
    std::fs::write(root.join("restart"), b"restart").unwrap();
    assert!(take_restart(&root));
    assert!(!take_restart(&root));
    #[cfg(unix)]
    {
        std::fs::write(root.join("kept"), b"kept").unwrap();
        std::os::unix::fs::symlink(root.join("kept"), root.join("restart")).unwrap();
        assert!(take_restart(&root));
        assert!(root.join("kept").exists());
    }
    // Something that cannot be removed as a file is ignored.
    std::fs::create_dir(root.join("restart")).unwrap();
    assert!(!take_restart(&root));
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn bounded_restart_requires_consent_and_resets_after_healthy_session() {
    use std::time::Duration;
    let mut attempts = 0;
    assert_eq!(restart_delay(false, &mut attempts, Duration::ZERO), None);
    for delay in [1, 2, 4, 8, 16, 30, 30, 30] {
        assert_eq!(
            restart_delay(true, &mut attempts, Duration::ZERO),
            Some(Duration::from_secs(delay))
        );
    }
    assert_eq!(
        restart_delay(true, &mut attempts, Duration::from_secs(1)),
        None
    );
    assert_eq!(
        restart_delay(true, &mut attempts, Duration::from_secs(31)),
        Some(Duration::from_secs(1))
    );
}

pub fn entry() -> bool {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(windows)]
    if args.get(1).map(String::as_str) == Some("--vpn-helper-release") {
        if args.len() != 2 || windows_supervisor::release().is_err() {
            std::process::exit(1);
        }
        return true;
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if args.get(1).map(String::as_str) == Some("--vpn-helper-release") {
        if args.len() != 4
            || supervisor::release_guard(Path::new(&args[2]), args[3].parse().unwrap_or(0)).is_err()
        {
            std::process::exit(1);
        }
        return true;
    }
    if args.get(1).map(String::as_str) != Some("--vpn-helper") {
        return false;
    }
    if args.len() != 5 {
        std::process::exit(64);
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let result = supervisor::run(
        Path::new(&args[2]),
        Path::new(&args[3]),
        args[4].parse().unwrap_or(0),
    );
    #[cfg(target_os = "windows")]
    let result = windows_supervisor::run(
        Path::new(&args[2]),
        Path::new(&args[3]),
        args[4].parse().unwrap_or(0),
    );
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    let result: Result<(), String> =
        Err("This platform does not yet support safe privileged TUN shutdown.".into());
    if result.is_err() {
        std::process::exit(1);
    }
    true
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn validate_owned_tun(bytes: &[u8]) -> Result<(), String> {
    supervisor::validate_config(bytes)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod supervisor {
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};
    use std::{
        fs::{self, File, OpenOptions},
        io::{Read, Write},
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        },
        path::{Path, PathBuf},
        process::{Child, Command, Stdio},
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };
    type Result<T> = std::result::Result<T, String>;
    static STOP: AtomicBool = AtomicBool::new(false);
    static CORE_LAUNCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    static CORE_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    extern "C" fn stop_signal(_: i32) {
        STOP.store(true, Ordering::Relaxed);
    }
    #[cfg(target_os = "macos")]
    const ROOT: &str = "/Library/Application Support/AI Free VPN Helper";
    #[cfg(target_os = "linux")]
    const ROOT: &str = "/var/lib/ai-free-vpn-helper";
    #[cfg(target_os = "macos")]
    const INTERFACE: &str = "utun66";
    #[cfg(target_os = "linux")]
    const INTERFACE: &str = "aifreevpn0";

    fn io_error(_: std::io::Error) -> String {
        "A private helper file or system operation failed.".into()
    }
    fn nofollow(path: &Path, write: bool) -> Result<File> {
        OpenOptions::new()
            .read(true)
            .write(write)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
            .open(path)
            .map_err(io_error)
    }
    fn checked_file(path: &Path, owner: u32, write: bool) -> Result<File> {
        let file = nofollow(path, write)?;
        let meta = file.metadata().map_err(io_error)?;
        if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err("A regular, private, single-owner helper file is required.".into());
        }
        Ok(file)
    }
    fn read_bounded(mut file: File, maximum: u64) -> Result<Vec<u8>> {
        if !file.metadata().map_err(io_error)?.is_file() {
            return Err("A regular helper input file is required.".into());
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(maximum + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 > maximum {
            return Err("Helper input is too large.".into());
        }
        Ok(bytes)
    }
    struct Ready {
        directory: File,
        owner: u32,
    }
    impl Ready {
        fn new(runtime: &Path, owner: u32) -> Result<Self> {
            if runtime.join("ready.json").symlink_metadata().is_ok() {
                checked_file(&runtime.join("ready.json"), owner, false)?;
            }
            let directory = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(runtime)
                .map_err(io_error)?;
            let m = directory.metadata().map_err(io_error)?;
            if !m.is_dir() || m.uid() != owner || m.mode() & 0o077 != 0 {
                return Err("A private GUI runtime directory is required.".into());
            }
            Ok(Self { directory, owner })
        }
        fn write(&mut self, bytes: &[u8]) -> Result<()> {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let name = std::ffi::CString::new(format!("ready-{}-{nonce}.new", std::process::id()))
                .unwrap();
            let target = std::ffi::CString::new("ready.json").unwrap();
            let dir = self.directory.as_raw_fd();
            let fd = unsafe {
                libc::openat(
                    dir,
                    name.as_ptr(),
                    libc::O_WRONLY
                        | libc::O_CREAT
                        | libc::O_EXCL
                        | libc::O_NOFOLLOW
                        | libc::O_CLOEXEC,
                    0o600,
                )
            };
            if fd < 0 {
                return Err("Cannot create an atomic status record.".into());
            }
            let mut file = unsafe { File::from_raw_fd(fd) };
            let result = (|| {
                if unsafe { libc::fchown(fd, self.owner, !0 as libc::gid_t) } != 0 {
                    return Err("Cannot set status record owner.".into());
                }
                file.write_all(bytes)
                    .and_then(|_| file.sync_all())
                    .map_err(io_error)?;
                if unsafe { libc::renameat(dir, name.as_ptr(), dir, target.as_ptr()) } != 0 {
                    return Err("Cannot commit status record.".into());
                }
                self.directory.sync_all().map_err(io_error)
            })();
            if result.is_err() {
                unsafe {
                    libc::unlinkat(dir, name.as_ptr(), 0);
                }
            }
            result
        }
    }
    fn status(file: &mut Ready, state: &str, error: Option<&str>) -> Result<()> {
        let mut value = json!({"ready":state == "connected", "state":state,"recoveryPending":Path::new(ROOT).join("recovery.json").exists(),"corePid":CORE_PID.load(Ordering::Relaxed),"coreLaunch":CORE_LAUNCH.load(Ordering::Relaxed)});
        #[cfg(target_os = "macos")]
        {
            value["guardActive"] = json!(crate::network_guard::active(Path::new(ROOT)));
            value["recoveryPending"] = json!(
                value["recoveryPending"] == true || crate::network_guard::pending(Path::new(ROOT))
            );
        }
        if let Some(error) = error {
            value["error"] = json!(error);
        }
        let bytes = serde_json::to_vec(&value).map_err(|_| "Cannot encode helper state.")?;
        file.write(&bytes)
    }
    fn private_root() -> Result<PathBuf> {
        let root = PathBuf::from(ROOT);
        match fs::DirBuilder::new().mode(0o700).create(&root) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(io_error(error)),
        }
        let meta = fs::symlink_metadata(&root).map_err(io_error)?;
        if !meta.is_dir() || meta.uid() != 0 || meta.mode() & 0o077 != 0 {
            return Err("The privileged helper directory is not root-private.".into());
        }
        Ok(root)
    }
    fn write_new(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .map_err(io_error)?;
        file.write_all(bytes).map_err(io_error)?;
        file.sync_all().map_err(io_error)
    }
    fn root_lock(root: &Path) -> Result<File> {
        let path = root.join("supervisor.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .map_err(io_error)?;
        if file.metadata().map_err(io_error)?.uid() != 0 {
            return Err("Invalid supervisor lock.".into());
        }
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Another VPN supervisor is still active.".into());
        }
        Ok(file)
    }
    struct ChildGuard {
        child: Child,
        reaped: bool,
    }
    impl ChildGuard {
        fn spawn(command: &mut Command) -> Result<Self> {
            Ok(Self {
                child: command.spawn().map_err(io_error)?,
                reaped: false,
            })
        }
        fn exited(&mut self) -> Result<bool> {
            if self.reaped {
                return Ok(true);
            }
            self.reaped = self.child.try_wait().map_err(io_error)?.is_some();
            Ok(self.reaped)
        }
        fn stop(&mut self) -> Result<()> {
            if self.exited().unwrap_or(false) {
                return Ok(());
            }
            unsafe {
                libc::kill(self.child.id() as i32, libc::SIGINT);
            }
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                if self.exited().unwrap_or(false) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            self.child.kill().map_err(io_error)?;
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline {
                if self.exited().unwrap_or(false) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err("The VPN core could not be reaped; recovery data was retained.".into())
        }
    }
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
    fn clean_command(path: &Path) -> Command {
        let mut command = Command::new(path);
        command
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("LANG", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
    fn output(command: &mut Command) -> Result<String> {
        command.stdout(Stdio::piped());
        let mut child = ChildGuard::spawn(command)?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !child.exited()? {
            if Instant::now() >= deadline {
                return Err("A system network command timed out.".into());
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !child.child.wait().map_err(io_error)?.success() {
            return Err("A system network command failed.".into());
        }
        let mut text = String::new();
        if let Some(stdout) = child.child.stdout.take() {
            stdout
                .take(65536)
                .read_to_string(&mut text)
                .map_err(io_error)?;
        }
        Ok(text)
    }
    fn parent_uid(pid: u32) -> Result<u32> {
        if pid < 2 || pid > i32::MAX as u32 {
            return Err("Invalid parent process.".into());
        }
        #[cfg(target_os = "linux")]
        {
            fs::metadata(format!("/proc/{pid}"))
                .map(|m| m.uid())
                .map_err(io_error)
        }
        #[cfg(target_os = "macos")]
        {
            output(clean_command(Path::new("/bin/ps")).args([
                "-o",
                "uid=",
                "-p",
                &pid.to_string(),
            ]))?
            .trim()
            .parse()
            .map_err(|_| "Cannot identify the GUI owner.".into())
        }
    }
    fn executable_path(pid: u32) -> Option<PathBuf> {
        #[cfg(target_os = "linux")]
        {
            fs::read_link(format!("/proc/{pid}/exe")).ok()
        }
        #[cfg(target_os = "macos")]
        {
            let mut bytes = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
            let count = unsafe {
                libc::proc_pidpath(pid as i32, bytes.as_mut_ptr().cast(), bytes.len() as u32)
            };
            if count <= 0 {
                return None;
            }
            let end = bytes.iter().position(|b| *b == 0).unwrap_or(count as usize);
            Some(PathBuf::from(
                String::from_utf8_lossy(&bytes[..end]).as_ref(),
            ))
        }
    }
    fn interface_exists() -> bool {
        let name = std::ffi::CString::new(INTERFACE).expect("constant interface name");
        unsafe { libc::if_nametoindex(name.as_ptr()) != 0 }
    }
    #[derive(Default, Serialize, Deserialize)]
    struct Recovery {
        pid: Option<u32>,
        executable: PathBuf,
        dns: Vec<(String, Vec<String>)>,
        linux_dns: bool,
    }
    impl Recovery {
        fn save(&self, root: &Path) -> Result<()> {
            let temporary = root.join("recovery.new");
            // This directory is root-only and held under an exclusive lock.
            if temporary.exists() {
                fs::remove_file(&temporary).map_err(io_error)?;
            }
            write_new(
                &temporary,
                &serde_json::to_vec(self).map_err(|_| "Cannot encode recovery data.")?,
                0o600,
            )?;
            fs::rename(&temporary, root.join("recovery.json")).map_err(io_error)?;
            File::open(root)
                .and_then(|f| f.sync_all())
                .map_err(io_error)
        }
        fn restore_dns(&self) -> Result<()> {
            let mut failed = false;
            #[cfg(target_os = "macos")]
            for (service, addresses) in &self.dns {
                let mut cmd = clean_command(Path::new("/usr/sbin/networksetup"));
                cmd.args(["-setdnsservers", service]);
                if addresses.is_empty() {
                    cmd.arg("Empty");
                } else {
                    cmd.args(addresses);
                }
                if output(&mut cmd).is_err() {
                    failed = true;
                }
            }
            #[cfg(target_os = "linux")]
            if self.linux_dns && interface_exists() {
                let mut cmd = clean_command(Path::new("/usr/bin/resolvectl"));
                if output(cmd.args(["revert", INTERFACE])).is_err() {
                    failed = true;
                }
            }
            if failed {
                Err("DNS restoration failed; the root recovery record was retained. Retry disconnect or restart the app.".into())
            } else {
                Ok(())
            }
        }
    }
    fn recover_previous(root: &Path) -> Result<()> {
        let path = root.join("recovery.json");
        if !path.exists() {
            return Ok(());
        }
        let record: Recovery =
            serde_json::from_slice(&read_bounded(checked_file(&path, 0, false)?, 65536)?)
                .map_err(|_| "Invalid root recovery record.")?;
        let directory = record
            .executable
            .parent()
            .ok_or("Invalid recovery executable.")?;
        if directory.parent() != Some(root)
            || record.executable.file_name() != Some(std::ffi::OsStr::new("xray"))
            || !directory
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("run-"))
        {
            return Err("Recovery executable is outside the root-owned run directory.".into());
        }
        let mut candidates = vec![];
        if let Some(pid) = record.pid {
            candidates.push(pid);
        }
        #[cfg(target_os = "macos")]
        {
            let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
            if count <= 0 {
                return Err(
                    "Cannot enumerate orphaned VPN processes; recovery was retained.".into(),
                );
            }
            let mut pids = vec![0i32; count as usize + 256];
            let size = (pids.len() * std::mem::size_of::<i32>()) as i32;
            let actual = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) };
            if actual <= 0 || actual as usize >= pids.len() {
                return Err("Cannot confirm orphaned VPN process cleanup.".into());
            }
            candidates.extend(
                pids.into_iter()
                    .take(actual as usize)
                    .filter(|p| *p > 1)
                    .map(|p| p as u32)
                    .filter(|p| executable_path(*p).as_ref() == Some(&record.executable)),
            );
        }
        candidates.sort_unstable();
        candidates.dedup();
        for pid in candidates {
            if executable_path(pid).as_ref() == Some(&record.executable) {
                unsafe {
                    libc::kill(pid as i32, libc::SIGINT);
                }
                let deadline = Instant::now() + Duration::from_secs(3);
                while executable_path(pid).as_ref() == Some(&record.executable)
                    && Instant::now() < deadline
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if executable_path(pid).as_ref() == Some(&record.executable) {
                    unsafe {
                        libc::kill(pid as i32, libc::SIGKILL);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                if executable_path(pid).as_ref() == Some(&record.executable) {
                    return Err(
                        "The previous VPN process is still active; recovery was retained.".into(),
                    );
                }
            }
        }
        record.restore_dns()?;
        fs::remove_file(path).map_err(io_error)?;
        if let Some(directory) = record.executable.parent() {
            if directory.parent() == Some(root)
                && directory
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("run-"))
            {
                let _ = fs::remove_dir_all(directory);
            }
        }
        Ok(())
    }
    fn collect_dns() -> Result<Vec<(String, Vec<String>)>> {
        #[cfg(target_os = "macos")]
        {
            let services = output(
                clean_command(Path::new("/usr/sbin/networksetup")).arg("-listallnetworkservices"),
            )?;
            let mut saved = Vec::new();
            for service in services
                .lines()
                .skip(1)
                .filter(|s| !s.starts_with('*') && !s.is_empty())
            {
                let previous = output(
                    clean_command(Path::new("/usr/sbin/networksetup"))
                        .args(["-getdnsservers", service]),
                )?;
                let addresses = previous
                    .lines()
                    .filter(|s| s.parse::<std::net::IpAddr>().is_ok())
                    .map(str::to_owned)
                    .collect();
                saved.push((service.to_owned(), addresses));
            }
            Ok(saved)
        }
        #[cfg(target_os = "linux")]
        {
            Ok(Vec::new())
        }
    }
    fn no_external_files(value: &Value) -> bool {
        match value {
            Value::Object(object) => object.iter().all(|(key, value)| {
                let key = crate::full_config::security_fold(key);
                // Transport URL paths (XHTTP/WebSocket) are valid; filesystem inputs are not.
                !key.ends_with("file")
                    && key != "env"
                    && key != "masterkeylog"
                    && no_external_files(value)
            }),
            Value::Array(values) => values.iter().all(no_external_files),
            Value::String(value) => {
                crate::routing_assets::reference_name(value).is_some()
                    || !["ext:", "ext-ip:", "ext-domain:", "ext-site:"]
                        .iter()
                        .any(|prefix| value.starts_with(prefix))
            }
            _ => true,
        }
    }
    pub(super) fn validate_config(bytes: &[u8]) -> Result<()> {
        let value: Value = serde_json::from_slice(bytes).map_err(|_| "Invalid Xray JSON.")?;
        crate::full_config::validate_security_keys(&value)?;
        let object = value.as_object().ok_or("Invalid Xray configuration.")?;
        if object.keys().any(|key| {
            ![
                "log",
                "dns",
                "inbounds",
                "outbounds",
                "routing",
                "policy",
                "stats",
                "api",
                "observatory",
                "burstObservatory",
                "transport",
                "fakedns",
                "fakeDns",
                "version",
                "reverse",
                "metrics",
            ]
            .contains(&key.as_str())
        }) || !no_external_files(&value)
            || ["access", "error"].iter().any(|field| {
                value["log"][field]
                    .as_str()
                    .is_some_and(|s| !s.is_empty() && s != "none")
            })
        {
            return Err(
                "Privileged configuration contains unsupported file or control settings.".into(),
            );
        }
        if let Some(listen) = value["metrics"]["listen"].as_str() {
            if !listen
                .parse::<std::net::SocketAddr>()
                .is_ok_and(|s| s.ip().is_loopback() && s.port() >= 1024)
            {
                return Err("Metrics must listen on an unprivileged loopback port.".into());
            }
        }
        let inbounds = value["inbounds"]
            .as_array()
            .ok_or("TUN inbound required.")?;
        if value["api"]["listen"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
            || value["api"]["services"]
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s.as_str() != Some("StatsService")))
        {
            return Err("Privileged core permits only its owned loopback statistics API.".into());
        }
        if !(1..=3).contains(&inbounds.len())
            || inbounds[0]["protocol"] != "tun"
            || inbounds[0]["settings"]["name"] != INTERFACE
            || inbounds[1..].iter().any(|i| {
                i["listen"] != "127.0.0.1"
                    || !i["port"]
                        .as_u64()
                        .is_some_and(|p| (1024..=65535).contains(&p))
                    || !((i["protocol"] == "socks"
                        && i["tag"] == "proxy-in"
                        && i["settings"]["auth"] == "noauth")
                        || (i["protocol"] == "dokodemo-door"
                            && i["tag"] == "ai-free-vpn-stats-in"
                            && i["settings"]["address"] == "127.0.0.1"
                            && i["settings"]["network"] == "tcp"
                            && i["settings"]["followRedirect"] != true))
            })
        {
            return Err("Only the application's dedicated TUN interface is supported.".into());
        }
        let outbounds = value["outbounds"].as_array().ok_or("Outbounds required.")?;
        if outbounds.is_empty()
            || outbounds.iter().any(|out| {
                !crate::full_config::OFFICIAL_OUTBOUNDS
                    .contains(&out["protocol"].as_str().unwrap_or(""))
            })
        {
            return Err("Unsupported privileged outbound.".into());
        }
        Ok(())
    }
    struct Session {
        root: PathBuf,
        directory: PathBuf,
        recovery: Recovery,
        child: Option<ChildGuard>,
        finished: bool,
        release_guard: bool,
    }
    impl Session {
        fn finish(&mut self) -> Result<()> {
            if self.finished {
                return Ok(());
            }
            if let Some(child) = self.child.as_mut() {
                child.stop()?;
            }
            self.recovery.restore_dns()?;
            #[cfg(target_os = "macos")]
            if self.release_guard {
                crate::network_guard::release(&self.root)?;
            }
            let record = self.root.join("recovery.json");
            if record.exists() {
                fs::remove_file(record).map_err(io_error)?;
            }
            let _ = fs::remove_dir_all(&self.directory);
            self.finished = true;
            Ok(())
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            let _ = self.finish();
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn linux_caller(
        request_uid: Option<&str>,
        owner: u32,
        parent_executable: &Path,
        helper_executable: &Path,
        runtime: &Path,
    ) -> Result<()> {
        if request_uid.and_then(|uid| uid.parse::<u32>().ok()) != Some(owner)
            || parent_executable != helper_executable
            || !runtime.is_absolute()
            || !runtime.ends_with("runtime")
            || runtime
                .components()
                .any(|part| part == std::path::Component::ParentDir)
        {
            return Err("E_HELPER_IDENTITY".into());
        }
        Ok(())
    }

    pub fn release_guard(runtime: &Path, parent: u32) -> Result<()> {
        if unsafe { libc::geteuid() } != 0 {
            return Err("Administrator authorization required.".into());
        }
        let uid = parent_uid(parent)?;
        #[cfg(target_os = "macos")]
        if let Ok(request_uid) = std::env::var("SUDO_UID") {
            if request_uid.parse::<u32>().ok() != Some(uid) {
                return Err("E_HELPER_IDENTITY".into());
            }
        }
        #[cfg(target_os = "macos")]
        crate::macos_privilege::verify_parent(parent)?;
        #[cfg(target_os = "linux")]
        {
            linux_caller(
                std::env::var("PKEXEC_UID").ok().as_deref(),
                uid,
                &executable_path(parent).ok_or("E_HELPER_IDENTITY")?,
                &std::env::current_exe().map_err(io_error)?,
                runtime,
            )?;
            checked_file(&runtime.join("stop"), uid, false)?;
            checked_file(&runtime.join("root-session-pending"), uid, false)?;
        }
        let mut ready = Ready::new(runtime, uid)?;
        let root = private_root()?;
        let _lock = root_lock(&root)?;
        let result: Result<()> = (|| {
            recover_previous(&root)?;
            #[cfg(target_os = "macos")]
            crate::network_guard::release(&root)?;
            #[cfg(target_os = "linux")]
            if root.join("recovery.json").try_exists().map_err(io_error)? {
                return Err("The VPN recovery record is still pending.".into());
            }
            Ok(())
        })();
        match &result {
            Ok(()) => status(&mut ready, "disconnected", None)?,
            Err(error) => status(&mut ready, "error", Some(error))?,
        }
        result
    }

    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "camelCase", deny_unknown_fields)]
    struct RecoveryOptions {
        enabled: bool,
        allow_lan: bool,
        reconnect: bool,
    }

    pub fn run(config: &Path, core: &Path, parent: u32) -> Result<()> {
        #[cfg(target_os = "macos")]
        crate::macos_privilege::verify_parent(parent)?;
        if unsafe { libc::geteuid() } != 0 {
            return Err("The VPN supervisor requires administrator authorization.".into());
        }
        let uid = parent_uid(parent)?;
        #[cfg(target_os = "macos")]
        if let Ok(request_uid) = std::env::var("SUDO_UID") {
            if request_uid.parse::<u32>().ok() != Some(uid) {
                return Err("E_HELPER_IDENTITY".into());
            }
        }
        let parent_executable = executable_path(parent).ok_or("The GUI process is unavailable.")?;
        let runtime = config.parent().ok_or("Missing runtime directory.")?;
        #[cfg(target_os = "linux")]
        linux_caller(
            std::env::var("PKEXEC_UID").ok().as_deref(),
            uid,
            &parent_executable,
            &std::env::current_exe().map_err(io_error)?,
            runtime,
        )?;
        let mut ready = Ready::new(runtime, uid)?;
        let result = run_inner(
            config,
            core,
            parent,
            uid,
            &parent_executable,
            runtime,
            &mut ready,
        );
        if let Err(error) = &result {
            let _ = status(&mut ready, "error", Some(error));
        }
        result
    }
    fn run_inner(
        config: &Path,
        core: &Path,
        parent: u32,
        uid: u32,
        parent_executable: &Path,
        runtime: &Path,
        ready: &mut Ready,
    ) -> Result<()> {
        status(ready, "connecting", None)?;
        let bytes = read_bounded(checked_file(config, uid, false)?, 1_048_576)?;
        validate_config(&bytes)?;
        let options: RecoveryOptions = if runtime.join("recovery-options.json").exists() {
            serde_json::from_slice(&read_bounded(
                checked_file(&runtime.join("recovery-options.json"), uid, false)?,
                1024,
            )?)
            .map_err(|_| "Invalid recovery options.")?
        } else {
            RecoveryOptions::default()
        };
        #[cfg(not(target_os = "macos"))]
        if options.enabled {
            return Err("System network guard is not available on this platform.".into());
        }
        let core_bytes = read_bounded(nofollow(core, false)?, 134_217_728)?;
        let manifest: Value = serde_json::from_slice(&read_bounded(
            nofollow(&core.with_file_name("manifest.json"), false)?,
            16384,
        )?)
        .map_err(|_| "Invalid bundled core manifest.")?;
        // Capture immutable bytes before any privileged verification or copy.
        // User manifest hashes alone never authorize core or data updates.
        let mut assets = Vec::new();
        for name in ["geoip.dat", "geosite.dat"] {
            let data = read_bounded(nofollow(&core.with_file_name(name), false)?, 67_108_864)?;
            assets.push((name.to_owned(), data));
        }
        let graph: Value = serde_json::from_slice(&bytes).map_err(|_| "Invalid Xray JSON.")?;
        let mut routing_data = Vec::new();
        let names = crate::routing_assets::references(&graph);
        if names.len() > 8 {
            return Err("Too many routing resources".into());
        }
        let mut routing_size = 0;
        for name in names {
            let path = config
                .parent()
                .ok_or("Invalid config directory")?
                .join("routing-data")
                .join(&name);
            let data = read_bounded(
                checked_file(&path, uid, false)?,
                crate::routing_assets::MAX_ASSET,
            )?;
            crate::routing_assets::verify(&name, &data)?;
            routing_size += data.len();
            if routing_size > 64 * 1024 * 1024 {
                return Err("Routing resources exceed limit".into());
            }
            routing_data.push((name, data));
        }
        let root = private_root()?;
        let _lock = root_lock(&root)?;
        super::updates::verify(&root, core, &core_bytes, &manifest, &assets)?;
        recover_previous(&root)?;
        if interface_exists() {
            return Err("The dedicated VPN interface is already in use.".into());
        }
        unsafe {
            libc::signal(libc::SIGINT, stop_signal as *const () as libc::sighandler_t);
            libc::signal(
                libc::SIGTERM,
                stop_signal as *const () as libc::sighandler_t,
            );
        }
        let directory = root.join(format!("run-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .map_err(io_error)?;
        let mut session = Session {
            root,
            directory,
            recovery: Recovery::default(),
            child: None,
            finished: false,
            release_guard: false,
        };
        let operation = (|| -> Result<()> {
            let private_core = session.directory.join("xray");
            let private_config = session.directory.join("config.json");
            write_new(&private_core, &core_bytes, 0o700)?;
            write_new(&private_config, &bytes, 0o600)?;
            for (name, data) in &assets {
                write_new(&session.directory.join(name), data, 0o600)?;
            }
            for (name, data) in &routing_data {
                write_new(&session.directory.join(name), data, 0o600)?;
            }
            session.recovery.executable = private_core.clone();
            session.recovery.dns = collect_dns()?;
            session.recovery.linux_dns = cfg!(target_os = "linux");
            session.recovery.save(&session.root)?; // Commit before changing any OS network state.
            #[cfg(target_os = "macos")]
            if options.enabled {
                crate::network_guard::enable(
                    &session.root,
                    &serde_json::from_slice(&bytes).map_err(|_| "Invalid Xray JSON")?,
                    options.allow_lan,
                )?;
            } else {
                crate::network_guard::release(&session.root)?;
            }
            let guard_root = session.root.clone();
            let mut guard_check = Instant::now();
            let mut verify_guard = |force: bool| -> Result<()> {
                #[cfg(target_os = "macos")]
                if options.enabled && (force || guard_check.elapsed() >= Duration::from_secs(2)) {
                    crate::network_guard::verify(&guard_root)?;
                    guard_check = Instant::now();
                }
                #[cfg(not(target_os = "macos"))]
                let _ = (&guard_root, &mut guard_check, force);
                Ok(())
            };
            verify_guard(true)?;
            let mut command = clean_command(&private_core);
            command.stdout(Stdio::null()).stderr(Stdio::null());
            command
                .args(["run", "-config"])
                .arg(&private_config)
                .env("XRAY_LOCATION_ASSET", &session.directory);
            #[cfg(target_os = "linux")]
            {
                use std::os::unix::process::CommandExt;
                let supervisor_pid = std::process::id() as i32;
                unsafe {
                    command.pre_exec(move || {
                        // Also shut down the core if the supervisor is killed unexpectedly.
                        if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        if libc::getppid() != supervisor_pid {
                            return Err(std::io::Error::other("Supervisor already exited"));
                        }
                        Ok(())
                    });
                }
            }
            let stopping = || {
                STOP.load(Ordering::Relaxed)
                    || runtime.join("stop").exists()
                    || executable_path(parent).as_deref() != Some(parent_executable)
            };
            if stopping() {
                return Ok(());
            }
            session.child = Some(ChildGuard::spawn(&mut command)?);
            CORE_LAUNCH.fetch_add(1, Ordering::Relaxed);
            CORE_PID.store(
                session.child.as_ref().unwrap().child.id(),
                Ordering::Relaxed,
            );
            session.recovery.pid = session.child.as_ref().map(|c| c.child.id());
            session.recovery.save(&session.root)?;
            let deadline = Instant::now() + Duration::from_secs(10);
            while !interface_exists() {
                verify_guard(false)?;
                if session.child.as_mut().unwrap().exited()? {
                    return Err("Xray exited before creating the VPN interface.".into());
                }
                if stopping() {
                    return Ok(());
                }
                if Instant::now() >= deadline {
                    return Err("The VPN interface did not become ready.".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            #[cfg(target_os = "macos")]
            for (service, _) in &session.recovery.dns {
                output(clean_command(Path::new("/usr/sbin/networksetup")).args([
                    "-setdnsservers",
                    service,
                    "1.1.1.1",
                    "2606:4700:4700::1111",
                ]))?;
            }
            if session.child.as_mut().unwrap().exited()? {
                return Err("Xray stopped during VPN initialization.".into());
            }
            if stopping() {
                return Ok(());
            }
            status(ready, "connected", None)?;
            let mut attempts = 0u32;
            let mut healthy_since = Some(Instant::now());
            loop {
                if stopping() {
                    break;
                }
                verify_guard(false)?;
                // The application found that nothing comes back through a running core.
                let requested = super::take_restart(runtime);
                if requested || session.child.as_mut().unwrap().exited()? {
                    if healthy_since
                        .take()
                        .is_some_and(|t| t.elapsed() > Duration::from_secs(30))
                    {
                        attempts = 0;
                    }
                    if !requested && (!options.reconnect || attempts >= 8) {
                        if !options.enabled {
                            return Err("The VPN core exited unexpectedly.".into());
                        }
                        status(
                            ready,
                            "blocked",
                            Some("VPN 核心已停止，断网保护保持生效；可重试连接或解除保护"),
                        )?;
                        loop {
                            verify_guard(false)?;
                            if stopping() {
                                return Ok(());
                            }
                            if runtime.join("retry").exists() {
                                status(ready, "reconnecting", None)?;
                                fs::remove_file(runtime.join("retry")).map_err(io_error)?;
                                attempts = 0;
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                    status(ready, "reconnecting", None)?;
                    let delay = if requested {
                        Duration::ZERO
                    } else {
                        attempts += 1;
                        Duration::from_secs((1u64 << attempts.saturating_sub(1).min(5)).min(30))
                    };
                    let until = Instant::now() + delay;
                    while Instant::now() < until {
                        verify_guard(false)?;
                        if stopping() {
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    session.child.as_mut().unwrap().stop()?;
                    let deadline = Instant::now() + Duration::from_secs(2);
                    while interface_exists() && Instant::now() < deadline {
                        if stopping() {
                            return Ok(());
                        }
                        verify_guard(false)?;
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    if interface_exists() {
                        return Err(
                            "Old VPN interface did not close; network guard was retained.".into(),
                        );
                    }
                    verify_guard(true)?;
                    if stopping() {
                        return Ok(());
                    }
                    session.child = Some(ChildGuard::spawn(&mut command)?);
                    CORE_LAUNCH.fetch_add(1, Ordering::Relaxed);
                    CORE_PID.store(
                        session.child.as_ref().unwrap().child.id(),
                        Ordering::Relaxed,
                    );
                    session.recovery.pid = session.child.as_ref().map(|c| c.child.id());
                    session.recovery.save(&session.root)?;
                    let deadline = Instant::now() + Duration::from_secs(10);
                    while !interface_exists() && Instant::now() < deadline {
                        verify_guard(false)?;
                        if stopping() {
                            return Ok(());
                        }
                        if session.child.as_mut().unwrap().exited()? {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    if interface_exists() && !session.child.as_mut().unwrap().exited()? {
                        if stopping() {
                            return Ok(());
                        }
                        status(ready, "connected", None)?;
                        healthy_since = Some(Instant::now());
                    } else if !session.child.as_mut().unwrap().exited()? {
                        session.child.as_mut().unwrap().stop()?;
                    }
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            status(ready, "disconnecting", None)?;
            Ok(())
        })();
        session.release_guard = runtime.join("stop").exists();
        let cleanup = session.finish();
        cleanup?;
        operation?;
        status(ready, "disconnected", None)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn linux_caller_requires_invoking_owner_matching_binary_and_runtime() {
            let gui = "/usr/bin/ai-free-vpn";
            let runtime = "/fixture/runtime";
            let check = |uid: Option<&str>, parent: &str, path: &str| {
                linux_caller(
                    uid,
                    1000,
                    Path::new(parent),
                    Path::new(gui),
                    Path::new(path),
                )
            };
            check(Some("1000"), gui, runtime).unwrap();
            for uid in [None, Some(""), Some("1000x"), Some("1001")] {
                assert!(check(uid, gui, runtime).is_err());
            }
            assert!(check(Some("1000"), "/other/ai-free-vpn", runtime).is_err());
            for path in ["runtime", "/fixture/../runtime", "/fixture/other"] {
                assert!(check(Some("1000"), gui, path).is_err());
            }
        }

        #[test]
        fn official_json_outbounds_and_declarations_keep_privileged_file_boundary() {
            for protocol in ["hysteria", "masque", "loopback", "direct", "block"] {
                for dns_key in ["fakeDns", "fakedns"] {
                    let mut config = crate::engine::build_config(
                        json!({"tag":"proxy","protocol":protocol,"settings":{}}),
                        true,
                    );
                    config[dns_key] = json!([{"ipPool":"198.18.0.0/15","poolSize":65535}]);
                    config["version"] = json!({"min":"26","max":"26.12.22"});
                    assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_ok());
                    config["geodata"] = json!({});
                    assert!(
                        validate_config(&serde_json::to_vec(&config).unwrap())
                            .unwrap_err()
                            .contains("geodata")
                    );
                    config.as_object_mut().unwrap().remove("geodata");
                    config["outbounds"][0]["streamSettings"] =
                        json!({"tlsSettings":{"certificateFile":"fixture"}});
                    assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
                }
            }
        }
        #[test]
        fn status_commits_are_atomic_and_private() {
            let dir = std::env::temp_dir().join(format!("aifreevpn-ready-{}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            let path = dir.join("ready.json");
            crate::engine::private_write(&path, b"{\"state\":\"initial\"}").unwrap();
            let mut ready = Ready::new(&dir, unsafe { libc::geteuid() }).unwrap();
            let running = std::sync::Arc::new(AtomicBool::new(true));
            let flag = running.clone();
            let reader_path = path.clone();
            let reader = std::thread::spawn(move || {
                while flag.load(Ordering::SeqCst) {
                    let bytes = fs::read(&reader_path).unwrap();
                    let value: Value = serde_json::from_slice(&bytes).unwrap();
                    assert!(value["state"].is_string());
                }
            });
            for n in 0..100 {
                ready
                    .write(&serde_json::to_vec(&json!({"state":"connected","sequence":n})).unwrap())
                    .unwrap();
            }
            running.store(false, Ordering::SeqCst);
            reader.join().unwrap();
            let m = fs::metadata(path).unwrap();
            assert_eq!(m.mode() & 0o077, 0);
            assert_eq!(m.nlink(), 1);
            fs::remove_dir_all(dir).unwrap();
        }
        #[test]
        fn statistics_cannot_expose_management_api_or_external_listener() {
            let mut config =
                crate::engine::build_config(json!({"tag":"proxy","protocol":"vless"}), true);
            crate::traffic_stats::configure(&mut config).unwrap();
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_ok());
            config["api"]["listen"] = json!("0.0.0.0:10085");
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
            config["api"].as_object_mut().unwrap().remove("listen");
            config["api"]["services"] = json!(["HandlerService"]);
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
            config["api"]["services"] = json!(["StatsService"]);
            config["inbounds"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap()["listen"] = json!("0.0.0.0");
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
        }
        #[test]
        fn additional_inbound_must_be_strict_loopback_socks() {
            let mut config = json!({"inbounds":[{"protocol":"tun","settings":{"name":INTERFACE}},
                {"tag":"proxy-in","protocol":"socks","listen":"127.0.0.1","port":10808,"settings":{"auth":"noauth"}}],
                "outbounds":[{"protocol":"vless"}]});
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_ok());
            config["inbounds"][1]["listen"] = json!("0.0.0.0");
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
            config["inbounds"][1]["listen"] = json!("127.0.0.1");
            config["inbounds"][1]["port"] = json!(80);
            assert!(validate_config(&serde_json::to_vec(&config).unwrap()).is_err());
        }
    }
}
