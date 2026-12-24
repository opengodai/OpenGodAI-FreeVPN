//! macOS PF guard. Own anchor + own enable token; never replaces the main ruleset.
//! The anchor intentionally survives a process crash until explicit disconnect.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    net::{IpAddr, SocketAddr},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const ANCHOR: &str = "com.apple/000.ai-free-vpn";
const RECORD: &str = "network-guard.json";
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    token: String,
    #[serde(default)]
    boot_session: String,
    #[serde(default)]
    rules_digest: String,
    #[serde(default)]
    requested_digest: String,
}
fn endpoints(config: &Value) -> Result<BTreeSet<SocketAddr>> {
    fn server(v: &Value, set: &mut BTreeSet<SocketAddr>) -> Result<()> {
        if let (Some(address), Some(port)) = (v["address"].as_str(), v["port"].as_u64()) {
            let ip: IpAddr = address
                .parse()
                .map_err(|_| "断网保护要求连接前解析所有代理服务器地址")?;
            if ip.is_unspecified() || ip.is_loopback() || port == 0 || port > 65535 {
                return Err("断网保护不能使用回环或无效代理端点".into());
            }
            set.insert(SocketAddr::new(ip, port as u16));
        }
        Ok(())
    }
    fn download(v: &Value, set: &mut BTreeSet<SocketAddr>) -> Result<()> {
        if let Some(o) = v.as_object() {
            for (k, value) in o {
                if k == "downloadSettings" {
                    server(value, set)?;
                }
                download(value, set)?;
            }
        } else if let Some(a) = v.as_array() {
            for value in a {
                download(value, set)?;
            }
        }
        Ok(())
    }
    let mut set = BTreeSet::new();
    for out in config["outbounds"]
        .as_array()
        .ok_or("断网保护缺少代理出站")?
    {
        // The final exit is dialled by the first hop, so this computer never needs its address.
        if !crate::full_config::ENDPOINT_PROTOCOLS.contains(&out["protocol"].as_str().unwrap_or(""))
            || crate::engine::exit::behind(out)
        {
            continue;
        }
        let settings = &out["settings"];
        server(settings, &mut set)?;
        for key in ["vnext", "servers"] {
            if let Some(values) = settings[key].as_array() {
                for value in values {
                    server(value, &mut set)?;
                }
            }
        }
        if let Some(peers) = settings["peers"].as_array() {
            for peer in peers {
                let address: SocketAddr = peer["endpoint"]
                    .as_str()
                    .ok_or("WireGuard 端点无效")?
                    .parse()
                    .map_err(|_| "断网保护要求 WireGuard 使用已解析地址")?;
                if address.ip().is_unspecified()
                    || address.ip().is_loopback()
                    || address.port() == 0
                {
                    return Err("WireGuard 端点无效".into());
                }
                set.insert(address);
            }
        }
        download(&out["streamSettings"], &mut set)?;
    }
    if set.is_empty() || set.len() > 256 {
        return Err("断网保护需要 1–256 个有效代理端点".into());
    }
    Ok(set)
}
pub fn rules(config: &Value, allow_lan: bool) -> Result<String> {
    // A strict physical-interface guard cannot honour public direct bypasses.
    // Reject this combination instead of showing a connected but broken policy.
    let outbounds = config["outbounds"]
        .as_array()
        .ok_or("断网保护缺少代理出站")?;
    let direct: std::collections::HashSet<_> = outbounds
        .iter()
        .filter(|o| matches!(o["protocol"].as_str(), Some("freedom" | "direct")))
        .filter_map(|o| o["tag"].as_str())
        .collect();
    let incompatible = "断网保护与公网直连分流不兼容，请关闭其中一个";
    if outbounds
        .first()
        .is_some_and(|o| matches!(o["protocol"].as_str(), Some("freedom" | "direct")))
    {
        return Err(incompatible.into());
    }
    fn private_range(value: &Value) -> bool {
        let Some(text) = value.as_str() else {
            return false;
        };
        let mut parts = text.split('/');
        let Some(ip) = parts.next().and_then(|p| p.parse::<IpAddr>().ok()) else {
            return false;
        };
        let prefix = match parts.next() {
            None => {
                if ip.is_ipv4() {
                    32
                } else {
                    128
                }
            }
            Some(p) => match p.parse::<u8>() {
                Ok(n) => n,
                Err(_) => return false,
            },
        };
        if parts.next().is_some() {
            return false;
        }
        match ip {
            IpAddr::V4(ip) => {
                let bits = u32::from(ip);
                [
                    (0x0a000000, 8),
                    (0xac100000, 12),
                    (0xc0a80000, 16),
                    (0xa9fe0000, 16),
                    (0x7f000000, 8),
                ]
                .iter()
                .any(|(base, min)| {
                    prefix >= *min && prefix <= 32 && bits & (!0u32 << (32 - min)) == *base
                })
            }
            IpAddr::V6(ip) => {
                let bits = u128::from(ip);
                (prefix >= 7 && prefix <= 128 && bits >> 121 == 0x7e)
                    || (prefix >= 10 && prefix <= 128 && bits >> 118 == 0x3fa)
                    || (prefix == 128 && ip.is_loopback())
            }
        }
    }
    if let Some(rules) = config["routing"]["rules"].as_array() {
        for rule in rules {
            if rule["outboundTag"]
                .as_str()
                .is_some_and(|t| direct.contains(t))
                && !(allow_lan
                    && rule["ip"]
                        .as_array()
                        .is_some_and(|ips| !ips.is_empty() && ips.iter().all(private_range)))
            {
                return Err(incompatible.into());
            }
            if let Some(tag) = rule["balancerTag"].as_str() {
                if config["routing"]["balancers"]
                    .as_array()
                    .is_some_and(|pools| {
                        pools.iter().any(|pool| {
                            pool["tag"] == tag
                                && (pool["fallbackTag"]
                                    .as_str()
                                    .is_some_and(|t| direct.contains(t))
                                    || pool["selector"].as_array().is_some_and(|s| {
                                        s.iter().filter_map(Value::as_str).any(|prefix| {
                                            direct.iter().any(|t| t.starts_with(prefix))
                                        })
                                    }))
                        })
                    })
                {
                    return Err(incompatible.into());
                }
            }
        }
    }
    let mut text =
        String::from("pass out quick on lo0 all no state\npass out quick on utun66 all no state\n");
    // Only link-local address acquisition and neighbour discovery bypass the tunnel.
    text.push_str("pass out quick inet proto udp from any port 68 to 255.255.255.255 port 67 no state\npass out quick inet6 proto udp from fe80::/10 port 546 to ff02::1:2 port 547 no state\npass out quick inet6 proto icmp6 to { fe80::/10 ff02::/16 } icmp6-type { 133 134 135 136 } no state\n");
    for endpoint in endpoints(config)? {
        text.push_str(&format!(
            "pass out quick {} proto {{ tcp udp }} to {} port {} no state\n",
            if endpoint.is_ipv4() { "inet" } else { "inet6" },
            endpoint.ip(),
            endpoint.port()
        ));
    }
    if allow_lan {
        text.push_str("pass out quick inet to { 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 169.254.0.0/16 } no state\npass out quick inet6 to { fc00::/7 fe80::/10 } no state\n");
    }
    text.push_str("block drop out quick all\n");
    Ok(text)
}
// pfctl output is deliberately separated: diagnostics must never be mistaken
// for a ruleset, a token, or an empty state table.
fn command(program: &str, args: &[&str]) -> Result<(String, String)> {
    use std::io::Read;
    use std::time::{Duration, Instant};
    let mut child = Command::new(program)
        .env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "无法运行 macOS PF 状态检查")?;
    fn reader(
        pipe: impl Read + Send + 'static,
    ) -> std::thread::JoinHandle<std::io::Result<Vec<u8>>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
            Ok(bytes)
        })
    }
    let stdout = reader(child.stdout.take().ok_or("PF 输出不可用")?);
    let stderr = reader(child.stderr.take().ok_or("PF 输出不可用")?);
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("macOS PF 操作超时或失败，恢复记录已保留");
            }
        }
    };
    let out = stdout
        .join()
        .map_err(|_| "PF 输出读取失败")?
        .map_err(|_| "PF 输出读取失败")?;
    let err = stderr
        .join()
        .map_err(|_| "PF 输出读取失败")?
        .map_err(|_| "PF 输出读取失败")?;
    if !status?.success() || out.len() > 1024 * 1024 || err.len() > 1024 * 1024 {
        return Err("macOS PF 操作失败，恢复记录已保留".into());
    }
    Ok((
        String::from_utf8(out).map_err(|_| "PF 输出编码无效")?,
        String::from_utf8(err).map_err(|_| "PF 输出编码无效")?,
    ))
}
fn check_root(root: &Path) -> Result<()> {
    let m = fs::symlink_metadata(root).map_err(|_| "断网保护目录不可用")?;
    if !m.is_dir() || m.uid() != 0 || m.mode() & 0o077 != 0 {
        return Err("断网保护目录权限无效".into());
    }
    Ok(())
}
fn write(root: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    check_root(root)?;
    let path = root.join(name);
    let temp = root.join(format!("{name}.new"));
    if temp.exists() {
        fs::remove_file(&temp).map_err(|_| "无法清理断网保护临时文件")?;
    }
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&temp)
        .map_err(|_| "无法保存断网保护记录")?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| "无法保存断网保护记录")?;
    fs::rename(temp, &path).map_err(|_| "无法保存断网保护记录")?;
    fs::File::open(root)
        .and_then(|f| f.sync_all())
        .map_err(|_| "无法保存断网保护记录")?;
    Ok(path)
}
fn valid_token(value: &str) -> bool {
    value.parse::<u64>().is_ok()
        && !value.is_empty()
        && value.len() <= 20
        && value.bytes().all(|b| b.is_ascii_digit())
}
fn valid_boot(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn record(root: &Path) -> Result<Option<Record>> {
    use std::io::Read;
    check_root(root)?;
    let f = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(root.join(RECORD))
    {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("无法读取断网保护记录".into()),
    };
    let m = f.metadata().map_err(|_| "无法读取断网保护记录")?;
    if !m.is_file() || m.uid() != 0 || m.mode() & 0o077 != 0 || m.nlink() != 1 || m.len() > 4096 {
        return Err("断网保护记录权限无效".into());
    }
    let mut bytes = Vec::new();
    f.take(4097)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取断网保护记录")?;
    let r: Record = serde_json::from_slice(&bytes).map_err(|_| "断网保护记录无效")?;
    if (!r.token.is_empty() && !valid_token(&r.token))
        || (!r.boot_session.is_empty() && !valid_boot(&r.boot_session))
    {
        return Err("断网保护记录无效".into());
    }
    Ok(Some(r))
}
fn canonical(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
fn digest(text: &str) -> String {
    crate::digest::hash(canonical(text).as_bytes())
}
fn verify_main(text: &str) -> Result<()> {
    let mut hook = false;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match line {
            "anchor \"com.apple/*\" all" | "anchor \"com.apple/*\"" if !hook => hook = true,
            // Scrub rules do not pass packets or create filter states.
            "scrub-anchor \"com.apple/*\" all" | "scrub-anchor \"com.apple/*\"" => {}
            _ => return Err("系统 PF 包含无法确证安全的过滤规则或条件锚点，未启动连接".into()),
        }
    }
    if !hook {
        return Err("系统 PF 缺少无条件双栈安全锚点，未修改防火墙".into());
    }
    Ok(())
}
fn enabled(text: &str) -> Result<bool> {
    match text
        .lines()
        .find(|l| l.starts_with("Status: "))
        .and_then(|l| l.split_whitespace().nth(1))
    {
        Some("Enabled") => Ok(true),
        Some("Disabled") => Ok(false),
        _ => Err("无法确证 PF 是否启用".into()),
    }
}
fn references(text: &str) -> Result<BTreeSet<String>> {
    let lines: Vec<_> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    if lines.len() == 1
        && matches!(
            lines[0].trim(),
            "No pf starter references held" | "No pf_enabled references"
        )
    {
        return Ok(BTreeSet::new());
    }
    let header = lines
        .iter()
        .position(|l| l.contains("Process Name") && l.contains("TOKEN") && l.contains("TIMESTAMP"))
        .ok_or("PF 引用格式未知，不能安全处理令牌")?;
    if lines[..header].iter().any(|l| l.trim() != "TOKENS:") {
        return Err("PF 引用格式未知".into());
    }
    let start = lines[header].find("TOKEN").ok_or("PF 引用格式未知")?;
    let end = lines[header].find("TIMESTAMP").ok_or("PF 引用格式未知")?;
    if start >= end {
        return Err("PF 引用格式未知".into());
    }
    let mut tokens = BTreeSet::new();
    for line in &lines[header + 1..] {
        let token = line.get(start..end).ok_or("PF 引用格式未知")?.trim();
        if !valid_token(token) || !tokens.insert(token.to_string()) {
            return Err("PF 引用令牌无效".into());
        }
    }
    Ok(tokens)
}
fn returned_token(text: &str) -> Result<String> {
    let tokens: Vec<_> = text
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("Token :")
                .or_else(|| l.trim().strip_prefix("Token:"))
        })
        .map(str::trim)
        .collect();
    if tokens.len() != 1 || !valid_token(tokens[0]) {
        return Err("PF 未返回唯一有效令牌，恢复记录已保留".into());
    }
    Ok(tokens[0].into())
}
trait Backend {
    fn pf(&mut self, args: &[&str]) -> Result<String>;
    fn boot(&mut self) -> Result<String>;
    fn load(&mut self) -> Result<Option<Record>>;
    fn save(&mut self, record: &Record) -> Result<()>;
    fn rules_file(&mut self, rules: &str) -> Result<String>;
    fn forget(&mut self) -> Result<()>;
}
struct System<'a> {
    root: &'a Path,
}
impl Backend for System<'_> {
    fn pf(&mut self, args: &[&str]) -> Result<String> {
        let (out, err) = command("/sbin/pfctl", args)?;
        if args == ["-E"] {
            Ok(format!("{out}\n{err}"))
        } else {
            Ok(out)
        }
    }
    fn boot(&mut self) -> Result<String> {
        let (out, _) = command("/usr/sbin/sysctl", &["-n", "kern.bootsessionuuid"])?;
        let value = out.trim().to_ascii_lowercase();
        if !valid_boot(&value) {
            return Err("无法确认本次系统启动标识".into());
        }
        Ok(value)
    }
    fn load(&mut self) -> Result<Option<Record>> {
        record(self.root)
    }
    fn save(&mut self, r: &Record) -> Result<()> {
        write(
            self.root,
            RECORD,
            &serde_json::to_vec(r).map_err(|_| "无法保存断网保护记录")?,
        )?;
        Ok(())
    }
    fn rules_file(&mut self, rules: &str) -> Result<String> {
        Ok(write(self.root, "network-guard.pf", rules.as_bytes())?
            .to_str()
            .ok_or("断网保护路径无效")?
            .into())
    }
    fn forget(&mut self) -> Result<()> {
        for name in [RECORD, "network-guard.pf"] {
            match fs::remove_file(self.root.join(name)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("无法清理断网保护记录".into()),
            }
        }
        fs::File::open(self.root)
            .and_then(|f| f.sync_all())
            .map_err(|_| "无法同步断网保护记录".to_string())
    }
}
fn environment(b: &mut impl Backend) -> Result<()> {
    verify_main(&b.pf(&["-sr"])?)?;
    let interfaces = b.pf(&["-s", "Interfaces", "-v"])?;
    for line in interfaces.lines().filter(|l| l.contains("(skip)")) {
        if line.split_whitespace().next() != Some("lo0") {
            return Err("系统 PF 跳过了网络接口，无法启用断网保护".into());
        }
    }
    // Earlier anchors can quick-pass before our block; later anchors can create
    // inbound states whose replies would also bypass outbound filtering. Refuse
    // every nonempty foreign filter anchor rather than rewriting any of them.
    for name in b
        .pf(&["-a", "com.apple", "-s", "Anchors"])?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        let child = name.strip_prefix("com.apple/").unwrap_or(name);
        if child.is_empty()
            || !child
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err("PF 子锚点格式未知，未启动连接".into());
        }
        if child == "000.ai-free-vpn" {
            continue;
        }
        let full = format!("com.apple/{child}");
        if !canonical(&b.pf(&["-a", &full, "-sr"])?).is_empty() {
            return Err("其他 PF 子锚点包含过滤规则，无法保证断网保护".into());
        }
    }
    Ok(())
}
fn verify_record(b: &mut impl Backend, r: &Record, boot: &str) -> Result<()> {
    if r.boot_session != boot || r.token.is_empty() || r.rules_digest.is_empty() {
        return Err("断网保护记录不属于本次有效启用，需要恢复".into());
    }
    if !enabled(&b.pf(&["-s", "info"])?)?
        || !references(&b.pf(&["-s", "References"])?)?.contains(&r.token)
    {
        return Err("PF 保护或本应用引用已失效，需要恢复".into());
    }
    environment(b)?;
    // Our guard deliberately creates no states. Any external state can bypass
    // filtering and cannot safely be removed on another component's behalf.
    if !b.pf(&["-ss"])?.trim().is_empty() {
        return Err("PF 出现无法确认归属的连接状态，不能确认断网保护有效".into());
    }
    let actual = canonical(&b.pf(&["-a", ANCHOR, "-sr"])?);
    if !actual.ends_with("block drop out quick all") || digest(&actual) != r.rules_digest {
        return Err("本应用 PF 规则已改变，不能确认保护有效".into());
    }
    Ok(())
}
fn enable_with(b: &mut impl Backend, config: &Value, allow_lan: bool) -> Result<()> {
    let boot = b.boot()?;
    let source = rules(config, allow_lan)?;
    let requested = digest(&source);
    if let Some(r) = b.load()? {
        if verify_record(b, &r, &boot).is_ok() {
            if r.requested_digest != requested {
                return Err("断网保护策略已改变，请先明确断开再重新连接".into());
            }
            return Ok(()); // No new reference, no rules reload, no state flush.
        }
        // A recorded reference must be released explicitly before replacement.
        // Never abandon an ambiguous same-boot reference and leak an -E count.
        if r.boot_session == boot
            && !r.token.is_empty()
            && references(&b.pf(&["-s", "References"])?)?.contains(&r.token)
        {
            return Err("已有 PF 引用状态异常，请先恢复网络".into());
        }
        if r.boot_session.is_empty() {
            return Err("旧版 PF 记录没有启动标识，不能安全接管令牌".into());
        }
    }
    environment(b)?;
    if enabled(&b.pf(&["-s", "info"])?)?
        || !references(&b.pf(&["-s", "References"])?)?.is_empty()
        || !b.pf(&["-ss"])?.trim().is_empty()
    {
        return Err("PF 已由其他组件启用或仍有连接状态；为保留其规则，未启用断网保护".into());
    }
    let path = b.rules_file(&source)?;
    let expected = canonical(&b.pf(&["-n", "-v", "-a", ANCHOR, "-f", &path])?);
    if !expected.ends_with("block drop out quick all") {
        return Err("PF 未返回可验证的双栈规则".into());
    }
    let mut r = Record {
        boot_session: boot,
        token: String::new(),
        rules_digest: digest(&expected),
        requested_digest: requested,
    };
    b.save(&r)?; // Pending recovery survives a crash before rules/token installation.
    b.pf(&["-a", ANCHOR, "-f", &path])?;
    if digest(&b.pf(&["-a", ANCHOR, "-sr"])?) != r.rules_digest {
        return Err("PF 规则加载校验失败，恢复记录已保留".into());
    }
    // Rules are installed while PF is disabled; enabling must not expose a
    // default-pass interval or destroy another component's existing states.
    r.token = returned_token(&b.pf(&["-E"])?)?;
    if let Err(error) = b.save(&r) {
        // Only release the token returned by this exact invocation. Keep the
        // anchor and pending record if rollback cannot be confirmed.
        let _ = b.pf(&["-X", &r.token]);
        return Err(error);
    }
    verify_record(b, &r, &r.boot_session.clone())
}
fn release_with(b: &mut impl Backend) -> Result<()> {
    let Some(r) = b.load()? else {
        return Ok(());
    };
    let boot = b.boot()?;
    // Removing our anchor is always scoped, including stale/legacy records.
    b.pf(&["-a", ANCHOR, "-F", "rules"])?;
    if !canonical(&b.pf(&["-a", ANCHOR, "-sr"])?).is_empty() {
        return Err("本应用 PF 规则未清理，恢复记录已保留".into());
    }
    if r.boot_session.is_empty() && !r.token.is_empty() {
        return Err("旧版 PF 令牌所属启动会话未知；本应用规则已清理，但不能释放未知引用".into());
    }
    if r.boot_session == boot
        && r.token.is_empty()
        && !references(&b.pf(&["-s", "References"])?)?.is_empty()
    {
        return Err("PF 启用事务未记录令牌；本应用规则已清理，但不能释放无法确认归属的引用".into());
    }
    if r.boot_session == boot && !r.token.is_empty() {
        if references(&b.pf(&["-s", "References"])?)?.contains(&r.token) {
            let result = b.pf(&["-X", &r.token]);
            if references(&b.pf(&["-s", "References"])?)?.contains(&r.token) {
                return Err(result
                    .err()
                    .unwrap_or_else(|| "本应用 PF 引用未释放，恢复记录已保留".into()));
            }
        }
    }
    // A prior boot's token must never be sent to -X: values may be reused.
    b.forget()
}
pub fn pending(root: &Path) -> bool {
    match fs::symlink_metadata(root.join(RECORD)) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}
pub fn active(root: &Path) -> bool {
    verify(root).is_ok()
}
pub fn verify(root: &Path) -> Result<()> {
    let mut b = System { root };
    let r = b.load()?.ok_or("断网保护尚未启用")?;
    let boot = b.boot()?;
    verify_record(&mut b, &r, &boot)
}
pub fn enable(root: &Path, config: &Value, allow_lan: bool) -> Result<()> {
    enable_with(&mut System { root }, config, allow_lan)
}
pub fn release(root: &Path) -> Result<()> {
    release_with(&mut System { root })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn public_direct_policy_is_rejected_before_guard_activation() {
        let mut c = config();
        c["outbounds"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"tag":"direct","protocol":"freedom"}));
        c["routing"] = serde_json::json!({"rules":[{"type":"field","outboundTag":"direct","domain":["example.test"]}]});
        assert!(rules(&c, true).is_err());
        for ip in [
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "fc00::/7",
            "fe80::/10",
            "::1/128",
        ] {
            c["routing"]["rules"][0] =
                serde_json::json!({"type":"field","outboundTag":"direct","ip":[ip]});
            assert!(rules(&c, true).is_ok(), "{ip}");
            assert!(rules(&c, false).is_err());
        }
        for ip in [
            "10.0.0.0/7",
            "172.16.0.0/11",
            "fc00::/6",
            "::/0",
            "geoip:cn",
            "203.0.113.0/24",
        ] {
            c["routing"]["rules"][0]["ip"] = serde_json::json!([ip]);
            assert!(rules(&c, true).is_err(), "{ip}");
        }
        c["routing"] = serde_json::json!({"rules":[{"balancerTag":"all"}],"balancers":[{"tag":"all","selector":[""]}]});
        assert!(rules(&c, true).is_err());
    }
    const BOOT: &str = "11111111-2222-3333-4444-555555555555";
    const PREVIOUS: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    fn config() -> Value {
        serde_json::json!({"outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.8","port":443}]}}]})
    }
    fn refs(tokens: &[&str]) -> String {
        if tokens.is_empty() {
            return "No pf starter references held\n".into();
        }
        let mut s = format!(
            "TOKENS:\n{:<8} {:<28} {:<24} {}\n",
            "PID", "Process Name", "TOKEN", "TIMESTAMP"
        );
        for token in tokens {
            s.push_str(&format!(
                "{:<8} {:<28} {:<24} {}\n",
                123, "pfctl", token, "0 days 00:00:01"
            ));
        }
        s
    }
    #[derive(Default)]
    struct Mock {
        record: Option<Record>,
        enabled: bool,
        tokens: BTreeSet<String>,
        anchor: String,
        source: String,
        calls: Vec<Vec<String>>,
        main: Option<String>,
        children: Option<String>,
        foreign: String,
        states: String,
        fail_release_after_success: bool,
    }
    impl Backend for Mock {
        fn pf(&mut self, args: &[&str]) -> Result<String> {
            self.calls
                .push(args.iter().map(|s| s.to_string()).collect());
            match args {
                ["-sr"] => Ok(self
                    .main
                    .clone()
                    .unwrap_or_else(|| "anchor \"com.apple/*\" all".into())),
                ["-s", "Interfaces", "-v"] => Ok("lo0 (skip)\nen0\nutun66\n".into()),
                ["-s", "info"] => Ok(format!(
                    "Status: {} for 0 days 00:00:01\n",
                    if self.enabled { "Enabled" } else { "Disabled" }
                )),
                ["-s", "References"] => Ok(refs(
                    &self.tokens.iter().map(String::as_str).collect::<Vec<_>>(),
                )),
                ["-ss"] => Ok(self.states.clone()),
                ["-a", "com.apple", "-s", "Anchors"] => Ok(self
                    .children
                    .clone()
                    .unwrap_or_else(|| "000.ai-free-vpn".into())),
                ["-a", a, "-sr"] if *a == ANCHOR => Ok(self.anchor.clone()),
                ["-a", _, "-sr"] => Ok(self.foreign.clone()),
                ["-n", "-v", "-a", a, "-f", "/private/mock.pf"] if *a == ANCHOR => {
                    Ok(self.source.clone())
                }
                ["-a", a, "-f", "/private/mock.pf"] if *a == ANCHOR => {
                    self.anchor = self.source.clone();
                    Ok(String::new())
                }
                ["-a", a, "-F", "rules"] if *a == ANCHOR => {
                    self.anchor.clear();
                    Ok(String::new())
                }
                ["-E"] => {
                    self.enabled = true;
                    self.tokens.insert("100".into());
                    Ok("pf enabled\nToken : 100\n".into())
                }
                ["-X", token] => {
                    self.tokens.remove(*token);
                    self.enabled = !self.tokens.is_empty();
                    if self.fail_release_after_success {
                        Err("lost acknowledgement".into())
                    } else {
                        Ok(String::new())
                    }
                }
                _ => panic!("unexpected PF call: {args:?}"),
            }
        }
        fn boot(&mut self) -> Result<String> {
            Ok(BOOT.into())
        }
        fn load(&mut self) -> Result<Option<Record>> {
            Ok(self.record.clone())
        }
        fn save(&mut self, r: &Record) -> Result<()> {
            self.record = Some(r.clone());
            Ok(())
        }
        fn rules_file(&mut self, rules: &str) -> Result<String> {
            self.source = rules.into();
            Ok("/private/mock.pf".into())
        }
        fn forget(&mut self) -> Result<()> {
            self.record = None;
            Ok(())
        }
    }
    #[test]
    fn default_blocks_both_families_and_never_opens_public_dns() {
        let r = rules(&config(), false).unwrap();
        assert!(r.contains("to 192.0.2.8 port 443"));
        assert!(r.ends_with("block drop out quick all\n"));
        assert!(!r.contains("port 53"));
        assert!(!r.contains("192.168.0.0/16"));
    }
    #[test]
    fn refuses_dns_names_injection_and_loopback_escape() {
        for address in ["example.org", "192.0.2.1\npass out all", "127.0.0.1"] {
            let c = serde_json::json!({"outbounds":[{"protocol":"socks","settings":{"servers":[{"address":address,"port":1080}]}}]});
            assert!(rules(&c, false).is_err());
        }
    }
    #[test]
    fn hook_must_be_unconditional_and_cannot_have_other_filter_paths() {
        for text in [
            "pass out all",
            "anchor \"com.apple/*\" inet all",
            "anchor \"com.apple/*\" in all",
            "anchor \"com.apple/*\" on en0 all",
            "anchor \"foreign/*\" all\nanchor \"com.apple/*\" all",
            "pass out quick all\nanchor \"com.apple/*\"",
            "anchor \"com.apple/*\" all\npass in all",
            "anchor \"com.apple/*\" all\nanchor \"com.apple/*\" all",
        ] {
            assert!(verify_main(text).is_err(), "{text}");
        }
        assert!(
            verify_main("scrub-anchor \"com.apple/*\" all\nanchor \"com.apple/*\" all").is_ok()
        );
    }
    #[test]
    fn reference_parser_uses_token_column_not_pid_or_timestamp() {
        assert_eq!(
            references(&refs(&["77", "999"])).unwrap(),
            BTreeSet::from(["77".into(), "999".into()])
        );
        assert!(references("PF not available").is_err());
        assert!(references("").is_err());
        assert!(references(&refs(&["77", "77"])).is_err());
        assert!(returned_token("Token : 1\nToken : 2").is_err());
    }
    #[test]
    fn enable_is_idempotent_and_never_flushes_global_states() {
        let mut b = Mock::default();
        enable_with(&mut b, &config(), false).unwrap();
        enable_with(&mut b, &config(), false).unwrap();
        assert_eq!(b.calls.iter().filter(|a| a.as_slice() == ["-E"]).count(), 1);
        assert!(!b.calls.iter().any(|a| a.as_slice() == ["-F", "states"]));
        assert!(enable_with(&mut b, &config(), true).is_err());
        release_with(&mut b).unwrap();
        release_with(&mut b).unwrap();
        assert_eq!(
            b.calls
                .iter()
                .filter(|a| a.first().map(String::as_str) == Some("-X"))
                .count(),
            1
        );
    }
    #[test]
    fn stale_boot_token_is_never_released_even_when_value_reused() {
        let mut b = Mock {
            record: Some(Record {
                token: "100".into(),
                boot_session: PREVIOUS.into(),
                rules_digest: "old".into(),
                requested_digest: "old".into(),
            }),
            tokens: BTreeSet::from(["100".into()]),
            enabled: true,
            ..Default::default()
        };
        release_with(&mut b).unwrap();
        assert!(b.tokens.contains("100"));
        assert!(!b.calls.iter().any(|a| a[0] == "-X"));
        assert!(b.record.is_none());
    }
    #[test]
    fn absent_reference_and_lost_release_ack_are_idempotent() {
        for missing in [false, true] {
            let mut b = Mock::default();
            enable_with(&mut b, &config(), false).unwrap();
            b.fail_release_after_success = true;
            if missing {
                b.tokens.clear();
            }
            release_with(&mut b).unwrap();
            assert!(b.record.is_none());
            assert!(b.tokens.is_empty());
        }
    }
    #[test]
    fn verification_checks_kernel_not_just_record() {
        let mut b = Mock::default();
        enable_with(&mut b, &config(), false).unwrap();
        let r = b.record.clone().unwrap();
        b.enabled = false;
        assert!(verify_record(&mut b, &r, BOOT).is_err());
        b.enabled = true;
        b.anchor = "pass out all".into();
        assert!(verify_record(&mut b, &r, BOOT).is_err());
        assert!(verify_record(&mut b, &r, PREVIOUS).is_err());
    }
    #[test]
    fn refuses_foreign_rules_existing_states_and_foreign_enable_without_mutation() {
        for which in 0..4 {
            let mut b = Mock::default();
            match which {
                0 => {
                    b.children = Some("other".into());
                    b.foreign = "pass out quick all".into()
                }
                1 => b.states = "existing connection".into(),
                2 => b.enabled = true,
                _ => b.tokens.insert("other".into()).then_some(()).unwrap(),
            };
            assert!(enable_with(&mut b, &config(), false).is_err());
            assert!(b.record.is_none());
            assert!(
                !b.calls
                    .iter()
                    .any(|a| a[0] == "-E" || a.contains(&"-f".into()) || a.contains(&"-F".into()))
            );
        }
    }
    #[test]
    fn legacy_record_never_releases_unverifiable_token() {
        let r: Record = serde_json::from_str("{\"token\":\"100\"}").unwrap();
        let mut b = Mock {
            record: Some(r),
            tokens: BTreeSet::from(["100".into()]),
            ..Default::default()
        };
        assert!(release_with(&mut b).is_err());
        assert!(b.record.is_some());
        assert!(!b.calls.iter().any(|a| a[0] == "-X"));
    }
    #[test]
    fn stale_boot_record_can_enable_again_without_releasing_old_token() {
        let mut b = Mock {
            record: Some(Record {
                token: "77".into(),
                boot_session: PREVIOUS.into(),
                rules_digest: "old".into(),
                requested_digest: "old".into(),
            }),
            ..Default::default()
        };
        enable_with(&mut b, &config(), false).unwrap();
        assert_eq!(b.record.as_ref().unwrap().boot_session, BOOT);
        assert!(!b.calls.iter().any(|a| a[0] == "-X"));
    }
    #[test]
    fn incomplete_acquisition_preserves_uncertain_reference_for_recovery() {
        let mut b = Mock {
            record: Some(Record {
                token: String::new(),
                boot_session: BOOT.into(),
                rules_digest: "pending".into(),
                requested_digest: "pending".into(),
            }),
            tokens: BTreeSet::from(["100".into()]),
            ..Default::default()
        };
        assert!(release_with(&mut b).is_err());
        assert!(b.record.is_some());
        assert!(b.tokens.contains("100"));
        assert!(!b.calls.iter().any(|a| a[0] == "-X"));
    }
    #[test]
    fn external_state_invalidates_guard_and_release_preserves_foreign_reference() {
        let mut b = Mock::default();
        enable_with(&mut b, &config(), false).unwrap();
        let r = b.record.clone().unwrap();
        b.states = "unknown state".into();
        assert!(verify_record(&mut b, &r, BOOT).is_err());
        b.tokens.insert("777".into());
        release_with(&mut b).unwrap();
        assert_eq!(b.tokens, BTreeSet::from(["777".into()]));
        assert!(b.enabled);
        assert!(!b.calls.iter().any(|a| a.as_slice() == ["-F", "states"]));
    }
}
