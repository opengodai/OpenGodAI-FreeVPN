//! Windows privileged TUN supervisor. All unsafe blocks are narrow Win32 FFI boundaries.
//! A private console supplies CTRL_BREAK_EVENT; a kill-on-close Job Object is the crash fallback.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    ffi::c_void,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::{ffi::OsStrExt, io::FromRawHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
    Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC},
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::{
        Com::{CoCreateGuid, CoTaskMemFree},
        Console::*,
        JobObjects::*,
        SystemInformation::GetWindowsDirectoryW,
        Threading::*,
    },
    UI::{
        Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath},
        WindowsAndMessaging::{SW_HIDE, ShowWindow},
    },
};

type Result<T> = std::result::Result<T, String>;
const INTERFACE: &str = "aifreevpn0";
static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn console_stop(_: u32) -> i32 {
    STOP.store(true, Ordering::Relaxed);
    1
}
fn wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
fn error(message: &str) -> String {
    format!("{message} (Windows error {})", unsafe { GetLastError() })
}
fn check(ok: i32, message: &str) -> Result<()> {
    if ok == 0 { Err(error(message)) } else { Ok(()) }
}
struct Handle(HANDLE);
impl Handle {
    fn new(raw: HANDLE, message: &str) -> Result<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            Err(error(message))
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Local(*mut c_void);
impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                LocalFree(self.0);
            }
        }
    }
}
struct Mib(*mut c_void);
impl Drop for Mib {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                FreeMibTable(self.0);
            }
        }
    }
}
struct Sid(Vec<u32>);
impl Sid {
    fn ptr(&self) -> PSID {
        self.0.as_ptr().cast_mut().cast()
    }
}
fn process_sid(process: HANDLE) -> Result<Sid> {
    let mut raw = null_mut();
    check(
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut raw) },
        "Cannot read process token",
    )?;
    let token = Handle::new(raw, "Cannot open token")?;
    let mut length = 0;
    unsafe {
        GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut length);
    }
    if length == 0 || length > 65536 {
        return Err("Invalid process identity.".into());
    }
    let mut buffer = vec![0u64; (length as usize + 7) / 8];
    check(
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                length,
                &mut length,
            )
        },
        "Cannot read process identity",
    )?;
    let sid = unsafe { (*(buffer.as_ptr().cast::<TOKEN_USER>())).User.Sid };
    let size = unsafe { GetLengthSid(sid) };
    let output = Sid(vec![0u32; (size as usize + 3) / 4]);
    check(
        unsafe { CopySid(size, output.ptr(), sid) },
        "Cannot copy process identity",
    )?;
    Ok(output)
}
fn administrator() -> Result<()> {
    let mut raw = null_mut();
    check(
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) },
        "Cannot check elevation",
    )?;
    let token = Handle::new(raw, "Cannot open elevation token")?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0;
    check(
        unsafe {
            GetTokenInformation(
                token.0,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut returned,
            )
        },
        "Cannot read elevation",
    )?;
    if elevation.TokenIsElevated == 0 {
        return Err("Administrator authorization is required for Windows TUN.".into());
    }
    Ok(())
}
fn privileged_sid(sid: PSID) -> bool {
    unsafe {
        IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0
            || IsWellKnownSid(sid, WinLocalSystemSid) != 0
    }
}
/// Reject unexpected trustees, null DACLs, reparse points, and owner-based WRITE_DAC bypasses.
fn verify_acl(handle: HANDLE, user: Option<&Sid>, object: SE_OBJECT_TYPE) -> Result<()> {
    let mut owner = null_mut();
    let mut dacl = null_mut();
    let mut descriptor = null_mut();
    let code = unsafe {
        GetSecurityInfo(
            handle,
            object,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    if code != ERROR_SUCCESS {
        return Err("Cannot verify file security.".into());
    }
    let _descriptor = Local(descriptor);
    let owner_valid = user.map_or_else(
        || privileged_sid(owner),
        |u| unsafe { EqualSid(owner, u.ptr()) != 0 },
    );
    if !owner_valid || dacl.is_null() {
        return Err("The helper file has an unsafe owner or ACL.".into());
    }
    if user.is_none() {
        let mut control = 0;
        let mut revision = 0;
        check(
            unsafe { GetSecurityDescriptorControl(descriptor, &mut control, &mut revision) },
            "Cannot inspect protected ACL",
        )?;
        if control & SE_DACL_PROTECTED == 0 {
            return Err("The administrator ACL must disable inheritance.".into());
        }
    }
    let count = unsafe { (*dacl).AceCount };
    if count == 0 {
        return Err("The helper ACL has no usable entries.".into());
    }
    for index in 0..count {
        let mut ace = null_mut();
        check(
            unsafe { GetAce(dacl, index as u32, &mut ace) },
            "Cannot read ACL entry",
        )?;
        let header = unsafe { &*ace.cast::<ACE_HEADER>() };
        // ACCESS_DENIED_ACE is harmless; only plain allow entries are accepted otherwise.
        if header.AceType == 1 {
            continue;
        }
        if header.AceType != 0 {
            return Err("Unsupported helper ACL entry.".into());
        }
        let allow = unsafe { &*ace.cast::<ACCESS_ALLOWED_ACE>() };
        let sid = (&allow.SidStart as *const u32).cast_mut().cast();
        if !privileged_sid(sid) && !user.is_some_and(|u| unsafe { EqualSid(sid, u.ptr()) != 0 }) {
            return Err("Helper input must not be accessible to other users.".into());
        }
    }
    Ok(())
}
fn file_open(
    path: &Path,
    write: bool,
    user: Option<&Sid>,
    check_acl: bool,
    directory: bool,
) -> Result<File> {
    let access = GENERIC_READ | READ_CONTROL | if write { GENERIC_WRITE } else { 0 };
    let flags = FILE_FLAG_OPEN_REPARSE_POINT
        | if directory {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
    let raw = unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            access,
            FILE_SHARE_READ,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        )
    };
    let handle = Handle::new(raw, "Cannot open helper file")?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    check(
        unsafe { GetFileInformationByHandle(handle.0, &mut info) },
        "Cannot inspect helper file",
    )?;
    if info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || ((info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory)
        || (!directory && info.nNumberOfLinks != 1)
    {
        return Err("Reparse points, hard links, and unexpected file types are forbidden.".into());
    }
    if check_acl {
        verify_acl(handle.0, user, SE_FILE_OBJECT)?;
    }
    let raw = handle.0;
    std::mem::forget(handle);
    Ok(unsafe { File::from_raw_handle(raw) })
}
fn read_bounded(file: File, maximum: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read helper input.")?;
    if bytes.len() as u64 > maximum {
        return Err("Helper input is too large.".into());
    }
    Ok(bytes)
}
fn status(file: &mut File, state: &str, issue: Option<&str>) -> Result<()> {
    publish(file, state, issue, None)
}

fn publish(
    file: &mut File,
    state: &str,
    issue: Option<&str>,
    core: Option<(u32, u32)>,
) -> Result<()> {
    let mut value = json!({"ready":state == "connected", "state":state});
    if let Some((pid, launch)) = core {
        value["corePid"] = json!(pid);
        value["coreLaunch"] = json!(launch);
    }
    if let Some(issue) = issue {
        value["error"] = json!(issue);
    }
    file.seek(SeekFrom::Start(0))
        .and_then(|_| file.set_len(0))
        .and_then(|_| file.write_all(value.to_string().as_bytes()))
        .and_then(|_| file.sync_all())
        .map_err(|_| "Cannot update VPN status.".into())
}
struct AdminSecurity(Local);
impl AdminSecurity {
    fn new() -> Result<Self> {
        let mut descriptor = null_mut();
        check(
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    wide("O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)").as_ptr(),
                    1,
                    &mut descriptor,
                    null_mut(),
                )
            },
            "Cannot create private security descriptor",
        )?;
        Ok(Self(Local(descriptor)))
    }
    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: 0,
        }
    }
    fn directory(&self, path: &Path) -> Result<File> {
        if unsafe { CreateDirectoryW(wide(path).as_ptr(), &self.attributes()) } == 0
            && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
        {
            return Err(error("Cannot create administrator directory"));
        }
        file_open(path, false, None, true, true)
    }
    fn create_file(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let raw = unsafe {
            CreateFileW(
                wide(path).as_ptr(),
                GENERIC_WRITE | READ_CONTROL,
                0,
                &self.attributes(),
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL | FILE_FLAG_WRITE_THROUGH | FILE_FLAG_OPEN_REPARSE_POINT,
                null_mut(),
            )
        };
        let handle = Handle::new(raw, "Cannot create administrator snapshot")?;
        verify_acl(handle.0, None, SE_FILE_OBJECT)?;
        let raw = handle.0;
        std::mem::forget(handle);
        let mut file = unsafe { File::from_raw_handle(raw) };
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|_| "Cannot save administrator snapshot.".into())
    }
}
fn root_directory(security: &AdminSecurity) -> Result<(PathBuf, File)> {
    let mut pointer = null_mut();
    if unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramData, 0, null_mut(), &mut pointer) } < 0 {
        return Err("Cannot locate ProgramData.".into());
    }
    let mut len = 0;
    unsafe {
        while *pointer.add(len) != 0 {
            len += 1;
        }
    }
    let root = PathBuf::from(String::from_utf16_lossy(unsafe {
        std::slice::from_raw_parts(pointer, len)
    }))
    .join("AI Free VPN Helper");
    unsafe {
        CoTaskMemFree(pointer.cast());
    }
    let hold = security.directory(&root)?; // Held without FILE_SHARE_DELETE: ancestors cannot be swapped.
    Ok((root, hold))
}
struct UpdateCache<'a> {
    root: &'a Path,
    security: &'a AdminSecurity,
}
impl super::updates::Cache for UpdateCache<'_> {
    fn load(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        if !super::updates::valid_cache_name(name) {
            return Err("Invalid private update cache name.".into());
        }
        let path = self.root.join(name);
        if unsafe { GetFileAttributesW(wide(&path).as_ptr()) } == INVALID_FILE_ATTRIBUTES {
            if matches!(
                unsafe { GetLastError() },
                ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND
            ) {
                return Ok(None);
            }
            return Err(error("Cannot inspect the administrator update cache"));
        }
        // Protected DACL, privileged owner, no reparse point, one hard link.
        read_bounded(file_open(&path, false, None, true, false)?, 8192).map(Some)
    }
    fn save(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        if !super::updates::valid_cache_name(name) || bytes.len() > 8192 {
            return Err("Invalid private update attestation.".into());
        }
        let mut id = windows_sys::core::GUID::default();
        if unsafe { CoCreateGuid(&mut id) } < 0 {
            return Err("Cannot identify an update attestation.".into());
        }
        let temporary = self.root.join(format!(
            "attestation-{:08x}-{:04x}-{:04x}-{:016x}.new",
            id.data1,
            id.data2,
            id.data3,
            u64::from_be_bytes(id.data4)
        ));
        self.security.create_file(&temporary, bytes)?;
        let result = check(
            unsafe {
                MoveFileExW(
                    wide(&temporary).as_ptr(),
                    wide(self.root.join(name)).as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            },
            "Cannot commit the administrator update attestation",
        );
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}
struct MutexGuard(Handle);
impl MutexGuard {
    fn acquire(security: &AdminSecurity) -> Result<Self> {
        let handle = Handle::new(
            unsafe {
                CreateMutexW(
                    &security.attributes(),
                    0,
                    wide("Global\\AIFreeVPNSupervisor-v1").as_ptr(),
                )
            },
            "Cannot lock VPN supervisor",
        )?;
        verify_acl(handle.0, None, SE_KERNEL_OBJECT)?;
        let result = unsafe { WaitForSingleObject(handle.0, 0) };
        if result != WAIT_OBJECT_0 && result != WAIT_ABANDONED {
            return Err("Another Windows VPN supervisor is active.".into());
        }
        Ok(Self(handle))
    }
}
impl Drop for MutexGuard {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0.0);
        }
    }
}
fn hashes() -> Result<(&'static str, &'static str)> {
    match std::env::consts::ARCH {
        "x86_64" => Ok((
            "1ca7a2cf61ba2c5d20b21a80d405b57933939751081cb289f07bd8ddf7cc3185",
            "e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce",
        )),
        "aarch64" => Ok((
            "8aa488d8520e8fe1f73891bfeffd70d621567544546fff935d6795f2b64cb8ba",
            "f7ba89005544be9d85231a9e0d5f23b2d15b3311667e2dad0debd344918a3f80",
        )),
        _ => Err("Unsupported Windows architecture.".into()),
    }
}
fn verified(path: &Path, expected: &str, maximum: u64) -> Result<Vec<u8>> {
    let bytes = read_bounded(file_open(path, false, None, false, false)?, maximum)?;
    if crate::digest::hash(&bytes) != expected {
        return Err("An executable or DLL does not match its pinned official release.".into());
    }
    Ok(bytes)
}
fn validate_config(bytes: &[u8]) -> Result<()> {
    fn no_files(value: &Value) -> bool {
        match value {
            Value::Object(map) => map.iter().all(|(key, value)| {
                let key = crate::full_config::security_fold(key);
                !key.ends_with("file") && key != "env" && key != "masterkeylog" && no_files(value)
            }),
            Value::Array(values) => values.iter().all(no_files),
            Value::String(value) => {
                crate::routing_assets::reference_name(value).is_some()
                    || !["ext:", "ext-ip:", "ext-domain:", "ext-site:"]
                        .iter()
                        .any(|prefix| value.starts_with(prefix))
            }
            _ => true,
        }
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "Invalid Xray configuration.")?;
    crate::full_config::validate_security_keys(&value)?;
    let object = value.as_object().ok_or("Invalid Xray configuration.")?;
    let inbound = value["inbounds"]
        .as_array()
        .ok_or("TUN inbound required.")?;
    let outbounds = value["outbounds"].as_array().ok_or("Outbounds required.")?;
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
    }) || !no_files(&value)
        || ["access", "error"].iter().any(|k| {
            value["log"][k]
                .as_str()
                .is_some_and(|s| !s.is_empty() && s != "none")
        })
        || value["api"]["services"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s.as_str() != Some("StatsService")))
        || value["api"]["listen"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        || value["metrics"]["listen"].as_str().is_some_and(|s| {
            !s.parse::<std::net::SocketAddr>()
                .is_ok_and(|a| a.ip().is_loopback() && a.port() >= 1024)
        })
        || !(1..=3).contains(&inbound.len())
        || inbound[0]["protocol"] != "tun"
        || inbound[0]["settings"]["name"] != INTERFACE
        || inbound[1..].iter().any(|i| {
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
        || outbounds.is_empty()
        || outbounds.iter().any(|o| {
            !crate::full_config::OFFICIAL_OUTBOUNDS.contains(&o["protocol"].as_str().unwrap_or(""))
        })
    {
        return Err("Unsupported privileged Xray configuration.".into());
    }
    // Require both address families and the upstream WFP DNS/misconfiguration guard.
    let settings = &inbound[0]["settings"];
    let routes = settings["autoSystemRoutingTable"]
        .as_array()
        .ok_or("Default routes are required.")?;
    let guards = settings["autoSystemWfpBlockLeak"]
        .as_array()
        .ok_or("Windows DNS protection is required.")?;
    if !routes.contains(&json!("0.0.0.0/0"))
        || !routes.contains(&json!("::/0"))
        || !guards.contains(&json!("dns"))
        || !guards.contains(&json!("misconfigtun"))
    {
        return Err("Dual-stack routing and Windows DNS protection are required.".into());
    }
    Ok(())
}
struct Console;
impl Console {
    fn private() -> Result<Self> {
        unsafe {
            FreeConsole();
        }
        check(
            unsafe { AllocConsole() },
            "Cannot create the VPN control console",
        )?;
        unsafe {
            ShowWindow(GetConsoleWindow(), SW_HIDE);
            SetConsoleCtrlHandler(Some(console_stop), 1);
        }
        Ok(Self)
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        unsafe {
            SetConsoleCtrlHandler(Some(console_stop), 0);
            FreeConsole();
        }
    }
}
struct CoreProcess {
    process: Handle,
    job: Handle,
    pid: u32,
    stopped: bool,
}
impl CoreProcess {
    fn start(core: &Path, config: &Path, directory: &Path, windows: &Path) -> Result<Self> {
        let job = Handle::new(
            unsafe { CreateJobObjectW(null(), null()) },
            "Cannot create VPN job",
        )?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        check(
            unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            },
            "Cannot configure VPN job",
        )?;
        let mut inheritable = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let nul = Handle::new(
            unsafe {
                CreateFileW(
                    wide("NUL").as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    &mut inheritable,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    null_mut(),
                )
            },
            "Cannot create null output",
        )?;
        let core_text = core.to_str().ok_or("Invalid core path.")?;
        let config_text = config.to_str().ok_or("Invalid configuration path.")?;
        let mut command = wide(format!("\"{core_text}\" run -config \"{config_text}\""));
        let mut environment = Vec::new();
        for (key, value) in [
            ("PATH", windows.join("System32")),
            ("SystemRoot", windows.to_path_buf()),
            ("TEMP", directory.to_path_buf()),
            ("TMP", directory.to_path_buf()),
            ("WINDIR", windows.to_path_buf()),
            ("XRAY_LOCATION_ASSET", directory.to_path_buf()),
        ] {
            environment.extend(wide(format!("{key}={}", value.display())));
        }
        environment.push(0);
        let mut startup = STARTUPINFOW::default();
        startup.cb = size_of::<STARTUPINFOW>() as u32;
        startup.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
        startup.wShowWindow = SW_HIDE as u16;
        startup.hStdInput = nul.0;
        startup.hStdOutput = nul.0;
        startup.hStdError = nul.0;
        let mut info = PROCESS_INFORMATION::default();
        check(
            unsafe {
                CreateProcessW(
                    wide(core).as_ptr(),
                    command.as_mut_ptr(),
                    null(),
                    null(),
                    1,
                    CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP | CREATE_UNICODE_ENVIRONMENT,
                    environment.as_ptr().cast(),
                    wide(directory).as_ptr(),
                    &startup,
                    &mut info,
                )
            },
            "Cannot start the official Xray process",
        )?;
        let process = Handle::new(info.hProcess, "Cannot retain VPN process")?;
        let thread = Handle::new(info.hThread, "Cannot retain VPN thread")?;
        let mut child = Self {
            process,
            job,
            pid: info.dwProcessId,
            stopped: false,
        };
        // The child is suspended until attached; it can never escape the kill-on-close job.
        if unsafe { AssignProcessToJobObject(child.job.0, child.process.0) } == 0 {
            unsafe {
                TerminateProcess(child.process.0, 1);
                WaitForSingleObject(child.process.0, 2000);
            }
            child.stopped = true;
            return Err(error("Cannot supervise the VPN job"));
        }
        if unsafe { ResumeThread(thread.0) } == u32::MAX {
            return Err(error("Cannot resume the VPN core"));
        }
        Ok(child)
    }
    fn exited(&self) -> bool {
        unsafe { WaitForSingleObject(self.process.0, 0) != WAIT_TIMEOUT }
    }
    fn stop(&mut self) -> Result<bool> {
        if self.stopped || self.exited() {
            self.stopped = true;
            return Ok(false);
        }
        // Go documents ^BREAK as os.Interrupt. Xray's main loop then runs server.Close().
        unsafe {
            GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, self.pid);
        }
        if unsafe { WaitForSingleObject(self.process.0, 6000) } == WAIT_OBJECT_0 {
            self.stopped = true;
            return Ok(false);
        }
        check(
            unsafe { TerminateJobObject(self.job.0, 1) },
            "Cannot terminate unresponsive VPN job",
        )?;
        if unsafe { WaitForSingleObject(self.process.0, 2000) } != WAIT_OBJECT_0 {
            return Err("The VPN process did not exit; recovery data was retained.".into());
        }
        self.stopped = true;
        Ok(true)
    }
}
impl Drop for CoreProcess {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
fn windows_directory() -> Result<PathBuf> {
    let mut bytes = vec![0u16; 32768];
    let count = unsafe { GetWindowsDirectoryW(bytes.as_mut_ptr(), bytes.len() as u32) } as usize;
    if count == 0 || count >= bytes.len() {
        return Err("Cannot locate Windows system directory.".into());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&bytes[..count])))
}
fn interface_luid() -> Option<NET_LUID_LH> {
    let mut luid = NET_LUID_LH::default();
    if unsafe { ConvertInterfaceAliasToLuid(wide(INTERFACE).as_ptr(), &mut luid) } == ERROR_SUCCESS
    {
        Some(luid)
    } else {
        None
    }
}
fn routes_ready(luid: NET_LUID_LH) -> bool {
    let mut table = null_mut();
    if unsafe { GetIpForwardTable2(AF_UNSPEC, &mut table) } != ERROR_SUCCESS {
        return false;
    }
    let _table = Mib(table.cast());
    let mut ipv4 = false;
    let mut ipv6 = false;
    for row in
        unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) }
    {
        if unsafe { row.InterfaceLuid.Value != luid.Value }
            || row.DestinationPrefix.PrefixLength != 0
        {
            continue;
        }
        match unsafe { row.DestinationPrefix.Prefix.si_family } {
            AF_INET => ipv4 = true,
            AF_INET6 => ipv6 = true,
            _ => (),
        }
    }
    ipv4 && ipv6
}
#[derive(Serialize, Deserialize)]
struct WeakHost {
    luid: u64,
    family: u16,
}
#[derive(Default, Serialize, Deserialize)]
struct Recovery {
    weak_hosts: Vec<WeakHost>,
    tunnel_luid: Option<u64>,
    directory: PathBuf,
}
impl Recovery {
    fn capture() -> Result<Self> {
        let mut table = null_mut();
        if unsafe { GetIpInterfaceTable(AF_UNSPEC, &mut table) } != ERROR_SUCCESS {
            return Err("Cannot snapshot Windows interface settings.".into());
        }
        let _table = Mib(table.cast());
        let rows = unsafe {
            std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
        };
        Ok(Self {
            weak_hosts: rows
                .iter()
                .filter(|row| row.WeakHostSend != 0)
                .map(|row| WeakHost {
                    luid: unsafe { row.InterfaceLuid.Value },
                    family: row.Family,
                })
                .collect(),
            tunnel_luid: None,
            directory: PathBuf::new(),
        })
    }
    fn save(&self, root: &Path, security: &AdminSecurity) -> Result<()> {
        let temporary = root.join("recovery.new");
        if temporary.exists() {
            fs::remove_file(&temporary).map_err(|_| "Cannot reset recovery staging file.")?;
        }
        security.create_file(
            &temporary,
            &serde_json::to_vec(self).map_err(|_| "Cannot encode recovery record.")?,
        )?;
        check(
            unsafe {
                MoveFileExW(
                    wide(&temporary).as_ptr(),
                    wide(root.join("recovery.json")).as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            },
            "Cannot commit recovery record",
        )
    }
    fn restore(&self) -> Result<()> {
        let mut failed = false;
        for saved in &self.weak_hosts {
            let mut row = MIB_IPINTERFACE_ROW::default();
            row.Family = saved.family;
            row.InterfaceLuid.Value = saved.luid;
            if unsafe { GetIpInterfaceEntry(&mut row) } != ERROR_SUCCESS {
                continue;
            }
            if row.WeakHostSend == 0 {
                row.WeakHostSend = 1;
                if row.Family == AF_INET {
                    row.SitePrefixLength = 0;
                }
                if unsafe { SetIpInterfaceEntry(&mut row) } != ERROR_SUCCESS {
                    failed = true;
                }
            }
        }
        if let Some(luid) = interface_luid() {
            // A previous run only owns this named interface. Never touch other adapters.
            if self.tunnel_luid != Some(unsafe { luid.Value }) {
                return Err(
                    "The VPN adapter identity changed; manual recovery is required.".into(),
                );
            }
            let mut routes = null_mut();
            if unsafe { GetIpForwardTable2(AF_UNSPEC, &mut routes) } == ERROR_SUCCESS {
                let _table = Mib(routes.cast());
                for row in unsafe {
                    std::slice::from_raw_parts(
                        (*routes).Table.as_ptr(),
                        (*routes).NumEntries as usize,
                    )
                } {
                    if unsafe { row.InterfaceLuid.Value == luid.Value }
                        && unsafe { DeleteIpForwardEntry2(row) } != ERROR_SUCCESS
                    {
                        failed = true;
                    }
                }
            } else {
                failed = true;
            }
            let mut addresses = null_mut();
            if unsafe { GetUnicastIpAddressTable(AF_UNSPEC, &mut addresses) } == ERROR_SUCCESS {
                let _table = Mib(addresses.cast());
                for row in unsafe {
                    std::slice::from_raw_parts(
                        (*addresses).Table.as_ptr(),
                        (*addresses).NumEntries as usize,
                    )
                } {
                    if unsafe { row.InterfaceLuid.Value == luid.Value }
                        && unsafe { DeleteUnicastIpAddressEntry(row) } != ERROR_SUCCESS
                    {
                        failed = true;
                    }
                }
            } else {
                failed = true;
            }
            let mut guid = windows_sys::core::GUID::default();
            if unsafe { ConvertInterfaceLuidToGuid(&luid, &mut guid) } == ERROR_SUCCESS {
                let mut empty = [0u16];
                for ipv6 in [false, true] {
                    let mut settings = DNS_INTERFACE_SETTINGS::default();
                    settings.Version = DNS_INTERFACE_SETTINGS_VERSION1;
                    settings.Flags =
                        (DNS_SETTING_NAMESERVER | if ipv6 { DNS_SETTING_IPV6 } else { 0 }) as u64;
                    settings.NameServer = empty.as_mut_ptr();
                    if unsafe { SetInterfaceDnsSettings(guid, &settings) } != ERROR_SUCCESS {
                        failed = true;
                    }
                }
            } else {
                failed = true;
            }
        }
        if failed {
            Err(
                "Windows network restoration failed; the protected recovery record was retained."
                    .into(),
            )
        } else {
            Ok(())
        }
    }
}
// An interrupted supervisor may leave a protected recovery record. This
// operation takes no paths from the caller and cannot start a VPN.
pub fn release() -> Result<()> {
    administrator()?;
    let security = AdminSecurity::new()?;
    let _mutex = MutexGuard::acquire(&security)?;
    let (root, _hold) = root_directory(&security)?;
    recover(&root)
}

fn recover(root: &Path) -> Result<()> {
    let path = root.join("recovery.json");
    if !path
        .try_exists()
        .map_err(|_| "Cannot check Windows recovery record.")?
    {
        return Ok(());
    }
    let saved: Recovery = serde_json::from_slice(&read_bounded(
        file_open(&path, false, None, true, false)?,
        1_048_576,
    )?)
    .map_err(|_| "Invalid Windows recovery record.")?;
    saved.restore()?;
    fs::remove_file(path).map_err(|_| "Cannot finish network recovery.")?;
    if saved.directory.parent() == Some(root)
        && saved
            .directory
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with("run-"))
    {
        let _ = fs::remove_dir_all(saved.directory);
    }
    Ok(())
}

fn record_adapter(root: &Path, security: &AdminSecurity, luid: u64) -> Result<()> {
    let temporary = root.join("adapter-owner.new");
    if temporary.exists() {
        fs::remove_file(&temporary).map_err(|_| "Cannot prepare adapter ownership record.")?;
    }
    security.create_file(&temporary, json!({"luid":luid}).to_string().as_bytes())?;
    check(
        unsafe {
            MoveFileExW(
                wide(&temporary).as_ptr(),
                wide(root.join("adapter-owner.json")).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        },
        "Cannot retain adapter ownership",
    )
}
fn owned_adapter(root: &Path, luid: u64) -> Result<bool> {
    let path = root.join("adapter-owner.json");
    if !path.exists() {
        return Ok(false);
    }
    let value: Value = serde_json::from_slice(&read_bounded(
        file_open(&path, false, None, true, false)?,
        4096,
    )?)
    .map_err(|_| "Invalid adapter ownership record.")?;
    Ok(value["luid"].as_u64() == Some(luid))
}

pub fn run(config: &Path, core: &Path, parent: u32) -> Result<()> {
    administrator()?;
    if parent < 2 {
        return Err("Invalid GUI process.".into());
    }
    let parent = Handle::new(
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, parent) },
        "Cannot monitor GUI process",
    )?;
    let sid = process_sid(parent.0)?;
    let runtime = config.parent().ok_or("Missing runtime directory.")?;
    let mut ready = file_open(&runtime.join("ready.json"), true, Some(&sid), true, false)?;
    let outcome = run_inner(config, core, runtime, &parent, &sid, &mut ready);
    if let Err(issue) = &outcome {
        let _ = status(&mut ready, "error", Some(issue));
    }
    outcome
}
fn run_inner(
    config: &Path,
    core: &Path,
    runtime: &Path,
    parent: &Handle,
    sid: &Sid,
    ready: &mut File,
) -> Result<()> {
    status(ready, "connecting", None)?;
    let config_bytes = read_bounded(file_open(config, false, Some(sid), true, false)?, 1_048_576)?;
    validate_config(&config_bytes)?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Options {
        enabled: bool,
        #[serde(rename = "allowLan")]
        _allow_lan: bool,
        reconnect: bool,
    }
    let options: Options = serde_json::from_slice(&read_bounded(
        file_open(
            &runtime.join("recovery-options.json"),
            false,
            Some(sid),
            true,
            false,
        )?,
        1024,
    )?)
    .map_err(|_| "Invalid recovery options.")?;
    if options.enabled {
        return Err("System network guard is unavailable on Windows.".into());
    }
    let (_, dll_hash) = hashes()?;
    let core_bytes = read_bounded(file_open(core, false, None, false, false)?, 134_217_728)?;
    // Wintun has its own fixed official trust anchor; updating Xray must never
    // authorize a replacement DLL merely through a mutable user manifest.
    let dll_bytes = verified(&core.with_file_name("wintun.dll"), dll_hash, 4_194_304)?;
    let manifest: Value = serde_json::from_slice(&read_bounded(
        file_open(
            &core.with_file_name("manifest.json"),
            false,
            None,
            false,
            false,
        )?,
        16384,
    )?)
    .map_err(|_| "Invalid core manifest.")?;
    let mut assets = Vec::new();
    for name in ["geoip.dat", "geosite.dat"] {
        assets.push((
            name.to_string(),
            read_bounded(
                file_open(&core.with_file_name(name), false, None, false, false)?,
                67_108_864,
            )?,
        ));
    }
    let graph: Value = serde_json::from_slice(&config_bytes).map_err(|_| "Invalid Xray JSON.")?;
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
            file_open(&path, false, Some(sid), true, false)?,
            crate::routing_assets::MAX_ASSET,
        )?;
        crate::routing_assets::verify(&name, &data)?;
        routing_size += data.len();
        if routing_size > 64 * 1024 * 1024 {
            return Err("Routing resources exceed limit".into());
        }
        routing_data.push((name, data));
    }
    let security = AdminSecurity::new()?;
    let _mutex = MutexGuard::acquire(&security)?;
    let (root, _root_hold) = root_directory(&security)?;
    super::updates::verify_snapshots(
        &core_bytes,
        &manifest,
        &assets,
        &mut UpdateCache {
            root: &root,
            security: &security,
        },
        || {
            read_bounded(
                file_open(
                    &core.with_file_name("release.zip"),
                    false,
                    None,
                    false,
                    false,
                )?,
                268_435_456,
            )
        },
    )?;
    recover(&root)?;
    if let Some(luid) = interface_luid() {
        if !owned_adapter(&root, unsafe { luid.Value })? {
            return Err("The dedicated VPN adapter is already in use by another owner.".into());
        }
    }
    let mut identifier = windows_sys::core::GUID::default();
    if unsafe { CoCreateGuid(&mut identifier) } < 0 {
        return Err("Cannot create a private run identifier.".into());
    }
    let directory = root.join(format!(
        "run-{}-{:08x}-{:04x}-{:04x}-{:016x}",
        unsafe { GetCurrentProcessId() },
        identifier.data1,
        identifier.data2,
        identifier.data3,
        u64::from_be_bytes(identifier.data4)
    ));
    let directory_hold = security.directory(&directory)?;
    security.create_file(&directory.join("xray.exe"), &core_bytes)?;
    security.create_file(&directory.join("wintun.dll"), &dll_bytes)?;
    security.create_file(&directory.join("config.json"), &config_bytes)?;
    for (name, data) in &assets {
        security.create_file(&directory.join(name), data)?;
    }
    for (name, data) in &routing_data {
        security.create_file(&directory.join(name), data)?;
    }
    let console = Console::private()?;
    let mut recovery = Recovery::capture()?;
    recovery.directory = directory.clone();
    recovery.save(&root, &security)?;
    let windows = windows_directory()?;
    let spawn = || {
        CoreProcess::start(
            &directory.join("xray.exe"),
            &directory.join("config.json"),
            &directory,
            &windows,
        )
    };
    let stopping = || {
        (unsafe { WaitForSingleObject(parent.0, 0) } != WAIT_TIMEOUT)
            || runtime.join("stop").exists()
            || STOP.load(Ordering::Relaxed)
    };
    let mut child = if stopping() { None } else { Some(spawn()?) };
    let operation = (|| -> Result<()> {
        let Some(child) = child.as_mut() else {
            return Ok(());
        };
        let mut launch = 1u32;
        let mut attempts = 0;
        loop {
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                if stopping() {
                    return Ok(());
                }
                if child.exited() {
                    return Err("Xray exited before creating the Windows VPN adapter.".into());
                }
                if let Some(luid) = interface_luid() {
                    let value = unsafe { luid.Value };
                    if recovery.tunnel_luid != Some(value) {
                        recovery.tunnel_luid = Some(value);
                        recovery.save(&root, &security)?;
                        record_adapter(&root, &security, value)?;
                    }
                    if routes_ready(luid) {
                        break;
                    }
                }
                if Instant::now() >= deadline {
                    return Err(
                        "The Windows VPN adapter and both default routes did not become ready."
                            .into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if stopping() {
                return Ok(());
            }
            publish(ready, "connected", None, Some((child.pid, launch)))?;
            let started = Instant::now();
            // The application asks for a new core when nothing comes back through a running one.
            let mut requested = false;
            while !child.exited() {
                if stopping() {
                    return status(ready, "disconnecting", None);
                }
                requested = super::take_restart(runtime)?;
                if requested {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            if stopping() {
                return Ok(());
            }
            let delay = if requested {
                Some(Duration::ZERO)
            } else {
                super::restart_delay(options.reconnect, &mut attempts, started.elapsed())
            };
            let Some(delay) = delay else {
                return Err("The Windows VPN core exited unexpectedly.".into());
            };
            status(ready, "reconnecting", None)?;
            child.stop()?;
            recovery.restore()?;
            let until = Instant::now() + delay;
            while Instant::now() < until {
                if stopping() {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            if let Some(luid) = interface_luid() {
                if recovery.tunnel_luid != Some(unsafe { luid.Value }) {
                    return Err("Windows VPN adapter ownership changed.".into());
                }
            }
            if stopping() {
                return Ok(());
            }
            // Reuse the already verified private snapshot and original recovery record.
            *child = spawn()?;
            launch = launch.wrapping_add(1);
        }
    })();
    let forced = child
        .as_mut()
        .map(CoreProcess::stop)
        .transpose()?
        .unwrap_or(false);
    recovery.restore()?;
    fs::remove_file(root.join("recovery.json")).map_err(|_| "Cannot finish Windows recovery.")?;
    drop(child);
    drop(console);
    drop(directory_hold);
    let _ = fs::remove_dir_all(directory);
    operation?;
    if forced {
        return Err(
            "Xray required forced termination; dedicated adapter settings were cleaned up.".into(),
        );
    }
    status(ready, "disconnected", None)
}
