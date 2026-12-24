//! What the running connection does, rule by rule. The official core announces each routing
//! decision to an app-owned loopback address. Everything stays in memory and is cleared when
//! the connection ends; nothing here is written to disk or leaves this device.
use ai_free_vpn_model::traffic::{HostUse, PolicyUse, RuleUse, Session};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const HOSTS: usize = 1000;
const SHOWN: usize = 200;
const HEAD: usize = 8 * 1024;
const BODY: usize = 16 * 1024;
const READERS: usize = 64;
const ENTRANCES: [&str; 2] = ["vpn-in", "proxy-in"];

/// Where the core sends its announcements, without the part that names the rule.
static ADDRESS: OnceLock<Option<String>> = OnceLock::new();
static BOOK: Mutex<Option<Book>> = Mutex::new(None);

struct Rule {
    kind: &'static str,
    label: String,
    policy: String,
    count: u64,
}
struct Book {
    token: String,
    complete: bool,
    rules: Vec<Rule>,
    /// Protocol of each way out, by tag.
    protocols: HashMap<String, String>,
    dns_servers: Vec<String>,
    connections: u64,
    blocked: u64,
    dns_queries: u64,
    hosts: HashMap<String, (u64, String)>,
}
/// The part of an announcement that is counted. Source addresses are never read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    #[serde(default)]
    destination: Option<String>,
    #[serde(default)]
    inbound_tag: Option<String>,
    #[serde(default)]
    outbound_tag: Option<String>,
}

impl Book {
    fn new(config: &Value, token: String) -> Self {
        let rules = config["routing"]["rules"].as_array();
        let protocols: HashMap<String, String> = outbounds(config)
            .filter_map(|out| {
                Some((
                    out["tag"].as_str()?.to_owned(),
                    out["protocol"].as_str().unwrap_or_default().to_owned(),
                ))
            })
            .collect();
        Self {
            token,
            complete: rules
                .into_iter()
                .flatten()
                .any(|rule| from_apps(rule) && kind(rule, &protocols) == "final"),
            rules: rules
                .into_iter()
                .flatten()
                .map(|rule| Rule {
                    kind: kind(rule, &protocols),
                    label: label(rule),
                    policy: rule["outboundTag"]
                        .as_str()
                        .or_else(|| rule["balancerTag"].as_str())
                        .unwrap_or_default()
                        .to_owned(),
                    count: 0,
                })
                .collect(),
            protocols,
            dns_servers: dns_servers(config),
            connections: 0,
            blocked: 0,
            dns_queries: 0,
            hosts: HashMap::new(),
        }
    }
    fn protocol(&self, tag: &str) -> &str {
        self.protocols.get(tag).map_or("", String::as_str)
    }
    fn count(&mut self, index: usize, seen: Announcement) {
        let Some(kind) = self.rules.get(index).map(|rule| rule.kind) else {
            return;
        };
        let inbound = seen.inbound_tag.unwrap_or_default();
        let outbound = seen.outbound_tag.unwrap_or_default();
        // Lookups of the core itself, and the second pass of a loopback line, are not
        // connections of an application.
        if !ENTRANCES.contains(&inbound.as_str()) {
            if kind == "rule" && self.protocol(&outbound) != "loopback" {
                self.rules[index].count += 1;
            }
            return;
        }
        if kind == "dns" {
            self.dns_queries += 1;
            return;
        }
        self.rules[index].count += 1;
        self.connections += 1;
        if self.protocol(&outbound) == "blackhole" {
            self.blocked += 1;
        }
        let Some(host) = seen.destination.as_deref().and_then(host) else {
            return;
        };
        if let Some(entry) = self.hosts.get_mut(&host) {
            *entry = (entry.0 + 1, outbound);
            return;
        }
        if self.hosts.len() >= HOSTS {
            let rarest = self
                .hosts
                .iter()
                .min_by_key(|(_, (count, _))| *count)
                .map(|(host, _)| host.clone());
            if let Some(rarest) = rarest {
                self.hosts.remove(&rarest);
            }
        }
        self.hosts.insert(host, (1, outbound));
    }
    fn clear(&mut self) {
        self.connections = 0;
        self.blocked = 0;
        self.dns_queries = 0;
        self.hosts.clear();
        self.rules.iter_mut().for_each(|rule| rule.count = 0);
    }
    fn session(&self) -> Session {
        // The same condition can appear more than once, for example once per port.
        let mut rules: Vec<RuleUse> = vec![];
        for rule in self.rules.iter().filter(|rule| rule.count > 0) {
            match rules.iter_mut().find(|used| {
                used.kind == rule.kind && used.label == rule.label && used.policy == rule.policy
            }) {
                Some(used) => used.count += rule.count,
                None => rules.push(RuleUse {
                    kind: rule.kind.into(),
                    label: rule.label.clone(),
                    policy: rule.policy.clone(),
                    count: rule.count,
                }),
            }
        }
        rules.sort_by(|a, b| b.count.cmp(&a.count));
        rules.truncate(SHOWN);
        let mut hosts: Vec<HostUse> = self
            .hosts
            .iter()
            .map(|(host, (count, policy))| HostUse {
                host: host.clone(),
                policy: policy.clone(),
                count: *count,
            })
            .collect();
        hosts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.host.cmp(&b.host)));
        hosts.truncate(SHOWN);
        Session {
            available: true,
            complete: self.complete,
            connections: self.connections,
            blocked: self.blocked,
            dns_queries: self.dns_queries,
            dns_servers: self.dns_servers.clone(),
            rules,
            hosts,
            policies: vec![],
        }
    }
}

fn outbounds(config: &Value) -> impl Iterator<Item = &Value> {
    config["outbounds"].as_array().into_iter().flatten()
}
fn from_apps(rule: &Value) -> bool {
    match &rule["inboundTag"] {
        Value::Null => true,
        Value::String(tag) => ENTRANCES.contains(&tag.as_str()),
        tags => tags
            .as_array()
            .into_iter()
            .flatten()
            .any(|tag| tag.as_str().is_some_and(|tag| ENTRANCES.contains(&tag))),
    }
}
/// Entries of a field that the core accepts as one text or as a list.
fn entries(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => text.split(',').map(|part| part.trim().to_owned()).collect(),
        Value::Number(number) => vec![number.to_string()],
        Value::Array(list) => list
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text.clone()),
                Value::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}
fn kind(rule: &Value, protocols: &HashMap<String, String>) -> &'static str {
    if rule["outboundTag"]
        .as_str()
        .and_then(|tag| protocols.get(tag))
        .is_some_and(|protocol| protocol == "dns")
    {
        return "dns";
    }
    let conditional = rule.as_object().is_some_and(|fields| {
        fields.iter().any(|(name, value)| match name.as_str() {
            "type" | "inboundTag" | "outboundTag" | "balancerTag" | "ruleTag" | "webhook" => false,
            "network" => {
                let networks = entries(value);
                !(networks.iter().any(|n| n == "tcp") && networks.iter().any(|n| n == "udp"))
            }
            _ => !value.is_null(),
        })
    });
    if !conditional {
        return "final";
    }
    let ips = entries(&rule["ip"]);
    if ips == ["::/0"] {
        "ipv6"
    } else if ips
        .iter()
        .any(|ip| ip == "192.168.0.0/16" || ip == "geoip:private")
    {
        "lan"
    } else {
        "rule"
    }
}
fn label(rule: &Value) -> String {
    if let Some(name) = rule["ruleTag"].as_str().filter(|name| !name.is_empty()) {
        return name.chars().take(64).collect();
    }
    for field in [
        "domain", "domains", "ip", "protocol", "process", "port", "network",
    ] {
        let entries = entries(&rule[field]);
        let Some(first) = entries.first() else {
            continue;
        };
        let first = [
            "geosite:", "geoip:", "domain:", "full:", "keyword:", "regexp:",
        ]
        .iter()
        .find_map(|prefix| first.strip_prefix(prefix))
        .unwrap_or(first);
        let mut text: String = first.chars().take(64).collect();
        if entries.len() > 1 {
            text.push_str(&format!(" +{}", entries.len() - 1));
        }
        return text;
    }
    String::new()
}
fn dns_servers(config: &Value) -> Vec<String> {
    let mut servers: Vec<String> = vec![];
    for server in config["dns"]["servers"].as_array().into_iter().flatten() {
        let Some(address) = server.as_str().or_else(|| server["address"].as_str()) else {
            continue;
        };
        // A personal DNS address can carry an account in its path, so only the host is shown.
        let name = url::Url::parse(address)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| address.chars().take(64).collect());
        if !servers.contains(&name) {
            servers.push(name);
        }
    }
    servers.truncate(16);
    servers
}
/// `name:port` or `[address]:port` without the port.
fn host(destination: &str) -> Option<String> {
    let (host, _) = destination.rsplit_once(':')?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (!host.is_empty() && host.len() <= 253 && !host.chars().any(char::is_control))
        .then(|| host.to_ascii_lowercase())
}

/// Makes the core announce its routing decisions to this app. Announcements an imported
/// configuration wants to send elsewhere are removed: they would tell a third party which
/// hosts are visited. Without a local address the connection works as usual, uncounted.
pub fn attach(config: &mut Value, root: &Path) {
    let address = ADDRESS.get_or_init(|| listen(root));
    let mut random = [0_u8; 16];
    let token = getrandom::fill(&mut random).ok().map(|()| {
        random
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    });
    let target = address.as_ref().zip(token);
    let book = target
        .as_ref()
        .map(|(_, token)| Book::new(config, token.clone()));
    if let Some(rules) = config
        .get_mut("routing")
        .and_then(|routing| routing.get_mut("rules"))
        .and_then(Value::as_array_mut)
    {
        for (index, rule) in rules.iter_mut().enumerate() {
            let Some(rule) = rule.as_object_mut() else {
                continue;
            };
            rule.remove("webhook");
            if let Some((address, token)) = &target {
                rule.insert(
                    "webhook".into(),
                    json!({"url":format!("{address}/{token}/{index}")}),
                );
            }
        }
    }
    *BOOK.lock().unwrap_or_else(|lock| lock.into_inner()) = book;
}
pub fn clear() {
    if let Some(book) = BOOK
        .lock()
        .unwrap_or_else(|lock| lock.into_inner())
        .as_mut()
    {
        book.clear();
    }
}
pub fn session(policies: Vec<PolicyUse>) -> Session {
    BOOK.lock()
        .unwrap_or_else(|lock| lock.into_inner())
        .as_ref()
        .map(|book| Session {
            policies,
            ..book.session()
        })
        .unwrap_or_default()
}
/// Ways out whose bytes count once. A loopback line, a dialer behind another line and whatever
/// such a dialer hands its traffic to repeat bytes that are already counted there.
pub fn policy_tags(config: &Value) -> Vec<String> {
    let mut repeated: Vec<&str> = outbounds(config)
        .flat_map(|out| {
            [
                out["streamSettings"]["sockopt"]["dialerProxy"].as_str(),
                out["proxySettings"]["tag"].as_str(),
            ]
        })
        .flatten()
        .collect();
    let mut index = 0;
    while let Some(tag) = repeated.get(index).copied() {
        for next in handed_on(config, tag) {
            if !repeated.contains(&next) {
                repeated.push(next);
            }
        }
        index += 1;
    }
    outbounds(config)
        .filter(|out| {
            !["loopback", "dns", "blackhole"].contains(&out["protocol"].as_str().unwrap_or(""))
        })
        .filter_map(|out| out["tag"].as_str())
        .filter(|tag| !repeated.contains(tag))
        .map(str::to_owned)
        .collect()
}
/// Where the rules send what enters the loopback `tag`.
fn handed_on<'a>(config: &'a Value, tag: &str) -> Vec<&'a str> {
    let entrance = outbounds(config)
        .find(|out| out["tag"] == tag && out["protocol"] == "loopback")
        .map(|out| &out["settings"]["inboundTag"]);
    let Some(entrance) = entrance.and_then(Value::as_str) else {
        return vec![];
    };
    let routing = &config["routing"];
    let list = |value: &'a Value| value.as_array().into_iter().flatten();
    let mut tags = vec![];
    for rule in list(&routing["rules"]) {
        if !list(&rule["inboundTag"]).any(|inbound| inbound == entrance) {
            continue;
        }
        tags.extend(rule["outboundTag"].as_str());
        for pool in list(&routing["balancers"]).filter(|pool| pool["tag"] == rule["balancerTag"]) {
            tags.extend(pool["fallbackTag"].as_str());
            for prefix in list(&pool["selector"]).filter_map(Value::as_str) {
                let lines = outbounds(config).filter_map(|out| out["tag"].as_str());
                tags.extend(lines.filter(|line| line.starts_with(prefix)));
            }
        }
    }
    tags
}

/// Serves a bounded number of peers at a time, for either kind of listener.
macro_rules! answer {
    ($listener:ident) => {{
        let readers = Arc::new(tokio::sync::Semaphore::new(READERS));
        while let Ok(permit) = readers.clone().acquire_owned().await {
            match $listener.accept().await {
                Ok((stream, _)) => {
                    tauri::async_runtime::spawn(async move {
                        let _ = serve(stream).await;
                        drop(permit);
                    });
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }};
}
/// The VPN service of Android outlives this process, and another app could then take over a
/// loopback port. A socket in the private directory cannot be taken over.
#[cfg(target_os = "android")]
fn listen(root: &Path) -> Option<String> {
    listen_private(&root.join("runtime"))
}
#[cfg(not(target_os = "android"))]
fn listen(_: &Path) -> Option<String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
    listener.set_nonblocking(true).ok()?;
    let port = listener.local_addr().ok()?.port();
    tauri::async_runtime::spawn(async move {
        if let Ok(listener) = tokio::net::TcpListener::from_std(listener) {
            answer!(listener);
        }
    });
    Some(format!("http://127.0.0.1:{port}"))
}
#[cfg(any(target_os = "android", all(test, unix)))]
fn listen_private(directory: &Path) -> Option<String> {
    let path = directory.join("routes.sock");
    std::fs::create_dir_all(directory).ok()?;
    let _ = std::fs::remove_file(&path);
    let listener = std::os::unix::net::UnixListener::bind(&path).ok()?;
    listener.set_nonblocking(true).ok()?;
    tauri::async_runtime::spawn(async move {
        if let Ok(listener) = tokio::net::UnixListener::from_std(listener) {
            answer!(listener);
        }
    });
    // The core reads the part after the colon as the request path.
    Some(format!("{}:", path.to_str()?))
}
async fn serve(mut stream: impl AsyncRead + AsyncWrite + Unpin) -> std::io::Result<()> {
    let mut held = Vec::new();
    loop {
        let one = tokio::time::timeout(Duration::from_secs(20), receive(&mut stream, &mut held));
        let Ok(Some((path, body))) = one.await.unwrap_or(Ok(None)) else {
            return Ok(());
        };
        let known = take(&path, &body);
        let answer: &[u8] = if known {
            b"HTTP/1.1 204 No Content\r\n\r\n"
        } else {
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        };
        stream.write_all(answer).await?;
        if !known {
            return Ok(());
        }
    }
}
/// One small POST request, or nothing when the peer is done or does not speak this form.
async fn receive(
    stream: &mut (impl AsyncRead + Unpin),
    held: &mut Vec<u8>,
) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let mut part = [0_u8; 2048];
    let head = loop {
        if let Some(end) = held.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        if held.len() > HEAD {
            return Ok(None);
        }
        match stream.read(&mut part).await? {
            0 => return Ok(None),
            n => held.extend_from_slice(&part[..n]),
        }
    };
    let Some((path, length)) = std::str::from_utf8(&held[..head]).ok().and_then(request) else {
        return Ok(None);
    };
    while held.len() < head + length {
        match stream.read(&mut part).await? {
            0 => return Ok(None),
            n => held.extend_from_slice(&part[..n]),
        }
    }
    let body = held[head..head + length].to_vec();
    held.drain(..head + length);
    Ok(Some((path, body)))
}
fn request(head: &str) -> Option<(String, usize)> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    if first.next()? != "POST" {
        return None;
    }
    let path = first.next()?.to_owned();
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .filter(|length| *length <= BODY)?;
    Some((path, length))
}
fn take(path: &str, body: &[u8]) -> bool {
    let Some((token, index)) = path
        .strip_prefix('/')
        .and_then(|path| path.split_once('/'))
        .and_then(|(token, index)| Some((token, index.parse::<usize>().ok()?)))
    else {
        return false;
    };
    let mut book = BOOK.lock().unwrap_or_else(|lock| lock.into_inner());
    let Some(book) = book.as_mut().filter(|book| book.token == token) else {
        return false;
    };
    let Ok(seen) = serde_json::from_slice(body) else {
        return false;
    };
    book.count(index, seen);
    true
}

#[cfg(test)]
#[path = "insights_tests.rs"]
mod tests;
