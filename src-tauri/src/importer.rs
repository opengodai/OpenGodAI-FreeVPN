//! Local import adapters. Never log subscription URLs, credentials, or QR contents.
use base64::{Engine as _, engine::general_purpose};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};
use url::Url;
#[path = "share_links.rs"]
mod share_links;

pub fn export_text(config: &str, format: &str) -> Result<(String, String), String> {
    let outbound: Value = serde_json::from_str(config).map_err(|_| "节点配置无效")?;
    let (text, kind) = match format {
        "json" => (
            serde_json::to_string_pretty(&outbound).map_err(|_| "无法导出配置")?,
            "完整 Xray JSON",
        ),
        "auto" | "link" => match share_links::export(&outbound) {
            Ok(link) => (link, "节点分享链接"),
            Err(_) if format == "auto" => (
                serde_json::to_string_pretty(&outbound).map_err(|_| "无法导出配置")?,
                "完整 Xray JSON（保留全部参数）",
            ),
            Err(error) => return Err(error),
        },
        _ => return Err("导出格式应为 auto、link 或 json".into()),
    };
    Ok((text, kind.into()))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn export(config: &str, format: &str) -> Result<String, String> {
    let (text, kind) = export_text(config, format)?;
    arboard::Clipboard::new()
        .map_err(|_| "无法访问剪贴板")?
        .set_text(text)
        .map_err(|_| "无法写入剪贴板")?;
    Ok(format!("已复制{kind}"))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub async fn file() -> Result<String, String> {
    let selected = rfd::AsyncFileDialog::new()
        .set_title(crate::preferences::tr("导入节点配置或订阅文件"))
        .add_filter(
            crate::preferences::tr("配置与节点列表"),
            &["json", "txt", "conf"],
        )
        .pick_file()
        .await
        .ok_or("已取消文件导入")?;
    tauri::async_runtime::spawn_blocking(move || {
        let file = std::fs::File::open(selected.path()).map_err(|_| "无法读取节点文件")?;
        let mut text = String::new();
        file.take(MAX_TEXT as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|_| "节点文件必须是 UTF-8 文本")?;
        if text.len() > MAX_TEXT {
            return Err("导入内容不得超过 4 MB".into());
        }
        Ok(text)
    })
    .await
    .map_err(|_| "文件导入任务未完成")?
}

pub const MAX_TEXT: usize = 4 * 1024 * 1024;
const MAX_IMAGE: u64 = 24 * 1024 * 1024;
pub const METADATA: &str = "_aiFreeVpnImport";

/// Inspect locally before normalization so all UI entry points keep subscription identity.
pub fn subscription_candidate(source: &str) -> Result<Option<String>, String> {
    if source.len() > MAX_TEXT {
        return Err("导入内容不得超过 4 MB".into());
    }
    let mut text = source
        .trim()
        .trim_start_matches('\u{feff}')
        .trim()
        .to_string();
    for _ in 0..=2 {
        if let Ok(url) = Url::parse(&text) {
            if ["http", "https"].contains(&url.scheme()) && !share_links::is_http_proxy(&text) {
                return subscription_url(&text).map(Some);
            }
        }
        if text.contains("://") || text.starts_with(['{', '[']) {
            break;
        }
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let decoded = [
            &general_purpose::STANDARD,
            &general_purpose::STANDARD_NO_PAD,
            &general_purpose::URL_SAFE,
            &general_purpose::URL_SAFE_NO_PAD,
        ]
        .into_iter()
        .find_map(|decoder| {
            decoder
                .decode(&compact)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
        });
        let Some(decoded) = decoded else { break };
        text = decoded.trim().to_string();
    }
    Ok(None)
}

pub struct DownloadedSubscription {
    pub config: String,
    pub headers: reqwest::header::HeaderMap,
}

/// Validate without making a request. Fragments are local annotations, not source identity.
pub fn subscription_url(source: &str) -> Result<String, String> {
    if source.len() > 8192 {
        return Err("订阅网址过长".into());
    }
    if source.trim().chars().any(char::is_whitespace) {
        return Err("订阅网址不能包含未编码的空白字符".into());
    }
    let mut url = Url::parse(source.trim()).map_err(|_| "订阅网址格式无效")?;
    if !["http", "https"].contains(&url.scheme())
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("订阅网址必须为 HTTP(S)，且不能在网址中包含登录密码".into());
    }
    url.set_fragment(None);
    Ok(url.into())
}

pub fn download_subscription(
    source: &str,
    options: &crate::subscriptions::RequestOptions,
) -> Result<DownloadedSubscription, String> {
    let (text, headers) = download_response(source, options)?;
    // A subscription may contain encoded data, but cannot cause another arbitrary download.
    let mut value = node_config(parse(&text, 0, false)?);
    if value["outbounds"].as_array().is_none() && value["protocol"].is_string() {
        value = json!({"outbounds":[value]});
    }
    let config = serde_json::to_string(&value).map_err(|_| "无法生成订阅节点配置")?;
    Ok(DownloadedSubscription { config, headers })
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn clipboard() -> Result<String, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|_| "无法访问剪贴板")?;
    if let Ok(text) = clipboard.get_text() {
        if !text.trim().is_empty() {
            if text.len() > MAX_TEXT {
                return Err("导入内容不得超过 4 MB".into());
            }
            return Ok(text);
        }
    }
    let pixels = clipboard
        .get_image()
        .map_err(|_| "剪贴板没有节点文本或二维码图片")?;
    decode_pixels(pixels.width, pixels.height, pixels.bytes.into_owned())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub async fn qr_image() -> Result<String, String> {
    let selected = rfd::AsyncFileDialog::new()
        .set_title(crate::preferences::tr("选择节点或订阅二维码图片"))
        .add_filter(
            crate::preferences::tr("二维码图片"),
            &["png", "jpg", "jpeg", "webp", "bmp"],
        )
        .pick_file()
        .await;
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(selected) = selected {
            let file = std::fs::File::open(selected.path()).map_err(|_| "无法读取二维码图片")?;
            if file.metadata().map_err(|_| "无法读取图片大小")?.len() > MAX_IMAGE {
                return Err("二维码图片不得超过 24 MB".into());
            }
            let mut reader = image::ImageReader::new(std::io::BufReader::new(file))
                .with_guessed_format()
                .map_err(|_| "无法识别图片格式")?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(96 * 1024 * 1024);
            reader.limits(limits);
            let image = reader.decode().map_err(|_| "图片无法解码或尺寸过大")?;
            decode_qr(image.to_luma8())
        } else {
            let mut clipboard =
                arboard::Clipboard::new().map_err(|_| "未选择图片，且无法访问剪贴板")?;
            let pixels = clipboard
                .get_image()
                .map_err(|_| "已取消选择；剪贴板中也没有二维码图片")?;
            decode_pixels(pixels.width, pixels.height, pixels.bytes.into_owned())
        }
    })
    .await
    .map_err(|_| "二维码识别任务未完成")?
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn decode_pixels(width: usize, height: usize, bytes: Vec<u8>) -> Result<String, String> {
    if width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || width
            .checked_mul(height)
            .is_none_or(|n| n > 24 * 1024 * 1024)
    {
        return Err("剪贴板图片尺寸过大".into());
    }
    let image = image::RgbaImage::from_raw(width as u32, height as u32, bytes)
        .ok_or("剪贴板图片数据不完整")?;
    decode_qr(image::DynamicImage::ImageRgba8(image).to_luma8())
}

fn decode_qr(image: image::GrayImage) -> Result<String, String> {
    let mut image = rqrr::PreparedImage::prepare(image);
    let mut contents = vec![];
    for grid in image.detect_grids() {
        if let Ok((_, text)) = grid.decode() {
            if !contents.contains(&text) {
                contents.push(text);
            }
        }
    }
    match contents.len() {
        0 => Err("图片中没有可识别的二维码".into()),
        1 => Ok(contents.remove(0)),
        _ => Err("图片包含多个二维码，请裁剪为一个后再导入".into()),
    }
}

pub fn normalize(text: &str) -> Result<String, String> {
    let value = node_config(parse(text, 0, true)?);
    serde_json::to_string(&value).map_err(|_| "无法生成节点配置".into())
}

fn node_config(mut value: Value) -> Value {
    if crate::full_config::is_full(&value) {
        return value;
    }
    if let Some(outbounds) = value.get_mut("outbounds").and_then(Value::as_array_mut) {
        outbounds.retain(|outbound| {
            !["freedom", "direct", "dns", "blackhole", "block", "loopback"]
                .contains(&outbound["protocol"].as_str().unwrap_or_default())
        });
    }
    value
}

fn parse(text: &str, depth: usize, allow_download: bool) -> Result<Value, String> {
    if text.len() > MAX_TEXT {
        return Err("导入内容不得超过 4 MB".into());
    }
    let text = text.trim().trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("导入内容为空".into());
    }
    if text.starts_with('{') || text.starts_with('[') {
        let value: Value = serde_json::from_str(text).map_err(|_| "Xray JSON 格式无效")?;
        return Ok(if value.is_array() {
            json!({"outbounds": value})
        } else {
            value
        });
    }
    if (text.starts_with("https://") || text.starts_with("http://"))
        && !share_links::is_http_proxy(text)
    {
        if !allow_download {
            return Err("订阅内容不能再次指向订阅网址".into());
        }
        let downloaded = download(text)?;
        return parse(&downloaded, depth + 1, false);
    }
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.iter().any(|l| share_links::recognizes(l)) {
        let mut outbounds = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if !share_links::recognizes(line) {
                return Err(format!(
                    "第 {} 行不是受支持的 Xray 节点；未导入部分列表",
                    index + 1
                ));
            }
            outbounds.push(
                share_links::parse(line)
                    .map_err(|error| format!("第 {} 行：{error}", index + 1))?,
            );
        }
        return Ok(json!({"outbounds":outbounds}));
    }
    if depth < 2 {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for decoder in [
            &general_purpose::STANDARD,
            &general_purpose::STANDARD_NO_PAD,
            &general_purpose::URL_SAFE,
            &general_purpose::URL_SAFE_NO_PAD,
        ] {
            if let Ok(bytes) = decoder.decode(&compact) {
                if let Ok(decoded) = std::str::from_utf8(&bytes) {
                    return parse(decoded, depth + 1, allow_download);
                }
            }
        }
    }
    Err("未识别到受支持的节点链接、Base64 订阅、Xray JSON 或 HTTP(S) 订阅网址".into())
}

fn download(source: &str) -> Result<String, String> {
    download_response(source, &crate::subscriptions::RequestOptions::default())
        .map(|(text, _)| text)
}

fn download_response(
    source: &str,
    options: &crate::subscriptions::RequestOptions,
) -> Result<(String, reqwest::header::HeaderMap), String> {
    options.validate()?;
    let url = subscription_url(source)?;
    let client = reqwest::blocking::Client::builder()
        .referer(false)
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5
                || !["https", "http"].contains(&attempt.url().scheme())
                || !attempt.url().username().is_empty()
                || attempt.url().password().is_some()
                || (attempt.url().scheme() == "http"
                    && attempt.previous().iter().any(|u| u.scheme() == "https"))
            {
                attempt.error("subscription redirect refused")
            } else {
                attempt.follow()
            }
        }))
        .user_agent(options.user_agent())
        .tls_danger_accept_invalid_certs(options.allow_insecure)
        .build()
        .map_err(|_| "无法创建订阅下载器")?;
    let response = client
        .get(url)
        .send()
        .map_err(|_| "订阅下载失败，请检查网址和网络")?
        .error_for_status()
        .map_err(|_| "订阅服务器返回错误状态")?;
    if response
        .content_length()
        .is_some_and(|size| size > MAX_TEXT as u64)
    {
        return Err("订阅内容不得超过 4 MB".into());
    }
    // Provider metadata is accepted only from the final authenticated HTTPS response.
    let headers = if response.url().scheme() == "https" && !options.allow_insecure {
        response.headers().clone()
    } else {
        reqwest::header::HeaderMap::new()
    };
    let mut bytes = Vec::new();
    response
        .take(MAX_TEXT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "订阅下载未完成")?;
    if bytes.len() > MAX_TEXT {
        return Err("订阅内容不得超过 4 MB".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "订阅不是 UTF-8 文本")?;
    Ok((text, headers))
}

fn decoded(value: &str) -> Result<String, String> {
    percent_encoding::percent_decode_str(value)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| "链接编码无效".into())
}

fn vless(source: &str) -> Result<Value, String> {
    let url = Url::parse(source).map_err(|_| "VLESS 链接格式无效")?;
    if url.scheme() != "vless" || url.username().is_empty() || url.password().is_some() {
        return Err("VLESS 链接缺少用户 ID 或格式无效".into());
    }
    let address = url
        .host_str()
        .ok_or("VLESS 链接缺少服务器地址")?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = url
        .port()
        .filter(|p| *p > 0)
        .ok_or("VLESS 链接缺少有效端口")?;
    let parameters: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let get = |key: &str| {
        parameters
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let network = match get("type").unwrap_or("tcp") {
        "tcp" | "raw" => "raw",
        "splithttp" | "xhttp" => "xhttp",
        "websocket" | "ws" => "ws",
        "grpc" => "grpc",
        "httpupgrade" => "httpupgrade",
        "kcp" | "mkcp" => "kcp",
        _ => return Err("链接使用了尚未支持的传输类型；请导入完整 Xray JSON".into()),
    };
    let security = get("security").unwrap_or("none");
    if !["none", "tls", "reality"].contains(&security) {
        return Err("链接的安全协议不受支持".into());
    }
    let mut user =
        json!({"id":decoded(url.username())?, "encryption":get("encryption").unwrap_or("none")});
    if let Some(flow) = get("flow") {
        user["flow"] = json!(flow);
    }
    let mut stream = json!({"network":network,"security":security});
    if security != "none" {
        let mut settings = json!({});
        for (key, field) in [
            ("sni", "serverName"),
            ("serverName", "serverName"),
            ("fp", "fingerprint"),
            ("fingerprint", "fingerprint"),
        ] {
            if let Some(value) = get(key) {
                settings[field] = json!(value);
            }
        }
        if security == "reality" {
            for (key, field) in [
                ("pbk", "publicKey"),
                ("password", "password"),
                ("sid", "shortId"),
                ("spx", "spiderX"),
                ("pqv", "mldsa65Verify"),
                ("mldsa65Verify", "mldsa65Verify"),
            ] {
                if let Some(value) = get(key) {
                    settings[field] = json!(value);
                }
            }
            stream["realitySettings"] = settings;
        } else {
            for key in [
                "minVersion",
                "maxVersion",
                "cipherSuites",
                "pinnedPeerCertSha256",
                "verifyPeerCertByName",
                "echConfigList",
            ] {
                if let Some(value) = get(key) {
                    settings[key] = json!(value);
                }
            }
            if let Some(value) = get("alpn") {
                settings["alpn"] = json!(
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .collect::<Vec<_>>()
                );
            }
            for key in [
                "allowInsecure",
                "enableSessionResumption",
                "disableSystemRoot",
                "useSystemCA",
            ] {
                if let Some(value) = get(key) {
                    settings[key] = json!(match value {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => return Err("TLS 布尔参数无效".into()),
                    });
                }
            }
            stream["tlsSettings"] = settings;
        }
    }
    let mut transport = json!({});
    match network {
        "xhttp" | "ws" | "httpupgrade" => {
            for key in ["host", "path"] {
                if let Some(value) = get(key) {
                    transport[key] = json!(value);
                }
            }
            if network == "xhttp" {
                if let Some(value) = get("mode") {
                    transport["mode"] = json!(value);
                }
                if let Some(value) = get("extra") {
                    let extra: Value =
                        serde_json::from_str(value).map_err(|_| "XHTTP extra 必须为 JSON 对象")?;
                    if !extra.is_object() {
                        return Err("XHTTP extra 必须为 JSON 对象".into());
                    }
                    transport["extra"] = extra;
                }
            } else if let Some(ed) = get("ed") {
                let ed: u32 = ed.parse().map_err(|_| "early data 参数无效")?;
                let path = get("path").unwrap_or("/");
                transport["path"] = json!(format!(
                    "{path}{}ed={ed}",
                    if path.contains('?') { "&" } else { "?" }
                ));
            }
            stream[match network {
                "xhttp" => "xhttpSettings",
                "ws" => "wsSettings",
                _ => "httpupgradeSettings",
            }] = transport;
        }
        "grpc" => {
            for key in ["serviceName", "authority"] {
                if let Some(value) = get(key) {
                    transport[key] = json!(value);
                }
            }
            if let Some(mode) = get("mode") {
                transport["multiMode"] = json!(mode == "multi");
            }
            stream["grpcSettings"] = transport;
        }
        "kcp" => {
            if let Some(seed) = get("seed") {
                transport["seed"] = json!(seed);
            }
            if let Some(header) = get("headerType") {
                transport["header"] = json!({"type":header});
            }
            stream["kcpSettings"] = transport;
        }
        "raw" => {
            if let Some(header) = get("headerType") {
                transport["header"] = json!({"type":header});
                if header == "http" {
                    if let Some(host) = get("host") {
                        transport["header"]["request"] =
                            json!({"headers":{"Host":host.split(',').collect::<Vec<_>>()}});
                    }
                    if let Some(path) = get("path") {
                        transport["header"]["request"]["path"] =
                            json!(path.split(',').collect::<Vec<_>>());
                    }
                }
                stream["rawSettings"] = transport;
            }
        }
        _ => unreachable!(),
    }
    let name = decoded(url.fragment().unwrap_or(address))?;
    Ok(
        json!({"protocol":"vless","tag":name,"settings":{"vnext":[{"address":address,"port":port,"users":[user]}]},"streamSettings":stream,
        METADATA:{"name":name,"parameters":parameters}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_request_options_reach_loopback_server_without_trusting_http_metadata() {
        use std::{io::Write, net::TcpListener, time::Instant};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "loopback request not received");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("loopback listener failed: {error}"),
                }
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0u8; 1];
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
                assert!(request.len() < 16_384);
            }
            let request = String::from_utf8(request).unwrap();
            assert!(
                request.to_lowercase().contains(
                    "user-agent: Local-Subscription-Test/1\r\n"
                        .to_lowercase()
                        .as_str()
                )
            );
            let body = r#"{"outbounds":[{"protocol":"socks","settings":{"servers":[{"address":"127.0.0.1","port":9}]}}]}"#;
            write!(stream,"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nprofile-title: untrusted-metadata\r\nsubscription-userinfo: total=999\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        });
        let options = crate::subscriptions::RequestOptions {
            user_agent: "Local-Subscription-Test/1".into(),
            allow_insecure: false,
        };
        let result = download_subscription(&format!("http://{address}/subscription"), &options);
        server.join().unwrap();
        let downloaded = result.unwrap();
        assert!(downloaded.headers.is_empty());
        assert!(downloaded.config.contains("socks"));
    }

    #[test]
    fn complete_xray_json_preserves_entire_outbound_graph_for_validation() {
        let source = json!({"outbounds":[{"protocol":"vless"},{"protocol":"freedom"},{"protocol":"dns"},{"protocol":"blackhole"},{"protocol":"future-proxy"}]}).to_string();
        let normalized: Value = serde_json::from_str(&normalize(&source).unwrap()).unwrap();
        assert_eq!(
            normalized["outbounds"],
            serde_json::from_str::<Value>(&source).unwrap()["outbounds"]
        );
    }

    #[test]
    fn subscription_urls_are_validated_without_requests() {
        assert_eq!(
            subscription_url(" https://example.invalid/sub?token=private#display ").unwrap(),
            "https://example.invalid/sub?token=private"
        );
        for source in [
            "file:///etc/passwd",
            "ftp://example.invalid/sub",
            "https://user:secret@example.invalid/sub",
        ] {
            let error = subscription_url(source).unwrap_err();
            assert!(!error.contains("secret") && !error.contains("example.invalid"));
        }
        assert_eq!(
            subscription_candidate("https://example.invalid/sub?token=private")
                .unwrap()
                .as_deref(),
            Some("https://example.invalid/sub?token=private")
        );
        let encoded = general_purpose::STANDARD.encode("https://example.invalid/sub?token=private");
        assert!(subscription_candidate(&encoded).unwrap().is_some());
        assert!(
            subscription_candidate("https://user:password@example.invalid:443#Proxy")
                .unwrap()
                .is_none()
        );
        assert!(
            subscription_url("https://example.invalid/first\nhttps://example.invalid/second")
                .is_err()
        );
    }

    #[test]
    fn vless_preserves_xhttp_encryption_and_metadata() {
        let source = "vless://00000000-0000-0000-0000-000000000001@example.invalid:443?encryption=mlkem768x25519plus.native.0rtt.key&type=xhttp&security=tls&sni=tls.invalid&fp=chrome&alpn=h2%2Ch3&path=%2Fstream&mode=auto&extra=%7B%22noSSEHeader%22%3Atrue%2C%22downloadSettings%22%3A%7B%22address%22%3A%22download.invalid%22%7D%7D&futureOption=retained#My%20Node";
        let config: Value = serde_json::from_str(&normalize(source).unwrap()).unwrap();
        let outbound = &config["outbounds"][0];
        assert_eq!(outbound["tag"], "My Node");
        assert_eq!(
            outbound["settings"]["vnext"][0]["users"][0]["encryption"],
            "mlkem768x25519plus.native.0rtt.key"
        );
        assert_eq!(
            outbound["streamSettings"]["xhttpSettings"]["extra"]["downloadSettings"]["address"],
            "download.invalid"
        );
        assert_eq!(
            outbound["streamSettings"]["tlsSettings"]["alpn"],
            json!(["h2", "h3"])
        );
        assert!(
            outbound[METADATA]["parameters"]
                .as_array()
                .unwrap()
                .iter()
                .any(|pair| pair == &json!(["futureOption", "retained"]))
        );
    }

    #[test]
    fn base64_subscription_preserves_ipv6_and_names() {
        let source = "vless://id@[2001:db8::1]:443?security=reality&pbk=public&sid=abcd&pqv=verify#IPv6\nvless://id@example.invalid:8443?type=grpc&serviceName=service&mode=multi#Second";
        let encoded = general_purpose::URL_SAFE_NO_PAD.encode(source);
        let config: Value = serde_json::from_str(&normalize(&encoded).unwrap()).unwrap();
        assert_eq!(config["outbounds"].as_array().unwrap().len(), 2);
        assert_eq!(
            config["outbounds"][0]["settings"]["vnext"][0]["address"],
            "2001:db8::1"
        );
        assert_eq!(
            config["outbounds"][0]["streamSettings"]["realitySettings"]["mldsa65Verify"],
            "verify"
        );
        assert_eq!(
            config["outbounds"][1]["streamSettings"]["grpcSettings"]["multiMode"],
            true
        );
    }

    #[test]
    fn rejects_partial_imports_and_redacts_errors() {
        let secret = "vless://secret@example.invalid:443?type=removed#Secret";
        let error = normalize(secret).unwrap_err();
        assert!(!error.contains("secret") && !error.contains("example.invalid"));
        assert!(normalize("vless://id@example.invalid:443\nvmess://private").is_err());
        assert!(normalize(&"A".repeat(MAX_TEXT + 1)).is_err());
        assert!(parse("https://example.invalid/token", 1, false).is_err());
    }
}
