//! Bounded node parsing without filesystem, UI, credential or network dependencies.
use base64::{Engine as _, engine::general_purpose};
use serde_json::{Value, json};
use url::Url;
pub mod routing;
mod settings_form;
mod share_links;
pub use settings_form::flatten;
pub const MAX_TEXT: usize = 4 * 1024 * 1024;
pub const METADATA: &str = "_aiFreeVpnImport";
pub fn parse_offline(text: &str) -> Result<Value, String> {
    parse_with(text, 0, false, &|_| Err("E_PARSER_NETWORK_DISABLED".into())).map(node_config)
}
pub fn normalize_with(
    text: &str,
    download: &dyn Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    serde_json::to_string(&node_config(parse_with(text, 0, true, download)?))
        .map_err(|_| "无法生成节点配置".into())
}
pub fn export_text(config: &str, format: &str) -> Result<(String, String), String> {
    let mut outbound: Value = serde_json::from_str(config).map_err(|_| "节点配置无效")?;
    flatten_config(&mut outbound);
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

/// Brings a node, or every outbound of a whole configuration, to the form the current core loads.
pub fn flatten_config(config: &mut Value) {
    match config.get_mut("outbounds").and_then(Value::as_array_mut) {
        Some(outbounds) => outbounds.iter_mut().for_each(flatten),
        None => flatten(config),
    }
}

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

pub fn is_full(value: &Value) -> bool {
    value.get("outbounds").is_some()
        && (value.as_object().is_some_and(|o| {
            o.keys()
                .any(|k| k != "outbounds" && k != "remarks" && k != "name")
        }) || value["outbounds"].as_array().is_some_and(|a| {
            a.iter().any(|o| {
                ![
                    "vless",
                    "vmess",
                    "trojan",
                    "shadowsocks",
                    "socks",
                    "http",
                    "wireguard",
                ]
                .contains(&o["protocol"].as_str().unwrap_or(""))
                    || !o["proxySettings"].is_null()
                    || !o["streamSettings"]["sockopt"]["dialerProxy"].is_null()
            })
        }))
}
pub fn node_config(mut value: Value) -> Value {
    if is_full(&value) {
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

pub fn parse_with(
    text: &str,
    depth: usize,
    allow_download: bool,
    download: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Value, String> {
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
        return parse_with(&downloaded, depth + 1, false, download);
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
                    return parse_with(decoded, depth + 1, allow_download, download);
                }
            }
        }
    }
    Err("未识别到受支持的节点链接、Base64 订阅、Xray JSON 或 HTTP(S) 订阅网址".into())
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

#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn offline_inputs_cannot_invoke_a_downloader() {
        assert!(parse_offline("https://example.invalid/private-token").is_err());
        let encoded = general_purpose::STANDARD.encode("https://example.invalid/private-token");
        assert!(parse_offline(&encoded).is_err());
        assert!(parse_offline(&"x".repeat(MAX_TEXT + 1)).is_err());
    }
    #[test]
    fn redirects_inside_a_subscription_are_rejected() {
        let calls = std::cell::Cell::new(0);
        let result = normalize_with("https://example.invalid/first", &|_| {
            calls.set(calls.get() + 1);
            Ok("https://example.invalid/second".into())
        });
        assert!(result.is_err());
        assert_eq!(calls.get(), 1);
    }
    #[test]
    fn deeply_nested_json_returns_an_error() {
        let input = format!("{}0{}", "[".repeat(256), "]".repeat(256));
        assert!(parse_offline(&input).is_err());
    }
}
