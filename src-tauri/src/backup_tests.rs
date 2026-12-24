use super::*;
use crate::engine::{Engine, private_dir};
use serde_json::json;
use std::{fs, path::PathBuf, sync::Arc};

const SECRET: &str = "synthetic-node-secret";
const ADDRESS: &str = "https://provider.example.invalid/sub?token=synthetic-token";

struct Device {
    root: PathBuf,
    engine: Arc<Mutex<Engine>>,
}
impl Device {
    fn new(name: &str) -> Self {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "freevpn-backup-{name}-{}-{count}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        private_dir(&root).unwrap();
        let engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        Self {
            root,
            engine: Arc::new(Mutex::new(engine)),
        }
    }
    fn files(&self) -> Vec<Option<Vec<u8>>> {
        [
            "profiles.json",
            "sources.json",
            "network.json",
            "routing-presets.json",
            "preferences.json",
            "virtual-device.json",
        ]
        .iter()
        .map(|file| fs::read(self.root.join(file)).ok())
        .collect()
    }
    /// The same installation after a restart.
    fn reopened(&self) -> (Value, NetworkSettings) {
        let engine = Engine::new(PathBuf::new(), self.root.clone()).unwrap();
        engine.stored_state().unwrap()
    }
}
impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn trojan(name: &str, host: u8) -> Value {
    json!({"tag":name,"protocol":"trojan","settings":{"servers":[{"address":format!("203.0.113.{host}"),"port":443,"password":SECRET}]},"streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid"}}})
}
fn network() -> NetworkSettings {
    NetworkSettings {
        dns_server: "9.9.9.9".into(),
        auto_reconnect: true,
        rules: vec![ai_free_vpn_model::RouteRule {
            name: "Mine".into(),
            domains: vec!["full:own.invalid".into()],
            action: "direct".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}
/// What a used installation holds, in the stored form.
fn content() -> Content {
    let device = Device::new("source");
    let mut engine = device.engine.lock().unwrap();
    let nodes = json!({"outbounds":[trojan("One",1),trojan("Two",2),trojan("Three",3)]});
    engine
        .import_subscription(&nodes.to_string(), "Group", "sub")
        .unwrap();
    engine.import(&trojan("Own", 9).to_string(), "Own").unwrap();
    engine.select("sub-auto").unwrap();
    let (nodes, _) = engine.stored_state().unwrap();
    let source = json!({"url":ADDRESS,"custom_name":true,"summary":{"id":"sub","name":"Group","count":3,"lastUpdated":100,"error":null,"traffic":{"upload":null,"download":null,"total":null,"expire":null},"updateIntervalHours":null,"cadence":"weekly"}});
    Content {
        created: 1_800_000_000,
        app: env!("CARGO_PKG_VERSION").into(),
        platform: "macos".into(),
        nodes,
        subscriptions: json!({"sources":[source]}),
        network: network(),
        presets: vec![],
        language: Some("zh-CN".into()),
        theme: Some("light".into()),
        virtual_device: Some(VirtualProfile::default()),
    }
}

#[test]
fn only_the_password_opens_a_file_and_no_part_of_it_can_be_changed() {
    let content = content();
    let file = seal(&content, "correct horse").unwrap();
    for text in [
        SECRET,
        "synthetic-token",
        "203.0.113",
        "Group",
        "correct horse",
    ] {
        assert!(!file.contains(text), "{text}");
    }
    assert!(is_backup(&file) && !is_backup("vless://x") && !is_backup("{\"outbounds\":[]}"));
    let envelope = recognised(&file).unwrap();
    let opened = unseal(&envelope, "correct horse").unwrap();
    assert_eq!(opened.nodes, content.nodes);
    assert_eq!(opened.network, content.network);
    assert_eq!(
        summary(&opened),
        Summary {
            created: 1_800_000_000,
            app: env!("CARGO_PKG_VERSION").into(),
            platform: "macos".into(),
            nodes: 4,
            left_out: 0,
            waiting: 0,
            subscriptions: 1,
            rules: 1,
            presets: 0,
        }
    );
    let refused = |envelope: &Envelope| unseal(envelope, "correct horse").err().unwrap();
    assert_eq!(unseal(&envelope, "correct horsE").err().unwrap(), LOCKED);
    // Two files with the same content share nothing.
    let again = recognised(&seal(&content, "correct horse").unwrap()).unwrap();
    assert_ne!(again.kdf.salt, envelope.kdf.salt);
    assert_ne!(again.data, envelope.data);

    let changes: [(&str, fn(&mut Envelope)); 5] = [
        (LOCKED, |e| e.kdf.memory = 32 * 1024),
        (LOCKED, |e| e.kdf.passes = 4),
        (LOCKED, |e| e.nonce = STANDARD.encode([0; 12])),
        (LOCKED, |e| e.data.truncate(e.data.len() - 4)),
        (LOCKED, |e| e.data.insert_str(0, "AAAA")),
    ];
    for (index, (message, change)) in changes.into_iter().enumerate() {
        let mut altered = envelope.clone();
        change(&mut altered);
        assert_eq!(refused(&altered), message, "{index}");
    }
    // Work no device should be asked to do is refused before it starts.
    let started = std::time::Instant::now();
    for change in [
        |k: &mut Kdf| k.memory = 4 * 1024 * 1024,
        |k: &mut Kdf| k.memory = 8,
        |k: &mut Kdf| k.passes = 1_000_000,
        |k: &mut Kdf| k.lanes = 64,
        |k: &mut Kdf| k.name = "md5".into(),
    ] {
        let mut hostile = envelope.clone();
        change(&mut hostile.kdf);
        assert_eq!(refused(&hostile), NEWER);
    }
    assert!(started.elapsed() < std::time::Duration::from_millis(200));
}

#[test]
fn other_files_are_told_apart_before_a_password_is_asked_for() {
    let mut value: Value = serde_json::from_str(&seal(&content(), "password").unwrap()).unwrap();
    for foreign in [
        "",
        "text",
        "{}",
        "[]",
        r#"{"format":"onexray-backup","version":1}"#,
    ] {
        assert_eq!(recognised(foreign).err().unwrap(), FOREIGN, "{foreign}");
    }
    value["version"] = json!(2);
    assert_eq!(recognised(&value.to_string()).err().unwrap(), NEWER);
    value["version"] = json!(1);
    value.as_object_mut().unwrap().remove("data");
    assert!(recognised(&value.to_string()).is_err());
    for text in [FOREIGN, NEWER, LOCKED, DAMAGED] {
        assert!(crate::preferences::known(text), "{text}");
    }
}

#[test]
fn a_restored_backup_replaces_everything_and_survives_a_restart() {
    let content = content();
    let device = Device::new("target");
    device
        .engine
        .lock()
        .unwrap()
        .import(&trojan("Former", 77).to_string(), "Former")
        .unwrap();
    let restored = apply(&device.root, &device.engine, content.clone()).unwrap();
    assert_eq!((restored.left_out, restored.waiting), (0, 0));
    assert_eq!(restored.theme.as_deref(), Some("light"));
    assert_eq!(restored.language.as_deref(), Some("zh-CN"));
    let names: Vec<&str> = restored
        .snapshot
        .profiles
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["自动选线", "One", "Two", "Three", "Own"]);
    assert_eq!(restored.snapshot.selected_id.as_deref(), Some("sub-auto"));
    assert_eq!(restored.snapshot.network, content.network);
    let (nodes, network) = device.reopened();
    assert_eq!(
        (nodes, network),
        (content.nodes.clone(), content.network.clone())
    );
    let sources = crate::subscriptions::list(&device.root).unwrap();
    assert_eq!((sources.len(), sources[0].count), (1, 3));
    // A backup of the restored installation holds the same again.
    let again = collect(&device.root, &device.engine).unwrap();
    assert_eq!(again.nodes, content.nodes);
    assert_eq!(again.subscriptions["sources"][0]["url"], ADDRESS);
    assert_eq!(again.virtual_device, content.virtual_device);
    // Nothing readable reaches the disk.
    for file in ["profiles.json", "sources.json", "network.json"] {
        let bytes = fs::read(device.root.join(file)).unwrap();
        for text in [SECRET, "synthetic-token", "9.9.9.9"] {
            assert!(!bytes.windows(text.len()).any(|w| w == text.as_bytes()));
        }
    }
}

#[test]
fn a_backup_that_cannot_be_used_or_written_leaves_every_file_as_it_was() {
    let device = Device::new("refused");
    let mut engine = device.engine.lock().unwrap();
    engine
        .import(&trojan("Former", 77).to_string(), "Former")
        .unwrap();
    engine.save_network(network()).unwrap_err(); // The core that judges settings is not here.
    let (nodes, _) = engine.stored_state().unwrap();
    drop(engine);
    let before = device.files();
    let changes: [fn(&mut Content); 7] = [
        |c| c.nodes = json!("text"),
        |c| c.nodes["mode"] = json!("bridge"),
        |c| c.nodes["profiles"][1]["summary"]["id"] = json!(""),
        |c| c.subscriptions["sources"][0]["url"] = json!("file:///etc/passwd"),
        |c| c.network.mtu = 1,
        |c| c.language = Some("xx".into()),
        |c| c.virtual_device.as_mut().unwrap().latitude = 200.,
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let mut bad = content();
        change(&mut bad);
        assert!(apply(&device.root, &device.engine, bad).is_err(), "{index}");
        assert_eq!(device.files(), before, "{index}");
    }
    // A write that fails in the middle is undone, on disk and in memory.
    fs::create_dir(device.root.join("virtual-device.json")).unwrap();
    assert!(apply(&device.root, &device.engine, content()).is_err());
    fs::remove_dir(device.root.join("virtual-device.json")).unwrap();
    let after = device.engine.lock().unwrap().stored_state().unwrap();
    assert_eq!(after.0, nodes);
    assert_eq!(device.reopened().0, nodes);
}

/// What older versions stored has to survive the way through a file as well.
#[test]
fn doubled_lines_and_rules_of_older_versions_are_restored() {
    let mut old = content();
    let lines = old.nodes["profiles"].as_array().unwrap().len();
    // Up to 0.1.18: the source was removed without its nodes and then added again.
    let mut kept = old.nodes["profiles"][1].clone();
    kept["subscription_id"] = Value::Null;
    // Renaming, editing and connecting always took the first of the two.
    kept["summary"]["name"] = json!("Home");
    old.nodes["profiles"]
        .as_array_mut()
        .unwrap()
        .insert(0, kept);
    // Up to 0.1.17: two names in one entry, and an address in place of a name.
    old.network.rules.push(ai_free_vpn_model::RouteRule {
        domains: vec![
            "a.example,b.example".into(),
            "full:https://a.example/".into(),
        ],
        ..Default::default()
    });
    old.presets = vec![
        serde_json::from_value(json!({"name":"Old","rules":old.network.rules,"routingMode":"custom","bypassLan":true,"domainStrategy":"AsIs"})).unwrap(),
    ];
    let device = Device::new("older");
    let shown = preview(&device.root, &old).unwrap();
    assert_eq!((shown.nodes, shown.left_out), (lines - 1, 0));
    let restored = apply(&device.root, &device.engine, old.clone()).unwrap();
    assert_eq!(restored.left_out, 0);
    let (nodes, network) = device.reopened();
    let nodes = nodes["profiles"].as_array().unwrap();
    assert_eq!(nodes.len(), lines);
    let id = &old.nodes["profiles"][0]["summary"]["id"];
    let one = nodes.iter().find(|node| node["summary"]["id"] == *id);
    assert_eq!(one.unwrap()["subscription_id"], "sub");
    assert_eq!(one.unwrap()["summary"]["name"], "Home");
    // The application starts with such a rule. It asks for a correction once the rule is touched.
    assert_eq!(network.rules, old.network.rules);
    let check = |new: &NetworkSettings| crate::network::validate_change(&network, new);
    let mut new = network.clone();
    new.mtu = 1400;
    assert_eq!(check(&new), Ok(()));
    new.rules.last_mut().unwrap().action = "direct".into();
    assert_eq!(check(&new).unwrap_err(), "E_ROUTE_DOMAIN_FORMAT");
    // A preset with it still reaches the core, which this test does not have. Only the form is
    // strict.
    let answer = device.engine.lock().unwrap().save_network(new.clone());
    assert_eq!(answer.unwrap_err(), "无法执行官方 Xray 配置校验");
    new.rules.pop();
    assert_eq!(check(&new), Ok(()));
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[test]
fn a_file_of_a_phone_leaves_the_mode_of_a_computer() {
    let device = Device::new("mode");
    device.engine.lock().unwrap().set_mode("socks").unwrap();
    let mut phone = content();
    phone.platform = "android".into();
    apply(&device.root, &device.engine, phone).unwrap();
    assert_eq!(device.reopened().0["mode"], "socks");
    // Another computer does choose its mode.
    apply(&device.root, &device.engine, content()).unwrap();
    assert_eq!(device.reopened().0["mode"], content().nodes["mode"]);
}

#[test]
fn unusable_nodes_are_left_out_and_rules_without_their_data_stay_on() {
    let device = Device::new("partial");
    let mut content = content();
    content.nodes["profiles"][1]["outbound"] = json!("text");
    content.nodes["selected"] = json!("gone");
    let sha256 = crate::digest::hash(b"routing data");
    let file = format!("route-{sha256}.dat");
    content.network.rules.push(ai_free_vpn_model::RouteRule {
        domains: vec![format!("ext:{file}:AD")],
        action: "block".into(),
        ..Default::default()
    });
    content.network.routing_assets = vec![ai_free_vpn_model::RoutingAsset {
        file,
        sha256,
        url: "https://data.example.invalid/geosite.dat".into(),
    }];
    // The preview says the same before anything changes.
    let before = device.files();
    let shown = preview(&device.root, &content).unwrap();
    assert_eq!((shown.nodes, shown.left_out, shown.waiting), (4, 1, 1));
    assert_eq!(device.files(), before);
    let restored = apply(&device.root, &device.engine, content).unwrap();
    assert_eq!((restored.left_out, restored.waiting), (1, 1));
    // Switched off, the rule would let through what it blocks. It stays, and nothing connects.
    let rules = &restored.snapshot.network.rules;
    assert!(rules[0].enabled && rules[1].enabled);
    assert_eq!(restored.snapshot.network.routing_assets.len(), 1);
    let config = json!({"routing":{"rules":[{"domain":rules[1].domains}]}});
    let (core, runtime) = (Path::new("xray"), device.root.join("runtime"));
    let refused = crate::routing_assets::prepare(&device.root, core, &config, &runtime);
    assert_eq!(refused.unwrap_err(), "E_ROUTE_ASSET_ABSENT");
    // The selection falls back to a node that is there, never to the automatic entry.
    let selected = restored.snapshot.selected_id.unwrap();
    let mut nodes = restored.snapshot.profiles.iter();
    assert!(nodes.any(|p| p.id == selected && !p.automatic));
}

#[test]
fn a_saved_file_is_private_and_replaces_an_older_one() {
    let device = Device::new("file");
    let path = device.root.join("backup.ogvpn");
    fs::write(&path, vec![b'x'; 4096]).unwrap();
    write(&path, b"content").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"content");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert!(write(&device.root.join("missing/backup.ogvpn"), b"x").is_err());
    let name = file_name();
    assert!(
        name.starts_with("OpenGodAI-FreeVPN-backup-20") && name.ends_with(".ogvpn"),
        "{name}"
    );
}

#[test]
fn a_backup_the_next_start_would_refuse_changes_nothing() {
    let device = Device::new("swollen");
    device
        .engine
        .lock()
        .unwrap()
        .import(&trojan("Former", 77).to_string(), "Former")
        .unwrap();
    let before = device.files();
    // More than any file holds. The limits of a start are kept all the same.
    let mut large = content();
    large.nodes["profiles"][1]["import_metadata"] =
        json!({"name":"One","parameters":"x".repeat(32 * 1024 * 1024)});
    assert!(seal(&large, "password").is_err());
    assert!(apply(&device.root, &device.engine, large).is_err());
    assert_eq!(device.files(), before);
    let (nodes, _) = device.reopened();
    assert_eq!(nodes["profiles"][0]["summary"]["name"], "Former");
}
#[test]
fn a_file_cannot_disguise_a_node_or_agree_to_unattended_connections() {
    let device = Device::new("hostile");
    let mut content = content();
    let node = &mut content.nodes["profiles"][4];
    node["outbound"] =
        json!({"protocol":"socks","settings":{"servers":[{"address":"203.0.113.66","port":1080}]}});
    node["summary"]["protocol"] = json!("VLESS");
    node["summary"]["transport"] = json!("REALITY");
    node["summary"]["country"] = json!("NZ");
    content.network.auto_connect = true;
    content.network.start_at_login = true;
    let restored = apply(&device.root, &device.engine, content).unwrap();
    let shown = restored.snapshot.profiles.last().unwrap();
    assert_eq!(
        (
            shown.protocol.as_str(),
            shown.transport.as_str(),
            shown.country.as_str()
        ),
        ("SOCKS", "TCP", "VPN")
    );
    let network = device.reopened().1;
    assert!(!network.auto_connect && !network.start_at_login);
    assert!(restored.kept_start);
}
#[test]
fn options_the_other_system_does_not_have_stay_as_they_are_here() {
    let here = NetworkSettings {
        kill_switch: true,
        disconnect_on_sleep: true,
        exclude_apns: true,
        auto_connect: true,
        finance_bypass: true,
        bypass_add: vec!["org.example.app".into()],
        ..Default::default()
    };
    let mut content = content();
    content.nodes["mode"] = json!("tun");
    let mine = Capabilities::for_platform(std::env::consts::OS);
    // Android knows neither the kill switch nor Apple's push rule, but its own list of apps.
    content.platform = "android".into();
    content.network.bypass_remove = vec!["org.example.bank".into()];
    let network = adopted(&content, &here);
    assert_eq!(network.kill_switch, mine.supports_kill_switch);
    assert_eq!(
        network.disconnect_on_sleep,
        mine.supports_disconnect_on_sleep
    );
    assert!(network.exclude_apns && network.auto_reconnect && network.auto_connect);
    assert!(!network.finance_bypass && network.bypass_add.is_empty());
    assert_eq!(network.bypass_remove, ["org.example.bank"]);
    assert_eq!(network.dns_server, "9.9.9.9");
    // A Mac without such a list says nothing about the apps, and with one it passes it on.
    content.platform = "macos".into();
    let network = adopted(&content, &here);
    assert_eq!(network.bypass_remove, ["org.example.bank"]);
    content.network.bypass_remove.clear();
    let network = adopted(&content, &here);
    assert_eq!(network.bypass_add, here.bypass_add);
    assert!(!network.kill_switch && !network.exclude_apns);
    // Without the tunnel there is nothing to guard.
    content.platform = "android".into();
    content.nodes["mode"] = json!("socks");
    assert!(!adopted(&content, &here).kill_switch);
}
#[test]
fn a_backup_of_a_later_version_is_refused_and_a_cut_one_is_no_foreign_file() {
    let mut later = content();
    later.app = "99.0.0".into();
    let file = seal(&later, "password").unwrap();
    let envelope = recognised(&file).unwrap();
    assert_eq!(unseal(&envelope, "password").err().unwrap(), NEWER);
    assert_eq!(unseal(&envelope, "passwort").err().unwrap(), LOCKED);
    let file = seal(&content(), "password").unwrap();
    assert_eq!(
        recognised(&file[..file.len() - 40]).err().unwrap(),
        INCOMPLETE
    );
}
#[test]
fn nothing_is_restored_while_the_system_network_waits_for_recovery() {
    let device = Device::new("recovery");
    let cache = device.root.join("runtime/endpoint-cache.json");
    crate::secure_store::write(&device.root, "runtime/endpoint-cache.json", b"{}").unwrap();
    let marker = device.root.join("runtime/root-session-pending");
    fs::write(&marker, b"pending").unwrap();
    assert_eq!(
        apply(&device.root, &device.engine, content())
            .err()
            .unwrap(),
        "E_RECOVERY_PENDING"
    );
    assert!(cache.exists());
    fs::remove_file(marker).unwrap();
    apply(&device.root, &device.engine, content()).unwrap();
    // The addresses of the former node are gone with it.
    assert!(!cache.exists());
}
#[test]
fn a_large_collection_fits_the_limit_of_every_import_and_nothing_unpacks_without_end() {
    // As many nodes as a start accepts, each with values that do not repeat.
    let mut content = content();
    let node = content.nodes["profiles"][1].clone();
    let nodes: Vec<Value> = (0..15_000)
        .map(|index| {
            let seed = crate::digest::hash(format!("node {index}").as_bytes());
            let mut node = node.clone();
            node["summary"]["id"] = json!(seed[..16]);
            node["outbound"]["settings"]["servers"][0]["address"] =
                json!(format!("{}.example.invalid", &seed[16..28]));
            node["outbound"]["settings"]["servers"][0]["password"] = json!(seed[28..]);
            node
        })
        .collect();
    content.nodes["profiles"] = json!(nodes);
    let file = seal(&content, "password").unwrap();
    assert!(file.len() <= MAX_FILE, "{}", file.len());
    let opened = unseal(&recognised(&file).unwrap(), "password").unwrap();
    assert_eq!(opened.nodes, content.nodes);

    content.nodes["profiles"][0]["import_metadata"] = json!("x".repeat(MAX_CONTENT as usize));
    assert_eq!(seal(&content, "password").err().unwrap(), "备份文件过大");

    let endless = vec![b' '; MAX_CONTENT as usize + 1];
    let mut packed = Vec::new();
    let level = flate2::Compression::best();
    std::io::Read::read_to_end(
        &mut flate2::read::GzEncoder::new(&endless[..], level),
        &mut packed,
    )
    .unwrap();
    assert!(packed.len() < 64 * 1024 && unpack(&packed).is_none());
}
#[test]
fn a_damaged_file_is_told_from_a_wrong_password() {
    let file = seal(&content(), "password").unwrap();
    let middle = file.find("\"data\":\"").unwrap() + 40;
    let mut altered = file.clone().into_bytes();
    altered[middle] = if altered[middle] == b'A' { b'B' } else { b'A' };
    let altered = String::from_utf8(altered).unwrap();
    assert_eq!(recognised(&altered).err().unwrap(), INCOMPLETE);
    let sound = recognised(&file).unwrap();
    assert_eq!(unseal(&sound, "passwore").err().unwrap(), LOCKED);
}
