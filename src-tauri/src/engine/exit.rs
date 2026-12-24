//! The final exit: one more node behind the selected one.
//!
//! Traffic leaves this computer through the selected node, or through its automatic pool, and
//! reaches the exit node by way of it. The exit takes the place of `proxy`, so every rule keeps
//! its meaning, and it dials through the hop that stood there before. There is no fallback: when
//! either of the two does not answer, nothing leaves through the other one alone.
use super::*;

/// Tag of the node, or of the loopback into the pool, that leads to the exit.
pub(crate) const HOP: &str = "first-hop";
pub(super) const GONE: &str = "最终出口节点已不存在；请重新选择，或关闭最终出口";
pub(super) const UNFIT: &str = "此节点不能用作最终出口，请选择其他节点";
pub(super) const CHAINED: &str =
    "此节点通过另一个出站连接，不能单独使用；请导入包含该出站的完整配置";

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Exit {
    pub(super) id: String,
    /// Shown when the node itself is gone.
    pub(super) name: String,
}
impl Exit {
    pub(super) fn to(node: &Profile) -> Self {
        Self {
            id: node.summary.id.clone(),
            name: node.summary.name.clone(),
        }
    }
}

/// Transports whose every connection goes through the core's own dialer.
const TRANSPORTS: [&str; 10] = [
    "raw",
    "tcp",
    "xhttp",
    "splithttp",
    "ws",
    "websocket",
    "httpupgrade",
    "grpc",
    "kcp",
    "mkcp",
];
/// Masks that only change the bytes. The others open sockets or look names up by themselves.
const MASKS: [&str; 6] = [
    "fragment",
    "noise",
    "salamander",
    "sudoku",
    "header-custom",
    "mkcp-legacy",
];
/// The core matches field names without regard to case. Another spelling of one of these could
/// name a connection this file does not see, and that one would leave from this computer.
const FIELDS: [&str; 23] = [
    "protocol",
    "settings",
    "streamSettings",
    "proxySettings",
    "targetStrategy",
    "network",
    "method",
    "security",
    "sockopt",
    "dialerProxy",
    "xhttpSettings",
    "splithttpSettings",
    "extra",
    "downloadSettings",
    "tlsSettings",
    "alpn",
    "echConfigList",
    "echSockopt",
    "finalmask",
    // Inside `finalmask`: the lists of masks and the kind of each.
    "tcp",
    "udp",
    "type",
    "multiplex",
];

/// A node that dials through an outbound of its own choice. Alone it has none: the name leads
/// nowhere, or back to the node itself, which fills the memory. Only `direct` is always there.
pub(super) fn dependent(node: &Profile) -> bool {
    fn dials(value: &Value) -> bool {
        match value {
            Value::Object(fields) => fields.iter().any(|(key, value)| {
                let names = crate::full_config::security_fold(key) == "dialerproxy"
                    && value
                        .as_str()
                        .is_some_and(|tag| !["", "direct"].contains(&tag));
                key != "headers" && (names || dials(value))
            }),
            Value::Array(values) => values.iter().any(dials),
            _ => false,
        }
    }
    dials(&node.outbound)
}

/// A single node that leaves its dialling to the core. A pool, a complete configuration and a
/// node with a chain of its own cannot stand behind another node. WireGuard looks its server up
/// from this computer and keeps one flow for as long as the core runs.
pub(super) fn usable(node: &Profile) -> bool {
    !node.summary.automatic
        && node.full_config.is_none()
        && node.outbound["protocol"] != "wireguard"
        && node.outbound["proxySettings"].is_null()
        && canonical(&node.outbound)
        && streams(&node.outbound["streamSettings"])
            .iter()
            .all(|stream| {
                TRANSPORTS.contains(&transport(stream).as_str())
                    && !chained(stream)
                    && ["tcp", "udp"].iter().all(|kind| {
                        let masks = stream["finalmask"][kind].as_array();
                        masks.into_iter().flatten().all(|mask| {
                            mask["type"]
                                .as_str()
                                .is_some_and(|kind| MASKS.contains(&kind))
                        })
                    })
            })
}
/// Whether the node names a dialer of its own. The tag it means is not part of this graph, or is
/// an unrelated one that happens to have the same name; a circle then fills the memory.
fn chained(stream: &Value) -> bool {
    let dialer = stream["sockopt"]["dialerProxy"].as_str();
    dialer.is_some_and(|tag| !tag.is_empty())
}
fn canonical(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().all(|(key, value)| {
            let folded = crate::full_config::security_fold(key);
            let alias =
                |field: &&str| key != *field && crate::full_config::security_fold(field) == folded;
            // Header names belong to the request, not to the configuration.
            !FIELDS.iter().any(alias) && (key == "headers" || canonical(value))
        }),
        Value::Array(values) => values.iter().all(canonical),
        _ => true,
    }
}
/// The transport name as the core reads it: `method` counts before `network`.
pub(super) fn transport(stream: &Value) -> String {
    stream["method"]
        .as_str()
        .or_else(|| stream["network"].as_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("raw")
        .to_ascii_lowercase()
}
const DOWNLOADS: [&str; 4] = [
    "/xhttpSettings/downloadSettings",
    "/xhttpSettings/extra/downloadSettings",
    "/splithttpSettings/downloadSettings",
    "/splithttpSettings/extra/downloadSettings",
];
/// A transport and the separate download transports it names.
fn streams(stream: &Value) -> Vec<&Value> {
    let downloads = DOWNLOADS
        .iter()
        .filter_map(|path| stream.pointer(path))
        .filter(|download| !download.is_null());
    std::iter::once(stream).chain(downloads).collect()
}
/// Whether the exit itself travels in datagrams, as QUIC and mKCP do.
pub(super) fn needs_datagrams(node: &Profile) -> bool {
    streams(&node.outbound["streamSettings"])
        .iter()
        .any(|stream| match transport(stream).as_str() {
            "kcp" | "mkcp" => true,
            "xhttp" | "splithttp" => {
                let alpn = &stream["tlsSettings"]["alpn"];
                *alpn == "h3" || *alpn == json!(["h3"])
            }
            _ => false,
        })
}
/// Whether `entry` can lead to `exit`. An HTTP proxy carries no datagrams.
pub(super) fn reaches(entry: &Profile, exit: &Profile) -> bool {
    !chained(&entry.outbound["streamSettings"])
        && (entry.outbound["protocol"] != "http" || !needs_datagrams(exit))
}

/// Whether two entries are the same node. A link is stored in the nested form of its settings,
/// the same node exported as JSON and imported again in the flat one.
pub(super) fn same(one: &Profile, other: &Profile) -> bool {
    let [one, other] = [one, other].map(|node| {
        let mut outbound = node.outbound.clone();
        ai_free_vpn_parser::flatten(&mut outbound);
        outbound
    });
    one == other
}

/// Whether an outbound is reached through the first hop, never from this computer.
pub(crate) fn behind(outbound: &Value) -> bool {
    outbound["streamSettings"]["sockopt"]["dialerProxy"] == HOP
}

/// Puts `node` behind the way out the graph has now.
pub(super) fn append(config: &mut Value, node: &Profile) -> Result<(), String> {
    let mut exit = node.outbound.clone();
    ai_free_vpn_parser::flatten(&mut exit);
    exit["tag"] = json!("proxy");
    dial_through(&mut exit["streamSettings"])?;
    let outbounds = config["outbounds"].as_array_mut().ok_or(UNFIT)?;
    let first = outbounds.first_mut().ok_or(UNFIT)?;
    first["tag"] = json!(HOP);
    if first["protocol"] == "loopback" {
        // One shared connection would stay on the line it was opened on after that line died.
        if let Some(settings) = exit["settings"].as_object_mut() {
            settings.remove("multiplex");
        }
    }
    for hop in outbounds.iter_mut() {
        if hop["tag"] == HOP || hop["tag"].as_str().is_some_and(auto::is_line) {
            lead(hop);
        }
    }
    outbounds.insert(0, exit);
    Ok(())
}

/// The hop now asks for the exit instead of the destination.
fn lead(hop: &mut Value) {
    // This would look the exit's name up here, by way of the exit itself.
    if let Some(fields) = hop.as_object_mut() {
        fields.remove("targetStrategy");
    }
    // By default the core turns datagrams for port 443 away, so that browsers use TCP. All a hop
    // carries is the exit: QUIC, or the datagrams of a Shadowsocks exit. Neither setting reaches
    // the server or changes anything for TCP.
    if hop["settings"]["flow"] == "xtls-rprx-vision" {
        hop["settings"]["flow"] = json!("xtls-rprx-vision-udp443");
    }
    if hop["settings"]["multiplex"].is_object() {
        hop["settings"]["multiplex"]["xudpProxyUDP443"] = json!("allow");
    }
}

/// Linux and Android copy traffic straight between sockets once every outbound on the way allows
/// it. With two of them, Vision in front of another hop or of the TLS fragment dialer, earlier
/// bytes still wait between the two and downloads arrive damaged. One node alone keeps the copy.
pub(super) fn settle(config: &mut Value) {
    let linux = cfg!(any(target_os = "linux", target_os = "android"));
    if linux && relayed(&config["outbounds"]) {
        keep_order(config);
    }
}
/// Whether an outbound dials through another one, whatever brought that along.
fn relayed(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| {
            let dialer = crate::full_config::security_fold(key) == "dialerproxy"
                && value.as_str().is_some_and(|tag| !tag.is_empty());
            key != "headers" && (dialer || relayed(value))
        }),
        Value::Array(values) => values.iter().any(relayed),
        _ => false,
    }
}
/// The core leaves an entrance with a mask of its own alone. This one only looks at the first
/// bytes sent to the application, which are never a TLS greeting, and changes nothing.
pub(super) fn keep_order(config: &mut Value) {
    for entrance in config["inbounds"].as_array_mut().into_iter().flatten() {
        if entrance["protocol"] == "socks" {
            entrance["streamSettings"]["finalmask"]["tcp"] = json!([{"type":"fragment","settings":{"packets":"tlshello","length":"100-200","delay":"0"}}]);
        }
    }
}

/// Every connection of this transport goes through the first hop. Socket options describe sockets
/// of this computer: the exit opens none, and some of them would look its name up here. A
/// separate download address and the lookup for Encrypted Client Hello have options of their own.
fn dial_through(stream: &mut Value) -> Result<(), String> {
    let part = |value: &Value| value.is_null() || value.is_object();
    if !part(stream) || !part(&stream["sockopt"]) || !part(&stream["tlsSettings"]) {
        return Err(UNFIT.into());
    }
    stream["sockopt"] = json!({"dialerProxy":HOP});
    let asks = |tls: &Value| {
        let list = tls["echConfigList"].as_str();
        list.is_some_and(|list| list.contains("://"))
    };
    if stream.get("tlsSettings").is_some_and(asks) {
        stream["tlsSettings"]["echSockopt"] = json!({"dialerProxy":HOP});
    }
    for path in DOWNLOADS {
        if let Some(download) = stream.pointer_mut(path).filter(|value| !value.is_null()) {
            dial_through(download)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, address: &str) -> Value {
        json!({"tag":name,"protocol":"vless","settings":{"vnext":[{"address":address,"port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid"}}})
    }
    fn engine(name: &str) -> (PathBuf, Engine) {
        let root = std::env::temp_dir().join(format!("freevpn-exit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        engine.store.mode = "socks".into();
        (root, engine)
    }
    fn id(engine: &Engine, name: &str) -> String {
        let mut nodes = engine.store.profiles.iter();
        let node = nodes.find(|p| p.summary.name == name).unwrap();
        node.summary.id.clone()
    }
    /// Records the choice the way `set_final_exit` does, without asking the core.
    fn choose(engine: &mut Engine, name: &str) {
        let id = id(engine, name);
        engine.store.exit = Some(Exit::to(engine.store.node(&id).unwrap()));
    }
    fn tags(config: &Value) -> Vec<&str> {
        let outbounds = config["outbounds"].as_array().unwrap();
        outbounds.iter().filter_map(|o| o["tag"].as_str()).collect()
    }

    #[test]
    fn the_exit_takes_the_place_of_the_proxy_and_dials_through_the_selected_node() {
        let (root, mut engine) = engine("plain");
        let source =
            json!({"outbounds":[node("Near","203.0.113.1"),node("Far","exit.example.invalid")]});
        engine.import(&source.to_string(), "").unwrap();
        let near = id(&engine, "Near");
        engine.select(&near).unwrap();
        let (plain, _) = engine.route(false).unwrap();
        choose(&mut engine, "Far");
        let (chained, _) = engine.route(false).unwrap();
        // Rules, DNS and listeners are untouched; `proxy` now is the exit.
        for field in ["routing", "dns", "inbounds"] {
            // The local entrance has a mask there.
            if field != "inbounds" || cfg!(not(target_os = "linux")) {
                assert_eq!(chained[field], plain[field], "{field}");
            }
        }
        assert_eq!(tags(&chained), ["proxy", HOP, "direct", "dns-out", "block"]);
        let exit = &chained["outbounds"][0];
        assert_eq!(exit["settings"]["address"], "exit.example.invalid");
        assert!(behind(exit) && !behind(&chained["outbounds"][1]));
        assert_eq!(
            chained["outbounds"][1]["settings"]["address"],
            "203.0.113.1"
        );
        // The bytes of the first hop are the bytes of the exit and are shown once.
        assert_eq!(crate::insights::policy_tags(&chained), ["proxy", "direct"]);

        // Its name is looked up by the first hop, never by this computer.
        let mut outbounds = chained["outbounds"].as_array().unwrap().clone();
        let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let seen = asked.clone();
        resolve_endpoint_outbounds(
            &mut outbounds,
            false,
            std::time::Duration::from_secs(2),
            || false,
            move |out| {
                seen.lock().unwrap().push(out["tag"].clone());
                Ok(out)
            },
        )
        .unwrap();
        assert_eq!(*asked.lock().unwrap(), [json!(HOP)]);

        assert!(engine.snapshot().final_exit.unwrap().behind);

        // The exit itself needs no second hop, whichever source it was selected from.
        let far = id(&engine, "Far");
        let mut twin = engine.store.node(&far).unwrap().clone();
        twin.summary.id = "twin".into();
        let mut flat = twin.clone();
        flat.summary.id = "flat".into();
        ai_free_vpn_parser::flatten(&mut flat.outbound);
        assert_ne!(flat.outbound, twin.outbound);
        engine.store.profiles.extend([twin, flat]);
        for id in [far.as_str(), "twin", "flat"] {
            engine.select(id).unwrap();
            assert_eq!(
                tags(&engine.route(false).unwrap().0)[..2],
                ["proxy", "direct"]
            );
            let shown = engine.snapshot().final_exit.unwrap();
            assert!(shown.available && !shown.behind);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pool_leads_to_the_exit_and_never_contains_it() {
        let (root, mut engine) = engine("pool");
        let source = json!({"outbounds":[node("A","203.0.113.1"),node("B","203.0.113.2"),node("C","203.0.113.3")]});
        engine
            .import_subscription(&source.to_string(), "Group", "sub")
            .unwrap();
        engine.select("sub-auto").unwrap();
        // The same server imported once more is the exit; the pool leaves out its own copy.
        let mut twin = engine.store.node(&id(&engine, "B")).unwrap().clone();
        (twin.summary.id, twin.summary.name) = ("twin".into(), "Twin".into());
        twin.subscription_id = None;
        let mut flat = twin.clone();
        (flat.summary.id, flat.summary.name) = ("flat".into(), "Flat".into());
        ai_free_vpn_parser::flatten(&mut flat.outbound);
        engine.store.profiles.extend([twin, flat]);
        for name in ["Twin", "Flat"] {
            choose(&mut engine, name);
            assert_eq!(engine.route(false).unwrap().1.len(), 2, "{name}");
        }
        choose(&mut engine, "B");
        let (config, lines) = engine.route(false).unwrap();
        let names: Vec<&str> = lines.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(names, ["A", "C"]);
        assert_eq!(
            tags(&config),
            [
                "proxy", HOP, "direct", "dns-out", "block", "line-000", "line-001"
            ]
        );
        assert_eq!(config["outbounds"][1]["protocol"], "loopback");
        assert_eq!(config["outbounds"][0]["settings"]["address"], "203.0.113.2");
        assert_eq!(crate::insights::policy_tags(&config), ["proxy", "direct"]);
        // Two lines, one of them the exit: the entry stays and leads through the other one.
        let two = json!({"outbounds":[node("A","203.0.113.1"),node("B","203.0.113.2")]});
        engine
            .import_subscription(&two.to_string(), "Group", "sub")
            .unwrap();
        engine.prune_automatic_entries();
        assert_eq!(engine.store.selected.as_deref(), Some("sub-auto"));
        assert_eq!(engine.route(false).unwrap().1.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_lost_exit_stops_the_connection_and_a_changed_one_is_followed() {
        let (root, mut engine) = engine("lost");
        let lines = |near: &str, far: &str| {
            json!({"outbounds":[node("Near",near),node("Far",far)]}).to_string()
        };
        engine
            .import_subscription(&lines("203.0.113.1", "203.0.113.2"), "Group", "sub")
            .unwrap();
        let near = id(&engine, "Near");
        engine.select(&near).unwrap();
        choose(&mut engine, "Far");
        engine.persist().unwrap();
        let shown = |engine: &mut Engine| engine.snapshot().final_exit.unwrap();
        assert!(shown(&mut engine).available);

        // The provider moves both lines: the choice and the selection follow the names.
        engine
            .import_subscription(&lines("203.0.113.11", "203.0.113.12"), "Group", "sub")
            .unwrap();
        let near = id(&engine, "Near");
        assert_eq!(engine.store.selected.as_deref(), Some(near.as_str()));
        assert_eq!(shown(&mut engine).id, id(&engine, "Far"));
        assert!(shown(&mut engine).available);
        // Another subscription that uses the same names has no say in it.
        let (selected, exit) = (engine.store.selected.clone(), shown(&mut engine));
        engine
            .import_subscription(&lines("203.0.113.21", "203.0.113.22"), "Other", "other")
            .unwrap();
        assert_eq!(engine.store.selected, selected);
        assert_eq!(shown(&mut engine), exit);
        engine.remove_subscription_nodes("other").unwrap();
        // An alias shows, survives a restart, and does not break the match.
        let far = id(&engine, "Far");
        engine.rename(&far, "Mine").unwrap();
        assert_eq!(shown(&mut engine).name, "Mine");

        // Without the node nothing connects, and nothing leaves through the first hop alone.
        engine.remove(&far).unwrap();
        let lost = shown(&mut engine);
        assert!(!lost.available && lost.name == "Mine");
        assert_eq!(engine.route(false).unwrap_err(), GONE);
        let mut again = Engine::new(PathBuf::new(), root.clone()).unwrap();
        assert_eq!(shown(&mut again).name, "Mine");
        engine.set_final_exit(None).unwrap();
        assert!(engine.snapshot().final_exit.is_none());
        assert!(engine.route(false).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_pair_that_cannot_work_is_refused_when_it_is_chosen() {
        let (root, mut engine) = engine("pair");
        let proxy = json!({"tag":"Proxy","protocol":"http","settings":{"servers":[{"address":"203.0.113.3","port":8080}]}});
        let mut far = node("Far", "exit.example.invalid");
        far["streamSettings"] = json!({"network":"xhttp","security":"tls","tlsSettings":{"alpn":["h3"]},"xhttpSettings":{"path":"/"}});
        let lines =
            json!({"outbounds":[proxy,node("A","203.0.113.1"),node("B","203.0.113.2"),far]});
        engine
            .import_subscription(&lines.to_string(), "Group", "sub")
            .unwrap();
        let (near, far) = (id(&engine, "Proxy"), id(&engine, "Far"));
        engine.select(&near).unwrap();
        engine.error = Some(GONE.into());
        assert_eq!(engine.set_final_exit(Some(&far)).unwrap_err(), UNFIT);
        assert!(engine.store.exit.is_none());
        // A pool that starts with such a line leads there through the other lines.
        engine.select("sub-auto").unwrap();
        assert_ne!(engine.set_final_exit(Some(&far)), Err(UNFIT.into()));
        choose(&mut engine, "Far");
        let lines = engine.route(false).unwrap().1;
        let names: Vec<&str> = lines.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        // The page tells a pair that cannot work from one that needs no second hop.
        let shown = |engine: &mut Engine| {
            let exit = engine.snapshot().final_exit.unwrap();
            (exit.behind, exit.unfit)
        };
        assert_eq!(shown(&mut engine), (true, false));
        engine.select(&near).unwrap();
        assert_eq!(shown(&mut engine), (false, true));
        engine.select(&far).unwrap();
        assert_eq!(shown(&mut engine), (false, false));
        // Turning the exit off answers the message that asked for it.
        engine.set_final_exit(None).unwrap();
        assert!(engine.snapshot().error.is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_name_that_two_lines_shared_is_not_followed_and_the_exit_is_no_substitute() {
        let (root, mut engine) = engine("shared");
        let import = |engine: &mut Engine, lines: Value| {
            let source = json!({"outbounds":lines}).to_string();
            engine.import_subscription(&source, "Group", "sub").unwrap();
        };
        let (a, b) = (node("HK", "203.0.113.10"), node("HK", "203.0.113.11"));
        import(&mut engine, json!([node("Near", "203.0.113.1"), a, b]));
        let of = |engine: &Engine, address: &str| {
            let mut nodes = engine.store.profiles.iter();
            let node = nodes.find(|p| p.outbound.to_string().contains(address));
            node.unwrap().summary.id.clone()
        };
        let near = id(&engine, "Near");
        engine.select(&near).unwrap();
        let far = of(&engine, "203.0.113.11");
        engine.store.exit = Some(Exit::to(engine.store.node(&far).unwrap()));
        // The provider drops the chosen one of the two. The other one is not a successor.
        import(
            &mut engine,
            json!([node("Near", "203.0.113.1"), node("HK", "203.0.113.10")]),
        );
        assert!(!engine.snapshot().final_exit.unwrap().available);
        assert_eq!(engine.route(false).unwrap_err(), GONE);

        // The selected node goes. Another line takes its place in front of the exit.
        let lines = json!([
            node("Far", "203.0.113.2"),
            node("Other", "203.0.113.3"),
            node("Near", "203.0.113.1")
        ]);
        import(&mut engine, lines);
        let near = id(&engine, "Near");
        engine.select(&near).unwrap();
        choose(&mut engine, "Far");
        engine.remove(&near).unwrap();
        let other = id(&engine, "Other");
        assert_eq!(engine.store.selected.as_deref(), Some(other.as_str()));
        assert!(engine.snapshot().final_exit.unwrap().behind);
        // The exit itself or a complete configuration would drop a hop. The person is asked.
        let mut full = engine.store.node(&other).unwrap().clone();
        full.summary.id = "full".into();
        full.full_config = Some(json!({"outbounds":[]}));
        engine.store.profiles.insert(0, full);
        engine.remove(&other).unwrap();
        assert_eq!(engine.store.selected, None);
        assert!(engine.route(false).is_err());
        let next = json!({"outbounds":[node("Next", "203.0.113.4")]});
        engine.import(&next.to_string(), "").unwrap();
        let next = id(&engine, "Next");
        assert_eq!(engine.store.selected.as_deref(), Some(next.as_str()));
        // Without an exit the first node is as good as any other.
        engine.remove(&next).unwrap();
        assert_eq!(engine.store.selected, None);
        engine.set_final_exit(None).unwrap();
        assert!(engine.store.selected.is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_a_single_node_without_a_chain_of_its_own_can_be_the_exit() {
        let (root, mut engine) = engine("unfit");
        engine
            .import(
                &json!({"outbounds":[node("Near","203.0.113.1"),node("Far","203.0.113.2")]})
                    .to_string(),
                "",
            )
            .unwrap();
        let mut far = engine.store.profiles[1].clone();
        assert!(usable(&far));
        far.outbound["streamSettings"]["sockopt"]["dialerProxy"] = json!("other");
        assert!(!usable(&far));
        for change in [
            |p: &mut Profile| p.summary.automatic = true,
            |p: &mut Profile| p.full_config = Some(json!({})),
            |p: &mut Profile| p.outbound["protocol"] = json!("wireguard"),
            |p: &mut Profile| p.outbound["proxySettings"] = json!({"tag":"other"}),
        ] {
            let mut node = engine.store.profiles[1].clone();
            change(&mut node);
            assert!(!usable(&node));
            engine.store.exit = Some(Exit::to(&node));
        }
        assert_eq!(
            engine.set_final_exit(Some("nowhere")).unwrap_err(),
            "节点不存在"
        );

        // Both legs of a split transfer go through the first hop.
        let mut stream = json!({"network":"xhttp","xhttpSettings":{"extra":{"downloadSettings":{"address":"203.0.113.9","port":443,"sockopt":{"mark":1}}}}});
        dial_through(&mut stream).unwrap();
        let download = &stream["xhttpSettings"]["extra"]["downloadSettings"];
        // Options for a socket of this computer are gone: the exit opens none here.
        assert_eq!(download["sockopt"], json!({"dialerProxy":HOP}));
        assert!(dial_through(&mut json!({"sockopt":"text"})).is_err());
        for text in [GONE, UNFIT, CHAINED] {
            assert!(crate::preferences::known(text), "{text}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    fn made(outbound: Value) -> Profile {
        profile("Node", outbound).unwrap()
    }
    fn chain(entry: &Value, exit: &Value, settings: &NetworkSettings) -> Value {
        let mut config = build_config(made(entry.clone()).outbound, false);
        crate::network::apply(&mut config, settings);
        append(&mut config, &made(exit.clone())).unwrap();
        config
    }

    #[test]
    fn another_spelling_cannot_hide_a_connection_from_the_first_hop() {
        let xhttp = |extra: Value| {
            let mut node = node("Far", "exit.example.invalid");
            node["streamSettings"] = json!({"network":"xhttp","security":"tls","tlsSettings":{},"xhttpSettings":{"path":"/","headers":{"Network":"a header"},"extra":extra}});
            node
        };
        let down = json!({"address":"203.0.113.9","port":443,"network":"xhttp"});
        assert!(usable(&made(xhttp(json!({"downloadSettings":down})))));
        for alias in [
            "DownloadSettings",
            "downloadsettings",
            "download\u{17f}ettings",
        ] {
            assert!(!usable(&made(xhttp(json!({alias:down})))), "{alias}");
        }
        for (place, alias) in [
            ("/streamSettings", "Sockopt"),
            ("/streamSettings", "\u{17f}ockopt"),
            ("/streamSettings/sockopt", "dialerproxy"),
            ("/streamSettings/tlsSettings", "echconfiglist"),
            ("/streamSettings", "XhttpSettings"),
            ("", "StreamSettings"),
        ] {
            let mut node = node("Far", "exit.example.invalid");
            node["streamSettings"]["sockopt"] = json!({});
            node.pointer_mut(place).unwrap()[alias] = json!({});
            assert!(!usable(&made(node)), "{alias}");
        }
        // Transports and masks that make connections of their own.
        for (field, value) in [
            ("network", json!("xdrive")),
            ("method", json!("hysteria")),
            ("finalmask", json!({"udp":[{"type":"realm"}]})),
            ("finalmask", json!({"udp":[{"type":"xicmp"}]})),
            ("finalmask", json!({"tcp":[{"type":"xmc"}]})),
            // The core reads these as `udp`, `tcp` and `type`.
            ("finalmask", json!({"UDP":[{"type":"xicmp"}]})),
            ("finalmask", json!({"Tcp":[{"type":"xmc"}]})),
            (
                "finalmask",
                json!({"udp":[{"type":"noise","Type":"realm"}]}),
            ),
        ] {
            let mut node = node("Far", "exit.example.invalid");
            node["streamSettings"][field] = value;
            assert!(!usable(&made(node)), "{field}");
        }
    }

    #[test]
    fn a_node_that_needs_another_outbound_is_refused_alone_and_left_out_of_a_pool() {
        let (root, mut engine) = engine("chained");
        let with = |place: &str, tag: &str| {
            let mut own = node("Own", "203.0.113.9");
            own["streamSettings"]["xhttpSettings"] = json!({"headers":{"dialerProxy":"a header"},"extra":{"downloadSettings":{"sockopt":{}}}});
            own["streamSettings"]["sockopt"] = json!({});
            own.pointer_mut(place).unwrap()["dialerproxy"] = json!(tag);
            made(own)
        };
        let download = "/streamSettings/xhttpSettings/extra/downloadSettings/sockopt";
        for place in ["/streamSettings/sockopt", download] {
            for tag in ["proxy", "elsewhere"] {
                assert!(dependent(&with(place, tag)), "{place} {tag}");
            }
            for tag in ["", "direct"] {
                assert!(!dependent(&with(place, tag)), "{place} {tag}");
            }
        }
        engine.store.profiles = vec![with(download, "proxy")];
        let id = engine.store.profiles[0].summary.id.clone();
        engine.select(&id).unwrap();
        assert_eq!(engine.route(false).unwrap_err(), CHAINED);
        assert_eq!(engine.probe_spec(&id, 1).err().unwrap(), CHAINED);
        let lines = [
            made(node("A", "203.0.113.1")),
            with(download, "proxy"),
            made(node("B", "203.0.113.2")),
        ];
        let entry = auto::entry("sub", "Group", &lines).unwrap();
        engine.store.profiles = lines.into();
        for line in &mut engine.store.profiles {
            line.subscription_id = Some("sub".into());
        }
        assert_eq!(auto::members(&engine.store, &entry).len(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_exit_keeps_no_socket_option_and_asks_for_its_name_through_the_first_hop() {
        let mut far = node("Far", "exit.example.invalid");
        far["streamSettings"]["sockopt"] = json!({"domainStrategy":"ForceIP","addressPortStrategy":"SrvPortAndAddress","mark":255,"interface":"en0"});
        far["streamSettings"]["tlsSettings"]["echConfigList"] =
            json!("exit.example.invalid+https://192.0.2.53/dns-query");
        let mut near = node("Near", "203.0.113.1");
        near["targetStrategy"] = json!("UseIP");
        let settings = NetworkSettings {
            fragmentation: true,
            ..Default::default()
        };
        let config = chain(&near, &far, &settings);
        let (exit, hop) = (&config["outbounds"][0], &config["outbounds"][1]);
        assert_eq!(
            exit["streamSettings"]["sockopt"],
            json!({"dialerProxy":HOP})
        );
        assert_eq!(
            exit["streamSettings"]["tlsSettings"]["echSockopt"],
            json!({"dialerProxy":HOP})
        );
        // The local network sees the first hop, so its greeting is the one to split.
        assert_eq!(
            hop["streamSettings"]["sockopt"]["dialerProxy"],
            "fragment-out"
        );
        assert!(hop.get("targetStrategy").is_none());
        // The guard lets nothing out towards the exit, whether it is a name or an address.
        #[cfg(target_os = "macos")]
        for address in ["exit.example.invalid", "203.0.113.99"] {
            let config = chain(&near, &node("Far", address), &settings);
            let rules = crate::network_guard::rules(&config, settings.bypass_lan).unwrap();
            assert!(rules.contains("to 203.0.113.1 port 443"));
            assert!(!rules.contains("203.0.113.99"));
        }
    }

    #[test]
    fn a_first_hop_lets_the_datagrams_of_the_exit_through() {
        let mut far = node("Far", "exit.example.invalid");
        far["streamSettings"] = json!({"network":"xhttp","security":"tls","tlsSettings":{"alpn":["h3"]},"xhttpSettings":{"path":"/"}});
        let mut near = node("Near", "203.0.113.1");
        near["settings"]["vnext"][0]["users"][0]["flow"] = json!("xtls-rprx-vision");
        near["mux"] = json!({"enabled":true,"concurrency":8});
        let settings = NetworkSettings::default();
        let hop = chain(&near, &far, &settings)["outbounds"][1]["settings"].clone();
        assert_eq!(hop["flow"], "xtls-rprx-vision-udp443");
        assert_eq!(hop["multiplex"]["xudpProxyUDP443"], "allow");
        // Shadowsocks travels over TCP but sends the datagrams of applications as such.
        let shadow = json!({"protocol":"shadowsocks","settings":{"servers":[{"address":"exit.example.invalid","port":443,"method":"aes-256-gcm","password":"p"}]}});
        let hop = chain(&near, &shadow, &settings)["outbounds"][1]["settings"].clone();
        assert_eq!(hop["flow"], "xtls-rprx-vision-udp443");
        assert_eq!(hop["multiplex"]["xudpProxyUDP443"], "allow");

        // An HTTP proxy carries none. Alone it is refused, in a pool it is left out.
        let proxy = json!({"protocol":"http","settings":{"servers":[{"address":"203.0.113.3","port":8080}]}});
        assert!(!reaches(&made(proxy.clone()), &made(far.clone())));
        assert!(reaches(
            &made(proxy.clone()),
            &made(node("Far", "203.0.113.2"))
        ));
        let mut own = node("Own", "203.0.113.4");
        own["streamSettings"]["sockopt"] = json!({"dialerProxy":"proxy"});
        assert!(!reaches(&made(own), &made(node("Far", "203.0.113.2"))));
        let (root, mut engine) = engine("datagrams");
        let lines = json!({"outbounds":[node("A","203.0.113.1"),proxy,far]});
        engine
            .import_subscription(&lines.to_string(), "Group", "sub")
            .unwrap();
        engine.select("sub-auto").unwrap();
        let far = engine.store.profiles.last().unwrap().summary.name.clone();
        choose(&mut engine, &far);
        assert_eq!(engine.route(false).unwrap().1.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_shared_connection_is_given_up_only_behind_a_pool() {
        let mut far = node("Far", "exit.example.invalid");
        far["mux"] = json!({"enabled":true,"concurrency":8});
        let exit = |config: Value| config["outbounds"][0]["settings"]["multiplex"].clone();
        let settings = NetworkSettings::default();
        assert!(exit(chain(&node("Near", "203.0.113.1"), &far, &settings)).is_object());
        let lines = [
            made(node("A", "203.0.113.1")),
            made(node("B", "203.0.113.2")),
        ];
        let (mut config, _) = auto::graph(
            &lines.iter().enumerate().collect::<Vec<_>>(),
            false,
            &settings,
        )
        .unwrap();
        append(&mut config, &made(far)).unwrap();
        assert!(exit(config).is_null());
    }

    #[test]
    fn every_graph_with_two_outbounds_on_the_way_keeps_the_order_of_its_bytes() {
        let linux = cfg!(any(target_os = "linux", target_os = "android"));
        let (root, mut engine) = engine("order");
        let source = json!({"outbounds":[node("A","203.0.113.1"),node("B","203.0.113.2"),node("C","203.0.113.3")]});
        engine
            .import_subscription(&source.to_string(), "Group", "sub")
            .unwrap();
        let masked = |engine: &Engine, id: &str| {
            let probe = engine.probe_spec(id, 20000).unwrap().2;
            let run = engine.route(false).unwrap().0;
            [run, probe].map(|config| config["inbounds"][0]["streamSettings"].is_object())
        };
        let one = id(&engine, "A");
        for entry in [one.as_str(), "sub-auto"] {
            engine.select(entry).unwrap();
            engine.network.fragmentation = false;
            assert_eq!(masked(&engine, entry), [false, false], "{entry}");
            engine.network.fragmentation = true;
            assert_eq!(masked(&engine, entry), [linux, linux], "{entry}");
        }
        engine.network.fragmentation = false;
        choose(&mut engine, "C");
        assert_eq!(masked(&engine, "sub-auto"), [linux, false]);
        // A provider's own chain in a complete configuration.
        let mut own = node("own", "203.0.113.9");
        own["streamSettings"]["sockopt"] = json!({"dialerProxy":"way"});
        let mut way = node("way", "203.0.113.8");
        way["tag"] = json!("way");
        let full = json!({"remarks":"Own","dns":{},"outbounds":[own,way]});
        engine.import(&full.to_string(), "").unwrap_err(); // no core here; the graph is what counts
        let config = crate::full_config::runtime(&full, false, &engine.network).unwrap();
        assert!(relayed(&config["outbounds"]));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_local_entrance_only_gains_a_mask_that_changes_nothing() {
        let mut config = build_config(json!({"tag":"proxy","protocol":"freedom"}), true);
        crate::network::apply(&mut config, &NetworkSettings::default());
        let before = config.clone();
        keep_order(&mut config);
        assert_eq!(config["inbounds"][0], before["inbounds"][0]);
        assert_eq!(config["inbounds"][1]["tag"], "proxy-in");
        assert_eq!(
            config["inbounds"][1]["streamSettings"]["finalmask"]["tcp"][0]["type"],
            "fragment"
        );
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        crate::helper::validate_owned_tun(&serde_json::to_vec(&config).unwrap()).unwrap();
    }
}
