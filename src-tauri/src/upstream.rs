//! Official XTLS release metadata and bounded, immutable artifact verification.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    time::Duration,
};
pub const CORE: &str = "Xray-core";
pub const DATA: &str = "Xray-rules-dat";
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
    pub digest: Option<String>,
    pub size: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    pub draft: bool,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
pub fn tag(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
pub fn client(proxy: Option<u16>) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .user_agent(concat!("OpenGodAI-FreeVPN/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("redirect limit");
            }
            let u = attempt.url();
            if u.scheme() == "https"
                && matches!(
                    u.host_str(),
                    Some(
                        "github.com"
                            | "api.github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("non-official redirect")
            }
        }));
    if let Some(port) = proxy {
        builder = builder.proxy(
            reqwest::Proxy::all(format!("socks5h://127.0.0.1:{port}"))
                .map_err(|_| "无法配置更新通道")?,
        );
    }
    builder.build().map_err(|_| "无法创建更新连接".into())
}
pub fn get(
    client: &reqwest::blocking::Client,
    url: &str,
    maximum: usize,
) -> Result<Vec<u8>, String> {
    let mut response = client
        .get(url)
        .send()
        .map_err(|_| "无法连接 XTLS 官方发布源")?;
    if !response.status().is_success() {
        return Err(format!("XTLS HTTP {}", response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|n| n > maximum as u64)
    {
        return Err("官方发布文件超过大小限制".into());
    }
    let mut bytes = Vec::new();
    response
        .by_ref()
        .take(maximum as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "官方发布下载中断")?;
    if bytes.len() > maximum {
        return Err("官方发布文件超过大小限制".into());
    }
    Ok(bytes)
}
pub fn release(repo: &str, version: Option<&str>, proxy: Option<u16>) -> Result<Release, String> {
    if ![CORE, DATA].contains(&repo) || version.is_some_and(|v| !tag(v)) {
        return Err("官方发布版本无效".into());
    }
    let suffix = version
        .map(|v| format!("tags/{v}"))
        .unwrap_or_else(|| "latest".into());
    let bytes = get(
        &client(proxy)?,
        &format!("https://api.github.com/repos/XTLS/{repo}/releases/{suffix}"),
        1048576,
    )?;
    let release: Release = serde_json::from_slice(&bytes).map_err(|_| "官方发布元数据无效")?;
    if release.draft
        || release.prerelease
        || !tag(&release.tag)
        || version.is_some_and(|v| v != release.tag)
    {
        return Err("仅接受 XTLS 官方稳定发布".into());
    }
    Ok(release)
}
pub fn select<'a>(release: &'a Release, repo: &str, name: &str) -> Result<&'a Asset, String> {
    let matches: Vec<_> = release.assets.iter().filter(|a| a.name == name).collect();
    if matches.len() != 1 {
        return Err("官方发布缺少目标文件或文件名重复".into());
    }
    let asset = matches[0];
    if asset.url
        != format!(
            "https://github.com/XTLS/{repo}/releases/download/{}/{name}",
            release.tag
        )
    {
        return Err("官方发布文件地址无效".into());
    }
    digest(asset)?;
    Ok(asset)
}
pub fn digest(asset: &Asset) -> Result<&str, String> {
    asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|h| {
            h.len() == 64
                && h.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
        .ok_or("官方发布没有有效的 SHA-256，已拒绝更新".into())
}
#[cfg(test)]
pub fn download(asset: &Asset, proxy: Option<u16>, maximum: usize) -> Result<Vec<u8>, String> {
    if asset.size > maximum as u64 {
        return Err("官方发布文件超过大小限制".into());
    }
    let bytes = get(&client(proxy)?, &asset.url, maximum)?;
    if bytes.len() as u64 != asset.size || hash(&bytes) != digest(asset)? {
        return Err("官方发布 SHA-256 校验失败".into());
    }
    Ok(bytes)
}
pub fn core_asset() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("Xray-macos-arm64-v8a.zip"),
        ("macos", "x86_64") => Ok("Xray-macos-64.zip"),
        ("linux", "aarch64") => Ok("Xray-linux-arm64-v8a.zip"),
        ("linux", "x86_64") => Ok("Xray-linux-64.zip"),
        ("windows", "aarch64") => Ok("Xray-windows-arm64-v8a.zip"),
        ("windows", "x86_64") => Ok("Xray-windows-64.zip"),
        _ => Err("上游没有当前平台的发布文件".into()),
    }
}
pub fn unpack(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "官方 ZIP 文件无效")?;
    if archive.len() > 128 {
        return Err("官方 ZIP 文件条目过多".into());
    }
    let mut result = BTreeMap::new();
    let mut total = 0usize;
    const ALLOWED: &[&str] = &[
        "xray",
        "xray.exe",
        "geoip.dat",
        "geosite.dat",
        "LICENSE",
        "LICENSE.txt",
        "wintun.dll",
        "LICENSE-Wintun",
    ];
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|_| "官方 ZIP 条目无效")?;
        let name = entry
            .name()
            .map_err(|_| "官方 ZIP 条目名无效")?
            .into_owned();
        if !ALLOWED.contains(&name.as_str()) {
            continue;
        }
        if entry.is_symlink()
            || !entry.is_file()
            || entry.size() > 134217728
            || result.contains_key(&name)
        {
            return Err("官方 ZIP 条目不安全或重复".into());
        }
        let mut data = Vec::new();
        entry
            .by_ref()
            .take(134217729)
            .read_to_end(&mut data)
            .map_err(|_| "官方 ZIP 解压失败")?;
        total = total.saturating_add(data.len());
        if data.len() > 134217728 || total > 268435456 {
            return Err("官方 ZIP 解压超过限制".into());
        }
        result.insert(name, data);
    }
    for name in [
        if cfg!(windows) { "xray.exe" } else { "xray" },
        "geoip.dat",
        "geosite.dat",
    ] {
        if !result.contains_key(name) {
            return Err("官方 ZIP 缺少核心或规则文件".into());
        }
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Downloads the current official XTLS archive and verifies its digest/contents; no VPN node traffic"]
    fn official_archive_matches_bundled_core_without_modification() {
        let release = release(CORE, Some("v26.11.9"), None).unwrap();
        let asset = select(&release, CORE, core_asset().unwrap()).unwrap();
        let bytes = download(asset, None, 268435456).unwrap();
        let files = unpack(&bytes).unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts/core");
        let name = if cfg!(windows) { "xray.exe" } else { "xray" };
        assert_eq!(
            hash(&files[name]),
            hash(&std::fs::read(root.join(name)).unwrap())
        );
    }
    #[test]
    fn release_paths_and_hashes_cannot_be_redirected_by_metadata() {
        let mut r = Release {
            tag: "v26.11.9".into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: "fixture.zip".into(),
                url: "https://evil.example/fixture.zip".into(),
                digest: Some(format!("sha256:{}", "0".repeat(64))),
                size: 1,
            }],
        };
        assert!(select(&r, CORE, "fixture.zip").is_err());
        r.assets[0].url =
            "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/fixture.zip".into();
        assert!(select(&r, CORE, "fixture.zip").is_ok());
        r.assets[0].digest = None;
        assert!(select(&r, CORE, "fixture.zip").is_err());
        assert!(!tag("../../run"));
    }
}
