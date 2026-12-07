use ai_free_vpn_model::NetworkSettings;
use serde_json::{Value, json};

pub fn validate(settings: &NetworkSettings) -> Result<(), String> {
    if !["global", "bypass_cn", "custom", "direct"].contains(&settings.routing_mode.as_str()) {
        return Err("无效路由模式".into());
    }
    for packages in [&settings.bypass_add, &settings.bypass_remove] {
        if packages.iter().map(String::len).sum::<usize>() > 8192
            || packages.len() > 256
            || packages.iter().any(|p| {
                p.len() > 255
                    || !p.contains('.')
                    || p.split('.').any(|part| {
                        !part.starts_with(|c: char| c.is_ascii_alphabetic())
                            || !part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    })
            })
        {
            return Err("E_ANDROID_PACKAGE_NAME".into());
        }
    }
    if !(1280..=9000).contains(&settings.mtu) {
        return Err("MTU 应为 1280–9000".into());
    }
    if settings.socks_port < 1024 {
        return Err("本地端口应为 1024–65535".into());
    }
    if settings.dns_server.len() > 1024
        || settings.dns_server.chars().any(char::is_whitespace)
        || !(settings.dns_server.parse::<std::net::IpAddr>().is_ok()
            || settings.dns_server.starts_with("https://"))
    {
        return Err("DNS 应为 IP 地址或 HTTPS DoH 地址".into());
    }
    if !["AsIs", "IPIfNonMatch", "IPOnDemand"].contains(&settings.domain_strategy.as_str()) {
        return Err("无效域名匹配策略".into());
    }
    if let Some(server) = &settings.direct_dns_server {
        if server.len() > 1024
            || server.chars().any(char::is_whitespace)
            || !(server.parse::<std::net::IpAddr>().is_ok() || server.starts_with("https://"))
        {
            return Err("DNS 应为 IP 地址或 HTTPS DoH 地址".into());
        }
    }
    if !["UseIP", "UseIPv4", "UseIPv6"].contains(&settings.dns_strategy.as_str()) {
        return Err("无效 DNS 查询策略".into());
    }
    if !settings.ipv6 && settings.dns_strategy == "UseIPv6" {
        return Err("IPv6 已关闭，不能选择仅 IPv6 DNS".into());
    }
    if settings.rules.len() > ai_free_vpn_parser::routing::MAX_RULES {
        return Err("最多允许 512 条规则".into());
    }
    if settings.routing_assets.len() > 8 {
        return Err("E_ROUTE_ASSET_MANIFEST".into());
    }
    for asset in &settings.routing_assets {
        let url = url::Url::parse(&asset.url).map_err(|_| "E_ROUTE_ASSET_URL")?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err("E_ROUTE_ASSET_URL".into());
        }
        if asset.file != format!("route-{}.dat", asset.sha256)
            || !crate::routing_assets::valid_name(&asset.file)
        {
            return Err("E_ROUTE_ASSET_DIGEST".into());
        }
    }
    for rule in &settings.rules {
        if !["proxy", "direct", "block"].contains(&rule.action.as_str()) {
            return Err("规则动作必须为代理、直连或阻断".into());
        }
        if !["", "tcp", "udp", "tcp,udp"].contains(&rule.network.as_str()) {
            return Err("规则网络类型无效".into());
        }
        if rule.domains.is_empty()
            && rule.ips.is_empty()
            && rule.port.is_empty()
            && rule.network.is_empty()
        {
            return Err("规则至少填写域名、IP、端口或网络类型".into());
        }
        if rule.domains.len() + rule.ips.len() > 1024 {
            return Err("单条规则匹配项过多".into());
        }
        for domain in &rule.domains {
            if domain.starts_with("ext:") && !managed_reference(domain, settings) {
                return Err("E_ROUTE_ASSET_MISSING".into());
            }
            if domain.is_empty() || domain.len() > 512 || domain.chars().any(char::is_whitespace) {
                return Err("域名规则不能为空或包含空格".into());
            }
        }
        for ip in &rule.ips {
            if ip.starts_with("ext:") {
                if !managed_reference(ip, settings) {
                    return Err("E_ROUTE_ASSET_MISSING".into());
                }
                continue;
            }
            if ip.starts_with("geoip:") {
                if ip.len() > 80 || ip.contains(['/', '\\']) {
                    return Err("GeoIP 规则无效".into());
                }
                continue;
            }
            let mut parts = ip.split('/');
            let address = parts
                .next()
                .unwrap_or("")
                .parse::<std::net::IpAddr>()
                .map_err(|_| "IP/CIDR 规则无效")?;
            if let Some(prefix) = parts.next() {
                let n = prefix.parse::<u8>().map_err(|_| "CIDR 前缀无效")?;
                if n > if address.is_ipv4() { 32 } else { 128 } {
                    return Err("CIDR 前缀超出范围".into());
                }
            }
            if parts.next().is_some() {
                return Err("CIDR 格式无效".into());
            }
        }
        if !rule.port.is_empty() {
            for range in rule.port.split(',') {
                let values = range
                    .split('-')
                    .map(str::parse::<u16>)
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "端口格式应为 443、80,443 或 1000-2000")?;
                if values.is_empty()
                    || values.len() > 2
                    || values.contains(&0)
                    || (values.len() == 2 && values[0] > values[1])
                {
                    return Err("规则端口范围无效".into());
                }
            }
        }
    }
    Ok(())
}
fn managed_reference(value: &str, settings: &NetworkSettings) -> bool {
    crate::routing_assets::reference_name(value)
        .is_some_and(|name| settings.routing_assets.iter().any(|a| a.file == name))
}

pub fn apply(config: &mut Value, settings: &NetworkSettings) {
    config["log"] = json!({"loglevel":"none"});
    let inbound = &mut config["inbounds"][0];
    if inbound["protocol"] == "tun" {
        inbound["settings"]["mtu"] = json!(settings.mtu);
        if !settings.ipv6 {
            // Keep an IPv6 route to avoid bypass leaks, then explicitly reject it below.
            inbound["settings"]["dns"] = json!(["1.1.1.1"]);
        }
    } else {
        inbound["port"] = json!(settings.socks_port);
    }
    inbound["sniffing"] =
        json!({"enabled":settings.sniffing,"destOverride":["http","tls","quic"],"routeOnly":true});
    if inbound["protocol"] == "tun" {
        config["inbounds"].as_array_mut().unwrap().push(json!({"tag":"proxy-in","listen":"127.0.0.1","port":settings.socks_port,"protocol":"socks","settings":{"auth":"noauth","udp":true},"sniffing":{"enabled":settings.sniffing,"destOverride":["http","tls","quic"],"routeOnly":true}}));
    }
    config["dns"]["servers"] = json!([settings.dns_server]);
    // Local DNS is scoped to explicit direct-domain rules, never a catch-all
    // fallback. IP/port/network conditions cannot choose a domain resolver.
    if let Some(server) = &settings.direct_dns_server {
        let domains: Vec<_> = settings
            .rules
            .iter()
            .filter(|r| r.enabled && r.action == "direct")
            .flat_map(|r| r.domains.iter())
            .collect();
        if !domains.is_empty() {
            config["dns"]["servers"].as_array_mut().unwrap().push(json!({
                "address":server,"domains":domains,"skipFallback":true,"finalQuery":true,"tag":"direct-dns"
            }));
            config["dns"]["disableFallbackIfMatch"] = json!(true);
        }
    }
    config["dns"]["queryStrategy"] = json!(if settings.ipv6 {
        settings.dns_strategy.as_str()
    } else {
        "UseIPv4"
    });
    config["outbounds"]
        .as_array_mut()
        .unwrap()
        .push(json!({"tag":"block","protocol":"blackhole","settings":{}}));
    if settings.fragmentation {
        config["outbounds"][0]["streamSettings"]["sockopt"]["dialerProxy"] = json!("fragment-out");
        config["outbounds"].as_array_mut().unwrap().push(json!({"tag":"fragment-out","protocol":"freedom","settings":{"fragment":{"packets":"tlshello","length":"100-200","interval":"10-20"}}}));
    }
    let final_action = if settings.routing_mode == "direct" {
        "direct"
    } else {
        "proxy"
    };
    let mut rules = vec![
        json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"port":"53","outboundTag":"dns-out"}),
        json!({"type":"field","inboundTag":["direct-dns"],"outboundTag":"direct"}),
    ];
    if !settings.ipv6 {
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"ip":["::/0"],"outboundTag":"block"}));
    }
    if settings.bypass_lan {
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"ip":["10.0.0.0/8","172.16.0.0/12","192.168.0.0/16","127.0.0.0/8","169.254.0.0/16","fc00::/7","fe80::/10","::1/128"],"outboundTag":"direct"}));
    }
    if settings.exclude_apns {
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"domain":["domain:push.apple.com"],"outboundTag":"direct"}));
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"network":"tcp","ip":["17.0.0.0/8"],"port":"5223","outboundTag":"direct"}));
    }
    // Custom rules keep their explicit order and run before regional defaults.
    for rule in settings.rules.iter().filter(|rule| rule.enabled) {
        let mut value =
            json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"outboundTag":rule.action});
        if !rule.domains.is_empty() {
            value["domain"] = json!(rule.domains)
        }
        if !rule.ips.is_empty() {
            value["ip"] = json!(rule.ips)
        }
        if !rule.port.is_empty() {
            value["port"] = json!(rule.port)
        }
        if !rule.network.is_empty() {
            value["network"] = json!(rule.network)
        }
        rules.push(value);
    }
    if settings.routing_mode == "bypass_cn" {
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"domain":["geosite:cn"],"outboundTag":"direct"}));
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"ip":["geoip:cn"],"outboundTag":"direct"}));
    }
    if settings.domain_strategy == "IPIfNonMatch" && final_action == "proxy" {
        // A client-inbound catch-all would match before Xray's second IP pass.
        // Unmatched application traffic already uses the first (proxy) outbound.
        rules.push(json!({"type":"field","inboundTag":["internal-dns"],"outboundTag":"proxy"}));
    } else {
        rules.push(json!({"type":"field","inboundTag":["vpn-in","proxy-in","internal-dns"],"outboundTag":final_action}));
    }
    config["routing"] = json!({"domainStrategy":settings.domain_strategy,"rules":rules});
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_bypass_requires_exact_package_names() {
        let mut network = NetworkSettings::default();
        network.bypass_add.push("org.example.bank".into());
        network.bypass_remove.push("org.example.wallet".into());
        assert!(validate(&network).is_ok());
        network.bypass_add.push("org.example.*".into());
        assert!(validate(&network).is_err());
    }

    #[test]
    fn regional_dns_is_not_fallback_and_ip_second_pass_has_no_early_catch_all() {
        let mut s = NetworkSettings {
            direct_dns_server: Some("192.0.2.53".into()),
            domain_strategy: "IPIfNonMatch".into(),
            ..Default::default()
        };
        s.rules.push(ai_free_vpn_model::RouteRule {
            domains: vec!["domain:example.invalid".into()],
            action: "direct".into(),
            ..Default::default()
        });
        let mut c = crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
        apply(&mut c, &s);
        assert_eq!(c["dns"]["servers"][0], s.dns_server);
        assert_eq!(c["dns"]["servers"][1]["skipFallback"], true);
        assert_eq!(c["dns"]["servers"][1]["finalQuery"], true);
        assert_eq!(
            c["routing"]["rules"].as_array().unwrap().last().unwrap()["inboundTag"],
            json!(["internal-dns"])
        );
        s.rules.clear();
        let mut c = crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
        apply(&mut c, &s);
        assert_eq!(
            c["dns"]["servers"].as_array().unwrap().len(),
            1,
            "no direct domains means no local DNS request"
        );
    }
    #[test]
    fn ipv6_off_is_blocked_not_unrouted() {
        let s = NetworkSettings {
            ipv6: false,
            ..Default::default()
        };
        let mut c = crate::engine::build_config(json!({"tag":"proxy","protocol":"vless"}), true);
        apply(&mut c, &s);
        assert_eq!(
            c["inbounds"][0]["settings"]["autoSystemRoutingTable"],
            json!(["0.0.0.0/0", "::/0"])
        );
        assert!(
            c["routing"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["ip"] == json!(["::/0"]) && r["outboundTag"] == "block")
        );
    }
    #[test]
    fn invalid_ranges_are_rejected() {
        let mut s = NetworkSettings::default();
        s.rules.push(ai_free_vpn_model::RouteRule {
            port: "9000-80".into(),
            ..Default::default()
        });
        assert!(validate(&s).is_err());
    }
    #[test]
    fn dns_keeps_proxy_default_and_user_rule_order() {
        let mut c = crate::engine::build_config(json!({"tag":"proxy","protocol":"vless"}), true);
        apply(&mut c, &NetworkSettings::default());
        let r = c["routing"]["rules"].as_array().unwrap();
        assert_eq!(r[0]["outboundTag"], "dns-out");
        assert_eq!(r.last().unwrap()["outboundTag"], "proxy");
    }
}
