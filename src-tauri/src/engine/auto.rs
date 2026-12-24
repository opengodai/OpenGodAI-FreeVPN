//! Automatic line selection over the plain link lines of one subscription.
//!
//! The application graph is kept as it is: every rule still names `proxy`. Under automatic
//! selection `proxy` is a loopback that hands traffic to one pool. The official core checks each
//! line on a timer and sends new connections to the line that answers fastest. A line that stops
//! answering is left out until it answers again, so the next connections move to another line.
use super::*;

/// Lines taken from one subscription, in its own order.
pub(super) const LIMIT: usize = 32;
/// Stored name and place label of the entry. The interface shows them in its own language.
pub(super) const NAME: &str = "自动选线";
pub(super) const NO_LINES: &str = "自动选线没有可用线路；请检查网络或刷新订阅";
pub(super) const NO_CONFIG: &str = "自动选线由订阅里的线路组成，没有可查看、编辑或导出的单独配置";
const POOL: &str = "auto";
const ENTRY: &str = "auto-in";
/// The detection service the application already uses for latency. Any answer counts as alive.
const PROBE: &str = "https://speed.cloudflare.com/__down?bytes=0";
/// Every check is a full HTTPS exchange over every line, about 20 kB each on the wire. The pause
/// grows with the number of lines so that checking costs about the same for any subscription.
fn interval(lines: usize) -> String {
    format!("{}s", (lines * 25).clamp(60, 600))
}

/// Fixed width keeps every tag from being a prefix of another; selectors match by prefix.
fn tag(index: usize) -> String {
    format!("line-{index:03}")
}

pub(super) fn is_line(tag: &str) -> bool {
    tag.strip_prefix("line-")
        .is_some_and(|rest| rest.len() == 3 && rest.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The entry kept beside the lines of a subscription that has at least two usable ones.
pub(super) fn entry(subscription: &str, group: &str, lines: &[Profile]) -> Option<Profile> {
    let usable: Vec<&Profile> = lines.iter().filter(|line| usable(line)).collect();
    let first = usable.first()?;
    (usable.len() > 1).then(|| Profile {
        summary: ProfileSummary {
            group: group.into(),
            full_config: false,
            automatic: true,
            id: format!("{subscription}-auto"),
            name: NAME.into(),
            city: NAME.into(),
            country: "VPN".into(),
            protocol: first.summary.protocol.clone(),
            transport: "AUTO".into(),
        },
        // Never dialled by itself; the lines are read again each time a connection starts.
        outbound: first.outbound.clone(),
        import_metadata: None,
        subscription_id: Some(subscription.into()),
        full_config: None,
        renamed: false,
    })
}

fn plain(line: &Profile) -> bool {
    !line.summary.automatic && line.full_config.is_none()
}

/// The official core refuses to load a VLESS line that has neither TLS, REALITY nor VLESS
/// encryption, and one refused line would stop every other line of the graph. The core lets
/// such a line through when its server address is private; the pool makes no exception,
/// because server names are resolved only when a connection starts.
fn sealed(outbound: &Value) -> bool {
    if outbound["protocol"] != "vless" {
        return true;
    }
    let security = outbound["streamSettings"]["security"]
        .as_str()
        .unwrap_or("");
    if ["tls", "reality"].contains(&security) {
        return true;
    }
    let keyed = |value: &Value| {
        value
            .as_str()
            .is_some_and(|text| !text.is_empty() && text != "none")
    };
    let settings = &outbound["settings"];
    let mut users = settings["vnext"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|server| server["users"].as_array().into_iter().flatten())
        .peekable();
    if users.peek().is_some() {
        users.all(|user| keyed(&user["encryption"]))
    } else {
        keyed(&settings["encryption"])
    }
}

/// A line the pool can take. One left out can still be selected by hand.
fn usable(line: &Profile) -> bool {
    plain(line) && sealed(&line.outbound) && !exit::dependent(line)
}

/// The lines an entry stands for right now: the usable nodes still kept from its subscription.
pub(super) fn members<'a>(store: &'a Store, entry: &Profile) -> Vec<&'a Profile> {
    store
        .profiles
        .iter()
        .filter(|line| {
            usable(line)
                && line.subscription_id.is_some()
                && line.subscription_id == entry.subscription_id
        })
        .take(LIMIT)
        .collect()
}
/// The members a connection uses. The final exit is no way to itself.
pub(super) fn lines<'a>(store: &'a Store, entry: &Profile) -> Vec<&'a Profile> {
    let mut lines = members(store, entry);
    if let Some(exit) = store.exit.as_ref().and_then(|exit| store.node(&exit.id)) {
        lines.retain(|line| !exit::same(line, exit) && exit::reaches(line, exit));
    }
    lines
}

/// A line and its place among all lines of its entry. The place names it in the graph, also when
/// others are left out, so an interface that starts beside a running connection names it right.
pub(super) type Line<'a> = (usize, &'a Profile);
pub(super) fn numbered<'a>(store: &'a Store, entry: &Profile) -> Vec<Line<'a>> {
    lines(store, entry).into_iter().enumerate().collect()
}

/// The lines `loads` accepts, found by halving a refused group. A good group costs one check.
pub(super) fn accepted<T: Copy>(lines: &[T], loads: &dyn Fn(&[T]) -> bool) -> Vec<T> {
    if lines.is_empty() || loads(lines) {
        return lines.to_vec();
    }
    if lines.len() == 1 {
        return vec![];
    }
    let (first, second) = lines.split_at(lines.len() / 2);
    let mut kept = accepted(first, loads);
    kept.extend(accepted(second, loads));
    kept
}

/// The smallest configuration that makes the core judge these lines and nothing else.
pub(super) fn outbounds_only(outbounds: &[&Value]) -> Value {
    let outbounds: Vec<Value> = outbounds
        .iter()
        .enumerate()
        .map(|(index, outbound)| {
            let mut outbound = (*outbound).clone();
            outbound["tag"] = json!(tag(index));
            ai_free_vpn_parser::flatten(&mut outbound);
            outbound
        })
        .collect();
    json!({"log":{"loglevel":"none"},"outbounds":outbounds})
}

/// Line tags and the node names shown to the person, in the order `graph` uses.
pub(super) fn names(lines: &[Line]) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|(place, line)| (tag(*place), line.summary.name.clone()))
        .collect()
}

/// A subscription that pairs each node with a `tcp-` line means that line as the plain way in.
/// It is used until the first check has finished and whenever no line answers.
fn fallback(lines: &[Line]) -> usize {
    let named = |name: &str| lines.iter().any(|(_, line)| line.summary.name == name);
    lines
        .iter()
        .position(|(_, line)| {
            let plain = line.summary.name.strip_prefix("tcp-");
            plain.is_some_and(named)
        })
        .unwrap_or(0)
}

/// The running graph and, for each line tag, the node name shown to the person.
pub(super) fn graph(
    lines: &[Line],
    tun: bool,
    settings: &NetworkSettings,
) -> Result<(Value, Vec<(String, String)>), String> {
    if lines.is_empty() {
        return Err(NO_LINES.into());
    }
    let mut config = build_config(
        json!({"tag":"proxy","protocol":"loopback","settings":{"inboundTag":ENTRY}}),
        tun,
    );
    crate::network::apply(&mut config, settings);
    // The shared settings hang the TLS fragment dialer on the first outbound. Here that is the
    // loopback, which dials nothing; each line that can use the dialer gets it below.
    if let Some(first) = config["outbounds"][0].as_object_mut() {
        first.remove("streamSettings");
    }
    let names = names(lines);
    let outbounds = config["outbounds"].as_array_mut().ok_or(NO_LINES)?;
    for (place, line) in lines {
        let mut outbound = line.outbound.clone();
        outbound["tag"] = json!(tag(*place));
        ai_free_vpn_parser::flatten(&mut outbound);
        if settings.fragmentation && validate_transport_options(&outbound, settings).is_ok() {
            crate::network::set_sockopt(&mut outbound, "dialerProxy", json!("fragment-out"));
        }
        outbounds.push(outbound);
    }
    let tags: Vec<&str> = names.iter().map(|(tag, _)| tag.as_str()).collect();
    config["observatory"] = json!({"subjectSelector":tags,"probeUrl":PROBE,"probeInterval":interval(tags.len()),"enableConcurrency":true});
    // The pool always names a real line to fall back to, so a pick can never come back empty
    // and send traffic round the loopback again.
    config["routing"]["balancers"] = json!([{"tag":POOL,"selector":tags,"strategy":{"type":"leastPing"},"fallbackTag":tags[fallback(lines)]}]);
    // No application rule names the loopback entrance, so the place of this rule does not change
    // what matches. It goes last to leave the leading rules exactly as other code expects them.
    config["routing"]["rules"]
        .as_array_mut()
        .ok_or(NO_LINES)?
        .push(json!({"type":"field","inboundTag":[ENTRY],"balancerTag":POOL}));
    // Per-line counters tell which line carries the traffic. They stay in memory only.
    config["policy"]["system"]["statsOutboundUplink"] = json!(true);
    config["policy"]["system"]["statsOutboundDownlink"] = json!(true);
    Ok((config, names))
}

/// Lines can be dropped after the graph is built, when a server name does not resolve or an
/// older address cache holds fewer of them. Keep the checks and the pool on the lines present.
pub(super) fn reconcile(config: &mut Value) -> Result<(), String> {
    let present: Vec<String> = config["outbounds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|outbound| outbound["tag"].as_str())
        .filter(|tag| is_line(tag))
        .map(str::to_owned)
        .collect();
    if present.is_empty() {
        return Err(NO_LINES.into());
    }
    config["observatory"]["subjectSelector"] = json!(present);
    config["observatory"]["probeInterval"] = json!(interval(present.len()));
    let pool = &mut config["routing"]["balancers"][0];
    pool["selector"] = json!(present);
    if !pool["fallbackTag"]
        .as_str()
        .is_some_and(|tag| present.iter().any(|line| line == tag))
    {
        pool["fallbackTag"] = json!(present[0]);
    }
    Ok(())
}

#[cfg(test)]
#[path = "auto_core_tests.rs"]
mod core_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_slow_down_as_lines_are_added() {
        let pauses = [1, 2, 3, 12, 24, LIMIT].map(interval);
        assert_eq!(pauses, ["60s", "60s", "75s", "300s", "600s", "600s"]);
    }

    fn line(name: &str, address: &str, security: &str) -> Profile {
        let mut made = profile(
            name,
            json!({"protocol":"vless","settings":{"vnext":[{"address":address,"port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"raw","security":security}}),
        )
        .unwrap();
        made.subscription_id = Some("sub".into());
        made
    }

    /// A line protected by VLESS encryption alone, with no TLS to fragment.
    fn keyed(name: &str, address: &str) -> Profile {
        let mut made = line(name, address, "none");
        made.outbound["settings"]["vnext"][0]["users"][0]["encryption"] =
            json!("mlkem768x25519plus.native.0rtt.EXAMPLEKEY");
        made
    }

    fn fixture() -> Vec<Profile> {
        vec![
            line("NZL-AKL-A1", "203.0.113.10", "tls"),
            line("tcp-NZL-AKL-A1", "203.0.113.11", "reality"),
            keyed("USA-IAD-A1", "203.0.113.12"),
        ]
    }

    fn tags(config: &Value) -> Vec<String> {
        config["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|outbound| outbound["tag"].as_str())
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn entry_needs_two_plain_lines_and_reads_members_from_the_store() {
        let lines = fixture();
        assert!(entry("sub", "Group", &lines[..1]).is_none());
        let made = entry("sub", "Group", &lines).unwrap();
        assert!(made.summary.automatic && !made.summary.full_config);
        assert_eq!(made.summary.id, "sub-auto");
        assert_eq!(
            (made.summary.name.as_str(), made.summary.group.as_str()),
            (NAME, "Group")
        );
        let mut other = line("Other", "203.0.113.20", "tls");
        other.subscription_id = Some("other".into());
        let mut manual = line("Manual", "203.0.113.21", "tls");
        manual.subscription_id = None;
        let mut store = Store {
            profiles: vec![made.clone(), other, manual],
            selected: None,
            exit: None,
            mode: "socks".into(),
        };
        store.profiles.extend(lines);
        // Only the plain lines of its own subscription; never itself, another source or a
        // node the person added by hand.
        let found: Vec<&str> = members(&store, &made)
            .iter()
            .map(|line| line.summary.name.as_str())
            .collect();
        assert_eq!(found, ["NZL-AKL-A1", "tcp-NZL-AKL-A1", "USA-IAD-A1"]);
        // A second entry counts as no line when a subscription is read again.
        let mut again = fixture();
        again.insert(0, made);
        assert_eq!(
            entry("sub", "Group", &again).unwrap().summary.id,
            "sub-auto"
        );
        assert!(entry("sub", "Group", &again[..2]).is_none());
    }

    #[test]
    fn graph_keeps_application_rules_and_hands_proxy_traffic_to_one_pool() {
        let lines = fixture();
        let lines: Vec<Line> = lines.iter().enumerate().collect();
        for tun in [false, true] {
            let settings = NetworkSettings::default();
            let (config, names) = graph(&lines, tun, &settings).unwrap();
            let mut plain = build_config(json!({"tag":"proxy","protocol":"freedom"}), tun);
            crate::network::apply(&mut plain, &settings);
            // Listeners, DNS and every application rule are the ones any node gets.
            assert_eq!(config["inbounds"], plain["inbounds"]);
            assert_eq!(config["dns"], plain["dns"]);
            let rules = config["routing"]["rules"].as_array().unwrap();
            let (own, shared) = rules.split_last().unwrap();
            assert_eq!(
                *own,
                json!({"type":"field","inboundTag":["auto-in"],"balancerTag":"auto"})
            );
            assert_eq!(shared, &plain["routing"]["rules"].as_array().unwrap()[..]);
            // No shared rule can catch what the loopback sends back in.
            assert!(shared.iter().all(|rule| {
                rule["inboundTag"]
                    .as_array()
                    .is_some_and(|tags| !tags.is_empty() && tags.iter().all(|tag| tag != "auto-in"))
            }));
            assert_eq!(
                config["outbounds"][0],
                json!({"tag":"proxy","protocol":"loopback","settings":{"inboundTag":"auto-in"}})
            );
            assert_eq!(
                tags(&config),
                [
                    "proxy", "direct", "dns-out", "block", "line-000", "line-001", "line-002"
                ]
            );
            assert_eq!(
                names,
                [
                    ("line-000".to_owned(), "NZL-AKL-A1".to_owned()),
                    ("line-001".to_owned(), "tcp-NZL-AKL-A1".to_owned()),
                    ("line-002".to_owned(), "USA-IAD-A1".to_owned()),
                ]
            );
            let lines_only = json!(["line-000", "line-001", "line-002"]);
            assert_eq!(config["observatory"]["subjectSelector"], lines_only);
            assert_eq!(config["observatory"]["enableConcurrency"], true);
            assert!(
                config["observatory"]["probeUrl"]
                    .as_str()
                    .unwrap()
                    .starts_with(crate::http_latency::ENDPOINT)
            );
            let pool = &config["routing"]["balancers"][0];
            assert_eq!(pool["selector"], lines_only);
            assert_eq!(pool["strategy"]["type"], "leastPing");
            // The paired plain line is the way in before the first check and when none answers.
            assert_eq!(pool["fallbackTag"], "line-001");
            assert_eq!(config["policy"]["system"]["statsOutboundUplink"], true);
            // The statistics entrance and the privileged helper accept the graph unchanged.
            let mut counted = config.clone();
            crate::traffic_stats::configure(&mut counted).unwrap();
            assert_eq!(counted["policy"]["system"]["statsOutboundDownlink"], true);
            assert_eq!(counted["policy"]["system"]["statsInboundUplink"], true);
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            if tun {
                crate::helper::validate_owned_tun(&serde_json::to_vec(&counted).unwrap()).unwrap();
            }
        }
        assert_eq!(
            graph(&[], false, &NetworkSettings::default()).unwrap_err(),
            NO_LINES
        );
        // Everything a person can be shown about the entry is application text.
        for text in [NAME, NO_LINES, NO_CONFIG] {
            assert!(crate::preferences::known(text), "{text}");
        }
    }

    #[test]
    fn unpaired_names_fall_back_to_the_first_line_and_tags_never_share_a_prefix() {
        let lines: Vec<Profile> = (0..LIMIT)
            .map(|index| line(&format!("Node {index}"), "203.0.113.10", "tls"))
            .collect();
        let refs: Vec<Line> = lines.iter().enumerate().collect();
        let (config, names) = graph(&refs, false, &NetworkSettings::default()).unwrap();
        assert_eq!(config["routing"]["balancers"][0]["fallbackTag"], "line-000");
        assert_eq!(names.len(), LIMIT);
        for (index, (tag, _)) in names.iter().enumerate() {
            assert!(is_line(tag));
            assert!(
                names
                    .iter()
                    .enumerate()
                    .all(|(other, (name, _))| other == index || !name.starts_with(tag.as_str()))
            );
        }
        for other in ["line-1", "line-0000", "line-00a", "proxy", "auto-in", ""] {
            assert!(!is_line(other));
        }
    }

    #[test]
    fn a_vless_line_without_tls_or_encryption_stays_out_of_the_pool() {
        let bare = line("Bare", "203.0.113.30", "none");
        assert!(!sealed(&bare.outbound));
        assert!(fixture().iter().all(|line| sealed(&line.outbound)));
        // The same rule for settings written without the server list.
        let flat = |encryption: &str| json!({"protocol":"vless","settings":{"address":"203.0.113.31","port":443,"id":"00000000-0000-4000-8000-000000000001","encryption":encryption},"streamSettings":{"network":"raw","security":"none"}});
        assert!(sealed(&flat("mlkem768x25519plus.native.0rtt.EXAMPLEKEY")));
        assert!(!sealed(&flat("none")) && !sealed(&flat("")));
        assert!(!sealed(&json!({"protocol":"vless"})));
        // The rule is the core's rule for VLESS; other protocols are not judged here.
        assert!(sealed(&json!({"protocol":"vmess"})));

        // Beside one usable line it leaves no pool to make; beside two it is left out of theirs.
        let mut lines = vec![bare, line("A", "203.0.113.32", "tls")];
        assert!(entry("sub", "Group", &lines).is_none());
        lines.push(line("B", "203.0.113.33", "tls"));
        let made = entry("sub", "Group", &lines).unwrap();
        assert_eq!(made.outbound, lines[1].outbound);
        let mut store = Store {
            profiles: vec![made.clone()],
            selected: None,
            exit: None,
            mode: "socks".into(),
        };
        store.profiles.extend(lines);
        let pooled = members(&store, &made);
        let found: Vec<&str> = pooled
            .iter()
            .map(|line| line.summary.name.as_str())
            .collect();
        assert_eq!(found, ["A", "B"]);
        let pooled = numbered(&store, &made);
        let (config, _) = graph(&pooled, false, &NetworkSettings::default()).unwrap();
        assert_eq!(
            config["observatory"]["subjectSelector"],
            json!(["line-000", "line-001"])
        );
    }

    #[test]
    fn fragment_dialer_goes_to_lines_that_can_use_it_and_never_to_the_loopback() {
        let mut lines = fixture();
        lines[1].outbound["streamSettings"]["sockopt"]["dialerProxy"] = json!("direct");
        let refs: Vec<Line> = lines.iter().enumerate().collect();
        let settings = NetworkSettings {
            fragmentation: true,
            ..Default::default()
        };
        let (config, _) = graph(&refs, true, &settings).unwrap();
        let outbound = |tag: &str| {
            config["outbounds"]
                .as_array()
                .unwrap()
                .iter()
                .find(|outbound| outbound["tag"] == tag)
                .unwrap()
                .clone()
        };
        assert!(outbound("proxy").get("streamSettings").is_none());
        assert_eq!(outbound("fragment-out")["protocol"], "freedom");
        let dialer = |tag: &str| outbound(tag)["streamSettings"]["sockopt"]["dialerProxy"].clone();
        assert_eq!(dialer("line-000"), "fragment-out");
        // A line with a dialer of its own keeps it; a line without TLS has nothing to fragment.
        assert_eq!(dialer("line-001"), "direct");
        assert!(dialer("line-002").is_null());
        // A line with something else in that place is left to the core, which refuses it.
        for (field, odd) in [("sockopt", json!([])), ("streamSettings", json!("none"))] {
            let mut odd_line = fixture().remove(0);
            if field == "sockopt" {
                odd_line.outbound["streamSettings"]["sockopt"] = odd.clone();
            } else {
                odd_line.outbound["streamSettings"] = odd.clone();
            }
            let (config, _) = graph(&[(0, &odd_line)], false, &settings).unwrap();
            let made = config["outbounds"].as_array().unwrap();
            let made = made.iter().find(|out| out["tag"] == "line-000").unwrap();
            assert_eq!(made["streamSettings"], odd_line.outbound["streamSettings"]);
            let mut alone = build_config(odd_line.outbound.clone(), false);
            crate::network::apply(&mut alone, &settings);
            assert!(validate_transport_options(&odd_line.outbound, &settings).is_err());
        }
    }

    #[test]
    fn lines_that_are_left_out_keep_their_numbers_and_are_no_way_to_fall_back_to() {
        let mut lines: Vec<Profile> = ["A", "tcp-A", "B", "tcp-B"]
            .map(|name| line(name, "203.0.113.10", "tls"))
            .into();
        // The core refuses the first plain way in.
        let kept: Vec<Line> = lines
            .iter()
            .enumerate()
            .filter(|(at, _)| *at != 1)
            .collect();
        let (config, names) = graph(&kept, false, &NetworkSettings::default()).unwrap();
        let shown: Vec<_> = names
            .iter()
            .map(|(tag, name)| (tag.as_str(), name.as_str()))
            .collect();
        assert_eq!(
            shown,
            [("line-000", "A"), ("line-002", "B"), ("line-003", "tcp-B")]
        );
        let pool = &config["routing"]["balancers"][0];
        assert_eq!(
            pool["selector"],
            json!(["line-000", "line-002", "line-003"])
        );
        assert_eq!(pool["fallbackTag"], "line-003");
        lines.truncate(1);
        let (config, _) = graph(&[(7, &lines[0])], false, &NetworkSettings::default()).unwrap();
        assert_eq!(config["routing"]["balancers"][0]["fallbackTag"], "line-007");
    }

    #[test]
    fn dropped_lines_leave_the_checks_and_the_pool_on_the_lines_still_present() {
        let lines = fixture();
        let refs: Vec<Line> = lines.iter().enumerate().collect();
        let (mut config, _) = graph(&refs, false, &NetworkSettings::default()).unwrap();
        let untouched = config.clone();
        reconcile(&mut config).unwrap();
        assert_eq!(config, untouched);
        let remove = |config: &mut Value, tag: &str| {
            config["outbounds"]
                .as_array_mut()
                .unwrap()
                .retain(|outbound| outbound["tag"] != tag)
        };
        // Losing the fallback line moves the fallback to a line that is still there.
        remove(&mut config, "line-001");
        reconcile(&mut config).unwrap();
        let left = json!(["line-000", "line-002"]);
        assert_eq!(config["observatory"]["subjectSelector"], left);
        assert_eq!(config["routing"]["balancers"][0]["selector"], left);
        assert_eq!(config["routing"]["balancers"][0]["fallbackTag"], "line-000");
        remove(&mut config, "line-000");
        reconcile(&mut config).unwrap();
        assert_eq!(config["routing"]["balancers"][0]["fallbackTag"], "line-002");
        remove(&mut config, "line-002");
        assert_eq!(reconcile(&mut config).unwrap_err(), NO_LINES);
    }
}
