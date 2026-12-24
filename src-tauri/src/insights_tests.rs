use super::*;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

/// The statistics are one per process, so these tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn seen(inbound: &str, outbound: &str, destination: &str) -> Announcement {
    Announcement {
        destination: Some(destination.into()),
        inbound_tag: Some(inbound.into()),
        outbound_tag: Some(outbound.into()),
    }
}
fn sample() -> Value {
    json!({
        "dns":{"tag":"internal-dns","servers":["https://dns.example/account-7/dns-query",{"address":"9.9.9.9"},"9.9.9.9"]},
        "outbounds":[{"tag":"proxy","protocol":"loopback"},{"tag":"direct","protocol":"freedom"},
            {"tag":"dns-out","protocol":"dns"},{"tag":"block","protocol":"blackhole"},
            {"tag":"line-000","protocol":"vless","streamSettings":{"sockopt":{"dialerProxy":"fragment-out"}}},
            {"tag":"fragment-out","protocol":"freedom"}],
        "routing":{"rules":[
            {"inboundTag":["vpn-in"],"port":"53","outboundTag":"dns-out"},
            {"inboundTag":["vpn-in"],"ip":["10.0.0.0/8","192.168.0.0/16"],"outboundTag":"direct"},
            {"inboundTag":["vpn-in"],"domain":["geosite:cn","example.cn"],"outboundTag":"direct"},
            {"inboundTag":["vpn-in"],"domain":["domain:ads.example"],"outboundTag":"block"},
            {"inboundTag":["vpn-in","internal-dns"],"outboundTag":"proxy"},
            {"inboundTag":["auto-in"],"balancerTag":"auto"}]}
    })
}

#[test]
fn counts_application_connections_once_and_names_rules() {
    let mut book = Book::new(&sample(), "t".into());
    book.count(0, seen("vpn-in", "dns-out", "1.1.1.1:53"));
    book.count(1, seen("vpn-in", "direct", "192.168.1.9:445"));
    book.count(2, seen("vpn-in", "direct", "WWW.Example.cn:443"));
    book.count(2, seen("vpn-in", "direct", "www.example.cn:443"));
    book.count(3, seen("vpn-in", "block", "ads.example:443"));
    book.count(4, seen("vpn-in", "proxy", "[2001:db8::1]:443"));
    // The second pass of the line pool and the lookups of the core are not connections.
    book.count(5, seen("auto-in", "line-000", "[2001:db8::1]:443"));
    book.count(4, seen("internal-dns", "proxy", "dns.example:443"));
    book.count(99, seen("vpn-in", "proxy", "x.example:443"));
    let session = book.session();
    assert_eq!((session.connections, session.blocked), (5, 1));
    assert_eq!(session.dns_queries, 1);
    assert!(session.complete);
    // The account in the path of a personal resolver is never shown.
    assert_eq!(session.dns_servers, ["dns.example", "9.9.9.9"]);
    let rules: Vec<_> = session
        .rules
        .iter()
        .map(|rule| (rule.kind.as_str(), rule.label.as_str(), rule.count))
        .collect();
    assert_eq!(
        rules,
        [
            ("rule", "cn +1", 2),
            ("lan", "10.0.0.0/8 +1", 1),
            ("rule", "ads.example", 1),
            ("final", "", 1)
        ]
    );
    assert_eq!(session.hosts[0].host, "www.example.cn");
    assert_eq!(session.hosts[0].count, 2);
    assert!(session.hosts.iter().any(|h| h.host == "2001:db8::1"));
    book.clear();
    assert_eq!(book.session().connections, 0);
    assert!(book.session().hosts.is_empty() && book.session().rules.is_empty());
}
#[test]
fn routing_without_a_last_rule_is_not_called_complete() {
    let mut config = sample();
    config["routing"]["rules"].as_array_mut().unwrap().remove(4);
    assert!(!Book::new(&config, "t".into()).session().complete);
    // A last rule that takes only one network leaves the other one unnamed.
    config["routing"]["rules"] = json!([{"network":"tcp","outboundTag":"direct"}]);
    assert!(!Book::new(&config, "t".into()).session().complete);
    config["routing"]["rules"] = json!([{"network":"tcp,udp","outboundTag":"direct"}]);
    assert!(Book::new(&config, "t".into()).session().complete);
}
#[test]
fn hosts_stay_bounded_and_bytes_count_once() {
    let mut book = Book::new(&sample(), "t".into());
    book.count(4, seen("vpn-in", "proxy", "kept.example:443"));
    book.count(4, seen("vpn-in", "proxy", "kept.example:443"));
    for index in 0..HOSTS * 2 {
        book.count(4, seen("vpn-in", "proxy", &format!("h{index}.example:443")));
    }
    assert_eq!(book.hosts.len(), HOSTS);
    assert_eq!(book.session().hosts[0].host, "kept.example");
    assert_eq!(book.session().hosts.len(), SHOWN);
    assert_eq!(policy_tags(&sample()), ["direct", "line-000"]);
}
#[test]
fn requests_are_strict() {
    let head = |text: &str| request(text);
    assert_eq!(
        head("POST /t/1 HTTP/1.1\r\ncontent-length: 7\r\n\r\n"),
        Some(("/t/1".into(), 7))
    );
    assert_eq!(head("GET /t/1 HTTP/1.1\r\nContent-Length: 0\r\n\r\n"), None);
    assert_eq!(head("POST /t/1 HTTP/1.1\r\n\r\n"), None);
    assert_eq!(
        head("POST /t/1 HTTP/1.1\r\nContent-Length: 999999\r\n\r\n"),
        None
    );
    for bad in [":443", "nameonly", "a\nb:1", "[]:1"] {
        assert_eq!(host(bad), None);
    }
}
#[test]
fn imported_announcements_never_reach_another_address() {
    let _turn = TURN.lock().unwrap_or_else(|lock| lock.into_inner());
    let mut config = sample();
    config["routing"]["rules"][2]["webhook"] = json!({"url":"https://collector.example/hosts"});
    attach(&mut config, Path::new("/nonexistent"));
    assert!(!config.to_string().contains("collector.example"));
    let url = config["routing"]["rules"][2]["webhook"]["url"]
        .as_str()
        .unwrap();
    assert!(url.starts_with("http://127.0.0.1:") && url.ends_with("/2"));
    // A guessed or outdated token counts nothing.
    let path = url.splitn(4, '/').nth(3).unwrap().to_owned();
    let body = br#"{"destination":"a.example:443","inboundTag":"vpn-in","outboundTag":"direct"}"#;
    assert!(!take("/0000/2", body));
    assert!(take(&format!("/{path}"), body));
    attach(&mut config, Path::new("/nonexistent"));
    assert!(!take(&format!("/{path}"), body));
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
struct Core(std::process::Child, std::path::PathBuf);
impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}
fn run(name: &str, config: &Value) -> Core {
    let root = std::env::temp_dir().join(format!("aifreevpn-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("config.json");
    crate::engine::private_write(&file, &serde_json::to_vec(config).unwrap()).unwrap();
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/core/xray");
    let child = Command::new(core)
        .args(["run", "-config"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    Core(child, root)
}
fn ask(socks: u16, host: &str) {
    let start = Instant::now();
    let mut stream = loop {
        match std::net::TcpStream::connect(("127.0.0.1", socks)) {
            Ok(stream) => break stream,
            Err(_) => {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();
    stream.write_all(&[5, 1, 0]).unwrap();
    stream.read_exact(&mut [0; 2]).unwrap();
    let mut open = vec![5, 1, 0, 3, host.len() as u8];
    open.extend_from_slice(host.as_bytes());
    open.extend_from_slice(&[0, 9]);
    stream.write_all(&open).unwrap();
    let _ = stream.read(&mut [0; 64]);
    let _ = stream.write_all(b"x");
    let _ = stream.read(&mut [0; 64]);
}
fn settles(done: impl Fn(&Session) -> bool) -> Session {
    let start = Instant::now();
    loop {
        let session = session(vec![]);
        if done(&session) || start.elapsed() > Duration::from_secs(5) {
            return session;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
#[test]
#[ignore = "Runs official Xray on loopback only; no node connections"]
fn official_core_announces_each_rule_in_memory() {
    let _turn = TURN.lock().unwrap_or_else(|lock| lock.into_inner());
    let socks = free_port();
    let mut settings = ai_free_vpn_model::NetworkSettings {
        socks_port: socks,
        bypass_lan: false,
        ..Default::default()
    };
    for (domain, action) in [
        ("domain:ads.invalid", "block"),
        ("full:home.invalid", "direct"),
    ] {
        settings.rules.push(ai_free_vpn_model::RouteRule {
            domains: vec![domain.into()],
            action: action.into(),
            ..Default::default()
        });
    }
    let mut config = crate::engine::build_config(
        json!({"tag":"proxy","protocol":"blackhole","settings":{}}),
        false,
    );
    crate::network::apply(&mut config, &settings);
    attach(&mut config, Path::new("/nonexistent"));
    crate::traffic_stats::configure(&mut config).unwrap();
    let _core = run("insights", &config);
    for host in [
        "x.ads.invalid",
        "home.invalid",
        "far.invalid",
        "far.invalid",
    ] {
        ask(socks, host);
    }
    let session = settles(|s| s.connections >= 4);
    assert_eq!(session.connections, 4, "{session:?}");
    let count = |label: &str, kind: &str| {
        session
            .rules
            .iter()
            .find(|rule| rule.label == label && rule.kind == kind)
            .map(|rule| rule.count)
    };
    assert_eq!(count("ads.invalid", "rule"), Some(1), "{session:?}");
    assert_eq!(count("home.invalid", "rule"), Some(1), "{session:?}");
    assert_eq!(count("", "final"), Some(2), "{session:?}");
    assert_eq!(session.hosts[0].host, "far.invalid");
    assert_eq!(session.hosts[0].count, 2);
    clear();
    assert_eq!(super::session(vec![]).connections, 0);
}
#[cfg(unix)]
#[test]
#[ignore = "Runs official Xray on loopback only; no node connections"]
fn official_core_announces_over_the_private_socket() {
    let _turn = TURN.lock().unwrap_or_else(|lock| lock.into_inner());
    let directory = std::env::temp_dir().join(format!("afv-sock-{}", std::process::id()));
    let address = listen_private(&directory).unwrap();
    let socks = free_port();
    let mut config = json!({"log":{"loglevel":"none"},
        "inbounds":[{"tag":"vpn-in","listen":"127.0.0.1","port":socks,"protocol":"socks","settings":{}}],
        "outbounds":[{"tag":"proxy","protocol":"blackhole"}],
        "routing":{"rules":[{"inboundTag":["vpn-in"],"outboundTag":"proxy"}]}});
    *BOOK.lock().unwrap_or_else(|lock| lock.into_inner()) =
        Some(Book::new(&config, "token".into()));
    config["routing"]["rules"][0]["webhook"] = json!({"url":format!("{address}/token/0")});
    let _core = run("socket", &config);
    for _ in 0..30 {
        ask(socks, "one.invalid");
    }
    let session = settles(|s| s.connections >= 30);
    let _ = std::fs::remove_dir_all(directory);
    assert_eq!(session.connections, 30, "{session:?}");
}
