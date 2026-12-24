//! Lossless storage of official Xray graphs. Only app-owned inbounds are run.
use ai_free_vpn_model::NetworkSettings;
use serde_json::{Value, json};
#[path = "config_keys.rs"]
mod config_keys;
pub(crate) use config_keys::{security_fold, validate_security_keys};

/// Android adds its native TUN after this proxy template. Keep both app-owned
/// entrances under the same original full-graph inbound restrictions.
#[cfg(any(target_os = "android", test))]
pub fn mobile_proxy_entry(config: &mut Value) {
    let mut proxy = false;
    if let Some(inbounds) = config["inbounds"].as_array_mut() {
        for inbound in inbounds {
            if inbound["tag"] == "vpn-in" && inbound["protocol"] == "socks" {
                inbound["tag"] = json!("proxy-in");
            }
            proxy |= inbound["tag"] == "proxy-in";
        }
    }
    if proxy
        && let Some(rules) = config
            .get_mut("routing")
            .and_then(|routing| routing.get_mut("rules"))
            .and_then(Value::as_array_mut)
    {
        for rule in rules {
            if let Some(tags) = rule.get_mut("inboundTag").and_then(Value::as_array_mut)
                && tags.iter().any(|tag| tag == "vpn-in")
                && !tags.iter().any(|tag| tag == "proxy-in")
            {
                tags.push(json!("proxy-in"));
            }
        }
    }
}
pub const PROXIES: &[&str] = &[
    "vless",
    "vmess",
    "trojan",
    "shadowsocks",
    "socks",
    "http",
    "wireguard",
];
pub const ENDPOINT_PROTOCOLS: &[&str] = &[
    "vless",
    "vmess",
    "trojan",
    "shadowsocks",
    "socks",
    "http",
    "wireguard",
    "hysteria",
    "masque",
];
/// Official v26.12.22 outbound registry. The simple-node PROXIES list remains
/// separate so JSON-only protocols cannot enter the simple editor/import path.
pub(crate) const OFFICIAL_OUTBOUNDS: &[&str] = &[
    "vless",
    "vmess",
    "trojan",
    "shadowsocks",
    "socks",
    "http",
    "wireguard",
    "hysteria",
    "masque",
    "loopback",
    "direct",
    "freedom",
    "block",
    "blackhole",
    "dns",
];
pub use ai_free_vpn_parser::is_full;
pub fn primary(value: &Value) -> Result<Value, String> {
    value["outbounds"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|o| {
                    PROXIES.contains(&o["protocol"].as_str().unwrap_or(""))
                        || matches!(o["protocol"].as_str(), Some("hysteria" | "masque"))
                })
                .or_else(|| a.first())
        })
        .cloned()
        .ok_or("完整配置没有可用的 Xray 出站".into())
}
pub fn runtime(source: &Value, tun: bool, settings: &NetworkSettings) -> Result<Value, String> {
    validate_security_keys(source)?;
    let mut config = source.clone();
    let object = source.as_object().ok_or("完整配置必须为 JSON 对象")?;
    const FIELDS: &[&str] = &[
        "log",
        "dns",
        "inbounds",
        "outbounds",
        "routing",
        "policy",
        "stats",
        "api",
        "observatory",
        "burstObservatory",
        "transport",
        "fakedns",
        "fakeDns",
        "version",
        "reverse",
        "metrics",
        "remarks",
        "name",
    ];
    if object.keys().any(|k| !FIELDS.contains(&k.as_str())) {
        return Err("完整配置包含未知顶层字段，未导入以避免静默丢失".into());
    }
    if settings.fragmentation {
        return Err("完整配置自行管理出站链路，请先关闭全局 TLS 分片".into());
    }
    if source["api"]["listen"]
        .as_str()
        .is_some_and(|s| !s.is_empty())
    {
        return Err("完整配置包含独立 API 监听，请移除此监听后导入；应用会建立本机统计入口".into());
    }
    for field in ["access", "error"] {
        if source["log"][field]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s != "none")
        {
            return Err("完整配置不能让权限助手写入自定义日志文件".into());
        }
    }
    let outbounds = source["outbounds"]
        .as_array()
        .ok_or("完整配置缺少出站列表")?;
    if outbounds.is_empty() || outbounds.len() > 128 {
        return Err("完整配置出站数量应为 1–128".into());
    }
    if outbounds
        .iter()
        .any(|out| !OFFICIAL_OUTBOUNDS.contains(&out["protocol"].as_str().unwrap_or("")))
    {
        return Err("完整配置包含当前官方 Xray 不支持的出站协议".into());
    }
    let mut tags = std::collections::HashSet::new();
    for out in outbounds {
        if let Some(tag) = out["tag"].as_str() {
            if tag.is_empty() || !tags.insert(tag) {
                return Err("完整配置出站标签为空或重复".into());
            }
        }
    }
    let inbound_tags: Vec<&str> = source["inbounds"]
        .as_array()
        .map(|a| a.iter().filter_map(|i| i["tag"].as_str()).collect())
        .unwrap_or_default();
    // Loopback dispatch creates an inbound tag without a listening inbound.
    // Those routing labels must survive replacement of the real listeners.
    let loopback_tags: std::collections::HashSet<&str> = outbounds
        .iter()
        .filter(|out| out["protocol"] == "loopback")
        .filter_map(|out| out["settings"]["inboundTag"].as_str())
        .filter(|tag| !tag.is_empty())
        .collect();
    let mut template = crate::engine::build_config(primary(source)?, tun);
    crate::network::apply(&mut template, settings);
    config["inbounds"] = template["inbounds"].clone();
    ai_free_vpn_parser::flatten_config(&mut config);
    // Never inherit imported log destinations or levels.
    config["log"] = json!({"loglevel":"none"});
    if let Some(rules) = config["routing"]["rules"].as_array_mut() {
        for rule in rules {
            if let Some(original) = rule["inboundTag"].as_array() {
                if inbound_tags.len() > 1
                    && original
                        .iter()
                        .any(|tag| tag.as_str().is_some_and(|tag| inbound_tags.contains(&tag)))
                {
                    return Err("完整配置按多个入站分流，不能无损映射到单一 VPN 隧道".into());
                }
                if original.iter().any(|tag| {
                    !tag.as_str()
                        .is_some_and(|s| inbound_tags.contains(&s) || loopback_tags.contains(s))
                }) {
                    return Err("完整配置引用了无法映射的入站标签".into());
                }
                let mut mapped: Vec<String> = Vec::new();
                for tag in original.iter().filter_map(Value::as_str) {
                    if loopback_tags.contains(tag) && !mapped.iter().any(|old| old == tag) {
                        mapped.push(tag.to_owned());
                    }
                    if inbound_tags.contains(&tag) {
                        for target in if tun {
                            &["vpn-in", "proxy-in"][..]
                        } else {
                            &["vpn-in"][..]
                        } {
                            if !mapped.iter().any(|old| old == target) {
                                mapped.push((*target).to_owned());
                            }
                        }
                    }
                }
                rule["inboundTag"] = json!(mapped);
            }
        }
    }
    if !settings.ipv6 {
        let mut tag = "ai-free-vpn-ipv6-block".to_string();
        while tags.contains(tag.as_str()) {
            tag.push('_');
        }
        config["outbounds"]
            .as_array_mut()
            .unwrap()
            .push(json!({"tag":tag,"protocol":"blackhole","settings":{}}));
        if !config["routing"].is_object() {
            config["routing"] = json!({});
        }
        if config["routing"]["rules"].is_null() {
            config["routing"]["rules"] = json!([]);
        }
        config["routing"]["rules"]
            .as_array_mut()
            .ok_or("完整配置路由规则必须为数组")?
            .insert(0, json!({"type":"field","ip":["::/0"],"outboundTag":tag}));
    }
    config.as_object_mut().unwrap().remove("remarks");
    config.as_object_mut().unwrap().remove("name");
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if tun {
        crate::helper::validate_owned_tun(
            &serde_json::to_vec(&config).map_err(|_| "完整配置无法编码")?,
        )?;
    }
    Ok(config)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mobile_proxy_obeys_full_graph_inbound_rules_and_is_idempotent() {
        let mut graph = json!({"inbounds":[{"tag":"vpn-in","protocol":"socks"}],"outbounds":[{"tag":"direct","protocol":"freedom"},{"tag":"block","protocol":"blackhole"}],"routing":{"rules":[{"inboundTag":["vpn-in"],"domain":["example.invalid"],"outboundTag":"block"},{"inboundTag":["other"],"outboundTag":"direct"}]}});
        mobile_proxy_entry(&mut graph);
        assert_eq!(graph["inbounds"][0]["tag"], "proxy-in");
        assert_eq!(
            graph["routing"]["rules"][0]["inboundTag"],
            json!(["vpn-in", "proxy-in"])
        );
        assert_eq!(graph["routing"]["rules"][1]["inboundTag"], json!(["other"]));
        let once = graph.clone();
        mobile_proxy_entry(&mut graph);
        assert_eq!(graph, once);
        let mut no_rules = json!({"inbounds":[{"tag":"proxy-in","protocol":"socks"}]});
        let unchanged = no_rules.clone();
        mobile_proxy_entry(&mut no_rules);
        assert_eq!(no_rules, unchanged);
    }
    #[test]
    fn preserves_fake_dns_alias_and_pure_version_for_both_runtime_modes() {
        for key in ["fakeDns", "fakedns"] {
            let source = json!({key:[{"ipPool":"198.18.0.0/15","poolSize":65535}],"version":{"min":"26","max":"26.12.22"},"outbounds":[{"protocol":"direct","settings":{}}]});
            for tun in [false, true] {
                let result = runtime(&source, tun, &Default::default()).unwrap();
                assert_eq!(result[key], source[key]);
                assert_eq!(result["version"], source["version"]);
            }
        }
        let source = json!({"fakeDns":[],"fakedns":[],"outbounds":[{"protocol":"direct"}]});
        assert!(runtime(&source, false, &Default::default()).is_err());
    }
    #[test]
    fn official_additions_are_json_only_and_unknown_protocols_are_rejected() {
        for protocol in ["hysteria", "masque", "loopback", "direct", "block"] {
            let source = json!({"outbounds":[{"protocol":protocol,"settings":{}}]});
            assert!(is_full(&source));
            for tun in [false, true] {
                let result = runtime(&source, tun, &Default::default()).unwrap();
                assert_eq!(result["outbounds"], source["outbounds"]);
            }
        }
        for protocol in ["sing-box", "tuic", "hysteria2", "unknown"] {
            assert!(
                runtime(
                    &json!({"outbounds":[{"protocol":protocol}]}),
                    false,
                    &Default::default()
                )
                .is_err()
            );
        }
        assert!(
            runtime(
                &json!({"geodata":{},"outbounds":[{"protocol":"direct"}]}),
                false,
                &Default::default()
            )
            .unwrap_err()
            .contains("geodata")
        );
    }
    #[test]
    fn preserves_loopback_synthetic_tags_and_maps_only_real_listeners() {
        let source = json!({"inbounds":[{"tag":"source-in","protocol":"socks"}],"outbounds":[{"tag":"again","protocol":"loopback","settings":{"inboundTag":"second-pass"}},{"tag":"direct","protocol":"direct"}],"routing":{"rules":[{"inboundTag":["source-in"],"outboundTag":"again"},{"inboundTag":["second-pass"],"outboundTag":"direct"}]}});
        let result = runtime(&source, true, &Default::default()).unwrap();
        assert_eq!(
            result["routing"]["rules"][0]["inboundTag"],
            json!(["vpn-in", "proxy-in"])
        );
        assert_eq!(
            result["routing"]["rules"][1]["inboundTag"],
            json!(["second-pass"])
        );
        assert_eq!(result["outbounds"], source["outbounds"]);
    }
    #[test]
    fn preserves_dns_graph_balancer_and_unknown_transport_options() {
        let source = json!({"dns":{"servers":["https://dns.example/dns-query"]},"inbounds":[{"tag":"source-in","protocol":"socks"}],"outbounds":[{"tag":"entry","protocol":"vless","settings":{},"streamSettings":{"sockopt":{"dialerProxy":"exit"},"xhttpSettings":{"extra":{"future":"kept"}}}},{"tag":"exit","protocol":"socks","settings":{}},{"tag":"direct","protocol":"freedom"}],"routing":{"balancers":[{"tag":"pool","selector":["entry","exit"]}],"rules":[{"inboundTag":["source-in"],"balancerTag":"pool"}]}});
        let c = runtime(&source, true, &NetworkSettings::default()).unwrap();
        assert_eq!(c["dns"], source["dns"]);
        assert_eq!(c["outbounds"], source["outbounds"]);
        assert_eq!(c["routing"]["balancers"], source["routing"]["balancers"]);
        assert_eq!(
            c["routing"]["rules"][0]["inboundTag"],
            json!(["vpn-in", "proxy-in"])
        );
        assert_eq!(source["inbounds"][0]["tag"], "source-in");
    }
    /// The shapes a subscription server issues for automatic line selection: probe every
    /// line, prefer the fastest, and fall back to the plain TCP line when probes fail.
    fn issued_line(tag: &str, stream: Value) -> Value {
        json!({"tag":tag,"protocol":"vless","settings":{"vnext":[{"address":"203.0.113.10","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"mlkem768x25519plus.native.0rtt.EXAMPLEKEY"}]}]},"streamSettings":stream})
    }
    #[test]
    fn issued_automatic_selection_graph_runs_unchanged_in_both_modes() {
        let xhttp = json!({"network":"xhttp","security":"tls","tlsSettings":{"serverName":"edge.example.invalid","alpn":["h3"]},"xhttpSettings":{"host":"edge.example.invalid","path":"/example-xhttp/","mode":"packet-up"}});
        let reality = json!({"network":"tcp","security":"reality","realitySettings":{"serverName":"www.example.com","fingerprint":"chrome","publicKey":"EXAMPLEPUBLICKEY","shortId":"0123abcd"}});
        let source = json!({
            "remarks":"Example-Auto",
            "log":{"loglevel":"warning"},
            "dns":{"servers":[{"address":"localhost","domains":["domain:internal.example"]},"192.0.2.53"]},
            "inbounds":[{"tag":"socks-in","listen":"127.0.0.1","port":10808,"protocol":"socks","settings":{"udp":true}},{"tag":"http-in","listen":"127.0.0.1","port":10809,"protocol":"http"}],
            "outbounds":[issued_line("NZL-AKL-A1",xhttp),issued_line("tcp-NZL-AKL-A1",reality),{"tag":"direct","protocol":"freedom"},{"tag":"block","protocol":"blackhole"}],
            "observatory":{"subjectSelector":["NZL-","tcp-"],"probeUrl":"https://probe.example.invalid/generate_204","probeInterval":"30s","enableConcurrency":true},
            "routing":{"domainStrategy":"IPIfNonMatch","balancers":[{"tag":"auto","selector":["NZL-"],"strategy":{"type":"leastPing"},"fallbackTag":"tcp-NZL-AKL-A1"}],"rules":[
                {"type":"field","ip":["192.0.2.53"],"outboundTag":"direct"},
                {"type":"field","port":"53","outboundTag":"direct"},
                {"type":"field","domain":["domain:internal.example"],"outboundTag":"direct"},
                {"type":"field","ip":["203.0.113.10"],"outboundTag":"direct"},
                {"type":"field","ip":["geoip:private"],"outboundTag":"direct"},
                {"type":"field","ip":["geoip:cn"],"outboundTag":"direct"},
                {"type":"field","domain":["geosite:cn"],"outboundTag":"direct"},
                {"type":"field","network":"tcp,udp","balancerTag":"auto"}]},
            "stats":{}
        });
        assert!(is_full(&source));
        assert_eq!(primary(&source).unwrap()["tag"], "NZL-AKL-A1");
        let settings = NetworkSettings {
            ipv6: true,
            ..Default::default()
        };
        // Only the form of the proxy settings follows the current core.
        let mut expected = source.clone();
        ai_free_vpn_parser::flatten_config(&mut expected);
        assert_eq!(
            expected["outbounds"][0]["settings"]["address"],
            "203.0.113.10"
        );
        for tun in [false, true] {
            let c = runtime(&source, tun, &settings).unwrap();
            for field in ["dns", "outbounds", "observatory", "routing", "stats"] {
                assert_eq!(c[field], expected[field], "{field}");
            }
            assert!(c.get("remarks").is_none());
            assert_eq!(c["log"], json!({"loglevel":"none"}));
            // The two listeners the server suggested are replaced by the application's own.
            assert!(
                c["inbounds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|i| i["tag"] == "vpn-in" || i["tag"] == "proxy-in")
            );
        }
        // With IPv6 off the application adds its own block rule first and keeps the rest in order.
        let mut blocked = settings.clone();
        blocked.ipv6 = false;
        let c = runtime(&source, true, &blocked).unwrap();
        let rules = c["routing"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["ip"], json!(["::/0"]));
        assert_eq!(
            rules[1..],
            source["routing"]["rules"].as_array().unwrap()[..]
        );
        assert_eq!(c["routing"]["balancers"], source["routing"]["balancers"]);
    }
    #[test]
    fn issued_retry_graph_keeps_its_loopback_second_pass() {
        let vision = json!({"network":"raw","security":"reality","realitySettings":{"serverName":"www.example.com","fingerprint":"chrome","publicKey":"EXAMPLEPUBLICKEY","shortId":"0123abcd"}});
        let xhttp = json!({"network":"xhttp","security":"tls","tlsSettings":{"serverName":"edge.example.invalid","alpn":["h3"]},"xhttpSettings":{"host":"edge.example.invalid","path":"/example-xhttp/","mode":"packet-up"}});
        let mut first = issued_line("vision-NZL-AKL-A1", vision);
        first["settings"]["vnext"][0]["users"][0]["flow"] = json!("xtls-rprx-vision");
        let source = json!({
            "inbounds":[{"tag":"socks-in","listen":"127.0.0.1","port":10808,"protocol":"socks"},{"tag":"http-in","listen":"127.0.0.1","port":10809,"protocol":"http"}],
            "outbounds":[first,issued_line("xhttp-NZL-AKL-A1",xhttp),{"tag":"retry-xhttp","protocol":"loopback","settings":{"inboundTag":"retry-only"}},{"tag":"direct","protocol":"freedom"},{"tag":"block","protocol":"blackhole"}],
            "observatory":{"subjectSelector":["vision-","xhttp-"],"probeUrl":"https://probe.example.invalid/generate_204","probeInterval":"30s"},
            "routing":{"balancers":[{"tag":"auto","selector":["vision-"],"strategy":{"type":"leastPing"},"fallbackTag":"retry-xhttp"},{"tag":"xhttp-only","selector":["xhttp-"],"strategy":{"type":"leastPing"},"fallbackTag":"block"}],"rules":[
                {"type":"field","inboundTag":["retry-only"],"balancerTag":"xhttp-only"},
                {"type":"field","ip":["geoip:private"],"outboundTag":"direct"},
                {"type":"field","network":"tcp,udp","balancerTag":"auto"}]}
        });
        let settings = NetworkSettings {
            ipv6: true,
            ..Default::default()
        };
        for tun in [false, true] {
            let c = runtime(&source, tun, &settings).unwrap();
            let mut expected = source.clone();
            ai_free_vpn_parser::flatten_config(&mut expected);
            assert_eq!(c["outbounds"], expected["outbounds"]);
            assert_eq!(c["routing"], source["routing"]);
            assert_eq!(c["observatory"], source["observatory"]);
        }
    }
    #[test]
    fn refuses_ambiguous_inbound_mapping_and_file_logging() {
        let mut s = json!({"inbounds":[{"tag":"a"},{"tag":"b"}],"outbounds":[{"protocol":"socks","settings":{}}],"routing":{"rules":[{"inboundTag":["a"],"outboundTag":"proxy"}]}});
        assert!(runtime(&s, true, &NetworkSettings::default()).is_err());
        s["routing"] = json!({});
        s["log"] = json!({"error":"/tmp/private-user-file"});
        assert!(runtime(&s, true, &NetworkSettings::default()).is_err());
    }
    #[test]
    fn imported_server_listeners_are_replaced_by_the_owned_inbound() {
        let source = json!({"inbounds":[{"tag":"hysteria-in","protocol":"hysteria","listen":"0.0.0.0","port":443}],"outbounds":[{"tag":"direct","protocol":"freedom"}]});
        for tun in [false, true] {
            let c = runtime(&source, tun, &NetworkSettings::default()).unwrap();
            let inbounds = c["inbounds"].as_array().unwrap();
            assert_eq!(inbounds[0]["tag"], "vpn-in");
            assert_eq!(inbounds[0]["protocol"], if tun { "tun" } else { "socks" });
            assert!(
                inbounds
                    .iter()
                    .all(|i| i["tag"] == "vpn-in" || i["tag"] == "proxy-in")
            );
            assert!(
                inbounds
                    .iter()
                    .all(|i| i["listen"].as_str().is_none_or(|l| l == "127.0.0.1"))
            );
            assert!(inbounds.iter().all(|i| i["protocol"] != "hysteria"));
            assert!(
                !serde_json::to_string(inbounds)
                    .unwrap()
                    .contains("hysteria-in")
            );
        }
    }
}
