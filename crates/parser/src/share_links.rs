//! Common interoperable share formats for the bundled official Xray protocols.
//! Complex/unknown JSON fields are preserved by JSON export, never silently dropped.
use super::{METADATA, decoded};
use base64::{Engine as _, engine::general_purpose};
use serde_json::{Value, json};
use url::Url;

fn base64_text(source: &str) -> Result<String, String> {
    for decoder in [
        &general_purpose::STANDARD,
        &general_purpose::STANDARD_NO_PAD,
        &general_purpose::URL_SAFE,
        &general_purpose::URL_SAFE_NO_PAD,
    ] {
        if let Ok(bytes) = decoder.decode(source) {
            if let Ok(text) = String::from_utf8(bytes) {
                return Ok(text);
            }
        }
    }
    Err("分享链接的 Base64 内容无效".into())
}

pub fn is_http_proxy(source: &str) -> bool {
    Url::parse(source)
        .is_ok_and(|url| ["http", "https"].contains(&url.scheme()) && !url.username().is_empty())
}

pub fn recognizes(source: &str) -> bool {
    [
        "vless://",
        "vmess://",
        "trojan://",
        "ss://",
        "socks://",
        "socks5://",
    ]
    .iter()
    .any(|prefix| source.starts_with(prefix))
        || is_http_proxy(source)
}

pub fn parse(source: &str) -> Result<Value, String> {
    if source.starts_with("vless://") {
        return super::vless(source);
    }
    if source.starts_with("vmess://") {
        return vmess(source);
    }
    if source.starts_with("ss://") {
        return shadowsocks(source);
    }
    if source.starts_with("trojan://") {
        return trojan(source);
    }
    if source.starts_with("socks://") || source.starts_with("socks5://") || is_http_proxy(source) {
        return proxy(source);
    }
    Err("不支持此分享链接协议".into())
}

fn base_url(scheme: &str, address: &str, port: u16, user: &str, name: &str) -> Result<Url, String> {
    let host = if address.contains(':') && !address.starts_with('[') {
        format!("[{address}]")
    } else {
        address.to_string()
    };
    let mut url =
        Url::parse(&format!("{scheme}://{host}:{port}")).map_err(|_| "节点服务器地址无效")?;
    url.set_username(user).map_err(|_| "节点认证信息无效")?;
    url.set_fragment(Some(name));
    Ok(url)
}

fn trojan(source: &str) -> Result<Value, String> {
    let url = Url::parse(source).map_err(|_| "Trojan 链接格式无效")?;
    if url.username().is_empty() || url.password().is_some() {
        return Err("Trojan 链接缺少正确编码的密码".into());
    }
    let password = decoded(url.username())?;
    let mut template = url.clone();
    template
        .set_scheme("vless")
        .map_err(|_| "Trojan 链接格式无效")?;
    if !url.query_pairs().any(|(key, _)| key == "security") {
        template.query_pairs_mut().append_pair("security", "tls");
    }
    let mut outbound = super::vless(template.as_str())?;
    let endpoint = &outbound["settings"]["vnext"][0];
    outbound["settings"] = json!({"servers":[{"address":endpoint["address"],"port":endpoint["port"],"password":password}]});
    outbound["protocol"] = json!("trojan");
    Ok(outbound)
}

fn vmess(source: &str) -> Result<Value, String> {
    let encoded = source.strip_prefix("vmess://").ok_or("VMess 链接无效")?;
    let text = base64_text(encoded)?;
    let original: Value = serde_json::from_str(&text).map_err(|_| "VMess 链接必须包含有效 JSON")?;
    let field = |key: &str| {
        original[key]
            .as_str()
            .map(str::to_owned)
            .or_else(|| original[key].as_u64().map(|n| n.to_string()))
    };
    let address = field("add").ok_or("VMess 缺少服务器地址")?;
    let port: u16 = field("port")
        .ok_or("VMess 缺少端口")?
        .parse()
        .ok()
        .filter(|p| *p > 0)
        .ok_or("VMess 端口无效")?;
    let id = field("id")
        .filter(|s| !s.is_empty())
        .ok_or("VMess 缺少用户 ID")?;
    let name = field("ps").unwrap_or_else(|| address.clone());
    let mut template = base_url("vless", &address, port, &id, &name)?;
    let network = field("net")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "tcp".into());
    {
        let mut query = template.query_pairs_mut();
        query.append_pair("type", &network);
        query.append_pair(
            "security",
            if field("tls").as_deref() == Some("tls") {
                "tls"
            } else {
                "none"
            },
        );
        for key in ["host", "path", "sni", "alpn", "fp"] {
            if let Some(value) = field(key) {
                if !value.is_empty() {
                    query.append_pair(key, &value);
                }
            }
        }
        if let Some(kind) = field("type") {
            if !kind.is_empty() {
                query.append_pair("headerType", &kind);
            }
        }
        if network == "grpc" {
            if let Some(path) = field("path") {
                query.append_pair("serviceName", &path);
            }
        }
        if network == "xhttp" {
            for key in ["mode", "extra"] {
                if let Some(value) = field(key) {
                    query.append_pair(key, &value);
                }
            }
        }
    }
    let mut outbound = super::vless(template.as_str())?;
    outbound["protocol"] = json!("vmess");
    let alter_id = field("aid")
        .unwrap_or_else(|| "0".into())
        .parse::<u32>()
        .map_err(|_| "VMess alterId 无效")?;
    outbound["settings"]["vnext"][0]["users"] = json!([{"id":id,"alterId":alter_id,"security":field("scy").filter(|s|!s.is_empty()).unwrap_or_else(||"auto".into())}]);
    outbound[METADATA] = json!({"name":name,"vmess":original});
    Ok(outbound)
}

fn shadowsocks(source: &str) -> Result<Value, String> {
    let raw = source.strip_prefix("ss://").ok_or("Shadowsocks 链接无效")?;
    let (payload, fragment) = raw.split_once('#').unwrap_or((raw, ""));
    let expanded;
    let source = if !payload.contains('@') {
        let decoded = base64_text(payload)?;
        expanded = format!("ss://{decoded}#{fragment}");
        expanded.as_str()
    } else {
        source
    };
    let url = Url::parse(source).map_err(|_| "Shadowsocks 链接格式无效")?;
    if url
        .query_pairs()
        .any(|(key, value)| key == "plugin" && !value.is_empty())
    {
        return Err("此 Shadowsocks 链接需要外部插件；仅官方 Xray 内核不运行外部插件".into());
    }
    let (method, password) = if let Some(password) = url.password() {
        (decoded(url.username())?, decoded(password)?)
    } else {
        let credentials = base64_text(&decoded(url.username())?)?;
        let (method, password) = credentials
            .split_once(':')
            .ok_or("Shadowsocks 认证格式无效")?;
        (method.to_owned(), password.to_owned())
    };
    if method.is_empty() || password.is_empty() {
        return Err("Shadowsocks 加密方法或密码为空".into());
    }
    let address = url
        .host_str()
        .ok_or("Shadowsocks 缺少服务器地址")?
        .trim_matches(['[', ']']);
    let port = url
        .port()
        .filter(|p| *p > 0)
        .ok_or("Shadowsocks 缺少有效端口")?;
    let name = decoded(url.fragment().filter(|s| !s.is_empty()).unwrap_or(address))?;
    let parameters: Vec<_> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    Ok(
        json!({"protocol":"shadowsocks","tag":name,"settings":{"servers":[{"address":address,"port":port,"method":method,"password":password}]},METADATA:{"name":name,"parameters":parameters}}),
    )
}

fn proxy(source: &str) -> Result<Value, String> {
    let url = Url::parse(source).map_err(|_| "代理链接格式无效")?;
    let protocol = if ["http", "https"].contains(&url.scheme()) {
        "http"
    } else {
        "socks"
    };
    let address = url
        .host_str()
        .ok_or("代理链接缺少服务器地址")?
        .trim_matches(['[', ']']);
    let port = url
        .port_or_known_default()
        .filter(|p| *p > 0)
        .ok_or("代理链接缺少有效端口")?;
    let mut server = json!({"address":address,"port":port});
    if !url.username().is_empty() {
        let (user, pass) = if let Some(pass) = url.password() {
            (decoded(url.username())?, decoded(pass)?)
        } else if protocol == "socks" {
            let original = decoded(url.username())?;
            match base64_text(&original)
                .ok()
                .and_then(|v| v.split_once(':').map(|(u, p)| (u.to_owned(), p.to_owned())))
            {
                Some(pair) => pair,
                None => (original, String::new()),
            }
        } else {
            (decoded(url.username())?, String::new())
        };
        server["users"] = json!([{"user":user,"pass":pass}]);
    }
    let name = decoded(url.fragment().filter(|v| !v.is_empty()).unwrap_or(address))?;
    let parameters: Vec<_> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let mut outbound = json!({"protocol":protocol,"tag":name,"settings":{"servers":[server]},METADATA:{"name":name,"parameters":parameters}});
    if url.scheme() == "https" {
        outbound["streamSettings"] =
            json!({"network":"raw","security":"tls","tlsSettings":{"serverName":address}});
    }
    Ok(outbound)
}

fn canonical(mut value: Value) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.remove("tag");
        object.remove(METADATA);
    }
    if value["streamSettings"]["network"] == "tcp" {
        value["streamSettings"]["network"] = json!("raw");
    }
    value
}

/// Share links call the plain TCP transport `tcp`; Xray configuration calls it `raw`.
/// Writing `tcp` keeps exported links identical to the form subscription servers issue.
fn link_network(network: &str) -> &str {
    if network == "raw" { "tcp" } else { network }
}

pub fn export(outbound: &Value) -> Result<String, String> {
    let outbound = &crate::settings_form::nest(outbound);
    let failure = "此配置无法无损转换为通用分享链接，请导出完整 Xray JSON";
    let name = outbound["tag"].as_str().unwrap_or("OpenGodAI FreeVPN");
    let protocol = outbound["protocol"].as_str().ok_or(failure)?;
    let link = match protocol {
        "vless" | "trojan" => {
            let endpoint = if protocol == "vless" {
                &outbound["settings"]["vnext"][0]
            } else {
                &outbound["settings"]["servers"][0]
            };
            let user = if protocol == "vless" {
                &endpoint["users"][0]
            } else {
                endpoint
            };
            let credential = user[if protocol == "vless" {
                "id"
            } else {
                "password"
            }]
            .as_str()
            .ok_or(failure)?;
            let mut url = base_url(
                protocol,
                endpoint["address"].as_str().ok_or(failure)?,
                endpoint["port"]
                    .as_u64()
                    .and_then(|p| u16::try_from(p).ok())
                    .ok_or(failure)?,
                credential,
                name,
            )?;
            let stream = &outbound["streamSettings"];
            let network = stream["network"].as_str().unwrap_or("raw");
            let security = stream["security"].as_str().unwrap_or("none");
            {
                let mut query = url.query_pairs_mut();
                query
                    .append_pair("type", link_network(network))
                    .append_pair("security", security);
                if protocol == "vless" {
                    for key in ["encryption", "flow"] {
                        if let Some(value) = user[key].as_str() {
                            query.append_pair(key, value);
                        }
                    }
                }
                let tls = &stream[if security == "reality" {
                    "realitySettings"
                } else {
                    "tlsSettings"
                }];
                for (key, field) in [
                    ("sni", "serverName"),
                    ("fp", "fingerprint"),
                    ("pbk", "publicKey"),
                    ("sid", "shortId"),
                    ("spx", "spiderX"),
                    ("pqv", "mldsa65Verify"),
                    ("password", "password"),
                    ("minVersion", "minVersion"),
                    ("maxVersion", "maxVersion"),
                    ("cipherSuites", "cipherSuites"),
                    ("pinnedPeerCertSha256", "pinnedPeerCertSha256"),
                    ("verifyPeerCertByName", "verifyPeerCertByName"),
                    ("echConfigList", "echConfigList"),
                ] {
                    if let Some(value) = tls[field].as_str() {
                        query.append_pair(key, value);
                    }
                }
                if let Some(alpn) = tls["alpn"].as_array() {
                    let items: Option<Vec<_>> = alpn.iter().map(Value::as_str).collect();
                    query.append_pair("alpn", &items.ok_or(failure)?.join(","));
                }
                for key in [
                    "allowInsecure",
                    "enableSessionResumption",
                    "disableSystemRoot",
                    "useSystemCA",
                ] {
                    if let Some(value) = tls[key].as_bool() {
                        query.append_pair(key, if value { "true" } else { "false" });
                    }
                }
                let transport = &stream[match network {
                    "xhttp" | "splithttp" => "xhttpSettings",
                    "ws" => "wsSettings",
                    "grpc" => "grpcSettings",
                    "httpupgrade" => "httpupgradeSettings",
                    "kcp" => "kcpSettings",
                    _ => "rawSettings",
                }];
                for key in ["host", "path", "mode", "serviceName", "authority", "seed"] {
                    if let Some(value) = transport[key].as_str() {
                        query.append_pair(key, value);
                    }
                }
                if let Some(value) = transport["multiMode"].as_bool() {
                    query.append_pair("mode", if value { "multi" } else { "gun" });
                }
                if transport["extra"].is_object() {
                    query.append_pair(
                        "extra",
                        &serde_json::to_string(&transport["extra"]).map_err(|_| failure)?,
                    );
                }
                if let Some(header) = transport["header"]["type"].as_str() {
                    query.append_pair("headerType", header);
                }
            }
            url.to_string()
        }
        "shadowsocks" => {
            let server = &outbound["settings"]["servers"][0];
            let credential = general_purpose::URL_SAFE_NO_PAD.encode(format!(
                "{}:{}",
                server["method"].as_str().ok_or(failure)?,
                server["password"].as_str().ok_or(failure)?
            ));
            base_url(
                "ss",
                server["address"].as_str().ok_or(failure)?,
                server["port"]
                    .as_u64()
                    .and_then(|p| u16::try_from(p).ok())
                    .ok_or(failure)?,
                &credential,
                name,
            )?
            .to_string()
        }
        "socks" | "http" => {
            let server = &outbound["settings"]["servers"][0];
            let user = &server["users"][0];
            let mut url = base_url(
                if protocol == "socks" {
                    "socks5"
                } else if outbound["streamSettings"]["security"] == "tls" {
                    "https"
                } else {
                    "http"
                },
                server["address"].as_str().ok_or(failure)?,
                server["port"]
                    .as_u64()
                    .and_then(|p| u16::try_from(p).ok())
                    .ok_or(failure)?,
                user["user"].as_str().unwrap_or(""),
                name,
            )?;
            if let Some(pass) = user["pass"].as_str() {
                url.set_password(Some(pass)).map_err(|_| failure)?;
            }
            if protocol == "http" && url.username().is_empty() {
                return Err(failure.into());
            }
            url.to_string()
        }
        "vmess" => {
            let server = &outbound["settings"]["vnext"][0];
            let user = &server["users"][0];
            let stream = &outbound["streamSettings"];
            let network = stream["network"].as_str().unwrap_or("tcp");
            let transport = &stream[match network {
                "ws" => "wsSettings",
                "grpc" => "grpcSettings",
                "xhttp" => "xhttpSettings",
                "httpupgrade" => "httpupgradeSettings",
                _ => "rawSettings",
            }];
            let mut object = json!({"v":"2","ps":name,"add":server["address"],"port":server["port"],"id":user["id"],"aid":user["alterId"].as_u64().unwrap_or(0),"scy":user["security"].as_str().unwrap_or("auto"),"net":link_network(network),"tls":if stream["security"]=="tls"{"tls"}else{""}});
            for key in ["host", "path", "mode"] {
                if let Some(value) = transport[key].as_str() {
                    object[key] = json!(value);
                }
            }
            if network == "grpc" {
                if let Some(value) = transport["serviceName"].as_str() {
                    object["path"] = json!(value);
                }
            }
            if transport["extra"].is_object() {
                object["extra"] =
                    json!(serde_json::to_string(&transport["extra"]).map_err(|_| failure)?);
            }
            for (key, field) in [("sni", "serverName"), ("fp", "fingerprint")] {
                if let Some(value) = stream["tlsSettings"][field].as_str() {
                    object[key] = json!(value);
                }
            }
            if let Some(alpn) = stream["tlsSettings"]["alpn"].as_array() {
                let items: Option<Vec<_>> = alpn.iter().map(Value::as_str).collect();
                object["alpn"] = json!(items.ok_or(failure)?.join(","));
            }
            format!(
                "vmess://{}",
                general_purpose::STANDARD.encode(serde_json::to_vec(&object).map_err(|_| failure)?)
            )
        }
        _ => return Err(failure.into()),
    };
    let roundtrip = parse(&link).map_err(|_| failure)?;
    if canonical(roundtrip) != canonical(outbound.clone()) {
        return Err(failure.into());
    }
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_protocol_links_roundtrip_without_network() {
        for link in [
            "vless://id@example.invalid:443?type=xhttp&security=tls&sni=tls.invalid&path=%2Fstream&mode=auto#VLESS",
            "trojan://pa%3Ass%40word@example.invalid:443?sni=tls.invalid#Trojan",
            "ss://YWVzLTEyOC1nY206cGFzc3dvcmQ@example.invalid:8388#SS",
            "socks5://user:password@example.invalid:1080#SOCKS",
            "https://user:password@example.invalid:443#HTTPS",
        ] {
            let outbound = parse(link).unwrap();
            let exported = export(&outbound).unwrap();
            assert_eq!(canonical(parse(&exported).unwrap()), canonical(outbound));
        }
    }
    #[test]
    fn vmess_legacy_json_roundtrip_and_aead() {
        let content = json!({"v":"2","ps":"VMess","add":"example.invalid","port":"443","id":"00000000-0000-0000-0000-000000000001","aid":"0","scy":"auto","net":"ws","tls":"tls","sni":"tls.invalid","path":"/ws","host":"host.invalid"});
        let source = format!(
            "vmess://{}",
            general_purpose::STANDARD.encode(serde_json::to_vec(&content).unwrap())
        );
        let parsed = parse(&source).unwrap();
        assert_eq!(parsed["protocol"], "vmess");
        assert_eq!(parsed["settings"]["vnext"][0]["users"][0]["alterId"], 0);
        assert_eq!(
            canonical(parse(&export(&parsed).unwrap()).unwrap()),
            canonical(parsed)
        );
    }
    #[test]
    fn exported_links_keep_the_form_subscription_servers_issue() {
        fn query(link: &str) -> Vec<(String, String)> {
            let mut pairs: Vec<_> = Url::parse(link)
                .unwrap()
                .query_pairs()
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect();
            pairs.sort();
            pairs
        }
        for link in [
            "vless://00000000-0000-4000-8000-000000000001@203.0.113.10:443?encryption=mlkem768x25519plus.native.0rtt.EXAMPLEKEY&security=reality&sni=www.example.com&fp=chrome&pbk=EXAMPLEPUBLICKEY&sid=0123abcd&type=tcp#NZL-AKL-A1-Example",
            "vless://00000000-0000-4000-8000-000000000001@203.0.113.11:443?encryption=mlkem768x25519plus.native.0rtt.EXAMPLEKEY&security=tls&sni=edge.example.invalid&alpn=h3&type=xhttp&host=edge.example.invalid&path=%2Fexample-xhttp%2F&mode=packet-up#USA-IAD-A1-Example",
        ] {
            let outbound = parse(link).unwrap();
            let exported = export(&outbound).unwrap();
            assert_eq!(query(&exported), query(link));
            assert_eq!(
                Url::parse(&exported).unwrap().fragment(),
                Url::parse(link).unwrap().fragment()
            );
        }
        let plain = parse("vless://id@example.invalid:443#Plain").unwrap();
        assert!(export(&plain).unwrap().contains("type=tcp"));
        let content = json!({"v":"2","ps":"VMess","add":"example.invalid","port":"443","id":"00000000-0000-0000-0000-000000000001","aid":"0","net":"tcp"});
        let vmess = parse(&format!(
            "vmess://{}",
            general_purpose::STANDARD.encode(serde_json::to_vec(&content).unwrap())
        ))
        .unwrap();
        let exported = export(&vmess).unwrap();
        let decoded: Value =
            serde_json::from_str(&base64_text(exported.strip_prefix("vmess://").unwrap()).unwrap())
                .unwrap();
        assert_eq!(decoded["net"], "tcp");
    }
    #[test]
    fn complex_fields_never_silently_disappear_on_export() {
        let mut parsed =
            parse("vless://id@example.invalid:443?type=xhttp&security=tls#Complex").unwrap();
        parsed["streamSettings"]["sockopt"] = json!({"tcpFastOpen":true});
        assert!(export(&parsed).is_err());
        assert!(
            parse("ss://YWVzLTEyOC1nY206cGFzc3dvcmQ@example.invalid:8388?plugin=external").is_err()
        );
    }
}
