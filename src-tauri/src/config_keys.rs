//! Match the security boundary to Xray's Go encoding/json name matching.
//! Go accepts case-insensitive field names, including Unicode simple-fold
//! equivalents of ASCII S and K. serde_json::Value lookups do not. Reject
//! aliases of the fields we inspect before handing the same JSON to Xray.
//! Transport extensions and arbitrary maps (headers, DNS hosts) stay intact.
use serde_json::Value;

pub(crate) fn security_fold(key: &str) -> String {
    key.chars()
        .map(|c| match c {
            '\u{017f}' => 's', // Unicode long s, in Go's S/s simple-fold class.
            '\u{212a}' => 'k', // Kelvin sign, in Go's K/k simple-fold class.
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

fn canonical_fields(value: &Value, fields: &[&str]) -> Result<(), String> {
    let Some(object) = value.as_object() else {
        return Ok(());
    };
    for key in object.keys() {
        let folded = security_fold(key);
        if fields
            .iter()
            .any(|field| security_fold(field) == folded && key != field)
        {
            // Never reflect values or user-controlled keys into logs/errors.
            return Err("Xray 安全字段存在非规范大小写或混淆别名，请使用标准字段名".into());
        }
    }
    Ok(())
}

pub(crate) fn validate_security_keys(config: &Value) -> Result<(), String> {
    if let Some(object) = config.as_object() {
        if object.keys().any(|key| security_fold(key) == "geodata") {
            return Err(
                "完整配置中的 geodata 不允许自动下载或写入文件；请通过路由编辑器导入并校验依赖。"
                    .into(),
            );
        }
        // Official v26.12.22 uses fakeDns. Retain only the previously accepted
        // fakedns spelling, never two aliases whose decoding order could differ.
        let aliases: Vec<_> = object
            .keys()
            .filter(|key| security_fold(key) == "fakedns")
            .collect();
        if aliases.len() > 1 {
            return Err("fakeDns 与兼容别名 fakedns 不能同时出现".into());
        }
        if aliases
            .iter()
            .any(|key| !matches!(key.as_str(), "fakeDns" | "fakedns"))
        {
            return Err("Xray 安全字段存在非规范大小写或混淆别名，请使用标准字段名".into());
        }
    }
    canonical_fields(
        config,
        &[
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
            "reverse",
            "metrics",
            "version",
        ],
    )?;
    if let Some(version) = config.get("version").filter(|value| !value.is_null()) {
        let object = version
            .as_object()
            .ok_or("version 仅支持 min/max 版本声明")?;
        if object.iter().any(|(key, value)| {
            !matches!(key.as_str(), "min" | "max")
                || !value.as_str().is_some_and(|text| {
                    text.len() <= 64
                        && (text.is_empty()
                            || text.split('.').all(|part| {
                                !part.is_empty()
                                    && part.bytes().all(|byte| byte.is_ascii_digit())
                                    && part.parse::<i64>().is_ok()
                            }))
                })
        }) {
            return Err("version 仅支持 min/max 版本声明".into());
        }
    }
    canonical_fields(&config["api"], &["tag", "listen", "services"])?;
    canonical_fields(&config["metrics"], &["tag", "listen"])?;
    canonical_fields(&config["routing"], &["rules", "balancers"])?;
    if let Some(rules) = config["routing"]["rules"].as_array() {
        for rule in rules {
            canonical_fields(rule, &["outboundTag", "balancerTag", "ip", "webhook"])?;
        }
    }
    if let Some(pools) = config["routing"]["balancers"].as_array() {
        for pool in pools {
            canonical_fields(pool, &["tag", "fallbackTag", "selector"])?;
        }
    }
    // logLevel/loglevel are both in existing valid configurations. Only the
    // paths are security-sensitive here; do not rewrite unrelated options.
    canonical_fields(&config["log"], &["access", "error"])?;
    if let Some(inbounds) = config["inbounds"].as_array() {
        for inbound in inbounds {
            canonical_fields(
                inbound,
                &[
                    "protocol",
                    "listen",
                    "port",
                    "settings",
                    "tag",
                    "streamSettings",
                    "sniffing",
                    "allocate",
                ],
            )?;
            canonical_fields(
                &inbound["settings"],
                &[
                    // Official TUN settings.
                    "name",
                    "desc",
                    "mtu",
                    "gateway",
                    "dns",
                    "userLevel",
                    "autoSystemRoutingTable",
                    "autoOutboundsInterface",
                    "autoSystemDnsToGateway",
                    "autoSystemWfpBlockLeak",
                    // Owned loopback SOCKS and dokodemo-door settings.
                    "auth",
                    "accounts",
                    "udp",
                    "ip",
                    "address",
                    "port",
                    "network",
                    "timeout",
                    "followRedirect",
                ],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn official_fake_dns_and_single_legacy_alias_are_allowed() {
        for key in ["fakeDns", "fakedns"] {
            validate_security_keys(&json!({key:[{"ipPool":"198.18.0.0/15","poolSize":65535}]}))
                .unwrap();
        }
        assert!(validate_security_keys(&json!({"fakeDns":[],"fakedns":[]})).is_err());
        for key in ["FakeDns", "FAKEDNS", "fakeDnſ"] {
            assert!(validate_security_keys(&json!({key:[]})).is_err());
        }
    }

    #[test]
    fn version_is_only_a_bounded_min_max_declaration_and_geodata_is_explicitly_denied() {
        for value in [
            json!({}),
            json!({"min":"26","max":"26.12.22"}),
            json!({"min":"","max":"26.12.22.0"}),
            Value::Null,
        ] {
            validate_security_keys(&json!({"version":value})).unwrap();
        }
        for value in [
            json!(26),
            json!([]),
            json!({"Min":"26"}),
            json!({"min":26}),
            json!({"min":"26..9"}),
            json!({"min":"https://example.invalid"}),
            json!({"file":"fixture"}),
            json!({"url":"fixture"}),
        ] {
            assert!(validate_security_keys(&json!({"version":value})).is_err());
        }
        for key in ["geodata", "GeoData", "GEODATA"] {
            let error = validate_security_keys(&json!({key:{}})).unwrap_err();
            assert!(error.contains("geodata") && error.contains("写入文件"));
        }
    }

    #[test]
    fn rejects_api_metrics_and_log_aliases_with_or_without_canonical_key() {
        for (section, key, alias) in [
            ("api", "listen", "Listen"),
            ("api", "listen", "LISTEN"),
            ("api", "listen", "liſten"),
            ("api", "services", "Services"),
            ("api", "services", "ſervices"),
            ("metrics", "listen", "Listen"),
            ("log", "access", "Access"),
            ("log", "error", "ERROR"),
        ] {
            for duplicate in [false, true] {
                let mut config = json!({});
                config[section] = json!({});
                config[section][alias] = json!("fixture");
                if duplicate {
                    config[section][key] = json!("safe");
                }
                assert!(
                    validate_security_keys(&config).is_err(),
                    "{section}/{alias}"
                );
            }
        }
    }

    #[test]
    fn rejects_inbound_and_settings_aliases() {
        for alias in [
            "Listen",
            "liſten",
            "Port",
            "Protocol",
            "Settings",
            "ſettings",
            "Tag",
            "streamsettings",
        ] {
            let mut config = json!({"inbounds":[{"listen":"127.0.0.1","settings":{}}]});
            config["inbounds"][0][alias] = json!("fixture");
            assert!(validate_security_keys(&config).is_err(), "{alias}");
        }
        for alias in [
            "Name",
            "AUTH",
            "Address",
            "Network",
            "FollowRedirect",
            "followredirect",
            "autoSystemdnstoGateway",
            "autooutboundsinterface",
        ] {
            let mut config =
                json!({"inbounds":[{"settings":{"name":"utun66","followRedirect":false}}]});
            config["inbounds"][0]["settings"][alias] = json!(true);
            assert!(validate_security_keys(&config).is_err(), "{alias}");
        }
    }

    #[test]
    fn preserves_camel_case_and_unknown_transport_fields_without_rewriting() {
        let config = json!({
            "log":{"logLevel":"warning","dnsLog":true,"maskAddress":"half"},
            "inbounds":[{"protocol":"tun","settings":{"name":"utun66","autoSystemRoutingTable":["::/0"],"autoOutboundsInterface":"auto","autoSystemDnsToGateway":true}}],
            "outbounds":[{"streamSettings":{"futureOption":{"Listen":"opaque extension"},"xhttpSettings":{"extra":{"headers":{"User-Agent":"fixture","user-agent":"preserved"}}}}}],
            "dns":{"hosts":{"例子.test":"192.0.2.1"}}
        });
        let original = config.clone();
        validate_security_keys(&config).unwrap();
        assert_eq!(config, original);
        assert_eq!(security_fold("maſterKeyLog"), "masterkeylog");
        assert_eq!(security_fold("CertificateFILE"), "certificatefile");
    }

    #[test]
    fn aliases_are_rejected_before_runtime_remapping_or_statistics_mutation() {
        let base = crate::engine::build_config(
            json!({"tag":"proxy","protocol":"vless","settings":{}}),
            true,
        );
        for section in ["api", "metrics", "log"] {
            let mut config = base.clone();
            config[section] = if section == "log" {
                json!({"Access":"fixture"})
            } else {
                json!({"tag":"fixture","Listen":"0.0.0.0:10085"})
            };
            for tun in [false, true] {
                assert!(crate::full_config::runtime(&config, tun, &Default::default()).is_err());
            }
            assert!(crate::traffic_stats::configure(&mut config).is_err());
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            assert!(
                crate::helper::validate_owned_tun(&serde_json::to_vec(&config).unwrap()).is_err()
            );
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn privileged_file_control_rejects_unicode_simple_fold_aliases() {
        let mut config = crate::engine::build_config(
            json!({"tag":"proxy","protocol":"vless","settings":{}}),
            true,
        );
        config["outbounds"][0]["streamSettings"] =
            json!({"tlsSettings":{"maſterKeyLog":"fixture"}});
        assert!(crate::helper::validate_owned_tun(&serde_json::to_vec(&config).unwrap()).is_err());
    }
}
