//! Automatic selection carried out by the bundled official core, from the links of a
//! subscription to the line that carries each connection. Servers, lines and destinations are
//! loopback fixtures; nothing leaves this computer and no system setting is touched.
use super::*;
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const ID: &str = "00000000-0000-4000-8000-000000000001";
const TICK: Duration = Duration::from_millis(20);
const UP: u8 = 0;
/// Connections are closed at once, open ones included.
const CLOSED: u8 = 1;
/// Connections are accepted and never answered.
const SILENT: u8 = 2;

/// The network in front of one line.
struct Gate {
    port: u16,
    state: Arc<AtomicU8>,
    delay: Arc<AtomicU64>,
    opened: Arc<AtomicUsize>,
}
impl Gate {
    fn new(server: u16, delay: u64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let gate = Self {
            port: listener.local_addr().unwrap().port(),
            state: Arc::new(AtomicU8::new(UP)),
            delay: Arc::new(AtomicU64::new(delay)),
            opened: Arc::new(AtomicUsize::new(0)),
        };
        let (state, delay, opened) = (gate.state.clone(), gate.delay.clone(), gate.opened.clone());
        std::thread::spawn(move || {
            for client in listener.incoming().flatten() {
                opened.fetch_add(1, Ordering::SeqCst);
                if state.load(Ordering::SeqCst) == CLOSED {
                    continue;
                }
                let (state, delay) = (state.clone(), delay.load(Ordering::SeqCst));
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(delay));
                    let Ok(line) = TcpStream::connect(("127.0.0.1", server)) else {
                        return;
                    };
                    let (from, to) = (line.try_clone().unwrap(), client.try_clone().unwrap());
                    let shared = state.clone();
                    std::thread::spawn(move || carry(from, to, &shared));
                    carry(client, line, &state);
                });
            }
        });
        gate
    }
    fn set(&self, state: u8) {
        self.state.store(state, Ordering::SeqCst);
    }
}
fn carry(mut from: TcpStream, mut to: TcpStream, state: &AtomicU8) {
    let mut chunk = [0; 16 * 1024];
    let _ = from.set_read_timeout(Some(TICK));
    loop {
        match state.load(Ordering::SeqCst) {
            CLOSED => break,
            SILENT => {
                std::thread::sleep(TICK);
                continue;
            }
            _ => {}
        }
        match from.read(&mut chunk) {
            Ok(0) => break,
            Ok(size) if to.write_all(&chunk[..size]).is_ok() => {}
            Err(error)
                if [io::ErrorKind::WouldBlock, io::ErrorKind::TimedOut].contains(&error.kind()) => {
            }
            _ => break,
        }
    }
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

/// A web and datagram destination that answers with its own name and keeps what it was asked.
struct Destination {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
}
impl Destination {
    fn new(name: &'static str) -> Self {
        let (tcp, udp) = loop {
            let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
            if let Ok(udp) = UdpSocket::bind(tcp.local_addr().unwrap()) {
                break (tcp, udp);
            }
        };
        let made = Self {
            port: tcp.local_addr().unwrap().port(),
            asked: Default::default(),
        };
        std::thread::spawn(move || {
            let mut packet = [0; 2048];
            while let Ok((_, from)) = udp.recv_from(&mut packet) {
                let _ = udp.send_to(name.as_bytes(), from);
            }
        });
        let asked = made.asked.clone();
        std::thread::spawn(move || {
            for stream in tcp.incoming().flatten() {
                let asked = asked.clone();
                std::thread::spawn(move || answer(stream, name, &asked));
            }
        });
        made
    }
    fn was_asked(&self, text: &str) -> bool {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .any(|head| head.contains(text))
    }
}
fn answer(mut stream: TcpStream, name: &str, asked: &Mutex<Vec<String>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let (mut head, mut byte) = (Vec::new(), [0]);
    while !head.ends_with(b"\r\n\r\n") {
        if !matches!(stream.read(&mut byte), Ok(1)) {
            return;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    asked.lock().unwrap().push(head.clone());
    if head.starts_with("GET /echo") {
        // The caller decides how long this one stays quiet.
        let _ = stream.set_read_timeout(None);
        while matches!(stream.read(&mut byte), Ok(1)) && stream.write_all(&byte).is_ok() {}
        return;
    }
    let mut body = name.as_bytes().to_vec();
    if head.starts_with("GET /bulk") {
        body.resize(256 * 1024, b' ');
    }
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(&body);
}

struct Core(Child);
impl Core {
    fn run(core: &Path, file: &Path, config: &Value) -> Self {
        private_write(file, &serde_json::to_vec(config).unwrap()).unwrap();
        Self(
            Command::new(core)
                .args(["run", "-config"])
                .arg(file)
                .env("XRAY_LOCATION_ASSET", core.parent().unwrap())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }
    fn listens(&mut self, port: u16) {
        let started = Instant::now();
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            assert!(self.0.try_wait().unwrap().is_none(), "core exited");
            assert!(started.elapsed() < Duration::from_secs(10));
            std::thread::sleep(TICK);
        }
    }
}
impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn core_path() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    root.join("artifacts/core/xray")
        .with_extension(std::env::consts::EXE_EXTENSION)
}
fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}
fn encryption_keys(core: &Path) -> (String, String) {
    let output = Command::new(core).arg("vlessenc").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("\"{name}\": \"")))
            .unwrap()
            .trim_end_matches(['"', ','])
            .to_owned()
    };
    (value("decryption"), value("encryption"))
}
fn ask(socks: u16, url: &str) -> Result<String, reqwest::Error> {
    reqwest::blocking::Client::builder()
        .no_proxy()
        .proxy(reqwest::Proxy::all(format!("socks5h://127.0.0.1:{socks}"))?)
        .timeout(Duration::from_millis(1500))
        .build()?
        .get(url)
        .send()?
        .text()
        .map(|text| text.trim().to_owned())
}
/// Waits until a new connection takes `line`, then requires the next ones to stay on it.
fn settles(socks: u16, url: &str, line: &str, within: Duration) {
    let started = Instant::now();
    while ask(socks, url).ok().as_deref() != Some(line) {
        assert!(started.elapsed() < within, "never moved to {line}");
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("{line} after {:.1}s", started.elapsed().as_secs_f64());
    for _ in 0..5 {
        assert_eq!(ask(socks, url).unwrap(), line);
    }
}
/// Opens the local SOCKS entrance and returns the port of its answer.
fn socks_open(stream: &mut TcpStream, command: u8, port: u16) -> u16 {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reply = [0; 10];
    stream.write_all(&[5, 1, 0]).unwrap();
    stream.read_exact(&mut reply[..2]).unwrap();
    assert_eq!(reply[..2], [5, 0]);
    let [high, low] = port.to_be_bytes();
    stream
        .write_all(&[5, command, 0, 1, 127, 0, 0, 1, high, low])
        .unwrap();
    stream.read_exact(&mut reply).unwrap();
    assert_eq!(reply[..4], [5, 0, 0, 1]);
    u16::from_be_bytes([reply[8], reply[9]])
}
fn datagram(socks: u16, port: u16) -> String {
    let mut control = TcpStream::connect(("127.0.0.1", socks)).unwrap();
    let relay = socks_open(&mut control, 3, 0);
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let [high, low] = port.to_be_bytes();
    socket
        .send_to(
            &[0, 0, 0, 1, 127, 0, 0, 1, high, low, b'?'],
            ("127.0.0.1", relay),
        )
        .unwrap();
    let mut packet = [0; 512];
    let size = socket.recv(&mut packet).unwrap();
    String::from_utf8_lossy(&packet[10..size]).into_owned()
}

fn offline_engine(name: &str) -> (Folder, Engine) {
    let folder =
        Folder(std::env::temp_dir().join(format!("aifreevpn-{name}-{}", std::process::id())));
    private_dir(&folder.0).unwrap();
    private_write(
        &folder.0.join("profiles.json"),
        br#"{"profiles":[],"selected":null,"mode":"socks"}"#,
    )
    .unwrap();
    let engine = Engine::new(PathBuf::new(), folder.0.clone()).unwrap();
    (folder, engine)
}
fn import(engine: &mut Engine, id: &str, links: &[String]) {
    let source = ai_free_vpn_parser::parse_offline(&links.join("\n")).unwrap();
    engine
        .import_subscription(&source.to_string(), "Fixture", id)
        .unwrap();
}
fn trojan(host: u8, name: &str) -> String {
    format!("trojan://placeholder@203.0.113.{host}:443?security=tls&sni=example.com#{name}")
}

#[test]
#[ignore = "Runs official Xray configuration checks only"]
fn official_core_connects_without_the_lines_it_refuses() {
    let (_folder, mut engine) = offline_engine("refused-lines");
    engine.core = core_path();
    import(
        &mut engine,
        "sub",
        &[
            "trojan://x@203.0.113.1:443?security=none#open".into(),
            trojan(2, "first"),
            "ss://YWVzLTI1Ni1jZmI6eA==@203.0.113.3:8388#retired".into(),
            "trojan://x@203.0.113.4:443?security=tls&allowInsecure=1&sni=example.com#lax".into(),
            trojan(5, "second"),
        ],
    );
    engine.select("sub-auto").unwrap();
    engine.prepare_start(0).unwrap();
    let names: Vec<&str> = engine.auto_lines.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(names, ["first", "second"]);
    // An interface that starts beside a running connection has the names from the store alone.
    let entry = engine.store.node("sub-auto").unwrap();
    let again = auto::names(&auto::numbered(&engine.store, entry));
    assert!(again.len() > 2 && engine.auto_lines.iter().all(|line| again.contains(line)));
    engine.probe_spec("sub-auto", free_port()).unwrap();
    engine.save_network(engine.network.clone()).unwrap();

    // The plain way in is chosen among the lines that are left.
    import(
        &mut engine,
        "pair",
        &[
            trojan(11, "NZL-AKL-A1"),
            "ss://YWVzLTI1Ni1jZmI6eA==@203.0.113.12:8388#tcp-NZL-AKL-A1".into(),
            trojan(13, "USA-IAD-A1"),
            trojan(14, "tcp-USA-IAD-A1"),
        ],
    );
    engine.select("pair-auto").unwrap();
    let (config, lines) = engine.route(false).unwrap();
    let fallback = &config["routing"]["balancers"][0]["fallbackTag"];
    let used = lines.iter().find(|(tag, _)| fallback == tag).unwrap();
    assert_eq!((lines.len(), used.1.as_str()), (3, "tcp-USA-IAD-A1"));

    // A malformed line is refused like any other, also with TLS fragments.
    let good = |host: u8| json!({"tag":format!("Good {host}"),"protocol":"trojan","settings":{"servers":[{"address":format!("203.0.113.{host}"),"port":443,"password":"x"}]},"streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.com"}}});
    let mut odd = good(23);
    odd["streamSettings"]["sockopt"] = json!([]);
    let source = json!({"outbounds":[good(21), odd, good(22)]}).to_string();
    engine
        .import_subscription(&source, "Fixture", "odd")
        .unwrap();
    engine.select("odd-auto").unwrap();
    for fragmentation in [false, true] {
        let mut settings = engine.network.clone();
        settings.fragmentation = fragmentation;
        engine.save_network(settings).unwrap();
        let (_, lines) = engine.route(false).unwrap();
        let names: Vec<&str> = lines.iter().map(|(_, name)| name.as_str()).collect();
        assert_eq!(names, ["Good 21", "Good 22"], "{fragmentation}");
    }
}

#[test]
#[ignore = "Runs official Xray configuration checks only"]
fn official_core_runs_with_the_routing_data_it_was_checked_with() {
    let (folder, mut engine) = offline_engine("routing-data");
    engine.core = core_path();
    import(&mut engine, "sub", &[trojan(1, "one")]);
    // Left behind by a rule that was used once, or whose data was never here.
    let former = folder.0.join("runtime/routing-data");
    fs::create_dir_all(&former).unwrap();
    engine.network.routing_mode = "bypass_cn".into();
    let start = engine.prepare_start(0).unwrap();
    assert_eq!(start.assets, core_path().parent().unwrap());
    assert!(start.assets.join("geosite.dat").is_file());
}

#[test]
fn a_lost_selection_stays_with_its_subscription_and_kept_lines_are_taken_back() {
    let (_folder, mut engine) = offline_engine("selection");
    import(&mut engine, "other", &[trojan(9, "other")]);
    let lines = [trojan(1, "one"), trojan(2, "two"), trojan(3, "three")];
    import(&mut engine, "sub", &lines);
    engine.select("sub-auto").unwrap();
    engine.rename("sub-auto", "Mine").unwrap();
    import(&mut engine, "sub", &lines);
    let named = |engine: &Engine, id: &str| {
        let found = engine.store.profiles.iter().find(|p| p.summary.id == id);
        found.map(|p| p.summary.name.clone())
    };
    assert_eq!(named(&engine, "sub-auto").as_deref(), Some("Mine"));

    // Kept lines are the same nodes when the source is added again.
    engine.detach_subscription("sub").unwrap();
    let selected = engine.store.selected.clone().unwrap();
    assert_eq!(named(&engine, &selected).as_deref(), Some("one"));
    import(&mut engine, "sub", &lines);
    assert_eq!(engine.store.profiles.len(), 1 + 4);

    // One line left: the automatic entry goes, the subscription stays selected.
    engine.select("sub-auto").unwrap();
    import(&mut engine, "sub", &lines[2..]);
    let selected = engine.store.selected.clone().unwrap();
    assert_eq!(named(&engine, &selected).as_deref(), Some("three"));
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "Runs official Xray configuration checks only"]
fn official_core_guarded_pool_leaves_out_lines_to_this_computer() {
    let (_folder, mut engine) = offline_engine("guarded-pool");
    engine.core = core_path();
    let notice = "trojan://x@127.0.0.1:443?security=tls&sni=example.com#notice".into();
    import(
        &mut engine,
        "sub",
        &[notice, trojan(1, "one"), trojan(2, "two")],
    );
    engine.store.mode = "tun".into();
    engine.network.kill_switch = true;
    engine.select("sub-auto").unwrap();
    engine.prepare_start(0).unwrap();
    let names: Vec<&str> = engine.auto_lines.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(names, ["one", "two"]);

    // The guard accepts a single node under the default settings as well.
    let line = engine
        .store
        .profiles
        .iter()
        .find(|p| p.summary.name == "one");
    let id = line.unwrap().summary.id.clone();
    engine.select(&id).unwrap();
    engine.prepare_start(0).unwrap();
}

#[test]
#[ignore = "Runs official Xray against loopback lines and destinations only"]
fn official_core_moves_new_connections_to_the_fastest_line_that_answers() {
    // The product pauses 75 seconds between checks of three lines. FREEVPN_CHECK_SECONDS runs
    // this test at another pace; the default only shortens the wait.
    let pace: u64 = std::env::var("FREEVPN_CHECK_SECONDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(1);
    // One pause between checks, the five seconds the core gives a silent line, and some slack.
    let within = Duration::from_secs(pace + 5 + 4);
    let core = core_path();
    let folder =
        Folder(std::env::temp_dir().join(format!("aifreevpn-auto-core-{}", std::process::id())));
    let root = &folder.0;
    private_dir(root).unwrap();

    // The fastest line is neither the first one nor the paired line used as the fallback.
    let names = ["NZL-AKL-A1", "tcp-NZL-AKL-A1", "USA-IAD-A1"];
    let reached = names.map(Destination::new);
    let direct = Destination::new("direct");
    let outside = Destination::new("outside");
    let (decryption, encryption) = encryption_keys(&core);
    let inbound: [u16; 3] = std::array::from_fn(|_| free_port());
    let each = |make: &dyn Fn(usize) -> Value| (0..3).map(make).collect::<Vec<_>>();
    let mut server = Core::run(
        &core,
        &root.join("server.json"),
        &json!({"log":{"loglevel":"none"},
            "inbounds":each(&|i| json!({"tag":format!("in-{i}"),"listen":"127.0.0.1","port":inbound[i],"protocol":"vless","settings":{"clients":[{"id":ID}],"decryption":decryption}})),
            "outbounds":each(&|i| json!({"tag":format!("out-{i}"),"protocol":"freedom","settings":{"redirect":format!("127.0.0.1:{}",reached[i].port),"finalRules":[{"action":"allow"}]}})),
            "routing":{"rules":each(&|i| json!({"type":"field","inboundTag":[format!("in-{i}")],"outboundTag":format!("out-{i}")}))}}),
    );
    inbound.iter().for_each(|port| server.listens(*port));
    let delays = [220, 420, 20];
    let gates: [Gate; 3] = std::array::from_fn(|i| Gate::new(inbound[i], delays[i]));

    // From here on the application does the work: read the links, make the entry, build the graph.
    private_write(
        &root.join("profiles.json"),
        br#"{"profiles":[],"selected":null,"mode":"socks"}"#,
    )
    .unwrap();
    let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
    engine.core = core.clone();
    let socks = free_port();
    let rule = |action: &str| ai_free_vpn_model::RouteRule {
        action: action.into(),
        ..Default::default()
    };
    engine.network = NetworkSettings {
        socks_port: socks,
        // Loopback destinations must take the lines here, so an escape would be seen.
        bypass_lan: false,
        rules: vec![
            ai_free_vpn_model::RouteRule {
                domains: vec!["full:blocked.invalid".into()],
                ..rule("block")
            },
            ai_free_vpn_model::RouteRule {
                port: direct.port.to_string(),
                ..rule("direct")
            },
        ],
        ..Default::default()
    };
    let links: Vec<String> = names
        .iter()
        .zip(&gates)
        .map(|(name, gate)| {
            format!(
                "vless://{ID}@127.0.0.1:{}?encryption={encryption}&security=none&type=tcp#{name}",
                gate.port
            )
        })
        .collect();
    let source = ai_free_vpn_parser::parse_offline(&links.join("\n")).unwrap();
    assert_eq!(
        engine
            .import_subscription(&source.to_string(), "Fixture", "sub")
            .unwrap(),
        3
    );
    engine.select("sub-auto").unwrap();
    let prepared = engine.prepare_start(0).unwrap();
    let mut config: Value = serde_json::from_slice(&fs::read(&prepared.path).unwrap()).unwrap();
    assert_eq!(config["observatory"]["probeInterval"], "75s");
    config["observatory"]["probeInterval"] = json!(format!("{pace}s"));
    // The same kind of request, answered by the destination behind each line.
    config["observatory"]["probeUrl"] = json!("http://check.invalid/__down?bytes=0");
    let mut client = Core::run(&core, &root.join("client.json"), &config);
    client.listens(socks);
    let url = format!("http://127.0.0.1:{}/", outside.port);

    settles(socks, &url, "USA-IAD-A1", within);
    assert_eq!(datagram(socks, outside.port), "USA-IAD-A1");

    // Routing rules decide before the pool does.
    assert_eq!(
        ask(socks, &format!("http://127.0.0.1:{}/", direct.port)).unwrap(),
        "direct"
    );
    assert!(ask(socks, "http://blocked.invalid/").is_err());

    // The label names the line that carried the traffic.
    let source = crate::traffic_stats::Source {
        port: engine.stats_port,
        generation: 1,
        state: "connected".into(),
        lines: engine.auto_lines.clone(),
        policies: engine.policies.clone(),
    };
    let label = |line: &str| {
        let before = crate::traffic_stats::line_totals(&source).unwrap();
        assert_eq!(ask(socks, &format!("{url}bulk")).unwrap(), line);
        std::thread::sleep(Duration::from_millis(200));
        let after = crate::traffic_stats::line_totals(&source).unwrap();
        crate::traffic_stats::active_line(&source.lines, &before, &after)
    };
    assert_eq!(label("USA-IAD-A1").as_deref(), Some("USA-IAD-A1"));

    // A slower answer moves new connections and leaves an open one where it is.
    let mut held = TcpStream::connect(("127.0.0.1", socks)).unwrap();
    socks_open(&mut held, 1, outside.port);
    held.write_all(b"GET /echo HTTP/1.1\r\n\r\n").unwrap();
    let mut echoes = |byte: u8| {
        held.write_all(&[byte]).unwrap();
        let mut back = [0];
        held.read_exact(&mut back).unwrap();
        assert_eq!(back, [byte]);
    };
    echoes(b'a');
    gates[2].delay.store(700, Ordering::SeqCst);
    settles(socks, &url, "NZL-AKL-A1", within);
    echoes(b'b');
    assert_eq!(label("NZL-AKL-A1").as_deref(), Some("NZL-AKL-A1"));
    gates[2].delay.store(delays[2], Ordering::SeqCst);
    settles(socks, &url, "USA-IAD-A1", within);

    // A line that stops answering is left, and so is the next one when it closes.
    gates[2].set(SILENT);
    settles(socks, &url, "NZL-AKL-A1", within);
    gates[0].set(CLOSED);
    settles(socks, &url, "tcp-NZL-AKL-A1", within);
    assert_eq!(datagram(socks, outside.port), "tcp-NZL-AKL-A1");

    // With every line gone a request fails. It neither circles in the core nor goes out directly.
    gates[1].set(CLOSED);
    std::thread::sleep(within);
    let opened = || -> usize {
        gates
            .iter()
            .map(|gate| gate.opened.load(Ordering::SeqCst))
            .sum()
    };
    let before = opened();
    assert!(ask(socks, &url).is_err());
    std::thread::sleep(Duration::from_secs(2));
    assert!(opened() - before < 60, "{} connections", opened() - before);
    assert!(client.0.try_wait().unwrap().is_none());

    // The first line to answer again is used, and the fastest one once it is back.
    gates[1].set(UP);
    settles(socks, &url, "tcp-NZL-AKL-A1", within);
    gates[2].set(UP);
    settles(socks, &url, "USA-IAD-A1", within);

    assert!(outside.asked.lock().unwrap().is_empty());
    assert!(
        reached
            .iter()
            .all(|line| !line.was_asked("blocked.invalid"))
    );
    assert!(reached.iter().all(|line| line.was_asked("check.invalid")));
}

/// The final exit on the same rig.
#[path = "exit_core_tests.rs"]
mod final_exit;
