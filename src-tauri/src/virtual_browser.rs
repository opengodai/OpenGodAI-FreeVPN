//! Isolated Chromium emulation via the official DevTools protocol.
//! No system hardware identifiers or user's regular browser profile are modified.
use ai_free_vpn_model::VirtualProfile;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::Manager;
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};
type Socket = WebSocket<MaybeTlsStream<std::net::TcpStream>>;
#[cfg(test)]
#[path = "ui_checks.rs"]
mod ui_checks;
struct Session {
    child: Child,
    stop: Arc<AtomicBool>,
    port: u16,
}
static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();
fn session() -> &'static Mutex<Option<Session>> {
    SESSION.get_or_init(|| Mutex::new(None))
}
fn path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|_| "无法定位虚拟设备配置".into())
}
fn validate(p: &VirtualProfile) -> Result<(), String> {
    ai_free_vpn_model::virtual_device::validate(p)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_location_and_screen() {
        let mut p = VirtualProfile::default();
        p.latitude = 100.;
        assert!(validate(&p).is_err());
        p.latitude = 0.;
        p.width = 20;
        assert!(validate(&p).is_err());
    }
    #[test]
    #[ignore = "requires local Chromium; network is blocked except a loopback fixture"]
    fn real_chromium_emulation_offline() {
        use std::io::{Read, Write};
        let binary = browser().expect("local Chromium");
        let temp =
            std::env::temp_dir().join(format!("ai-free-vpn-cdp-test-{}", std::process::id()));
        fs::create_dir_all(&temp).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let http_port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let server_stop = stop.clone();
        let server = std::thread::spawn(move || {
            while !server_stop.load(Ordering::Relaxed) {
                if let Ok((mut stream, _)) = listener.accept() {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
                    let mut request = [0u8; 4096];
                    let _ = stream.read(&mut request);
                    let body = "<!doctype html><meta name=viewport content='width=device-width,initial-scale=1'><title>Local emulation fixture</title>";
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                } else {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
        let child = Command::new(binary)
            .arg(format!("--user-data-dir={}", temp.display()))
            .args([
                "--headless=new",
                "--remote-debugging-port=0",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-networking",
                "--disable-sync",
                "--proxy-server=socks5://127.0.0.1:9",
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1",
                "about:blank",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        struct Cleanup(Child, Arc<AtomicBool>, PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                self.1.store(true, Ordering::Relaxed);
                let _ = self.0.kill();
                let _ = self.0.wait();
                let _ = fs::remove_dir_all(&self.2);
            }
        }
        let _cleanup = Cleanup(child, stop.clone(), temp.clone());
        let start = Instant::now();
        let descriptor = loop {
            if let Ok(text) = fs::read_to_string(temp.join("DevToolsActivePort")) {
                break text;
            }
            assert!(start.elapsed() < Duration::from_secs(15));
            std::thread::sleep(Duration::from_millis(100));
        };
        let mut lines = descriptor.lines();
        let port = lines.next().unwrap().parse::<u16>().unwrap();
        let endpoint = format!("ws://127.0.0.1:{port}{}", lines.next().unwrap());
        let profile = VirtualProfile {
            device: "mobile".into(),
            model: "Test Device".into(),
            os: "android".into(),
            os_version: "17".into(),
            width: 412,
            height: 915,
            scale: 2.,
            locale: "en-US".into(),
            timezone: "UTC".into(),
            location_enabled: true,
            latitude: 1.25,
            longitude: 2.5,
            ..Default::default()
        };
        let mut c = Cdp::open(&endpoint).unwrap();
        c.call(
            "Browser.grantPermissions",
            json!({"permissions":["geolocation"]}),
            None,
        )
        .unwrap();
        let targets = c.call("Target.getTargets", json!({}), None).unwrap();
        let target = targets["targetInfos"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["type"] == "page")
            .unwrap()["targetId"]
            .as_str()
            .unwrap();
        let attached = c
            .call(
                "Target.attachToTarget",
                json!({"targetId":target,"flatten":true}),
                None,
            )
            .unwrap();
        let session = attached["sessionId"].as_str().unwrap();
        let version = c.call("Browser.getVersion", json!({}), None).unwrap();
        let product = version["product"].as_str().unwrap();
        apply(
            &mut c,
            &profile,
            product.split("/").nth(1).unwrap(),
            session,
        )
        .unwrap();
        c.call(
            "Page.navigate",
            json!({"url":format!("http://127.0.0.1:{http_port}/")}),
            Some(session),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let result=c.call("Runtime.evaluate",json!({"expression":"({ua:navigator.userAgent,platform:navigator.platform,width:screen.width,zone:Intl.DateTimeFormat().resolvedOptions().timeZone})","returnByValue":true}),Some(session)).unwrap();
        let value = &result["result"]["value"];
        assert!(value["ua"].as_str().unwrap().contains("Android 17"));
        assert_eq!(value["platform"], "Linux armv8l");
        assert_eq!(value["width"], 412);
        assert_eq!(value["zone"], "UTC");
        let geo=c.call("Runtime.evaluate",json!({"expression":"new Promise((resolve)=>navigator.geolocation.getCurrentPosition(p=>resolve({lat:p.coords.latitude,lon:p.coords.longitude}),e=>resolve({error:e.message}),{timeout:2000}))","awaitPromise":true,"returnByValue":true}),Some(session)).unwrap();
        assert_eq!(geo["result"]["value"]["lat"], 1.25, "{geo}");
        assert_eq!(geo["result"]["value"]["lon"], 2.5);
        stop.store(true, Ordering::Relaxed);
        drop(c);
        let _ = server.join();
    }
}
#[tauri::command]
pub fn get_virtual_profile(app: tauri::AppHandle) -> Result<VirtualProfile, String> {
    let file = path(&app)?.join("virtual-device.json");
    if !file.exists() {
        return Ok(VirtualProfile::default());
    }
    serde_json::from_slice(&fs::read(file).map_err(|_| "无法读取虚拟设备配置")?)
        .map_err(|_| "虚拟设备配置无效".into())
}
#[tauri::command]
pub fn save_virtual_profile(
    app: tauri::AppHandle,
    profile: VirtualProfile,
) -> Result<VirtualProfile, String> {
    validate(&profile)?;
    crate::engine::private_write(
        &path(&app)?.join("virtual-device.json"),
        &serde_json::to_vec_pretty(&profile).map_err(|_| "配置编码失败")?,
    )
    .map_err(|_| "配置保存失败")?;
    Ok(profile)
}
fn browser() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let mut candidates = vec![];
        for name in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
            if let Some(root) = std::env::var_os(name) {
                for relative in [
                    "Google/Chrome/Application/chrome.exe",
                    "Google/Chrome Dev/Application/chrome.exe",
                    "Microsoft/Edge/Application/msedge.exe",
                    "Chromium/Application/chrome.exe",
                ] {
                    candidates.push(PathBuf::from(&root).join(relative));
                }
            }
        }
        return candidates.into_iter().find(|p| p.is_file());
    }
    #[cfg(not(windows))]
    {
        [
            "/Applications/Google Chrome Dev.app/Contents/MacOS/Google Chrome Dev",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
            "/usr/bin/google-chrome",
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
    }
}
#[tauri::command]
pub async fn launch_virtual_browser(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || launch(app))
        .await
        .map_err(|_| "虚拟会话启动失败")?
}
fn launch(app: tauri::AppHandle) -> Result<String, String> {
    let snapshot = app
        .state::<crate::AppState>()
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot();
    if snapshot.state != "connected" {
        return Err("请先连接 OpenGodAI FreeVPN，再启动虚拟浏览器会话".into());
    }
    let profile = get_virtual_profile(app.clone())?;
    validate(&profile)?;
    let mut lock = session().lock().map_err(|_| "会话锁不可用")?;
    if let Some(current) = lock.as_mut() {
        if current
            .child
            .try_wait()
            .map_err(|_| "无法读取会话状态")?
            .is_none()
        {
            return Err("虚拟会话已打开；修改配置后请先关闭会话，再重新打开".into());
        }
    }
    let directory = path(&app)?.join("virtual-browser");
    fs::create_dir_all(&directory).map_err(|_| "无法创建隔离浏览器目录")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))
            .map_err(|_| "无法设置隔离目录权限")?;
    }
    let port_file = directory.join("DevToolsActivePort");
    let _ = fs::remove_file(&port_file);
    let binary = browser().ok_or("未找到支持 DevTools 的 Chromium 浏览器")?;
    let mut child = Command::new(binary)
        .arg(format!("--user-data-dir={}", directory.display()))
        .arg("--remote-debugging-port=0")
        .arg("--remote-debugging-address=127.0.0.1")
        .arg(format!(
            "--proxy-server=socks5://127.0.0.1:{}",
            snapshot.network.socks_port
        ))
        .arg("--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost")
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-sync",
            "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
            "about:blank",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动隔离浏览器")?;
    let start = Instant::now();
    let result = (|| -> Result<(u16, String), String> {
        loop {
            if child
                .try_wait()
                .map_err(|_| "浏览器状态读取失败")?
                .is_some()
            {
                return Err("浏览器启动后退出".into());
            }
            if let Ok(text) = fs::read_to_string(&port_file) {
                let mut lines = text.lines();
                if let (Some(port), Some(endpoint)) = (
                    lines.next().and_then(|s| s.parse::<u16>().ok()),
                    lines.next(),
                ) {
                    if endpoint.starts_with("/devtools/browser/") {
                        return Ok((port, format!("ws://127.0.0.1:{port}{endpoint}")));
                    }
                }
            }
            if start.elapsed() > Duration::from_secs(15) {
                return Err("等待浏览器调试接口超时".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })();
    let (port, endpoint) = match result {
        Ok(v) => v,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = stop.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = worker(&endpoint, &profile, worker_stop, tx.clone());
        if let Err(error) = result {
            let _ = tx.send(Err(error));
        }
    });
    match rx.recv_timeout(Duration::from_secs(15)) {
        Ok(Ok(())) => {
            *lock = Some(Session { child, stop, port });
            Ok("隔离浏览器会话已打开，虚拟设备配置已应用".into())
        }
        failure => {
            stop.store(true, Ordering::Relaxed);
            let _ = child.kill();
            let _ = child.wait();
            Err(failure
                .ok()
                .and_then(Result::err)
                .unwrap_or("应用虚拟设备配置超时".into()))
        }
    }
}
struct Cdp {
    socket: Socket,
    id: u64,
    pending: VecDeque<Value>,
    close_on_drop: bool,
}
impl Cdp {
    fn open(endpoint: &str) -> Result<Self, String> {
        let (mut socket, _) =
            tungstenite::connect(endpoint).map_err(|_| "无法连接本地浏览器调试接口")?;
        if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        }
        Ok(Self {
            socket,
            id: 0,
            pending: VecDeque::new(),
            close_on_drop: false,
        })
    }
    fn call(
        &mut self,
        method: &str,
        params: Value,
        session: Option<&str>,
    ) -> Result<Value, String> {
        self.id += 1;
        let id = self.id;
        let mut message = json!({"id":id,"method":method,"params":params});
        if let Some(session) = session {
            message["sessionId"] = json!(session)
        }
        self.socket
            .send(Message::Text(message.to_string().into()))
            .map_err(|_| "浏览器命令发送失败")?;
        let start = Instant::now();
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => {
                    let v: Value = serde_json::from_str(&text).map_err(|_| "浏览器响应无效")?;
                    if v["id"] == id {
                        if v.get("error").is_some() {
                            return Err(format!(
                                "{method}: {}",
                                v["error"]["message"]
                                    .as_str()
                                    .unwrap_or("invalid browser parameters")
                            ));
                        }
                        return Ok(v["result"].clone());
                    }
                    if self.pending.len() < 512 {
                        self.pending.push_back(v)
                    }
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return Err("浏览器调试会话已关闭".into()),
                _ => {}
            }
            if start.elapsed() > Duration::from_secs(5) {
                return Err("浏览器命令响应超时".into());
            }
        }
    }
}
fn worker(
    endpoint: &str,
    p: &VirtualProfile,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let mut c = Cdp::open(endpoint)?;
    c.close_on_drop = true;
    let version = c.call("Browser.getVersion", json!({}), None)?;
    let product = version["product"].as_str().unwrap_or("Chrome/160.0.0.0");
    let version = product.split('/').nth(1).unwrap_or("160.0.0.0");
    c.call("Target.setAutoAttach",json!({"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true,"filter":[{"type":"page","exclude":false}]}),None)?;
    if p.location_enabled {
        c.call(
            "Browser.grantPermissions",
            json!({"permissions":["geolocation"]}),
            None,
        )?;
    }
    let mut notified = false;
    while !stop.load(Ordering::Relaxed) {
        let event = if let Some(v) = c.pending.pop_front() {
            v
        } else {
            match c.socket.read() {
                Ok(Message::Text(text)) => {
                    serde_json::from_str(&text).map_err(|_| "浏览器事件格式无效")?
                }
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                Err(_) => break,
                _ => continue,
            }
        };
        if event["method"] == "Target.attachedToTarget"
            && event["params"]["targetInfo"]["type"] == "page"
        {
            if let Some(session) = event["params"]["sessionId"].as_str() {
                apply(&mut c, p, version, session)?;
                c.call("Runtime.runIfWaitingForDebugger", json!({}), Some(session))?;
                if !notified {
                    let _ = ready.send(Ok(()));
                    notified = true;
                }
            }
        }
    }
    let _ = c.call("Browser.close", json!({}), None);
    Ok(())
}
fn apply(c: &mut Cdp, p: &VirtualProfile, version: &str, session: &str) -> Result<(), String> {
    let mobile = p.device == "mobile";
    let (platform, system) = match p.os.as_str() {
        "windows" => ("Win32", "Windows NT 10.0; Win64; x64".to_owned()),
        "linux" => ("Linux x86_64", "X11; Linux x86_64".into()),
        "android" => (
            "Linux armv8l",
            format!("Linux; Android {}; {}", p.os_version, p.model),
        ),
        "ios" => (
            "iPhone",
            format!(
                "iPhone; CPU iPhone OS {} like Mac OS X",
                p.os_version.replace('.', "_")
            ),
        ),
        _ => ("MacIntel", "Macintosh; Intel Mac OS X 10_15_7".into()),
    };
    let ua = match p.browser_identity.as_str() {
        "firefox" => format!("Mozilla/5.0 ({system}; rv:140.0) Gecko/20100101 Firefox/140.0"),
        "safari" => format!(
            "Mozilla/5.0 ({system}) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{} {}Safari/605.1.15",
            p.os_version,
            if mobile { "Mobile/15E148 " } else { "" }
        ),
        _ => format!(
            "Mozilla/5.0 ({system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{version} {}Safari/537.36",
            if mobile { "Mobile " } else { "" }
        ),
    };
    let mut ua_params = json!({"userAgent":ua,"acceptLanguage":p.locale,"platform":platform});
    if p.browser_identity == "chrome" {
        ua_params["userAgentMetadata"] = json!({"brands":[{"brand":"Chromium","version":version.split('.').next().unwrap_or("160")}],"fullVersion":version,"platform":match p.os.as_str(){"windows"=>"Windows","macos"=>"macOS","android"=>"Android","ios"=>"iOS",_=>"Linux"},"platformVersion":p.os_version,"architecture":if mobile{"arm"}else{"x86"},"model":if mobile{p.model.as_str()}else{""},"mobile":mobile,"bitness":"64"});
    }
    c.call("Network.setUserAgentOverride", ua_params, Some(session))?;
    c.call("Emulation.setDeviceMetricsOverride",json!({"width":p.width,"height":p.height,"deviceScaleFactor":p.scale,"mobile":mobile,"screenWidth":p.width,"screenHeight":p.height}),Some(session))?;
    c.call(
        "Emulation.setTouchEmulationEnabled",
        json!({"enabled":mobile,"maxTouchPoints":if mobile{5}else{1}}),
        Some(session),
    )?;
    c.call(
        "Emulation.setTimezoneOverride",
        json!({"timezoneId":p.timezone}),
        Some(session),
    )?;
    if let Err(error) = c.call(
        "Emulation.setLocaleOverride",
        json!({"locale":p.locale}),
        Some(session),
    ) {
        if !error.ends_with("Another locale override is already in effect") {
            return Err(error);
        }
    }
    if p.location_enabled {
        c.call(
            "Emulation.setGeolocationOverride",
            json!({"latitude":p.latitude,"longitude":p.longitude,"accuracy":20}),
            Some(session),
        )?;
    }
    Ok(())
}
#[tauri::command]
pub async fn close_virtual_browser() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut lock = session().lock().map_err(|_| "会话锁不可用")?;
        if let Some(mut current) = lock.take() {
            current.stop.store(true, Ordering::Relaxed);
            for _ in 0..30 {
                if current.child.try_wait().ok().flatten().is_some() {
                    return Ok("虚拟会话已关闭".into());
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = current.child.kill();
            let _ = current.child.wait();
            let _ = current.port;
        }
        Ok("虚拟会话已关闭".into())
    })
    .await
    .map_err(|_| "关闭会话任务未完成")?
}
impl Drop for Cdp {
    fn drop(&mut self) {
        if self.close_on_drop {
            self.id += 1;
            let _ = self.socket.send(Message::Text(
                json!({"id":self.id,"method":"Browser.close","params":{}})
                    .to_string()
                    .into(),
            ));
        }
    }
}
