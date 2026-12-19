//! Local import adapters. Never log subscription URLs, credentials, or QR contents.
pub use ai_free_vpn_parser::{
    MAX_TEXT, METADATA, export_text, subscription_candidate, subscription_url,
};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};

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

const MAX_IMAGE: u64 = 24 * 1024 * 1024;

pub struct DownloadedSubscription {
    pub config: String,
    pub headers: reqwest::header::HeaderMap,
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

pub(crate) fn decode_qr(image: image::GrayImage) -> Result<String, String> {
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
    ai_free_vpn_parser::normalize_with(text, &download)
}
fn node_config(value: Value) -> Value {
    ai_free_vpn_parser::node_config(value)
}
fn parse(text: &str, depth: usize, allow_download: bool) -> Result<Value, String> {
    ai_free_vpn_parser::parse_with(text, depth, allow_download, &download)
}

fn download(source: &str) -> Result<String, String> {
    download_response(source, &crate::subscriptions::RequestOptions::default())
        .map(|(text, _)| text)
}

/// Subscription servers answer with these statuses when the address is no longer issued, the
/// account is disabled, or the request is not accepted as coming from a supported client.
/// The generic status message would hide the only steps that help.
fn refusal(status: u16) -> Option<&'static str> {
    matches!(status, 401 | 403 | 404 | 410).then_some(
        "订阅网址已失效或被服务器拒绝；网址可能已重新签发，或账号已停用。如果自定义过 User-Agent，请清空后重试",
    )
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
        .map_err(|_| "订阅下载失败，请检查网址和网络")?;
    if let Some(message) = refusal(response.status().as_u16()) {
        return Err(message.into());
    }
    let response = response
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

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine as _, engine::general_purpose};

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
    fn refused_subscription_requests_explain_the_next_step() {
        for status in [401, 403, 404, 410] {
            let message = refusal(status).unwrap();
            // The message is application text with all nine translations, never server text.
            assert!(crate::preferences::known(message));
            assert!(message.contains("User-Agent"));
        }
        for status in [200, 302, 400, 429, 500, 503] {
            assert!(refusal(status).is_none());
        }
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
