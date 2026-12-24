use ai_free_vpn_model::NetworkSettings;
use serde_json::{Value, json};

/// New input: what is stored has to pass, and the forms a person should correct are refused.
pub fn validate(settings: &NetworkSettings) -> Result<(), String> {
    validate_stored(settings)?;
    let servers = [
        Some(&settings.dns_server),
        settings.direct_dns_server.as_ref(),
    ];
    if !servers.into_iter().flatten().all(|s| valid_dns_server(s)) {
        return Err("DNS 应为 IP 地址或 HTTPS DoH 地址".into());
    }
    let mut domains = settings.rules.iter().flat_map(|rule| &rule.domains);
    if !domains.all(|domain| valid_domain_rule(domain)) {
        return Err("E_ROUTE_DOMAIN_FORMAT".into());
    }
    Ok(())
}
/// `new` in place of `old`. What an older version stored may stay until somebody touches it, so
/// that it does not stand in the way of every other setting.
pub fn validate_change(old: &NetworkSettings, new: &NetworkSettings) -> Result<(), String> {
    validate_stored(new)?;
    let mut touched = new.clone();
    touched.rules.retain(|rule| !old.rules.contains(rule));
    if touched.dns_server == old.dns_server {
        touched.dns_server = NetworkSettings::default().dns_server;
    }
    if touched.direct_dns_server == old.direct_dns_server {
        touched.direct_dns_server = None;
    }
    validate(&touched)
}
/// Sets a socket option of a node. A node with something else than options in that place stays as
/// it is, and the core refuses it.
pub(crate) fn set_sockopt(outbound: &mut Value, option: &str, value: Value) {
    let part = |value: &Value| value.is_null() || value.is_object();
    let stream = &outbound["streamSettings"];
    if part(stream) && part(&stream["sockopt"]) {
        outbound["streamSettings"]["sockopt"][option] = value;
    }
}
/// Settings of this device or of a backup. Versions up to 0.1.17 saved rules and DNS addresses
/// that `validate` refuses today, and the core runs them.
pub fn validate_stored(settings: &NetworkSettings) -> Result<(), String> {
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
    if !stored_dns_server(&settings.dns_server) {
        return Err("DNS 应为 IP 地址或 HTTPS DoH 地址".into());
    }
    if !["AsIs", "IPIfNonMatch", "IPOnDemand"].contains(&settings.domain_strategy.as_str()) {
        return Err("无效域名匹配策略".into());
    }
    if let Some(server) = &settings.direct_dns_server {
        if !stored_dns_server(server) {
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

#[derive(Clone, Copy, PartialEq)]
enum DomainPatternKind {
    Full,
    Domain,
    Substr,
    Other,
}

fn domain_pattern_kind(value: &str) -> (DomainPatternKind, &str) {
    if let Some(rest) = value.strip_prefix("full:") {
        (DomainPatternKind::Full, rest)
    } else if let Some(rest) = value.strip_prefix("domain:") {
        (DomainPatternKind::Domain, rest)
    } else if let Some(rest) = value.strip_prefix("keyword:") {
        (DomainPatternKind::Substr, rest)
    } else if value.starts_with("regexp:")
        || value.starts_with("dotless:")
        || value.starts_with("ext:")
        || value.starts_with("ext-domain:")
        || value.starts_with("ext-site:")
        || value.starts_with("geosite:")
    {
        (DomainPatternKind::Other, value)
    } else {
        // Xray's default domain type for both routing and DNS server domains.
        (DomainPatternKind::Substr, value)
    }
}

fn lowercase_for_match(value: &str) -> String {
    // Xray uses Go strings.ToLower (Unicode simple lowercase mapping). Rust's
    // to_lowercase can expand a character, e.g. U+0130 becomes "i" plus a
    // combining dot, so use the first mapping to match the Go matcher.
    value
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

fn domain_suffix(child: &str, parent: &str) -> bool {
    let child = lowercase_for_match(child);
    let parent = lowercase_for_match(parent);
    child == parent || child.ends_with(&format!(".{parent}"))
}

fn contains_folded(haystack: &str, needle: &str) -> bool {
    lowercase_for_match(haystack).contains(&lowercase_for_match(needle))
}

// Whether an earlier non-direct domain pattern could match a host covered by
// the candidate pattern. Unknown matcher types and ambiguous overlaps return
// true so a shadowed domain is never sent to the direct resolver.
fn domain_patterns_overlap(earlier: &str, candidate: &str) -> bool {
    let (a_kind, a_value) = domain_pattern_kind(earlier);
    let (b_kind, b_value) = domain_pattern_kind(candidate);
    match (a_kind, b_kind) {
        (DomainPatternKind::Full, DomainPatternKind::Full) => {
            lowercase_for_match(a_value) == lowercase_for_match(b_value)
        }
        (DomainPatternKind::Full, DomainPatternKind::Domain) => domain_suffix(a_value, b_value),
        (DomainPatternKind::Domain, DomainPatternKind::Full) => domain_suffix(b_value, a_value),
        (DomainPatternKind::Domain, DomainPatternKind::Domain) => {
            domain_suffix(a_value, b_value) || domain_suffix(b_value, a_value)
        }
        (DomainPatternKind::Full, DomainPatternKind::Substr) => contains_folded(a_value, b_value),
        (DomainPatternKind::Substr, DomainPatternKind::Full) => contains_folded(b_value, a_value),
        _ => true,
    }
}

// Only unconditional direct-domain rules may select the direct resolver, and
// only where no earlier enabled non-direct rule could match first. A non-direct
// rule with no domain condition may match any host through its other
// conditions, so it blocks all later direct-domain candidates conservatively.
fn direct_dns_domains(settings: &NetworkSettings) -> Vec<&str> {
    let mut blocked: Vec<&str> = Vec::new();
    let mut blocked_by_condition = false;
    let mut accepted: Vec<&str> = Vec::new();
    for rule in settings.rules.iter().filter(|rule| rule.enabled) {
        if rule.action == "direct"
            && rule.ips.is_empty()
            && rule.port.is_empty()
            && rule.network.is_empty()
        {
            for domain in &rule.domains {
                if !blocked_by_condition
                    && !accepted.contains(&domain.as_str())
                    && !blocked
                        .iter()
                        .any(|earlier| domain_patterns_overlap(earlier, domain))
                {
                    accepted.push(domain);
                }
            }
        } else if rule.action != "direct" {
            if rule.domains.is_empty() {
                blocked_by_condition = true;
            } else {
                blocked.extend(rule.domains.iter().map(String::as_str));
            }
        }
    }
    accepted
}

fn stored_dns_server(value: &str) -> bool {
    value.len() <= 1024
        && !value.chars().any(char::is_whitespace)
        && (value.parse::<std::net::IpAddr>().is_ok() || value.starts_with("https://"))
}
fn valid_dns_server(value: &str) -> bool {
    if value.len() > 1024 || value.chars().any(char::is_whitespace) {
        return false;
    }
    if value.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    let Some(authority) = value
        .strip_prefix("https://")
        .map(|rest| rest.split(['/', '?', '#']).next().unwrap_or(""))
    else {
        return false;
    };
    if authority.is_empty() {
        return false;
    }
    url::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

fn valid_domain_rule(value: &str) -> bool {
    if value.starts_with("regexp:") {
        // Commas and punctuation can be meaningful within a regular expression.
        return true;
    }
    if value.contains([',', '，'])
        || [
            "full：",
            "domain：",
            "geosite：",
            "regexp：",
            "keyword：",
            "dotless：",
            "ext：",
        ]
        .iter()
        .any(|prefix| value.starts_with(prefix))
    {
        return false;
    }
    let Some(host) = value
        .strip_prefix("full:")
        .or_else(|| value.strip_prefix("domain:"))
    else {
        return true;
    };
    // Exact and suffix matches accept a hostname, including IDNs, not a URL,
    // port, wildcard or a pasted list of several hostnames.
    if host.contains(['/', '\\', ':', '?', '#', '@', '%', '*', '：']) {
        return false;
    }
    let Ok(parsed) = url::Host::parse(host) else {
        return false;
    };
    let normalized = parsed.to_string();
    let normalized = normalized.strip_suffix('.').unwrap_or(&normalized);
    normalized.len() <= 253
        && normalized.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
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
    // DNS refusal is opt-in. Only the initial unconditional domain-block
    // rules can be applied before an address or connection metadata is known.
    // Earlier user allow rules, mixed conditions and Apple push exceptions
    // must retain their connection-level semantics.
    if settings.dns_blocking && !settings.exclude_apns {
        let mut hosts = serde_json::Map::new();
        for rule in settings.rules.iter().filter(|rule| rule.enabled) {
            if rule.action != "block"
                || rule.domains.is_empty()
                || !rule.ips.is_empty()
                || !rule.port.is_empty()
                || !rule.network.is_empty()
            {
                break;
            }
            for domain in &rule.domains {
                // Routing's unprefixed matcher is a substring, whereas
                // DNS hosts defaults to an exact match.
                let key = if domain.contains(':') {
                    domain.clone()
                } else {
                    format!("keyword:{domain}")
                };
                hosts.insert(key, json!("#3"));
            }
        }
        if !hosts.is_empty() {
            config["dns"]["hosts"] = Value::Object(hosts);
        }
    }
    // Local DNS is scoped to explicit direct-domain rules, never a catch-all
    // fallback. IP/port/network conditions cannot choose a domain resolver.
    if let Some(server) = &settings.direct_dns_server {
        let domains = direct_dns_domains(settings);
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
        set_sockopt(
            &mut config["outbounds"][0],
            "dialerProxy",
            json!("fragment-out"),
        );
        config["outbounds"].as_array_mut().unwrap().push(json!({"tag":"fragment-out","protocol":"freedom","settings":{"fragment":{"packets":"tlshello","length":"100-200","interval":"10-20"}}}));
    }
    let final_action = if settings.routing_mode == "direct" {
        "direct"
    } else {
        "proxy"
    };
    let mut rules = vec![
        json!({"type":"field","inboundTag":["vpn-in","proxy-in"],"port":"53","outboundTag":"dns-out"}),
    ];
    // The network guard refuses any public direct route, so this one exists only while used.
    if config["dns"]["servers"]
        .as_array()
        .is_some_and(|servers| servers.iter().any(|server| server["tag"] == "direct-dns"))
    {
        rules.push(json!({"type":"field","inboundTag":["direct-dns"],"outboundTag":"direct"}));
    }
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
    fn dns_server_requires_a_real_host_for_doh() {
        for bad in ["https://", "https:///dns-query"] {
            let mut s = NetworkSettings {
                dns_server: bad.into(),
                ..Default::default()
            };
            assert!(validate(&s).is_err(), "{bad}");
            s.dns_server = "1.1.1.1".into();
            s.direct_dns_server = Some(bad.into());
            assert!(validate(&s).is_err(), "{bad}");
        }
        for good in [
            "1.1.1.1",
            "2606:4700:4700::1111",
            "https://dns.example/dns-query",
        ] {
            let mut s = NetworkSettings {
                dns_server: good.into(),
                ..Default::default()
            };
            assert!(validate(&s).is_ok(), "{good}");
            s.direct_dns_server = Some(good.into());
            assert!(validate(&s).is_ok(), "{good}");
        }
    }
    #[test]
    fn direct_dns_domains_follow_first_match_order() {
        use ai_free_vpn_model::RouteRule;
        fn direct_domains(settings: &NetworkSettings) -> Vec<String> {
            let mut c =
                crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
            apply(&mut c, settings);
            c["dns"]["servers"]
                .as_array()
                .unwrap()
                .get(1)
                .and_then(|server| server["domains"].as_array())
                .map(|domains| {
                    domains
                        .iter()
                        .filter_map(|d| d.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        }
        let rule = |action: &str, domains: &[&str]| RouteRule {
            action: action.into(),
            domains: domains.iter().map(|d| (*d).to_owned()).collect(),
            ..Default::default()
        };
        let mut s = NetworkSettings {
            direct_dns_server: Some("192.0.2.53".into()),
            ..Default::default()
        };
        s.rules = vec![
            rule("proxy", &["domain:shadow.invalid"]),
            rule("direct", &["domain:shadow.invalid", "domain:open.invalid"]),
        ];
        assert_eq!(direct_domains(&s), vec!["domain:open.invalid"]);
        s.rules = vec![
            rule("direct", &["domain:open.invalid"]),
            rule("proxy", &["domain:open.invalid"]),
        ];
        assert_eq!(direct_domains(&s), vec!["domain:open.invalid"]);
        s.rules = vec![
            rule("proxy", &["full:www.example.invalid"]),
            rule("direct", &["domain:example.invalid"]),
        ];
        assert!(direct_domains(&s).is_empty());
        let mut conditional = rule("direct", &["domain:conditional.invalid"]);
        conditional.port = "443".into();
        s.rules = vec![conditional];
        assert!(direct_domains(&s).is_empty());
        s.rules = vec![
            rule("block", &["geosite:category-ads-all"]),
            rule("direct", &["geosite:cn"]),
        ];
        assert!(direct_domains(&s).is_empty());
        s.rules = vec![rule(
            "direct",
            &["domain:only.invalid", "domain:only.invalid"],
        )];
        assert_eq!(direct_domains(&s), vec!["domain:only.invalid"]);
        assert!(domain_suffix("Ä.example", "ä.example"));
        assert!(contains_folded("Ä.example", "ä"));
        assert_eq!(lowercase_for_match("İ.example"), "i.example");
        assert!(domain_suffix("İ.EXAMPLE", "i.example"));
        let mut port_only = rule("proxy", &[]);
        port_only.port = "443".into();
        s.rules = vec![port_only, rule("direct", &["domain:port-shadow.invalid"])];
        assert!(direct_domains(&s).is_empty());
        s.rules = vec![
            rule("proxy", &["ext-domain:geosite.dat:category"]),
            rule("direct", &["full:ads.example"]),
        ];
        assert!(direct_domains(&s).is_empty());
        s.rules = vec![
            rule("proxy", &["ext-site:geosite.dat:category"]),
            rule("direct", &["full:ads.example"]),
        ];
        assert!(direct_domains(&s).is_empty());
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
    fn invalid_literal_domains_cannot_be_saved_as_inactive_block_rules() {
        let mut s = NetworkSettings::default();
        s.rules.push(ai_free_vpn_model::RouteRule {
            action: "block".into(),
            ..Default::default()
        });
        for invalid in [
            "full:ad.example,full:ads.example",
            "full：广告.example",
            "domain:",
            "full:https://ad.example",
            "domain:*.example.com",
            "full:ad..example",
            "full:ad.example/path",
            "full:ad.example:443",
        ] {
            s.rules[0].domains = vec![invalid.into()];
            assert_eq!(
                validate(&s),
                Err("E_ROUTE_DOMAIN_FORMAT".into()),
                "{invalid}"
            );
        }
        s.rules[0].domains = [
            "full:ads.example",
            "domain:example.cn",
            "full:localhost",
            "full:xn--fiqs8s.example",
            "domain:example.com.",
            "full:_service._tcp.example",
            "geosite:category-ads-all",
            "geosite:google@cn",
            "regexp:^ad[0-9]{1,3}\\.example$",
            "keyword:advert",
            "dotless:pc-",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert!(validate(&s).is_ok());
    }
    #[test]
    fn dns_keeps_proxy_default_and_user_rule_order() {
        let mut c = crate::engine::build_config(json!({"tag":"proxy","protocol":"vless"}), true);
        apply(&mut c, &NetworkSettings::default());
        let r = c["routing"]["rules"].as_array().unwrap();
        assert_eq!(r[0]["outboundTag"], "dns-out");
        assert_eq!(r.last().unwrap()["outboundTag"], "proxy");
    }

    #[test]
    fn dns_blocking_only_applies_the_leading_enabled_domain_blocks() {
        use ai_free_vpn_model::RouteRule;
        let block = |domains: &[&str]| RouteRule {
            action: "block".into(),
            domains: domains.iter().map(|s| (*s).to_owned()).collect(),
            ..Default::default()
        };
        let mut disabled = block(&["full:disabled.example"]);
        disabled.enabled = false;
        let mut direct = block(&["full:allowed.example"]);
        direct.action = "direct".into();
        let mut conditional = block(&["full:conditional.example"]);
        conditional.port = "443".into();
        let mut settings = NetworkSettings {
            dns_blocking: true,
            rules: vec![
                disabled,
                block(&["full:ads.example", "geosite:category-ads-all", "advert"]),
                block(&["domain:ads2.example"]),
                direct.clone(),
                block(&["full:later.example"]),
            ],
            ..Default::default()
        };
        let build = |s: &NetworkSettings| {
            let mut c =
                crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
            apply(&mut c, s);
            c
        };
        let config = build(&settings);
        assert_eq!(
            config["dns"]["hosts"],
            json!({
                "full:ads.example":"#3",
                "geosite:category-ads-all":"#3",
                "keyword:advert":"#3",
                "domain:ads2.example":"#3"
            })
        );
        assert_eq!(
            config["routing"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["outboundTag"] == "block")
                .count(),
            3
        );
        settings.dns_blocking = false;
        assert!(build(&settings)["dns"].get("hosts").is_none());
        settings.dns_blocking = true;
        settings.exclude_apns = true;
        assert!(build(&settings)["dns"].get("hosts").is_none());
        settings.exclude_apns = false;
        settings.rules.insert(0, conditional);
        assert!(build(&settings)["dns"].get("hosts").is_none());
        settings.rules.remove(0);
        settings.rules.insert(0, direct);
        assert!(build(&settings)["dns"].get("hosts").is_none());
    }

    #[test]
    #[ignore = "Requires the official Xray binary and bundled GeoSite data; loopback only"]
    fn official_core_rejects_ad_dns_without_querying_upstream() {
        use ai_free_vpn_model::RouteRule;
        use std::{
            net::UdpSocket,
            process::{Child, Command, Stdio},
            time::Duration,
        };
        struct Process(Child);
        impl Drop for Process {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap();
        let core = root.join(if cfg!(windows) {
            "artifacts/core/xray.exe"
        } else {
            "artifacts/core/xray"
        });
        assert!(core.is_file(), "official Xray artifact required");
        let upstream = UdpSocket::bind("127.0.0.1:0").unwrap();
        upstream
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let upstream_port = upstream.local_addr().unwrap().port();
        let incoming = UdpSocket::bind("127.0.0.1:0").unwrap();
        let inbound_port = incoming.local_addr().unwrap().port();
        drop(incoming);
        let settings = NetworkSettings {
            dns_blocking: true,
            rules: vec![RouteRule {
                domains: vec![
                    "full:ads.example.invalid".into(),
                    "geosite:category-ads-all".into(),
                ],
                action: "block".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut config =
            crate::engine::build_config(json!({"tag":"proxy","protocol":"freedom"}), false);
        apply(&mut config, &settings);
        config["dns"]["servers"] = json!([{"address":"127.0.0.1","port":upstream_port}]);
        // Keep the generated DNS/routing graph, replacing only the ingress
        // listener with a loopback DNS fixture rather than a privileged TUN.
        config["inbounds"] = json!([{"tag":"vpn-in","protocol":"dokodemo-door","listen":"127.0.0.1",
            "port":inbound_port,"settings":{"address":"127.0.0.1","port":53,"network":"udp"}}]);
        let path = std::env::temp_dir().join(format!(
            "freevpn-dns-fixture-{}-{}.json",
            std::process::id(),
            crate::http_latency::now_ms()
        ));
        std::fs::write(&path, config.to_string()).unwrap();
        let process = Command::new(&core)
            .args(["run", "-c"])
            .arg(&path)
            .env("XRAY_LOCATION_ASSET", core.parent().unwrap())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let _process = Process(process);
        std::thread::sleep(Duration::from_millis(500));
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        client.connect(("127.0.0.1", inbound_port)).unwrap();
        let query = |host: &str, kind: u16| {
            let mut bytes = vec![0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
            for label in host.split('.') {
                bytes.push(label.len() as u8);
                bytes.extend_from_slice(label.as_bytes());
            }
            bytes.push(0);
            bytes.extend_from_slice(&kind.to_be_bytes());
            bytes.extend_from_slice(&[0, 1]);
            client.send(&bytes).unwrap();
        };
        let mut packet = [0u8; 1500];
        for (host, kind) in [
            ("ads.example.invalid", 1),
            ("ads.example.invalid", 28),
            ("ad.weixin.qq.com", 1),
        ] {
            query(host, kind);
            let size = client.recv(&mut packet).unwrap();
            assert!(size >= 12);
            assert_eq!(packet[3] & 0x0f, 3, "{host}, type {kind}");
        }
        upstream.set_nonblocking(true).unwrap();
        assert_eq!(
            upstream.recv(&mut packet).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        upstream.set_nonblocking(false).unwrap();
        query("normal.example.invalid", 1);
        let (size, peer) = upstream.recv_from(&mut packet).unwrap();
        let end = 12 + packet[12..size].iter().position(|&b| b == 0).unwrap() + 5;
        let mut response = packet[..end].to_vec();
        response[2..4].copy_from_slice(&[0x81, 0x80]);
        response[6..8].copy_from_slice(&[0, 1]);
        response[8..12].fill(0);
        response.extend_from_slice(&[0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 192, 0, 2, 1]);
        upstream.send_to(&response, peer).unwrap();
        let size = client.recv(&mut packet).unwrap();
        assert_eq!(packet[3] & 0x0f, 0);
        assert_eq!(&packet[size - 4..size], &[192, 0, 2, 1]);
        let _ = std::fs::remove_file(path);
    }
}
