//! The final exit carried out by the bundled official core, behind one node and behind an
//! automatic selection. Two server processes and every destination are loopback fixtures.
//!
//! The exit is stored under a name this computer could dial itself. That address is watched: a
//! connection there means the first hop was passed over. Only the first hop's own routing knows
//! the other way to the exit, one gate per line, so a gate also tells which line was used.
use super::*;

const EXIT: &str = "GBR-LHR-A1";
const NAMES: [&str; 3] = ["NZL-AKL-A1", "tcp-NZL-AKL-A1", "USA-IAD-A1"];

struct Rig {
    engine: Engine,
    core: PathBuf,
    socks: u16,
    url: String,
    /// In front of each line, dialled by this computer.
    lines: [Gate; 3],
    /// In front of the exit, dialled by the first hop for each line.
    ways: [Gate; 3],
    /// The exit's own address, dialled only by whoever skips the first hop.
    watched: Gate,
    /// Answers whatever the first hop is asked for besides the exit and the checks.
    alone: Destination,
    /// The address the application asks for.
    outside: Destination,
    behind: Destination,
    _servers: [Core; 2],
    folder: Folder,
}

fn rig(name: &str) -> Rig {
    let core = core_path();
    let folder =
        Folder(std::env::temp_dir().join(format!("aifreevpn-{name}-{}", std::process::id())));
    let root = folder.0.clone();
    private_dir(&root).unwrap();
    let [behind, alone, outside, check] =
        ["exit", "first hop alone", "outside", "check"].map(Destination::new);
    let (decryption, encryption) = encryption_keys(&core);
    let vless = |tag: String, port: u16| json!({"tag":tag,"listen":"127.0.0.1","port":port,"protocol":"vless","settings":{"clients":[{"id":ID}],"decryption":decryption}});
    let freedom = |tag: String, port: u16| json!({"tag":tag,"protocol":"freedom","settings":{"redirect":format!("127.0.0.1:{port}"),"finalRules":[{"action":"allow"}]}});

    let port = free_port();
    let watched = Gate::new(port, 0);
    let mut exit = Core::run(
        &core,
        &root.join("exit.json"),
        &json!({"log":{"loglevel":"none"},"inbounds":[vless("in".into(),port)],
            "outbounds":[freedom("out".into(),behind.port),freedom("itself".into(),watched.port)],
            "routing":{"rules":[{"type":"field","domain":["full:localhost"],"outboundTag":"itself"}]}}),
    );
    exit.listens(port);
    let ways: [Gate; 3] = std::array::from_fn(|_| Gate::new(port, 0));
    let inbound: [u16; 3] = std::array::from_fn(|_| free_port());
    let mut outbounds = vec![
        freedom("alone".into(), alone.port),
        freedom("check".into(), check.port),
    ];
    let mut rules =
        vec![json!({"type":"field","domain":["full:check.invalid"],"outboundTag":"check"})];
    for (index, way) in ways.iter().enumerate() {
        outbounds.push(freedom(format!("way-{index}"), way.port));
        rules.push(json!({"type":"field","inboundTag":[format!("in-{index}")],"domain":["full:localhost"],"port":watched.port,"outboundTag":format!("way-{index}")}));
    }
    let entrances: Vec<Value> = inbound
        .iter()
        .enumerate()
        .map(|(index, port)| vless(format!("in-{index}"), *port))
        .collect();
    let mut hop = Core::run(
        &core,
        &root.join("hop.json"),
        &json!({"log":{"loglevel":"none"},"inbounds":entrances,"outbounds":outbounds,"routing":{"rules":rules}}),
    );
    inbound.iter().for_each(|port| hop.listens(*port));
    let delays = [220, 420, 20];
    let lines: [Gate; 3] = std::array::from_fn(|index| Gate::new(inbound[index], delays[index]));

    private_write(
        &root.join("profiles.json"),
        br#"{"profiles":[],"selected":null,"mode":"socks"}"#,
    )
    .unwrap();
    let mut engine = Engine::new(PathBuf::new(), root).unwrap();
    engine.core = core.clone();
    let socks = free_port();
    engine.network = NetworkSettings {
        socks_port: socks,
        // Loopback destinations must take the chain here, so an escape would be seen.
        bypass_lan: false,
        ..Default::default()
    };
    let link = |host: &str, port: u16, name: &str| {
        format!("vless://{ID}@{host}:{port}?encryption={encryption}&security=none&type=tcp#{name}")
    };
    let mut links: Vec<String> = NAMES
        .iter()
        .zip(&lines)
        .map(|(name, gate)| link("127.0.0.1", gate.port, name))
        .collect();
    links.push(link("localhost", watched.port, EXIT));
    import(&mut engine, "sub", &links);
    let url = format!("http://127.0.0.1:{}/", outside.port);
    Rig {
        engine,
        core,
        socks,
        url,
        lines,
        ways,
        watched,
        alone,
        outside,
        behind,
        _servers: [exit, hop],
        folder,
    }
}

impl Rig {
    fn id(&self, name: &str) -> String {
        let mut nodes = self.engine.store.profiles.iter();
        let node = nodes.find(|p| p.summary.name == name).unwrap();
        node.summary.id.clone()
    }
    fn prepared(&mut self) -> Value {
        let prepared = self.engine.prepare_start(0).unwrap();
        serde_json::from_slice(&fs::read(&prepared.path).unwrap()).unwrap()
    }
    fn run(&self, config: &Value) -> Core {
        let mut client = Core::run(&self.core, &self.folder.0.join("client.json"), config);
        client.listens(self.socks);
        client
    }
    fn ask(&self) -> Result<String, reqwest::Error> {
        ask(self.socks, &self.url)
    }
    /// Connections opened to each line, to the exit by way of each line, and past the first hop.
    fn opened(&self) -> ([usize; 3], [usize; 3], usize) {
        let count = |gate: &Gate| gate.opened.load(Ordering::SeqCst);
        (
            std::array::from_fn(|index| count(&self.lines[index])),
            std::array::from_fn(|index| count(&self.ways[index])),
            count(&self.watched),
        )
    }
    /// The line that brought one more request to the exit.
    fn way(&self) -> Option<usize> {
        let before = self.opened().1;
        let answer = self.ask().ok()?;
        assert_eq!(answer, "exit");
        let after = self.opened().1;
        (0..3).find(|index| after[*index] > before[*index])
    }
    /// Waits until new connections take `line`, then requires the next ones to stay on it.
    fn settles(&self, line: usize, within: Duration) {
        let started = Instant::now();
        while self.way() != Some(line) {
            assert!(started.elapsed() < within, "never moved to line {line}");
            std::thread::sleep(Duration::from_millis(100));
        }
        eprintln!(
            "{} leads to the exit after {:.1}s",
            NAMES[line],
            started.elapsed().as_secs_f64()
        );
        for _ in 0..4 {
            assert_eq!(self.way(), Some(line));
        }
    }
    /// Bytes per outbound since the core started.
    fn totals(&self) -> std::collections::HashMap<String, u64> {
        let named = [
            "proxy",
            exit::HOP,
            "direct",
            "line-000",
            "line-001",
            "line-002",
        ];
        let source = crate::traffic_stats::Source {
            lines: named.map(|tag| (tag.into(), tag.into())).into(),
            ..self.source()
        };
        crate::traffic_stats::line_totals(&source).unwrap()
    }
    fn source(&self) -> crate::traffic_stats::Source {
        crate::traffic_stats::Source {
            port: self.engine.stats_port,
            generation: 1,
            state: "connected".into(),
            lines: self.engine.auto_lines.clone(),
            policies: self.engine.policies.clone(),
        }
    }
    /// Moves four bulk answers and returns what they added to each outbound.
    fn moved(&self) -> std::collections::HashMap<String, u64> {
        let before = self.totals();
        for _ in 0..4 {
            assert_eq!(
                ask(self.socks, &format!("{}bulk", self.url)).unwrap(),
                "exit"
            );
        }
        std::thread::sleep(Duration::from_millis(300));
        let mut after = self.totals();
        after.retain(|tag, total| {
            *total -= before.get(tag).copied().unwrap_or(0);
            *total > 0
        });
        after
    }
    /// Nothing left through the first hop alone, nothing past it, nothing directly.
    fn assert_no_escape(&self, watched: usize) {
        assert!(self.alone.asked.lock().unwrap().is_empty());
        assert!(self.outside.asked.lock().unwrap().is_empty());
        assert_eq!(self.opened().2, watched);
    }
}
/// Connections of applications the core has announced, and the names they asked for.
fn announced() -> (u64, Vec<String>) {
    std::thread::sleep(Duration::from_millis(300));
    let session = crate::insights::session(vec![]);
    let rules: u64 = session.rules.iter().map(|rule| rule.count).sum();
    assert_eq!(rules, session.connections);
    let hosts = session.hosts.into_iter().map(|used| used.host).collect();
    (session.connections, hosts)
}
const BULK: u64 = 4 * 256 * 1024;

#[test]
#[ignore = "Runs official Xray against loopback servers and destinations only"]
fn official_core_reaches_the_final_exit_only_through_the_selected_node() {
    let mut rig = rig("exit-plain");
    let (near, far) = (rig.id(NAMES[0]), rig.id(EXIT));
    rig.engine.select(&near).unwrap();
    rig.engine.set_final_exit(Some(&far)).unwrap();
    let config = rig.prepared();
    // The exit stands where every rule points. Its name is left for the first hop to look up.
    let outbounds = config["outbounds"].as_array().unwrap();
    assert_eq!(outbounds[0]["tag"], "proxy");
    assert_eq!(outbounds[0]["settings"]["address"], "localhost");
    assert_eq!(
        outbounds[0]["streamSettings"]["sockopt"],
        json!({"dialerProxy":exit::HOP})
    );
    assert_eq!(outbounds[1]["settings"]["port"], rig.lines[0].port);
    let mut client = rig.run(&config);

    // One request is one connection to the node and one from there to the exit; it is announced
    // once, under the name the application asked for.
    let (before, seen) = (rig.opened(), announced().0);
    for _ in 0..5 {
        assert_eq!(rig.ask().unwrap(), "exit");
    }
    let after = rig.opened();
    assert_eq!(after.0[0] - before.0[0], 5);
    assert_eq!(after.1, [before.1[0] + 5, 0, 0]);
    let (now, hosts) = announced();
    assert_eq!(now - seen, 5);
    assert_eq!(hosts, ["127.0.0.1"]);
    assert_eq!(datagram(rig.socks, rig.outside.port), "exit");

    // Both hops carry the bytes; they are shown once.
    let moved = rig.moved();
    assert!(
        moved["proxy"] >= BULK && moved["proxy"] < BULK * 11 / 10,
        "{moved:?}"
    );
    assert!(moved[exit::HOP] >= moved["proxy"]);
    assert_eq!(rig.engine.policies, ["proxy", "direct"]);

    // Either hop missing: the request fails, at once or by its own timeout.
    for state in [CLOSED, SILENT] {
        rig.ways[0].set(state);
        assert!(rig.ask().is_err());
        rig.ways[0].set(UP);
        assert_eq!(rig.ask().unwrap(), "exit");
        rig.lines[0].set(state);
        assert!(rig.ask().is_err());
        rig.lines[0].set(UP);
        assert_eq!(rig.ask().unwrap(), "exit");
    }
    assert!(client.0.try_wait().unwrap().is_none());
    rig.assert_no_escape(before.2);
}

#[test]
#[ignore = "Runs official Xray against loopback servers and destinations only"]
fn official_core_uses_the_exit_directly_when_it_is_the_selected_node() {
    let mut rig = rig("exit-itself");
    let far = rig.id(EXIT);
    rig.engine.select(&far).unwrap();
    rig.engine.set_final_exit(Some(&far)).unwrap();
    let config = rig.prepared();
    assert!(!config["outbounds"].to_string().contains(exit::HOP));
    let client = rig.run(&config);
    let before = rig.opened().2;
    assert_eq!(rig.ask().unwrap(), "exit");
    assert_eq!(rig.opened().2 - before, 1);
    drop(client);

    // Behind itself the node answers the same request with twice the connections.
    let mut doubled = config.clone();
    let node = rig.engine.store.node(&far).unwrap();
    exit::append(&mut doubled, node).unwrap();
    let client = rig.run(&doubled);
    let before = rig.opened().2;
    assert_eq!(rig.ask().unwrap(), "exit");
    assert_eq!(rig.opened().2 - before, 2);
    drop(client);
    assert!(rig.behind.asked.lock().unwrap().len() >= 2);

    // The same node from another source is still the same node.
    let mut twin = rig.engine.store.node(&far).unwrap().clone();
    twin.summary.id = "twin".into();
    twin.subscription_id = None;
    rig.engine.store.profiles.push(twin);
    rig.engine.select("twin").unwrap();
    assert!(!rig.prepared()["outbounds"].to_string().contains(exit::HOP));
}

#[test]
#[ignore = "Runs official Xray against loopback servers and destinations only"]
fn official_core_moves_the_way_to_the_exit_with_the_automatic_selection() {
    let mut rig = rig("exit-pool");
    let far = rig.id(EXIT);
    rig.engine.select("sub-auto").unwrap();
    rig.engine.set_final_exit(Some(&far)).unwrap();
    let mut config = rig.prepared();
    // The exit belongs to the same subscription and is no way to itself.
    let names: Vec<&str> = rig
        .engine
        .auto_lines
        .iter()
        .map(|(_, n)| n.as_str())
        .collect();
    assert_eq!(names, NAMES);
    config["observatory"]["probeInterval"] = json!("1s");
    config["observatory"]["probeUrl"] = json!("http://check.invalid/__down?bytes=0");
    let mut client = rig.run(&config);
    let within = Duration::from_secs(1 + 5 + 4);
    let watched = rig.opened().2;

    rig.settles(2, within);
    assert_eq!(datagram(rig.socks, rig.outside.port), "exit");
    // The second pass through the pool is no connection of an application.
    let seen = announced().0;
    for _ in 0..5 {
        assert_eq!(rig.ask().unwrap(), "exit");
    }
    let (now, hosts) = announced();
    assert_eq!(now - seen, 5);
    assert_eq!(hosts, ["127.0.0.1"]);

    // The bytes are shown once, under the exit, and the line in use is still known.
    let before = crate::traffic_stats::line_totals(&rig.source()).unwrap();
    let moved = rig.moved();
    let after = crate::traffic_stats::line_totals(&rig.source()).unwrap();
    assert!(
        moved["proxy"] >= BULK && moved["proxy"] < BULK * 11 / 10,
        "{moved:?}"
    );
    assert!(moved["line-002"] >= moved["proxy"]);
    assert_eq!(rig.engine.policies, ["proxy", "direct"]);
    assert_eq!(
        crate::traffic_stats::active_line(&rig.engine.auto_lines, &before, &after).as_deref(),
        Some(NAMES[2])
    );

    // A line that goes silent or closes is left; the exit stays the same.
    rig.lines[2].set(SILENT);
    rig.settles(0, within);
    rig.lines[0].set(CLOSED);
    rig.settles(1, within);
    rig.lines[0].set(UP);
    rig.lines[2].set(UP);
    rig.settles(2, within);

    // Without the exit no line answers in its place, however healthy the lines are.
    rig.ways.iter().for_each(|way| way.set(CLOSED));
    assert!(rig.ask().is_err());
    rig.ways.iter().for_each(|way| way.set(UP));
    assert_eq!(rig.ask().unwrap(), "exit");

    // Without any line a request fails. It neither circles in the core nor finds another way.
    rig.lines.iter().for_each(|line| line.set(CLOSED));
    std::thread::sleep(within);
    let opened = || rig.opened().0.iter().sum::<usize>();
    let before = opened();
    assert!(rig.ask().is_err());
    std::thread::sleep(Duration::from_secs(2));
    assert!(opened() - before < 60, "{} connections", opened() - before);
    assert!(client.0.try_wait().unwrap().is_none());
    rig.lines.iter().for_each(|line| line.set(UP));
    rig.settles(2, within);
    rig.assert_no_escape(watched);
}

#[test]
#[ignore = "Runs official Xray configuration checks only"]
fn official_xray_accepts_the_final_exit_in_every_mode() {
    let (_folder, mut engine) = offline_engine("exit-modes");
    engine.core = core_path();
    let key = "i3hKV_lR2H01gNw7n4eaPS7zO33usyM5gyZI1W9ZU3o";
    let host = "exit.example.com:443";
    let vless = |rest: &str| format!("vless://{ID}@{host}?encryption=none&{rest}");
    let split = "extra=%7B%22downloadSettings%22%3A%7B%22address%22%3A%22down.example.com%22%2C%22port%22%3A443%2C%22network%22%3A%22xhttp%22%2C%22security%22%3A%22tls%22%2C%22tlsSettings%22%3A%7B%22serverName%22%3A%22down.example.com%22%7D%2C%22xhttpSettings%22%3A%7B%22path%22%3A%22%2Fx%22%7D%7D%7D";
    let exits = [
        vless(&format!("type=tcp&security=reality&sni=www.example.com&fp=chrome&pbk={key}&sid=0123abcd&flow=xtls-rprx-vision#reality")),
        vless("type=tcp&security=tls&sni=www.example.com&flow=xtls-rprx-vision#tls"),
        vless("type=xhttp&security=tls&alpn=h2&path=%2Fx#h2"),
        vless("type=xhttp&security=tls&alpn=h3&path=%2Fx&mode=packet-up#h3"),
        vless(&format!("type=xhttp&security=tls&path=%2Fx&{split}#split")),
        vless("type=ws&security=tls&path=%2Fw#ws"),
        vless("type=httpupgrade&security=tls&path=%2Fw#upgrade"),
        vless("type=grpc&security=tls&serviceName=g#grpc"),
        vless("type=tcp&security=tls&echConfigList=https%3A%2F%2F192.0.2.53%2Fdns-query#ech"),
        format!("trojan://placeholder@{host}?security=tls#trojan"),
        "ss://MjAyMi1ibGFrZTMtYWVzLTEyOC1nY206QUFFQ0F3UUZCZ2NJQ1FvTERBME9Edz09@exit.example.com:8388#ss".into(),
        "vmess://eyJ2IjoiMiIsInBzIjoidm1lc3MiLCJhZGQiOiJleGl0LmV4YW1wbGUuY29tIiwicG9ydCI6IjQ0MyIsImlkIjoiMDAwMDAwMDAtMDAwMC00MDAwLTgwMDAtMDAwMDAwMDAwMDAxIiwiYWlkIjoiMCIsIm5ldCI6InRjcCIsInRscyI6InRscyJ9".into(),
        "socks5://u:p@exit.example.com:1080#socks".into(),
        "https://u:p@exit.example.com:8443#https".into(),
    ];
    import(&mut engine, "far", &exits);
    let line = |host: u8, name: &str| {
        format!(
            "vless://{ID}@203.0.113.{host}:443?encryption=none&type=tcp&security=reality&sni=www.example.com&fp=chrome&pbk={key}&sid=0123abcd&flow=xtls-rprx-vision#{name}"
        )
    };
    import(&mut engine, "sub", &[line(1, "one"), line(2, "two")]);
    let id = |engine: &Engine, name: &str| {
        let mut nodes = engine.store.profiles.iter();
        let node = nodes.find(|p| p.summary.name == name).unwrap();
        node.summary.id.clone()
    };
    let far: Vec<String> = engine
        .store
        .profiles
        .iter()
        .filter(|p| p.subscription_id.as_deref() == Some("far") && !p.summary.automatic)
        .map(|p| p.summary.name.clone())
        .collect();
    assert_eq!(far.len(), exits.len());
    let mut checked = 0;
    for near in [id(&engine, "one"), "sub-auto".into()] {
        engine.select(&near).unwrap();
        for name in &far {
            // The core judges the chain when it is chosen.
            let far = id(&engine, name);
            engine
                .set_final_exit(Some(&far))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            for (tun, fragmentation) in [(false, true), (true, false), (true, true)] {
                engine.network.fragmentation = fragmentation;
                let (mut config, _) = engine.route(tun).unwrap();
                exit::keep_order(&mut config);
                crate::traffic_stats::configure(&mut config).unwrap();
                assert!(
                    !serde_json::to_string(&config["outbounds"][0])
                        .unwrap()
                        .contains("fragment-out")
                );
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                if tun {
                    crate::helper::validate_owned_tun(&serde_json::to_vec(&config).unwrap())
                        .unwrap();
                }
                engine.validate_value(&config).unwrap_or_else(|error| {
                    panic!("{name} tun={tun} fragmentation={fragmentation}: {error}")
                });
                checked += 1;
            }
            engine.network.fragmentation = false;
        }
    }
    eprintln!("{checked} chains accepted");
}
