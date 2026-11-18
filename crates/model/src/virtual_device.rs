//! Browser identity and location input validation shared by desktop and Android.
use crate::VirtualProfile;
pub fn validate(p: &VirtualProfile) -> Result<(), String> {
    if !["desktop", "mobile"].contains(&p.device.as_str())
        || !["macos", "windows", "linux", "android", "ios"].contains(&p.os.as_str())
        || !["chrome", "safari", "firefox"].contains(&p.browser_identity.as_str())
    {
        return Err("虚拟设备类型无效".into());
    }
    if !(320..=7680).contains(&p.width)
        || !(320..=4320).contains(&p.height)
        || !p.scale.is_finite()
        || !(0.5..=4.).contains(&p.scale)
    {
        return Err("屏幕参数超出支持范围".into());
    }
    if !p.latitude.is_finite()
        || !p.longitude.is_finite()
        || !(-90. ..=90.).contains(&p.latitude)
        || !(-180. ..=180.).contains(&p.longitude)
    {
        return Err("虚拟经纬度无效".into());
    }
    if p.model.len() > 100
        || p.os_version.len() > 40
        || p.locale.len() > 40
        || p.timezone.len() > 100
        || p.model
            .chars()
            .chain(p.os_version.chars())
            .any(char::is_control)
    {
        return Err("虚拟设备参数过长或包含控制字符".into());
    }
    if !p
        .locale
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
        || !p
            .timezone
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
    {
        return Err("语言或时区格式无效".into());
    }
    Ok(())
}
