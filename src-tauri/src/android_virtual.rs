//! Isolated Android WebView process; virtual declarations never change the host OS.
use ai_free_vpn_model::VirtualProfile;
use serde_json::{Value, json};
use tauri::Manager;
fn file(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|_| "无法定位虚拟设备配置")?
        .join("virtual-device.json"))
}
#[tauri::command]
pub fn get_virtual_profile(app: tauri::AppHandle) -> Result<VirtualProfile, String> {
    let path = file(&app)?;
    let p = if path.exists() {
        let data = std::fs::read(path).map_err(|_| "无法读取虚拟设备配置")?;
        if data.len() > 16384 {
            return Err("虚拟设备配置无效".into());
        }
        serde_json::from_slice(&data).map_err(|_| "虚拟设备配置无效")?
    } else {
        VirtualProfile {
            device: "mobile".into(),
            model: "Pixel".into(),
            os: "android".into(),
            os_version: "17".into(),
            width: 412,
            height: 915,
            ..Default::default()
        }
    };
    ai_free_vpn_model::virtual_device::validate(&p)?;
    Ok(p)
}
#[tauri::command]
pub fn save_virtual_profile(
    app: tauri::AppHandle,
    profile: VirtualProfile,
) -> Result<VirtualProfile, String> {
    ai_free_vpn_model::virtual_device::validate(&profile)?;
    crate::engine::private_write(
        &file(&app)?,
        &serde_json::to_vec(&profile).map_err(|_| "配置编码失败")?,
    )
    .map_err(|_| "配置保存失败")?;
    Ok(profile)
}
#[tauri::command]
pub async fn launch_virtual_browser(app: tauri::AppHandle) -> Result<String, String> {
    let snapshot = app
        .state::<crate::AppState>()
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot();
    if snapshot.state != "connected" || snapshot.mode != "tun" {
        return Err("请先连接 AI Free VPN 的 TUN 模式，再打开虚拟会话".into());
    }
    let p = get_virtual_profile(app.clone())?;
    let system = match p.os.as_str() {
        "windows" => "Windows NT 10.0; Win64; x64".into(),
        "linux" => "X11; Linux x86_64".into(),
        "ios" => format!(
            "iPhone; CPU iPhone OS {} like Mac OS X",
            p.os_version.replace('.', '_'.to_string().as_str())
        ),
        "android" => format!("Linux; Android {}; {}", p.os_version, p.model),
        _ => "Macintosh; Intel Mac OS X 10_15_7".into(),
    };
    let ua = match p.browser_identity.as_str() {
        "firefox" => format!("Mozilla/5.0 ({system}; rv:140.0) Gecko/20100101 Firefox/140.0"),
        "safari" => format!(
            "Mozilla/5.0 ({system}) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{} Mobile/15E148 Safari/605.1.15",
            p.os_version
        ),
        _ => format!(
            "Mozilla/5.0 ({system}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 {}Safari/537.36",
            if p.device == "mobile" { "Mobile " } else { "" }
        ),
    };
    super::mobile_call(app,"launchBrowser",json!({"profileJson":serde_json::to_string(&p).map_err(|_|"配置编码失败")?,"port":snapshot.network.socks_port,"userAgent":ua})).await?;
    Ok("隔离浏览器会话已打开，虚拟设备配置已应用".into())
}
#[tauri::command]
pub async fn close_virtual_browser(app: tauri::AppHandle) -> Result<String, String> {
    super::mobile_call(app, "closeBrowser", json!({})).await?;
    Ok("虚拟会话已关闭".into())
}
#[tauri::command]
pub async fn tor_status(app: tauri::AppHandle) -> Result<Value, String> {
    super::mobile_call(app, "torStatus", json!({})).await
}
#[tauri::command]
pub async fn install_bundled_tor(app: tauri::AppHandle) -> Result<String, String> {
    let result = super::mobile_call(app, "installTor", json!({})).await?;
    result["message"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "无法启用内置官方 Tor Browser".into())
}
#[tauri::command]
pub async fn open_tor_browser(app: tauri::AppHandle, url: String) -> Result<String, String> {
    let snapshot = app
        .state::<crate::AppState>()
        .0
        .lock()
        .map_err(|_| "状态锁不可用")?
        .snapshot();
    if snapshot.state != "connected" || snapshot.mode != "tun" {
        return Err("请先连接 AI Free VPN 的 TUN 模式，再打开 Tor 会话".into());
    }
    let target = if url.trim().is_empty() {
        "about:tor".into()
    } else {
        let u = url::Url::parse(url.trim()).map_err(|_| "请输入完整的 .onion 地址")?;
        if !["http", "https"].contains(&u.scheme())
            || !u.host_str().is_some_and(|h| h.ends_with(".onion"))
            || !u.username().is_empty()
            || u.password().is_some()
        {
            return Err("此入口只接受 HTTP(S) .onion 地址".into());
        }
        u.to_string()
    };
    super::mobile_call(app, "openTor", json!({"text":target})).await?;
    Ok("已打开官方 Tor Browser；连接状态以 Tor Browser 为准".into())
}
