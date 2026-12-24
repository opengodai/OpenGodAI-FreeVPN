use ai_free_vpn_model::{FinalExit, NetworkSettings, ProfileSummary, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const REFUSED: &str = "官方 Xray 配置校验未通过，请检查节点、DNS 与路由规则；当前配置未改变";

mod auto;
pub(crate) mod exit;
mod profiles;
mod proxy;
pub(crate) use profiles::unusable;
use profiles::{Profile, Store, full_profile, presented, profile};
pub struct Engine {
    #[cfg(target_os = "android")]
    mobile_generation: u64,
    #[cfg(target_os = "android")]
    mobile_publication: JournalCursor,
    #[cfg(target_os = "android")]
    mobile_status_file: Option<PathBuf>,
    store: Store,
    committed_store: Store,
    root: PathBuf,
    core: PathBuf,
    version: String,
    child: Option<Child>,
    tun_input: Option<crate::privacy::TransientInput>,
    helper: bool,
    state: String,
    error: Option<String>,
    network: NetworkSettings,
    connected_since: Option<u64>,
    stats_port: Option<u16>,
    log_offset: u64,
    log_partial: String,
    log_redactions: Vec<String>,
    /// Line tags and node names of the running automatic selection; empty for any other node.
    auto_lines: Vec<(String, String)>,
    /// Tags of the running ways out whose bytes are shown per policy.
    policies: Vec<String>,
    connect_ticket: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Counts the choices of other nodes or settings. What the last connection ended with says
    /// nothing about them, so whoever shows it drops it when this number changes.
    pub(crate) choices: u64,
}
fn core_generation(ready: &Value, helper: Option<u32>) -> u64 {
    // Older helpers report only the PID. The launch counter covers PID reuse
    // when the UI was asleep through an entire supervisor restart.
    let pid = ready["corePid"]
        .as_u64()
        .unwrap_or_else(|| u64::from(helper.unwrap_or(0)));
    (ready["coreLaunch"].as_u64().unwrap_or(0) << 32) | pid
}

struct PreparedStart {
    tun: bool,
    runtime: PathBuf,
    path: PathBuf,
    guarded: bool,
    recovery_pending: bool,
}
#[cfg(any(target_os = "macos", test))]
fn parse_connected_system_vpn(text: &str) -> Option<String> {
    text.lines()
        .find(|line| line.contains("(Connected)") || line.contains("(Connecting)"))
        .map(|line| line.split('"').nth(1).unwrap_or("系统 VPN").to_owned())
}
#[cfg(all(target_os = "macos", not(test)))]
fn connected_system_vpn() -> Result<Option<String>, String> {
    let output = Command::new("/usr/sbin/scutil")
        .args(["--nc", "list"])
        .output()
        .map_err(|_| "E_VPN_STATUS")?;
    if !output.status.success() {
        return Err("E_VPN_STATUS".into());
    }
    Ok(parse_connected_system_vpn(&String::from_utf8_lossy(
        &output.stdout,
    )))
}
#[cfg(any(not(target_os = "macos"), test))]
fn connected_system_vpn() -> Result<Option<String>, String> {
    Ok(None)
}

pub(crate) use crate::private_fs::{private_dir, private_write};

// Previously unsupported toggles in old stores must never opt users into
// new unattended behavior. Record the platform only on an explicit settings save.
fn load_network(bytes: &[u8], platform: &str) -> Result<NetworkSettings, serde_json::Error> {
    let mut settings: NetworkSettings = serde_json::from_slice(bytes)?;
    // Up to 0.1.15 a rule could name the files of the core this way. It means the same.
    for line in settings.rules.iter_mut().flat_map(|rule| &mut rule.domains) {
        if let Some(code) = line.strip_prefix("ext:geosite.dat:") {
            *line = format!("geosite:{code}");
        }
    }
    if matches!(platform, "windows" | "linux") {
        #[derive(Deserialize)]
        struct Consent {
            #[serde(default, rename = "desktopConsent")]
            platform: String,
        }
        let consent: Consent = serde_json::from_slice(bytes)?;
        if consent.platform != platform {
            settings.auto_connect = false;
            settings.start_at_login = false;
            if platform == "windows" {
                settings.auto_reconnect = false;
            }
        }
    }
    Ok(settings)
}
fn stored_network(
    settings: &NetworkSettings,
    platform: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    let mut value = serde_json::to_value(settings)?;
    if matches!(platform, "windows" | "linux") {
        value["desktopConsent"] = json!(platform);
    }
    serde_json::to_vec_pretty(&value)
}

/// A subscription update that would change what the running connection is made of.
pub(crate) const IN_USE: &str = "正在使用的线路有变化，断开连接后再更新此订阅";
/// The longest a check of a configuration by the core may take.
#[cfg(not(target_os = "android"))]
const VALIDATION: std::time::Duration = std::time::Duration::from_secs(60);
/// Whether a program ended well. None if it did not end in time; it is stopped then.
#[cfg(not(target_os = "android"))]
fn finished(child: &mut Child, limit: std::time::Duration) -> Option<bool> {
    let deadline = std::time::Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
/// The longest node list a start reads.
const STORE_LIMIT: usize = 32 * 1024 * 1024;
struct Stored {
    store: Store,
    network: NetworkSettings,
    store_record: Option<crate::secure_store::Record>,
    network_record: Option<crate::secure_store::Record>,
}
/// What a start reads, with the limits of a start. A restored backup has to pass it as well.
fn stored(root: &Path) -> Result<Stored, Box<dyn std::error::Error>> {
    let network_record = crate::secure_store::read(root, "network.json", 32 * 1024 * 1024)?;
    let mut network = if let Some(record) = &network_record {
        let settings = load_network(&record.bytes, std::env::consts::OS)?;
        crate::network::validate_stored(&settings)?;
        settings
    } else {
        NetworkSettings::default()
    };
    let store_record = crate::secure_store::read(root, "profiles.json", STORE_LIMIT)?;
    let store = if let Some(record) = &store_record {
        serde_json::from_slice::<Store>(&record.bytes)?
    } else {
        Store {
            profiles: vec![],
            selected: None,
            exit: None,
            mode: "tun".into(),
        }
    };
    if !["tun", "socks"].contains(&store.mode.as_str()) {
        return Err("E_STORE_MODE".into());
    }
    ai_free_vpn_model::capabilities::Capabilities::for_platform(std::env::consts::OS)
        .for_mode(&store.mode)
        .normalize_legacy(&mut network);
    // Parse every legacy store before replacing its plaintext. Recoverable
    // transactions have already been handled, so no plaintext backup remains.
    #[cfg(not(target_os = "ios"))]
    crate::subscriptions::migrate(root).map_err(io::Error::other)?;
    Ok(Stored {
        store,
        network,
        store_record,
        network_record,
    })
}

impl Engine {
    pub fn new(resource: PathBuf, root: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        private_dir(&root)?;
        crate::storage::recover(&root)?;
        private_dir(&root.join("runtime"))?;
        crate::privacy::purge_legacy(&root)?;
        let Stored {
            store,
            network,
            store_record,
            network_record,
        } = stored(&root)?;
        if let Some(record) = &store_record {
            crate::secure_store::migrate(&root, "profiles.json", record)?;
        } else {
            crate::secure_store::write(
                &root,
                "profiles.json",
                &serde_json::to_vec_pretty(&store)?,
            )?;
        }
        if let Some(record) = &network_record {
            crate::secure_store::migrate(&root, "network.json", record)?;
        }
        if let Some(cache) =
            crate::secure_store::read(&root, "runtime/endpoint-cache.json", 1048576)?
        {
            // Preserve address snapshots used to reconnect while the network is
            // guarded. This derived cache must not expose outbound credentials.
            let _: Value = serde_json::from_slice(&cache.bytes)?;
            crate::secure_store::migrate(&root, "runtime/endpoint-cache.json", &cache)?;
        }
        crate::secure_store::finish_migration(&root)?;
        crate::privacy::purge_runtime_configs(&root)?;
        let filename = if cfg!(windows) { "xray.exe" } else { "xray" };
        // Executables and rules are distributed together in the application.
        // Preserve legacy downloads, but never select or refresh them.
        let core = resource.join("xray").join(filename);
        let version = Command::new(&core)
            .arg("version")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .and_then(|out| out.lines().next().map(str::to_owned))
            .unwrap_or_else(|| "内核未安装".into());
        Ok(Self {
            #[cfg(target_os = "android")]
            mobile_generation: 0,
            #[cfg(target_os = "android")]
            mobile_publication: JournalCursor::default(),
            #[cfg(target_os = "android")]
            mobile_status_file: None,
            committed_store: store.clone(),
            store,
            root,
            core,
            version,
            child: None,
            tun_input: None,
            helper: false,
            state: "disconnected".into(),
            error: None,
            network,
            connected_since: None,
            stats_port: None,
            log_offset: 0,
            log_partial: String::new(),
            log_redactions: vec![],
            auto_lines: vec![],
            policies: vec![],
            connect_ticket: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            choices: 0,
        })
    }

    fn persist(&mut self) -> Result<(), String> {
        let bytes = serde_json::to_vec(&self.store).map_err(|_| "保存失败".to_owned());
        let result = bytes.and_then(|bytes| {
            // The next start would refuse a longer list, and with it every node.
            if bytes.len() > STORE_LIMIT {
                return Err("节点过多，无法保存；请删除不再使用的订阅或节点".into());
            }
            crate::secure_store::write(&self.root, "profiles.json", &bytes)
                .map_err(|_| "无法写入私有配置".into())
        });
        match &result {
            Ok(()) => {
                let other = self.store.in_use() != self.committed_store.in_use();
                self.committed_store = self.store.clone();
                if other && self.ensure_stopped().is_ok() {
                    self.settled();
                }
            }
            Err(_) => self.store = self.committed_store.clone(),
        }
        result
    }
    pub(crate) fn source_transaction<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let transaction =
            crate::storage::Transaction::begin(&self.root).map_err(|_| "无法准备订阅事务")?;
        let before = self.store.clone();
        let outcome = operation(self).and_then(|value| {
            transaction
                .commit()
                .map(|_| value)
                .map_err(|_| "无法提交订阅事务".into())
        });
        if outcome.is_err() {
            self.store = before.clone();
            self.committed_store = before;
            crate::storage::recover(&self.root)
                .map_err(|_| "订阅事务恢复失败；请修复磁盘后重启，事务记录已保留")?;
        }
        outcome
    }
    /// Nodes and network settings in their stored form, for the encrypted backup.
    pub(crate) fn stored_state(&self) -> Result<(Value, NetworkSettings), String> {
        let nodes = serde_json::to_value(&self.store).map_err(|_| "无法读取节点配置")?;
        Ok((nodes, self.network.clone()))
    }
    /// Puts a backup in the place of everything stored, or changes nothing. `files` are further
    /// files of the application folder. Returns how many nodes were left out as unusable.
    pub(crate) fn replace_all(
        &mut self,
        nodes: Value,
        network: NetworkSettings,
        sources: &[u8],
        files: &[(&str, Vec<u8>)],
    ) -> Result<usize, String> {
        self.ensure_stopped()?;
        let state = self.snapshot();
        if state.guard_active || state.recovery_pending {
            return Err("E_RECOVERY_PENDING".into());
        }
        let (store, unusable) = profiles::restored(nodes)?;
        crate::network::validate_stored(&network)?;
        let transaction =
            crate::storage::Transaction::begin_all(&self.root).map_err(|_| "无法准备恢复备份")?;
        let before = self.store.clone();
        let outcome = (|| {
            self.store = store;
            self.prune_automatic_entries();
            self.keep_selection(None);
            self.persist()?;
            let write = |name: &str, bytes: &[u8]| {
                crate::secure_store::write(&self.root, name, bytes).map_err(|_| "无法写入备份内容")
            };
            write("sources.json", sources)?;
            write(
                "network.json",
                &stored_network(&network, std::env::consts::OS).map_err(|_| "网络配置保存失败")?,
            )?;
            for (name, bytes) in files {
                private_write(&self.root.join(name), bytes).map_err(|_| "无法写入备份内容")?;
            }
            // The next start reads the same files. What it would refuse must not be committed.
            stored(&self.root).map_err(|_| "备份内容无效，未修改当前数据")?;
            transaction.commit().map_err(|_| "无法写入备份内容".into())
        })();
        if let Err(error) = outcome {
            self.store = before.clone();
            self.committed_store = before;
            crate::storage::recover(&self.root)
                .map_err(|_| "恢复未完成，原有数据的记录已保留；请重启应用")?;
            return Err(error);
        }
        self.network = network;
        self.settled();
        crate::routing_assets::prune(&self.root, &self.network.routing_assets);
        // Addresses and credentials of the former node.
        let _ = fs::remove_file(self.root.join("runtime/endpoint-cache.json"));
        Ok(unusable)
    }
    /// The state of a connection without a core, for tests of what it holds back.
    #[cfg(test)]
    pub(crate) fn pretend(&mut self, state: &str) {
        self.state = state.into();
        self.connect_ticket
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
    /// The state, and a number that is another one for every connection. None as long as a phone
    /// has not said yet whether its VPN runs beside this interface.
    #[cfg(not(target_os = "ios"))]
    pub(crate) fn connection(&mut self) -> Option<(String, u64)> {
        #[cfg(target_os = "android")]
        if self.mobile_publication.latest == 0 {
            return None;
        }
        let state = self.snapshot().state;
        #[cfg(target_os = "android")]
        let number = self.mobile_generation;
        #[cfg(not(target_os = "android"))]
        let number = self.connection_revision();
        Some((state, number))
    }
    pub(crate) fn ensure_stopped(&self) -> Result<(), String> {
        if self.child.is_some()
            || ["connected", "connecting", "reconnecting", "disconnecting"]
                .contains(&self.state.as_str())
        {
            Err("请先断开连接再修改配置".into())
        } else {
            Ok(())
        }
    }
    pub fn select(&mut self, id: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        if !self.store.profiles.iter().any(|p| p.summary.id == id) {
            return Err("节点不存在".into());
        }
        self.store.selected = Some(id.into());
        self.persist()
    }
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 120 {
            return Err("名称长度应为 1–120 个字符".into());
        }
        let profile = self
            .store
            .profiles
            .iter_mut()
            .find(|p| p.summary.id == id)
            .ok_or("节点不存在")?;
        profile.renamed |= profile.summary.name != name;
        profile.summary.name = name.into();
        if let Some(exit) = self.store.exit.as_mut().filter(|exit| exit.id == id) {
            exit.name = name.into();
        }
        self.persist()?;

        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        if !self.store.profiles.iter().any(|p| p.summary.id == id) {
            return Err("节点不存在".into());
        }
        let source = self.selected_source();
        self.store.profiles.retain(|p| p.summary.id != id);
        self.prune_automatic_entries();
        self.keep_selection(source.as_deref());
        self.persist()?;

        Ok(())
    }
    /// The subscription the selected node came from, read before nodes are taken away.
    fn selected_source(&self) -> Option<String> {
        self.store
            .profiles
            .iter()
            .find(|p| Some(&p.summary.id) == self.store.selected.as_ref())
            .and_then(|p| p.subscription_id.clone())
    }
    /// Chooses the node behind the selected one, or none.
    pub fn set_final_exit(&mut self, id: Option<&str>) -> Result<(), String> {
        self.ensure_stopped()?;
        let chosen = match id {
            None => None,
            Some(id) => {
                let node = self.store.node(id).ok_or("节点不存在")?;
                if !exit::usable(node) {
                    return Err(exit::UNFIT.into());
                }
                Some(exit::Exit::to(node))
            }
        };
        let previous = std::mem::replace(&mut self.store.exit, chosen);
        // The core judges a new chain now, not when a connection starts. Turning the exit off
        // always works.
        if self.store.exit.is_some() {
            let selected = self.store.selected.as_deref();
            let fits = match selected.and_then(|id| self.store.node(id)) {
                Some(entry) => self.store.exit_behind(entry).map(|_| ()),
                None => Ok(()),
            };
            if let Err(error) = fits.and_then(|()| self.check_route(&self.network)) {
                self.store.exit = previous;
                return Err(error);
            }
        } else {
            self.keep_selection(None);
        }
        self.persist()?;
        self.settled();
        Ok(())
    }
    /// What the last connection ended with says nothing about a new choice of nodes or settings.
    fn settled(&mut self) {
        if self.state == "error" {
            self.state = "disconnected".into();
        }
        self.error = None;
        self.choices += 1;
        #[cfg(target_os = "android")]
        self.mobile_publication.settle();
    }
    /// `settings` without the switched-on rules whose data is not on this device. They must not
    /// count against a node or another setting. A connection keeps them and is refused.
    fn judging(&self, settings: &NetworkSettings) -> NetworkSettings {
        let mut settings = settings.clone();
        for index in crate::routing_assets::waiting(&self.root, &settings) {
            settings.rules[index].enabled = false;
        }
        settings
    }
    /// What the selected node, the exit and these settings would run. No node, nothing to run.
    fn check_route(&self, settings: &NetworkSettings) -> Result<(), String> {
        let selected = self.store.selected.as_deref();
        let Some(entry) = selected.and_then(|id| self.store.node(id)) else {
            return Ok(());
        };
        // A lost exit is reported by the connection; it must not stand in the way of settings.
        let exit = self.store.exit_behind(entry).unwrap_or(None);
        let settings = self.judging(settings);
        let (config, _) = self.graph(entry, exit, self.store.mode == "tun", &settings)?;
        self.validate_value(&config)
    }
    /// What a connection through the selected node runs, and the lines of its automatic selection.
    fn route(&self, tun: bool) -> Result<(Value, Vec<(String, String)>), String> {
        let selected = self.store.selected.as_deref();
        let entry = selected
            .and_then(|id| self.store.node(id))
            .ok_or("请先选择节点")?;
        self.graph(entry, self.store.exit_behind(entry)?, tun, &self.network)
    }
    fn graph(
        &self,
        entry: &Profile,
        exit: Option<&Profile>,
        tun: bool,
        settings: &NetworkSettings,
    ) -> Result<(Value, Vec<(String, String)>), String> {
        if let Some(source) = &entry.full_config {
            let mut config = crate::full_config::runtime(source, tun, settings)?;
            exit::settle(&mut config);
            return Ok((config, vec![]));
        }
        let (mut config, lines) = if entry.summary.automatic {
            self.pool(entry, tun, settings)?
        } else {
            // Phones always accepted this combination; there is simply nothing to split then.
            if !cfg!(any(target_os = "android", target_os = "ios")) {
                validate_transport_options(&entry.outbound, settings)?;
            }
            let mut config = build_config(entry.standalone()?, tun);
            crate::network::apply(&mut config, settings);
            (config, vec![])
        };
        if let Some(node) = exit {
            exit::append(&mut config, node)?;
        }
        exit::settle(&mut config);
        Ok((config, lines))
    }
    /// When the selected node is gone, stay with its subscription as long as that has a node.
    fn keep_selection(&mut self, source: Option<&str>) {
        let profiles = &self.store.profiles;
        if profiles
            .iter()
            .any(|p| Some(&p.summary.id) == self.store.selected.as_ref())
        {
            return;
        }
        // With an exit chosen, only a node that leads there is picked. The exit itself or a
        // complete configuration would drop a hop without a word, so the person is asked instead.
        let exit = self.store.exit.as_ref();
        let exit = exit.and_then(|exit| self.store.node(&exit.id));
        let chained = exit.is_some_and(exit::usable);
        let fits = |p: &&Profile| {
            !p.summary.automatic && (!chained || matches!(self.store.exit_behind(p), Ok(Some(_))))
        };
        let own = |p: &&Profile| source.is_some() && p.subscription_id.as_deref() == source;
        self.store.selected = match profiles.iter().find(|p| own(p) && fits(p)) {
            Some(line) => Some(line.summary.id.clone()),
            None if chained => profiles.iter().find(fits).map(|p| p.summary.id.clone()),
            None => profiles::first_choice(profiles),
        };
    }
    /// An automatic entry promises at least two usable plain lines of one subscription. A line
    /// removal or edit can break that promise, so retire the entry and keep a real selection.
    fn prune_automatic_entries(&mut self) {
        let stale: Vec<String> = self
            .store
            .profiles
            .iter()
            .filter(|p| p.summary.automatic)
            .filter(|p| auto::members(&self.store, p).len() < 2)
            .map(|p| p.summary.id.clone())
            .collect();
        if stale.is_empty() {
            return;
        }
        let source = self.selected_source();
        self.store
            .profiles
            .retain(|p| !stale.contains(&p.summary.id));
        if self
            .store
            .selected
            .as_ref()
            .is_none_or(|id| stale.contains(id))
        {
            self.keep_selection(source.as_deref());
        }
    }
    pub fn set_mode(&mut self, mode: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        if !["tun", "socks"].contains(&mode) {
            return Err("无效连接模式".into());
        }
        if cfg!(any(target_os = "android", target_os = "ios")) && mode != "tun" {
            return Err("移动端使用系统 VPN 隧道".into());
        }
        ai_free_vpn_model::capabilities::Capabilities::for_platform(std::env::consts::OS)
            .for_mode(mode)
            .validate_network(&self.network)?;
        self.store.mode = mode.into();
        self.persist()
    }
    pub fn batch_profiles(
        &mut self,
        ids: &[String],
        group: Option<&str>,
        remove: bool,
    ) -> Result<(), String> {
        self.ensure_stopped()?;
        if ids.is_empty() || ids.len() > 500 {
            return Err("请选择 1–500 个节点".into());
        }
        let keys: std::collections::HashSet<_> = ids.iter().collect();
        let source = self.selected_source();
        if keys
            .iter()
            .any(|id| !self.store.profiles.iter().any(|p| &p.summary.id == *id))
        {
            return Err("批量操作包含不存在的节点，未修改配置".into());
        }
        let group = group.unwrap_or("").trim();
        if group.chars().count() > 80 || group.chars().any(char::is_control) {
            return Err("分组名称应为 0–80 个可显示字符".into());
        }
        let previous = self.store.clone();
        if remove {
            self.store
                .profiles
                .retain(|p| !keys.contains(&p.summary.id));
        } else {
            for p in self
                .store
                .profiles
                .iter_mut()
                .filter(|p| keys.contains(&p.summary.id))
            {
                p.summary.group = group.to_owned();
            }
        }
        self.prune_automatic_entries();
        self.keep_selection(source.as_deref());
        if let Err(e) = self.persist() {
            self.store = previous;
            return Err(e);
        }
        Ok(())
    }
    pub fn import(&mut self, source: &str, name: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        if source.len() > 4 * 1024 * 1024 {
            return Err("配置不得超过 4 MB".into());
        }
        let config: Value =
            serde_json::from_str(source).map_err(|_| "请粘贴有效的 Xray JSON 配置")?;
        if crate::full_config::is_full(&config) {
            let title = if name.trim().is_empty() {
                config["remarks"]
                    .as_str()
                    .or_else(|| config["name"].as_str())
                    .unwrap_or("完整 Xray 配置")
            } else {
                name
            };
            let mut p = full_profile(title, &config)?;
            p.summary.id = format!(
                "full-{}",
                crate::digest::hash(&serde_json::to_vec(&config).map_err(|_| "配置无法序列化")?)
            );
            if self
                .store
                .profiles
                .iter()
                .any(|old| old.summary.id == p.summary.id)
            {
                return Err("完整配置已存在".into());
            }
            self.validate_value(&crate::full_config::runtime(
                &config,
                self.store.mode == "tun",
                &self.network,
            )?)?;
            p.full_config = Some(config);
            p.summary.full_config = true;
            let previous = self.store.clone();
            self.store.profiles.push(p);
            self.keep_selection(None);
            if let Err(e) = self.persist() {
                self.store = previous;
                return Err(e);
            }

            return Ok(());
        }
        let outbounds = config["outbounds"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![config]);
        let mut imported = vec![];
        for mut outbound in outbounds {
            let metadata = outbound
                .as_object_mut()
                .and_then(|object| object.remove("_aiFreeVpnImport"));
            let imported_name = if name.trim().is_empty() {
                metadata
                    .as_ref()
                    .and_then(|value| value["name"].as_str())
                    .or_else(|| outbound["tag"].as_str())
                    .unwrap_or("自定义节点")
                    .to_string()
            } else {
                name.to_string()
            };
            let mut imported_profile = profile(&imported_name, outbound)?;
            imported_profile.import_metadata = metadata;
            if !self
                .store
                .profiles
                .iter()
                .chain(imported.iter())
                .any(|p: &Profile| p.summary.id == imported_profile.summary.id)
            {
                imported.push(imported_profile);
            }
        }
        if imported.is_empty() {
            return Err("没有新的节点，或节点已存在".into());
        }
        #[cfg(target_os = "android")]
        self.validate_lines(&imported)?;
        self.store.profiles.extend(imported);
        self.keep_selection(None);
        self.persist()?;

        Ok(())
    }
    /// Replaces the nodes of a subscription. While a connection runs, everything may change except
    /// the nodes it uses; then nothing is changed and the answer is `IN_USE`.
    pub fn import_subscription(
        &mut self,
        source: &str,
        name: &str,
        id: &str,
    ) -> Result<usize, String> {
        let running = self.ensure_stopped().is_err();
        let config: Value = serde_json::from_str(source).map_err(|_| "订阅配置格式无效")?;
        let outs = config["outbounds"].as_array().ok_or("订阅没有出站节点")?;
        let mut incoming: Vec<Profile> = Vec::new();
        // The core that carries an Android connection judges no other configuration meanwhile.
        let judge = !(cfg!(target_os = "android") && running);
        if crate::full_config::is_full(&config) {
            let tun = self.store.mode == "tun";
            let runtime = crate::full_config::runtime(&config, tun, &self.network)?;
            if judge {
                self.validate_value(&runtime)?;
            }
            let mut p = full_profile(name, &config)?;
            p.summary.id = format!(
                "{}-full-{}",
                id,
                crate::digest::hash(&serde_json::to_vec(&config).map_err(|_| "配置无法序列化")?)
            );
            p.subscription_id = Some(id.into());
            p.full_config = Some(config.clone());
            incoming.push(p);
            if let Some(p) = incoming.last_mut() {
                p.summary.full_config = true;
                p.summary.group = name.to_string();
            }
        } else {
            for out in outs {
                let mut outbound = out.clone();
                let metadata = outbound
                    .as_object_mut()
                    .and_then(|o| o.remove("_aiFreeVpnImport"));
                let title = metadata
                    .as_ref()
                    .and_then(|m| m["name"].as_str())
                    .or_else(|| outbound["tag"].as_str())
                    .unwrap_or(name)
                    .to_owned();
                let mut p = profile(&title, outbound)?;
                p.summary.id = format!("{}-{}", id, p.summary.id);
                p.subscription_id = Some(id.into());
                p.summary.group = name.to_string();
                p.import_metadata = metadata;
                if !incoming
                    .iter()
                    .any(|existing| existing.summary.id == p.summary.id)
                {
                    incoming.push(p)
                }
            }
            if let Some(entry) = auto::entry(id, name, &incoming) {
                incoming.insert(0, entry);
            }
        }
        if incoming.is_empty() {
            return Err("订阅没有可用节点，已保留旧节点".into());
        }
        #[cfg(target_os = "android")]
        if judge {
            self.validate_lines(&incoming)?;
        }
        let count = incoming.iter().filter(|p| !p.summary.automatic).count();
        let previous = self.store.clone();
        for profile in &mut incoming {
            if let Some(existing) = previous
                .profiles
                .iter()
                .find(|p| p.summary.id == profile.summary.id)
            {
                profile.summary.group = existing.summary.group.clone();
                if profile.summary.automatic || existing.keeps_name() {
                    profile.summary.name = existing.summary.name.clone();
                    profile.renamed = true;
                }
            }
        }
        let source = self.selected_source();
        // A line whose parameters changed has a new identity. The selection and the exit follow
        // it by the name the provider gave it.
        let before: Vec<Profile> = previous
            .profiles
            .iter()
            .filter(|p| p.subscription_id.as_deref() == Some(id))
            .cloned()
            .collect();
        let followed = |node: &str| {
            let old = previous.node(node)?;
            old.successor(&incoming).filter(|_| {
                // A name that two lines shared does not tell which of them changed.
                old.successor(&before).is_some()
                    && old.subscription_id.as_deref() == Some(id)
                    && incoming.iter().all(|line| line.summary.id != node)
            })
        };
        if let Some(line) = self.store.selected.as_deref().and_then(&followed) {
            self.store.selected = Some(line.summary.id.clone());
        }
        let exit = self.store.exit.as_ref().map(|exit| exit.id.clone());
        if let Some(line) = exit.as_deref().and_then(&followed) {
            self.store.exit = Some(exit::Exit::to(line));
        }
        // Lines kept from an earlier removal of this source carry the same ids. Take them back
        // instead of storing them twice.
        self.store.profiles.retain(|p| {
            p.subscription_id.as_deref() != Some(id)
                && !incoming.iter().any(|line| line.summary.id == p.summary.id)
        });
        self.store.profiles.extend(incoming);
        self.keep_selection(source.as_deref());
        if running && self.store.in_use() != previous.in_use() {
            self.store = previous;
            return Err(IN_USE.into());
        }
        if let Err(e) = self.persist() {
            self.store = previous;
            return Err(e);
        }

        Ok(count)
    }
    pub fn remove_subscription_nodes(&mut self, id: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        let previous = self.store.clone();
        let source = self.selected_source();
        self.store
            .profiles
            .retain(|p| p.subscription_id.as_deref() != Some(id));
        self.keep_selection(source.as_deref());
        if let Err(e) = self.persist() {
            self.store = previous;
            return Err(e);
        }
        Ok(())
    }
    pub fn detach_subscription(&mut self, id: &str) -> Result<(), String> {
        self.ensure_stopped()?;
        let previous = self.store.clone();
        let source = self.selected_source();
        // The automatic entry reads its lines through the subscription and cannot outlive it.
        self.store
            .profiles
            .retain(|p| !(p.summary.automatic && p.subscription_id.as_deref() == Some(id)));
        self.keep_selection(source.as_deref());
        for p in &mut self.store.profiles {
            if p.subscription_id.as_deref() == Some(id) {
                p.subscription_id = None;
            }
        }
        self.keep_selection(source.as_deref());
        if let Err(e) = self.persist() {
            self.store = previous;
            return Err(e);
        }
        Ok(())
    }
    pub fn profile_config(&self, id: &str) -> Result<String, String> {
        let p = self
            .store
            .profiles
            .iter()
            .find(|p| p.summary.id == id)
            .ok_or("节点不存在")?;
        if p.summary.automatic {
            return Err(auto::NO_CONFIG.into());
        }
        if let Some(config) = &p.full_config {
            return serde_json::to_string_pretty(config).map_err(|_| "无法读取完整配置".into());
        }
        let mut out = p.outbound.clone();
        out["tag"] = json!(p.summary.name);
        serde_json::to_string_pretty(&out).map_err(|_| "无法读取节点配置".into())
    }
    pub(crate) fn routing_root(&self) -> PathBuf {
        self.root.clone()
    }
    pub(crate) fn probe_spec(
        &self,
        id: &str,
        port: u16,
    ) -> Result<(PathBuf, PathBuf, Value), String> {
        let p = self
            .store
            .profiles
            .iter()
            .find(|p| p.summary.id == id)
            .ok_or("E_NODE_NOT_FOUND")?;
        let mut settings = self.judging(&self.network);
        settings.socks_port = port;
        let mut config = if let Some(full) = &p.full_config {
            crate::full_config::runtime(full, false, &settings)?
        } else if p.summary.automatic {
            auto::graph(&self.pool_lines(p)?, false, &settings)?.0
        } else {
            let mut value = build_config(p.standalone()?, false);
            crate::network::apply(&mut value, &settings);
            value
        };
        exit::settle(&mut config);
        config["log"] = json!({"loglevel":"none"});
        Ok((self.core.clone(), self.root.join("probes"), config))
    }
    /// What a probe compares to notice that the node changed while it was measured.
    pub(crate) fn probe_identity(&self, id: &str) -> Result<String, String> {
        let p = self
            .store
            .profiles
            .iter()
            .find(|p| p.summary.id == id)
            .ok_or("节点不存在")?;
        if !p.summary.automatic {
            return self.profile_config(id);
        }
        serde_json::to_string(
            &auto::members(&self.store, p)
                .iter()
                .map(|line| &line.outbound)
                .collect::<Vec<_>>(),
        )
        .map_err(|_| "无法读取节点配置".into())
    }
    pub(crate) fn probe_must_keep_guard(&self) -> bool {
        self.network.kill_switch
    }
    pub fn update_profile_config(
        &mut self,
        id: &str,
        source: &str,
        name: &str,
    ) -> Result<(), String> {
        self.ensure_stopped()?;
        if source.len() > 1024 * 1024 {
            return Err("节点配置过大".into());
        }
        let value: Value = serde_json::from_str(source).map_err(|_| "节点 JSON 格式无效")?;
        let full = crate::full_config::is_full(&value).then(|| value.clone());
        let out = if full.is_some() {
            crate::full_config::primary(&value)?
        } else if value["outbounds"].is_array() {
            value["outbounds"][0].clone()
        } else {
            value
        };
        let previous = self.store.clone();
        let original = self
            .store
            .profiles
            .iter()
            .find(|p| p.summary.id == id)
            .ok_or("节点不存在")?
            .clone();
        if original.summary.automatic {
            return Err(auto::NO_CONFIG.into());
        }
        let label = if name.trim().is_empty() {
            &original.summary.name
        } else {
            name
        };
        let mut p = if let Some(source) = &full {
            full_profile(label, source)?
        } else {
            profile(label, out)?
        };
        p.summary.id = id.into();
        p.import_metadata = original.import_metadata.clone();
        p.renamed = original.renamed || p.summary.name != original.summary.name;
        p.subscription_id = original.subscription_id;
        p.full_config = full;
        p.summary.full_config = p.full_config.is_some();
        p.summary.group = original.summary.group.clone();
        if let Some(config) = &p.full_config {
            self.validate_value(&crate::full_config::runtime(
                config,
                self.store.mode == "tun",
                &self.network,
            )?)?;
        } else {
            self.validate_generated(&p.outbound, &self.judging(&self.network))?;
        }
        let index = self
            .store
            .profiles
            .iter()
            .position(|p| p.summary.id == id)
            .ok_or("节点不存在")?;
        self.store.profiles[index] = p;
        self.prune_automatic_entries();
        if let Err(e) = self.persist() {
            self.store = previous;
            return Err(e);
        }

        Ok(())
    }
    /// The core of a phone judges new lines before they are stored, until it accepts one. A line it
    /// refuses must not keep the others away, here as on a computer: a pool leaves it out, and the
    /// connection says so when somebody chooses it by hand.
    #[cfg(target_os = "android")]
    fn validate_lines(&self, profiles: &[Profile]) -> Result<(), String> {
        let settings = self.judging(&self.network);
        let mut answer = Ok(());
        for line in profiles {
            if line.full_config.is_none() && !line.summary.automatic {
                answer = self.validate_generated(&line.outbound, &settings);
                if answer.is_ok() {
                    break;
                }
            }
        }
        answer
    }
    fn validate_generated(&self, out: &Value, network: &NetworkSettings) -> Result<(), String> {
        validate_transport_options(out, network)?;
        let mut config = build_config(out.clone(), self.store.mode == "tun");
        crate::network::apply(&mut config, network);
        self.validate_value(&config)
    }
    /// The graph of an automatic entry without the lines the core refuses. Tags count every line
    /// of the entry, so an interface that starts beside a running connection names them right.
    fn pool(
        &self,
        entry: &Profile,
        tun: bool,
        settings: &NetworkSettings,
    ) -> Result<(Value, Vec<(String, String)>), String> {
        let accepted = self.pool_lines(entry)?;
        let lines = auto::lines(&self.store, entry);
        let (mut config, mut names) = auto::graph(&lines, tun, settings)?;
        if accepted.len() < lines.len() {
            let mut order = lines.iter();
            names.retain(|_| {
                let line = order.next();
                line.is_some_and(|line| accepted.iter().any(|kept| std::ptr::eq(*kept, *line)))
            });
            if let Some(outbounds) = config["outbounds"].as_array_mut() {
                outbounds.retain(|out| {
                    let tag = out["tag"].as_str().unwrap_or_default();
                    !auto::is_line(tag) || names.iter().any(|(kept, _)| kept == tag)
                });
            }
            auto::reconcile(&mut config)?;
        }
        Ok((config, names))
    }
    /// The lines of an automatic entry that the core agrees to load. It refuses a whole graph for
    /// one outdated line, such as a retired cipher, so such lines are found and left out here.
    fn pool_lines(&self, entry: &Profile) -> Result<Vec<&Profile>, String> {
        let lines = auto::lines(&self.store, entry);
        let accepted = auto::accepted(&lines, &|lines| {
            let outbounds: Vec<&Value> = lines.iter().map(|line| &line.outbound).collect();
            // Only a refusal speaks against a line. A check that cannot run is reported by the
            // connection itself.
            !self
                .validate_value(&auto::outbounds_only(&outbounds))
                .is_err_and(|error| error == REFUSED)
        });
        if accepted.is_empty() {
            // Android gives the same answer when the check itself cannot run. The start then says
            // what is wrong.
            if cfg!(target_os = "android") {
                return Ok(lines);
            }
            return Err(auto::NO_LINES.into());
        }
        Ok(accepted)
    }
    fn validate_value(&self, config: &Value) -> Result<(), String> {
        #[cfg(target_os = "android")]
        {
            let mut config = config.clone();
            if !crate::routing_assets::references(&config).is_empty() {
                let assets = crate::routing_assets::prepare(
                    &self.root,
                    &self.core,
                    &config,
                    &self.root.join("runtime"),
                )?;
                config["env"] = json!({"xray.location.asset":assets});
            }
            return crate::android::validate(&config);
        }
        #[cfg(not(target_os = "android"))]
        self.validate_cli(config)
    }
    #[cfg(not(target_os = "android"))]
    fn validate_cli(&self, config: &Value) -> Result<(), String> {
        // A connection prepares its start beside everything else, so two checks can run at once.
        static CHECKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let check = CHECKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = self.root.join(format!("runtime/validate-{check}.json"));
        private_write(
            &path,
            &serde_json::to_vec(&config).map_err(|_| "配置生成失败")?,
        )
        .map_err(|_| "无法写入校验配置")?;
        let _input = crate::privacy::TransientInput::new(&path);
        let mut check = Command::new(&self.core)
            .args(["run", "-test", "-config"])
            .arg(&path)
            .env(
                "XRAY_LOCATION_ASSET",
                crate::routing_assets::prepare(
                    &self.root,
                    &self.core,
                    config,
                    &self.root.join("runtime"),
                )?,
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "无法执行官方 Xray 配置校验")?;
        // Everything else waits for this answer. A core that hangs has given none.
        let accepted = finished(&mut check, VALIDATION);
        let _ = fs::remove_file(path);
        match accepted {
            Some(true) => Ok(()),
            Some(false) => Err(REFUSED.into()),
            None => Err("无法执行官方 Xray 配置校验".into()),
        }
    }
    pub fn save_network(&mut self, settings: NetworkSettings) -> Result<(), String> {
        ai_free_vpn_model::capabilities::Capabilities::for_platform(std::env::consts::OS)
            .for_mode(&self.store.mode)
            .validate_network(&settings)?;
        self.ensure_stopped()?;
        // The form refuses new entries that have to be corrected. What comes from a preset or
        // from an update of the data was stored before.
        crate::network::validate_stored(&settings)?;
        if let Some(p) = self
            .store
            .profiles
            .iter()
            .find(|p| Some(&p.summary.id) == self.store.selected.as_ref())
        {
            if p.full_config.is_some() {
                if settings.dns_server != self.network.dns_server
                    || settings.dns_blocking != self.network.dns_blocking
                    || settings.direct_dns_server != self.network.direct_dns_server
                    || settings.routing_assets != self.network.routing_assets
                    || settings.dns_strategy != self.network.dns_strategy
                    || settings.routing_mode != self.network.routing_mode
                    || settings.domain_strategy != self.network.domain_strategy
                    || settings.rules != self.network.rules
                    || settings.bypass_lan != self.network.bypass_lan
                    || settings.exclude_apns != self.network.exclude_apns
                {
                    return Err("完整配置使用自身 DNS 与路由，请在节点完整参数编辑器中修改".into());
                }
            }
        }
        self.check_route(&settings)?;
        if self.store.selected.is_none() && !settings.routing_assets.is_empty() {
            let node = json!({"tag":"proxy","protocol":"freedom"});
            self.validate_generated(&node, &self.judging(&settings))?;
        }
        #[cfg(target_os = "macos")]
        if settings.start_at_login != self.network.start_at_login {
            crate::native_lifecycle::set_login_option(settings.start_at_login)?;
        }
        let saved = crate::secure_store::write(
            &self.root,
            "network.json",
            &stored_network(&settings, std::env::consts::OS).map_err(|_| "网络配置保存失败")?,
        );
        if saved.is_err() {
            #[cfg(target_os = "macos")]
            if settings.start_at_login != self.network.start_at_login {
                crate::native_lifecycle::set_login_option(self.network.start_at_login)
                    .map_err(|_| "无法保存网络设置，登录项恢复失败")?;
            }
            return Err("无法保存网络设置".into());
        }
        self.network = settings;
        crate::routing_assets::prune(&self.root, &self.network.routing_assets);
        self.settled();
        Ok(())
    }
    pub fn snapshot(&mut self) -> Snapshot {
        self.snapshot_with_generation().0
    }
    pub(crate) fn snapshot_with_generation(&mut self) -> (Snapshot, u64) {
        // State, guard flags and core identity must come from one publication.
        let runtime = self.root.join("runtime");
        // The supervisor publishes reconnecting before removing the retry file.
        let retry_pending = self.state == "reconnecting" && runtime.join("retry").exists();
        let ready = fs::read(runtime.join("ready.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default();
        let generation = core_generation(&ready, self.child.as_ref().map(Child::id));
        if self.child.is_some() && self.helper {
            let state = ready["state"].as_str();
            // A requested retry can still see the blocked record before the
            // supervisor acknowledges it. Leave that old error behind.
            let waiting = retry_pending && state == Some("blocked");
            if !waiting {
                match state {
                    Some("connected") if ready["ready"] == true => self.state = "connected".into(),
                    Some(
                        next @ ("connecting" | "disconnecting" | "disconnected" | "error"
                        | "blocked" | "reconnecting"),
                    ) => {
                        self.state = next.into();
                    }
                    // A Windows writer can be between truncation and publication.
                    // Never report a previous verified connection on a missing record.
                    _ if self.state == "connected" => self.state = "reconnecting".into(),
                    _ => {}
                }
                self.error = ready["error"].as_str().map(crate::helper_errors::present);
            }
        }
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(exit)) = child.try_wait() {
                self.child = None;
                #[cfg(target_os = "linux")]
                if self.helper
                    && self.store.mode == "tun"
                    && linux_authorization_refused(&runtime, exit.code())
                {
                    self.helper = false;
                    self.error = Some("E_HELPER_INSTALL".into());
                }
                self.state = "disconnected".into();
                if !exit.success() && self.error.is_none() {
                    self.error = Some("内核或权限助手已退出；请检查系统 VPN 权限及内核配置".into());
                }
            }
        }
        // The privileged supervisor has its own private copy by the time it
        // reports readiness. Also drop the GUI input on any launcher exit.
        if self.child.is_none() || self.state == "connected" {
            self.tun_input = None;
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if self.state == "connected" && self.connected_since.is_none() {
            self.connected_since = Some(timestamp);
        }
        if ["disconnected", "error"].contains(&self.state.as_str()) {
            self.connected_since = None;
        }
        (
            Snapshot {
                capabilities: ai_free_vpn_model::capabilities::Capabilities::for_platform(
                    std::env::consts::OS,
                )
                .for_mode(&self.store.mode),
                operation: Default::default(),
                traffic: crate::traffic_stats::snapshot(),
                guard_active: self.helper && self.child.is_some() && ready["guardActive"] == true,
                recovery_pending: runtime.join("root-session-pending").exists()
                    || ready["recoveryPending"] == true,
                elapsed_seconds: self
                    .connected_since
                    .map(|t| timestamp.saturating_sub(t))
                    .unwrap_or(0),
                profiles: self
                    .store
                    .profiles
                    .iter()
                    .map(|p| presented(&p.summary))
                    .collect(),
                selected_id: self.store.selected.clone(),
                final_exit: self.store.exit.as_ref().map(|exit| {
                    let node = self.store.node(&exit.id).filter(|node| exit::usable(node));
                    let selected = self.store.selected.as_deref();
                    let entry = selected.and_then(|id| self.store.node(id));
                    FinalExit {
                        id: exit.id.clone(),
                        name: node.map_or(&exit.name, |node| &node.summary.name).clone(),
                        available: node.is_some(),
                        behind: entry.is_some_and(|entry| {
                            matches!(self.store.exit_behind(entry), Ok(Some(_)))
                        }),
                    }
                }),
                state: self.state.clone(),
                mode: self.store.mode.clone(),
                error: self.error.clone(),
                core_version: self.version.clone(),
                platform: format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH),
                network: self.network.clone(),
            },
            generation,
        )
    }

    pub(crate) fn check_system_vpn(&self) -> Result<(), String> {
        if self.store.mode == "tun" && connected_system_vpn()?.is_some() {
            return Err("E_VPN_ACTIVE".into());
        }
        Ok(())
    }

    pub(crate) fn start_shared(
        shared: &std::sync::Arc<std::sync::Mutex<Self>>,
    ) -> Result<Snapshot, String> {
        use std::sync::atomic::Ordering;
        let tun = shared.lock().map_err(|_| "状态锁不可用")?.store.mode == "tun";
        if let Some(_name) = if tun { connected_system_vpn()? } else { None } {
            let mut current = shared.lock().map_err(|_| "状态锁不可用")?;

            current.error = Some("E_VPN_ACTIVE".into());
            return Err("E_VPN_ACTIVE".into());
        }
        let (mut worker, ticket, pending) = {
            let mut current = shared.lock().map_err(|_| "状态锁不可用")?;
            if current.child.is_some() && current.state == "blocked" {
                private_write(&current.root.join("runtime/retry"), b"retry")
                    .map_err(|_| "无法重试连接")?;
                current.state = "reconnecting".into();
                current.error = None;
                return Ok(current.snapshot());
            }
            current.ensure_stopped()?;
            let ticket = current.connect_ticket.fetch_add(1, Ordering::AcqRel) + 1;
            let worker = Self {
                #[cfg(target_os = "android")]
                mobile_generation: current.mobile_generation,
                #[cfg(target_os = "android")]
                mobile_publication: current.mobile_publication.clone(),
                #[cfg(target_os = "android")]
                mobile_status_file: current.mobile_status_file.clone(),
                store: current.store.clone(),
                committed_store: current.committed_store.clone(),
                root: current.root.clone(),
                core: current.core.clone(),
                version: current.version.clone(),
                child: None,
                tun_input: None,
                helper: false,
                state: current.state.clone(),
                error: None,
                network: current.network.clone(),
                connected_since: None,
                stats_port: None,
                log_offset: current.log_offset,
                log_partial: current.log_partial.clone(),
                log_redactions: current.log_redactions.clone(),
                auto_lines: vec![],
                policies: vec![],
                connect_ticket: current.connect_ticket.clone(),
                choices: current.choices,
            };
            current.state = "connecting".into();
            current.error = None;
            let pending = current.snapshot();
            (worker, ticket, pending)
        };
        let shared = shared.clone();
        std::thread::spawn(move || -> Result<(), String> {
            // DNS and official core validation run without holding the shared Engine.
            let prepared = worker.prepare_start(ticket);
            let mut current = shared.lock().map_err(|_| "状态锁不可用")?;
            if current.connect_ticket.load(Ordering::Acquire) != ticket {
                if let Ok(prepared) = prepared {
                    let _ = fs::remove_file(prepared.path);
                }
                return Err("E_CANCELLED".into());
            }
            let result = prepared.and_then(|prepared| {
                current.stats_port = worker.stats_port;
                current.log_redactions = worker.log_redactions;
                current.auto_lines = worker.auto_lines;
                current.policies = worker.policies;
                current.log_offset = worker.log_offset;
                current.log_partial.clear();
                current.finish_start(prepared)
            });
            if let Err(error) = result {
                current.state = "error".into();
                current.error = Some(error.clone());
                return Err(error);
            }
            Ok(())
        });
        Ok(pending)
    }
    fn prepare_start(&mut self, ticket: u64) -> Result<PreparedStart, String> {
        self.ensure_stopped()?;
        self.error = None;
        self.log_offset = 0;
        self.log_partial.clear();
        if !self.core.is_file() {
            return Err("未找到官方 Xray 内核".into());
        }
        let profile = self
            .store
            .profiles
            .iter()
            .find(|p| Some(&p.summary.id) == self.store.selected.as_ref())
            .ok_or("请先选择节点")?;
        let runtime = self.root.join("runtime");
        let tun = self.store.mode == "tun";
        if self.network.kill_switch && !tun {
            return Err("系统断网保护仅支持 TUN 模式".into());
        }
        #[cfg(not(target_os = "macos"))]
        if self.network.kill_switch {
            return Err("系统断网保护当前先支持 macOS".into());
        }
        let automatic = profile.summary.automatic;
        let (mut config, mut auto_lines) = self.route(tun)?;
        let graph_hash = crate::digest::hash(
            &serde_json::to_vec(&config["outbounds"]).map_err(|_| "配置无法序列化")?,
        );
        let ready_before = fs::read(runtime.join("ready.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let guarded = ready_before
            .as_ref()
            .is_some_and(|v| v["guardActive"] == true);
        let recovery_pending = runtime.join("root-session-pending").exists()
            || ready_before
                .as_ref()
                .is_some_and(|v| v["recoveryPending"] == true);
        if !tun && (guarded || recovery_pending) {
            return Err("请先恢复系统网络，再启动本地代理模式".into());
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let cache = crate::secure_store::read(&self.root, "runtime/endpoint-cache.json", 1048576)
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice::<Value>(&b.bytes).ok())
            .filter(|v| {
                v["profileId"] == profile.summary.id
                    && v["hash"] == graph_hash
                    && v["updated"].as_u64().is_some_and(|at| {
                        at <= stamp.saturating_add(300) && stamp.saturating_sub(at) <= 86400
                    })
                    && v["outbounds"].is_array()
            });
        if guarded && cache.is_some() {
            config["outbounds"] = cache.unwrap()["outbounds"].clone();
        } else {
            #[cfg(target_os = "macos")]
            if guarded && crate::network_guard::rules(&config, self.network.bypass_lan).is_err() {
                return Err("受保护状态没有有效的代理地址缓存，请先解除保护再解析新地址".into());
            }
            let tickets = self.connect_ticket.clone();
            resolve_endpoint_outbounds(
                config["outbounds"].as_array_mut().unwrap(),
                automatic,
                std::time::Duration::from_secs(15),
                || tickets.load(std::sync::atomic::Ordering::Acquire) != ticket,
                resolve_outbound,
            )?;
        }
        if automatic {
            if let Some(outbounds) = config["outbounds"].as_array_mut() {
                // The network guard cannot protect a line that leads back to this computer, and
                // placeholder entries often do. Such a line must not stop the others.
                #[cfg(target_os = "macos")]
                if self.network.kill_switch {
                    for out in outbounds.iter_mut() {
                        if out["tag"].as_str().is_some_and(auto::is_line)
                            && crate::network_guard::rules(
                                &json!({"outbounds":[out.clone()]}),
                                self.network.bypass_lan,
                            )
                            .is_err()
                        {
                            *out = Value::Null;
                        }
                    }
                }
                outbounds.retain(|out| !out.is_null());
            }
            auto::reconcile(&mut config)?;
            let present: Vec<&str> = config["outbounds"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|out| out["tag"].as_str())
                .collect();
            auto_lines.retain(|(tag, _)| present.contains(&tag.as_str()));
        }
        let cache = json!({"profileId":profile.summary.id,"hash":graph_hash,"updated":stamp,"outbounds":config["outbounds"]});
        self.auto_lines = auto_lines;
        crate::insights::attach(&mut config, &self.root);
        self.policies = crate::insights::policy_tags(&config);
        self.stats_port = Some(crate::traffic_stats::configure(&mut config)?);
        #[cfg(target_os = "macos")]
        if self.network.kill_switch {
            crate::network_guard::rules(&config, self.network.bypass_lan)?;
        }
        self.log_redactions = credential_values(&config);
        let path = runtime.join(format!("config-{ticket}.json"));
        private_write(
            &path,
            &serde_json::to_vec(&config).map_err(|_| "配置生成失败")?,
        )
        .map_err(|_| "无法写入运行配置")?;
        let input = crate::privacy::TransientInput::new(&path);
        let mut validation = Command::new(&self.core)
            .args(["run", "-test", "-config"])
            .arg(&path)
            .env(
                "XRAY_LOCATION_ASSET",
                crate::routing_assets::prepare(&self.root, &self.core, &config, &runtime)?,
            )
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "内核无法启动")?;
        let started = std::time::Instant::now();
        let status = loop {
            if self
                .connect_ticket
                .load(std::sync::atomic::Ordering::Acquire)
                != ticket
                || started.elapsed() > std::time::Duration::from_secs(10)
            {
                let _ = validation.kill();
                let _ = validation.wait();
                let _ = fs::remove_file(&path);
                return Err("E_CANCELLED_OR_TIMEOUT".into());
            }
            if let Some(status) = validation.try_wait().map_err(|_| "无法读取核心校验状态")?
            {
                break status;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        };
        if !status.success() {
            return Err("官方 Xray 配置校验未通过；未启动连接".into());
        }
        crate::secure_store::write(
            &self.root,
            "runtime/endpoint-cache.json",
            &serde_json::to_vec(&cache).map_err(|_| "地址缓存编码失败")?,
        )
        .map_err(|_| "无法保存代理地址缓存")?;
        input.retain();
        Ok(PreparedStart {
            tun,
            runtime,
            path,
            guarded,
            recovery_pending,
        })
    }
    fn finish_start(&mut self, prepared: PreparedStart) -> Result<(), String> {
        let PreparedStart {
            tun,
            runtime,
            path,
            guarded,
            recovery_pending,
        } = prepared;
        let input = crate::privacy::TransientInput::new(&path);
        if tun {
            private_write(&runtime.join("recovery-options.json"),&serde_json::to_vec(&json!({"enabled":self.network.kill_switch,"allowLan":self.network.bypass_lan,"reconnect":self.network.auto_reconnect})).map_err(|_|"恢复选项编码失败")?).map_err(|_|"无法保存恢复选项")?;
            let _ = fs::remove_file(runtime.join("retry"));
            let _ = fs::remove_file(runtime.join("restart"));
            #[cfg(target_os = "macos")]
            {
                if let Some(_name) = connected_system_vpn()? {
                    return Err("E_VPN_ACTIVE".into());
                }
            }
            let _ = fs::remove_file(runtime.join("stop"));
            #[cfg(not(target_os = "macos"))]
            let executable = std::env::current_exe().map_err(|_| "无法定位应用")?;
            let parent = std::process::id().to_string();
            #[cfg(target_os = "macos")]
            let mut command = crate::macos_privilege::command(
                "--vpn-helper",
                &[
                    path.as_os_str(),
                    self.core.as_os_str(),
                    std::ffi::OsStr::new(&parent),
                ],
            )?;
            #[cfg(target_os = "linux")]
            let mut command = {
                let mut cmd = Command::new("/usr/bin/pkexec");
                cmd.arg(executable)
                    .arg("--vpn-helper")
                    .arg(&path)
                    .arg(&self.core)
                    .arg(parent);
                cmd
            };
            #[cfg(target_os = "windows")]
            let mut command = {
                let arguments = format!(
                    "--vpn-helper \"{}\" \"{}\" {}",
                    path.display(),
                    self.core.display(),
                    parent
                );
                elevated_windows_command(&executable, &arguments)
            };
            #[cfg(any(target_os = "android", target_os = "ios"))]
            return Err("移动端需要原生 VPN 插件".into());
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                command.stdout(Stdio::null()).stderr(Stdio::null());
                let marker = runtime.join("root-session-pending");
                let prior = recovery_pending
                    || guarded
                    || marker.try_exists().map_err(|_| "E_RECOVERY_PENDING")?;
                let launching = json!({"ready":false, "state":"connecting", "guardActive":false,
                    "recoveryPending":prior, "awaitingAuthorization":true});
                private_write(
                    &runtime.join("ready.json"),
                    launching.to_string().as_bytes(),
                )
                .map_err(|_| "无法准备 VPN 助手")?;
                private_write(&marker, b"pending").map_err(|_| "无法准备 VPN 助手")?;
                self.child = Some(command.spawn().map_err(|_| {
                    // No program ran. Preserve a marker from any earlier session.
                    if !prior {
                        let _ = fs::remove_file(&marker);
                    }
                    "无法启动系统 VPN 权限助手"
                })?);
                self.tun_input = Some(input);
                self.helper = true;
                self.state = "connecting".into();
            }
        } else {
            let _ = fs::remove_file(runtime.join("stop"));
            private_write(&runtime.join("ready.json"), b"{\"ready\":false}")
                .map_err(|_| "无法准备内核状态文件")?;
            self.child = Some(
                Command::new(std::env::current_exe().map_err(|_| "无法定位应用")?)
                    .arg("--proxy-helper")
                    .arg(&runtime)
                    .arg(&self.core)
                    .arg(std::process::id().to_string())
                    .stdin(Stdio::from(
                        crate::privacy::take_input(&path).map_err(|_| "E_PRIVACY_RUNTIME")?,
                    ))
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|_| "无法启动 Xray")?,
            );
            self.helper = true;
            self.state = "connecting".into();
        }
        Ok(())
    }
    pub fn stop(&mut self) -> Result<(), String> {
        self.connect_ticket
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        let had_root_helper = self.helper && self.store.mode == "tun";
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        let mut helper_exited_successfully = false;
        private_write(&self.root.join("runtime/stop"), b"stop")
            .map_err(|_| "无法通知 VPN 助手停止")?;
        if let Some(child) = self.child.as_mut() {
            if self.helper {
                // Windows permits 6s for a graceful stop and 2s for forced
                // termination, followed by adapter cleanup and launcher exit.
                let polls = if cfg!(windows) { 120 } else { 60 };
                for _ in 0..polls {
                    if child.try_wait().map_err(|_| "无法读取进程状态")?.is_some() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let Some(_exit) = child.try_wait().map_err(|_| "无法读取进程状态")? else {
                    return Err("正在等待系统 VPN 清理，请稍后重试断开".into());
                };
                #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
                {
                    helper_exited_successfully = _exit.success();
                }
                #[cfg(target_os = "linux")]
                if had_root_helper
                    && linux_authorization_refused(&self.root.join("runtime"), _exit.code())
                {
                    self.helper = false;
                }
            } else {
                #[cfg(unix)]
                unsafe {
                    libc::kill(child.id() as i32, libc::SIGINT);
                }
                #[cfg(windows)]
                {
                    let _ = child.kill();
                }
                let _ = child.wait();
            }
            self.child = None;
        }
        self.tun_input = None;
        self.state = "disconnected".into();
        #[cfg(target_os = "linux")]
        if let Err(error) = linux_cleanup(
            &self.root.join("runtime"),
            had_root_helper && self.helper,
            helper_exited_successfully,
        ) {
            self.error = Some(error.clone());
            return Err(error);
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            let ready_path = self.root.join("runtime/ready.json");
            let ready = fs::read(&ready_path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            let confirmed_clean = helper_exited_successfully
                && ready.as_ref().is_some_and(|v| {
                    v["state"] == "disconnected"
                        && v["guardActive"] != true
                        && v["recoveryPending"] != true
                });
            #[cfg(target_os = "macos")]
            if ready
                .as_ref()
                .is_some_and(|v| v["guardActive"] == true || v["recoveryPending"] == true)
                || (!confirmed_clean
                    && (had_root_helper || self.root.join("runtime/root-session-pending").exists()))
                || (self.store.mode == "tun"
                    && ready_path.exists()
                    && !ready.as_ref().is_some_and(|v| v["state"] == "disconnected"))
            {
                let runtime = self.root.join("runtime");
                let parent = std::process::id().to_string();
                let result = crate::macos_privilege::command(
                    "--vpn-helper-release",
                    &[runtime.as_os_str(), std::ffi::OsStr::new(&parent)],
                )?
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|_| "无法解除断网保护")?;
                if !result.success() {
                    return Err("断网保护尚未解除，请重试断开连接".into());
                }
            }
            #[cfg(windows)]
            if !confirmed_clean
                && (had_root_helper || self.root.join("runtime/root-session-pending").exists())
            {
                let executable = std::env::current_exe().map_err(|_| "无法定位应用")?;
                let result = elevated_windows_command(&executable, "--vpn-helper-release")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map_err(|_| "正在等待系统 VPN 清理，请稍后重试断开")?;
                if !result.success() {
                    return Err("正在等待系统 VPN 清理，请稍后重试断开".into());
                }
            }
        }
        if let Ok(bytes) = fs::read(self.root.join("runtime/ready.json")) {
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                if let Some(error) = value["error"].as_str() {
                    if value["guardActive"] == true || value["recoveryPending"] == true {
                        self.error = Some(error.into());
                        return Err(error.into());
                    }
                }
            }
        }
        self.error = None;
        if self.root.join("runtime/root-session-pending").exists() {
            fs::remove_file(self.root.join("runtime/root-session-pending"))
                .map_err(|_| "无法更新断开状态")?;
        }
        private_write(&self.root.join("runtime/ready.json"),br#"{"ready":false,"state":"disconnected","guardActive":false,"recoveryPending":false}"#).map_err(|_|"无法更新断开状态")?;
        crate::traffic_stats::finish();
        crate::privacy::purge_runtime_configs(&self.root)?;
        self.stats_port = None;
        self.auto_lines.clear();
        self.policies.clear();
        self.helper = false;
        Ok(())
    }

    pub(crate) fn active_snapshot(&mut self) -> (Snapshot, u64) {
        #[cfg(target_os = "android")]
        if let Some(path) = self.mobile_status_file.clone() {
            if let Ok(bytes) = fs::read(path) {
                if bytes.len() <= 16384 {
                    if let Ok(status) = serde_json::from_slice::<Value>(&bytes) {
                        if self.mobile_publication.accept(&status, false) {
                            self.apply_mobile_state(status);
                        }
                    }
                }
            }
        }
        #[cfg(target_os = "android")]
        return (self.snapshot(), self.mobile_generation);
        #[cfg(not(target_os = "android"))]
        self.snapshot_with_generation()
    }

    pub fn traffic_source(&mut self) -> crate::traffic_stats::Source {
        let (snapshot, generation) = self.active_snapshot();
        crate::traffic_stats::Source {
            port: self.stats_port,
            generation,
            state: snapshot.state,
            lines: self.auto_lines.clone(),
            policies: self.policies.clone(),
        }
    }
    /// Asks the privileged supervisor to replace the running core. The tunnel configuration, the
    /// recovery record and an active network guard stay as they are. False without a supervisor.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) fn renew_core(&mut self) -> Result<bool, String> {
        if !self.helper || self.child.is_none() || self.state != "connected" {
            return Ok(false);
        }
        private_write(&self.root.join("runtime/restart"), b"restart")
            .map_err(|_| "E_CORE_RESTART")?;
        Ok(true)
    }
    /// True while the running connection is an automatic selection over several lines.
    pub(crate) fn automatic_pool(&self) -> bool {
        !self.auto_lines.is_empty()
    }
    pub(crate) fn connection_revision(&self) -> u64 {
        self.connect_ticket
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// What the Android service itself applies. Rules travel inside the configuration; here they
    /// would exceed the size the service accepts.
    #[cfg(any(target_os = "android", target_os = "ios", test))]
    pub(crate) fn mobile_options(&self) -> Value {
        let network = &self.network;
        json!({
            "autoReconnect": network.auto_reconnect,
            // Automatic selection may replace a core whose line stopped answering.
            "automatic": self.automatic_pool(),
            "dnsBlocking": network.dns_blocking,
            "sniffing": network.sniffing,
            "mtu": network.mtu,
            "financeBypass": network.finance_bypass,
            "bypassAdd": network.bypass_add,
            "bypassRemove": network.bypass_remove,
        })
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn mobile_config(&mut self) -> Result<(String, String), String> {
        let profile = self
            .store
            .profiles
            .iter()
            .find(|p| Some(&p.summary.id) == self.store.selected.as_ref())
            .ok_or("请先选择节点")?;
        let (mut config, auto_lines) = self.route(false)?;
        // The system shows this name; the stored one of an unrenamed entry is always Chinese.
        let name = if profile.summary.automatic && profile.summary.name == auto::NAME {
            crate::preferences::tr(auto::NAME)
        } else {
            profile.summary.name.clone()
        };
        self.auto_lines = auto_lines;
        #[cfg(target_os = "android")]
        {
            crate::full_config::mobile_proxy_entry(&mut config);
            crate::insights::attach(&mut config, &self.root);
            self.policies = crate::insights::policy_tags(&config);
            self.stats_port = Some(crate::traffic_stats::configure(&mut config)?);
        }
        if !crate::routing_assets::references(&config).is_empty() {
            let assets = crate::routing_assets::prepare(
                &self.root,
                &self.core,
                &config,
                &self.root.join("runtime"),
            )?;
            config["env"] = json!({"xray.location.asset":assets});
        }
        Ok((
            serde_json::to_string(&config).map_err(|_| "配置生成失败")?,
            name,
        ))
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn mobile_state(&mut self, status: Value) {
        #[cfg(target_os = "android")]
        {
            if !self.mobile_publication.accept(&status, true) {
                return;
            }
            self.mobile_status_file = status["statusFile"].as_str().map(PathBuf::from);
        }
        self.apply_mobile_state(status);
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn apply_mobile_state(&mut self, status: Value) {
        #[cfg(target_os = "android")]
        {
            self.stats_port = status["statsPort"]
                .as_u64()
                .and_then(|v| u16::try_from(v).ok());
            self.mobile_generation = status["generation"].as_u64().unwrap_or(0);
        }
        let was_connected = self.state == "connected";
        if status["state"].as_str() == Some("connected") {
            if !was_connected {
                self.connected_since = Some(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs(),
                );
            }
        } else {
            self.connected_since = None;
        }
        self.state = status["state"].as_str().unwrap_or("disconnected").into();
        self.error = status["error"].as_str().map(str::to_owned);
        #[cfg(target_os = "android")]
        if self.state == "error" && self.mobile_publication.settled(&status) {
            self.state = "disconnected".into();
            self.error = None;
        }
        // The VPN outlives this process. Name its lines again after a restart of the interface.
        if self.state == "connected" && self.auto_lines.is_empty() {
            // Tags count every line of the pool, also those the core refused.
            let entry = self.store.selected.as_deref();
            let entry = entry.and_then(|id| self.store.node(id));
            self.auto_lines = entry
                .filter(|entry| entry.summary.automatic)
                .map(|entry| auto::names(&auto::lines(&self.store, entry)))
                .unwrap_or_default();
        }
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn mobile_version(&mut self, version: &str) {
        self.version = version.into();
    }
}

// The private file is a mirror, never an authority for a new UI process.
// Only plugin responses can establish the nonce and enrich equal publications.
#[cfg(any(target_os = "android", test))]
#[derive(Clone, Default)]
struct JournalCursor {
    nonce: String,
    latest: u64,
    /// The publication that was the last one when somebody chose other nodes or settings.
    settled: u64,
}

#[cfg(any(target_os = "android", test))]
impl JournalCursor {
    fn accept(&mut self, status: &Value, direct: bool) -> bool {
        let Some(order) = status["publication"].as_u64().filter(|n| *n > 0) else {
            return false;
        };
        let Some(nonce) = status["nonce"].as_str().filter(|n| !n.is_empty()) else {
            return false;
        };
        if self.nonce.is_empty() && direct {
            self.nonce = nonce.into();
        }
        if nonce != self.nonce || order < self.latest || (order == self.latest && !direct) {
            return false;
        }
        self.latest = order;
        true
    }
    /// The service keeps publishing the error of its last start. It is over from now on.
    fn settle(&mut self) {
        self.settled = self.latest;
    }
    fn settled(&self, status: &Value) -> bool {
        self.settled > 0 && status["publication"].as_u64() == Some(self.settled)
    }
}

// pkexec returns 126 for a dismissed prompt and 127 for an authorization
// error. The child may also return a code, so require the original GUI record
// with no previous recovery. The privileged helper replaces it before setup.
#[cfg(any(target_os = "linux", test))]
fn linux_authorization_refused(runtime: &Path, code: Option<i32>) -> bool {
    if !matches!(code, Some(126 | 127)) {
        return false;
    }
    let Some(record) = fs::read(runtime.join("ready.json"))
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
    else {
        return false;
    };
    record
        == json!({"ready":false,"state":"connecting","guardActive":false,
        "recoveryPending":false,"awaitingAuthorization":true})
        && fs::remove_file(runtime.join("root-session-pending")).is_ok()
}

#[cfg(any(target_os = "linux", test))]
fn confirm_linux_cleanup(
    had_root_helper: bool,
    helper_exited_successfully: bool,
    marker: bool,
    status: &Value,
    release: impl FnOnce() -> Result<Value, String>,
) -> Result<(), String> {
    let clean = |s: &Value| {
        s["state"] == "disconnected"
            && s["ready"] == false
            && s["recoveryPending"] == false
            && s.get("guardActive")
                .is_none_or(|v| v.as_bool() == Some(false))
            && s.get("error").is_none()
    };
    if !had_root_helper && !marker && status["recoveryPending"] != true {
        return Ok(());
    }
    // Only a supervised clean exit can vouch for the existing status file.
    if had_root_helper && helper_exited_successfully && clean(status) {
        return Ok(());
    }
    if !clean(&release()?) {
        return Err("E_RECOVERY_PENDING".into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_cleanup(runtime: &Path, had_root_helper: bool, success: bool) -> Result<(), String> {
    let marker = runtime.join("root-session-pending");
    let ready = runtime.join("ready.json");
    let read_status = || {
        fs::read(&ready)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default()
    };
    let pending = marker.try_exists().map_err(|_| "E_RECOVERY_PENDING")?;
    confirm_linux_cleanup(had_root_helper, success, pending, &read_status(), || {
        // A refusal or interrupted release must remain retryable. Invalidate
        // stale success before requesting a fresh acknowledgment under the lock.
        private_write(&marker, b"pending").map_err(|_| "E_RECOVERY_PENDING")?;
        private_write(
            &ready,
            br#"{"ready":false,"state":"disconnecting","recoveryPending":true}"#,
        )
        .map_err(|_| "E_RECOVERY_PENDING")?;
        let result = Command::new("/usr/bin/pkexec")
            .arg(std::env::current_exe().map_err(|_| "E_RECOVERY_PENDING")?)
            .arg("--vpn-helper-release")
            .arg(runtime)
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| "E_RECOVERY_PENDING")?;
        if !result.success() {
            return Err("E_RECOVERY_PENDING".into());
        }
        Ok(read_status())
    })
}

#[cfg(test)]
mod linux_cleanup_tests {
    use super::*;

    fn clean() -> Value {
        json!({"ready":false,"state":"disconnected","recoveryPending":false,"corePid":0})
    }

    #[test]
    fn refused_first_authorization_does_not_require_a_second_prompt() {
        let runtime = std::env::temp_dir().join(format!("freevpn-prompt-{}", std::process::id()));
        private_dir(&runtime).unwrap();
        let marker = runtime.join("root-session-pending");
        let ready = runtime.join("ready.json");
        let mut pending = json!({"ready":false,"state":"connecting","guardActive":false,
            "recoveryPending":false,"awaitingAuthorization":true});
        for code in [126, 127] {
            private_write(&marker, b"pending").unwrap();
            private_write(&ready, pending.to_string().as_bytes()).unwrap();
            assert!(!linux_authorization_refused(&runtime, None));
            assert!(!linux_authorization_refused(&runtime, Some(1)));
            assert!(linux_authorization_refused(&runtime, Some(code)));
            assert!(!marker.exists());
        }
        private_write(&marker, b"pending").unwrap();
        pending["recoveryPending"] = json!(true);
        private_write(&ready, pending.to_string().as_bytes()).unwrap();
        assert!(!linux_authorization_refused(&runtime, Some(126)));
        private_write(&ready, br#"{"state":"connecting","recoveryPending":false}"#).unwrap();
        assert!(!linux_authorization_refused(&runtime, Some(127)));
        assert!(marker.exists());
        fs::remove_dir_all(runtime).unwrap();
    }

    #[test]
    fn proxy_and_confirmed_tun_stops_do_not_request_elevation() {
        let proxy = json!({"ready":false,"state":"disconnected"});
        confirm_linux_cleanup(false, true, false, &proxy, || panic!("proxy")).unwrap();
        confirm_linux_cleanup(false, false, false, &Value::Null, || panic!("unused")).unwrap();
        confirm_linux_cleanup(true, true, true, &clean(), || panic!("clean")).unwrap();
    }

    #[test]
    fn interrupted_or_failed_tun_cleanup_can_retry_after_refusal() {
        for (had_helper, marker, status) in [
            (
                false,
                true,
                json!({"state":"connected","recoveryPending":true}),
            ),
            (
                false,
                false,
                json!({"state":"error","recoveryPending":true,"error":"failed"}),
            ),
            (true, true, Value::Null),
            (true, true, clean()),
            (false, true, clean()),
        ] {
            let attempt = |result: Result<Value, String>| {
                confirm_linux_cleanup(had_helper, false, marker, &status, || result)
            };
            assert_eq!(attempt(Err("denied".into())).unwrap_err(), "denied");
            attempt(Ok(clean())).unwrap();
        }
    }

    #[test]
    fn successful_exit_alone_never_confirms_tun_cleanup() {
        for invalid in [
            Value::Null,
            json!({"state":"disconnected","ready":false}),
            json!({"state":"disconnected","ready":false,"recoveryPending":true}),
            json!({"state":"disconnected","ready":true,"recoveryPending":false}),
            json!({"state":"connected","ready":false,"recoveryPending":false}),
            json!({"state":"disconnected","ready":false,"recoveryPending":false,"error":"failed"}),
        ] {
            let result = confirm_linux_cleanup(true, true, true, &invalid, || Ok(invalid.clone()));
            assert_eq!(result.unwrap_err(), "E_RECOVERY_PENDING");
        }
    }
}

#[cfg(windows)]
fn elevated_windows_command(executable: &std::path::Path, arguments: &str) -> Command {
    let mut cmd = Command::new("powershell.exe");
    let script = format!(
        "$p=Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -PassThru -Wait; exit $p.ExitCode",
        executable.display().to_string().replace('\'', "''"),
        arguments.replace('\'', "''")
    );
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    cmd
}

pub fn proxy_helper_entry() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--proxy-helper") {
        return false;
    }
    if args.len() != 5 {
        std::process::exit(64)
    }
    let runtime = Path::new(&args[2]);
    let core = Path::new(&args[3]);
    let parent = args[4].parse::<u32>().unwrap_or(0);
    if parent < 2 || !runtime.is_dir() {
        std::process::exit(64)
    }
    let ready = runtime.join("ready.json");
    #[cfg(windows)]
    let parent_handle = {
        use std::os::windows::io::{FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent) };
        if handle.is_null() {
            std::process::exit(1)
        }
        // A process handle remains bound to the original GUI even after PID reuse.
        unsafe { OwnedHandle::from_raw_handle(handle) }
    };
    let stop = runtime.join("stop");
    let stopping = || {
        if stop.exists() {
            return true;
        }
        #[cfg(unix)]
        {
            // The GUI starts its own local proxy supervisor directly.
            unsafe { libc::getppid() as u32 != parent }
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::{
                Foundation::WAIT_TIMEOUT, System::Threading::WaitForSingleObject,
            };
            unsafe { WaitForSingleObject(parent_handle.as_raw_handle(), 0) != WAIT_TIMEOUT }
        }
    };
    let result = run_proxy(core, runtime, &ready, stopping);
    let status = if result.is_ok() {
        br#"{"ready":false,"state":"disconnected"}"#.as_slice()
    } else {
        br#"{"ready":false,"state":"error","error":"E_CORE_EXIT"}"#.as_slice()
    };
    if private_write(&ready, status).is_err() || result.is_err() {
        std::process::exit(1);
    }
    true
}

fn run_proxy(
    core: &Path,
    runtime: &Path,
    ready: &Path,
    stopping: impl Fn() -> bool,
) -> io::Result<()> {
    if stopping() {
        return Ok(());
    }
    let (input, port) = proxy::input(io::stdin().lock())?;
    if stopping() {
        return Ok(());
    }
    proxy::ensure_vacant(port)?;
    let mut child = Command::new(core)
        .args(["run", "-config", "stdin:"])
        .env(
            "XRAY_LOCATION_ASSET",
            if runtime.join("routing-data").is_dir() {
                runtime.join("routing-data")
            } else {
                core.parent().unwrap_or(Path::new(".")).to_path_buf()
            },
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| {
        // Keep cancellation responsive even if Xray takes time to read stdin.
        let mut pipe = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("E_PROXY_INPUT"))?;
        let writer = std::thread::Builder::new().spawn(move || {
            use std::io::Write;
            pipe.write_all(&input)
        })?;
        let active = |child: &mut Child| -> io::Result<bool> {
            if stopping() {
                return Ok(false);
            }
            if child.try_wait()?.is_some() {
                return Err(io::Error::other("E_CORE_EXIT"));
            }
            Ok(true)
        };
        if !proxy::wait_ready(
            port,
            std::time::Duration::from_secs(15),
            || writer.is_finished(),
            || active(&mut child),
        )? {
            return Ok(());
        }
        writer
            .join()
            .map_err(|_| io::Error::other("E_PROXY_INPUT"))??;
        if !active(&mut child)? {
            return Ok(());
        }
        private_write(
            ready,
            serde_json::to_string(&json!({"ready":true,"state":"connected","corePid":child.id()}))?
                .as_bytes(),
        )?;
        while active(&mut child)? {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        Ok(())
    })();
    // Never signal a PID after try_wait has already reaped it.
    if child.try_wait()?.is_none() {
        #[cfg(unix)]
        unsafe {
            libc::kill(child.id() as i32, libc::SIGINT);
        }
        #[cfg(windows)]
        child.kill()?;
        for _ in 0..20 {
            if child.try_wait()?.is_some() {
                return result;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        child.kill()?;
        child.wait()?;
    }
    result
}

mod runtime_config;
pub use runtime_config::build_config;

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn protected_retry_waits_for_ack_and_never_reuses_a_broken_status() {
        let root = std::env::temp_dir().join(format!("freevpn-retry-{}", std::process::id()));
        let mut engine = Engine::new(root.join("no-resource"), root.clone()).unwrap();
        let ready = root.join("runtime/ready.json");
        let retry = root.join("runtime/retry");
        private_write(
            &ready,
            br#"{"state":"blocked","guardActive":true,"error":"blocked"}"#,
        )
        .unwrap();
        // The fixture child only waits for EOF, with no core, helper or network.
        engine.child = Some(
            Command::new("/bin/cat")
                .stdin(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        engine.helper = true;
        let input = root.join("runtime/config-42.json");
        private_write(&input, b"synthetic").unwrap();
        engine.tun_input = Some(crate::privacy::TransientInput::new(&input));
        assert_eq!(engine.snapshot().state, "blocked");
        let shared = std::sync::Arc::new(std::sync::Mutex::new(engine));
        let pending = Engine::start_shared(&shared).unwrap();
        assert_eq!(pending.state, "reconnecting");
        assert!(pending.guard_active && pending.error.is_none());
        assert!(retry.exists());
        let mut engine = shared.lock().unwrap();
        private_write(&ready, br#"{"state":"reconnecting","guardActive":true}"#).unwrap();
        fs::remove_file(retry).unwrap();
        assert_eq!(engine.snapshot().state, "reconnecting");
        private_write(
            &ready,
            br#"{"state":"connected","ready":true,"guardActive":true,"corePid":41,"coreLaunch":2}"#,
        )
        .unwrap();
        let (snapshot, generation) = engine.active_snapshot();
        assert_eq!(snapshot.state, "connected");
        assert_eq!(generation, (2u64 << 32) + 41);
        assert!(!input.exists());
        private_write(&ready, b"{").unwrap();
        assert_eq!(engine.snapshot().state, "reconnecting");
        assert!(engine.child.take().unwrap().wait().unwrap().success());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_error_goes_with_the_nodes_it_was_about() {
        let root = std::env::temp_dir().join(format!("freevpn-settled-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let line = |name: &str, host: &str| json!({"tag":name,"protocol":"socks","settings":{"servers":[{"address":host,"port":1080}]}});
        let import = |engine: &mut Engine, lines: Value| {
            let source = json!({"outbounds":lines}).to_string();
            engine.import_subscription(&source, "Group", "sub").unwrap();
        };
        let fail = |engine: &mut Engine| {
            (engine.state, engine.error) = ("error".into(), Some("E_TIMEOUT".into()));
            engine.choices
        };
        let near = line("Near", "192.0.2.1");
        import(&mut engine, json!([near]));
        // Another line beside the one that failed, and another name, change nothing about it.
        let before = fail(&mut engine);
        import(&mut engine, json!([near, line("Far", "192.0.2.2")]));
        let id = engine.store.selected.clone().unwrap();
        engine.rename(&id, "Mine").unwrap();
        assert_eq!(engine.error.as_deref(), Some("E_TIMEOUT"));
        assert_eq!(engine.choices, before);
        // Its own server moved, it was edited, or it is gone.
        import(
            &mut engine,
            json!([line("Near", "192.0.2.9"), line("Far", "192.0.2.2")]),
        );
        assert_eq!(
            (engine.state.as_str(), &engine.error),
            ("disconnected", &None)
        );
        assert_eq!(engine.choices, before + 1);
        fail(&mut engine);
        engine
            .remove(&engine.store.selected.clone().unwrap())
            .unwrap();
        assert_eq!(
            (engine.state.as_str(), &engine.error),
            ("disconnected", &None)
        );
        // While a connection runs, its own message stays.
        fail(&mut engine);
        engine.state = "connected".into();
        import(
            &mut engine,
            json!([line("Far", "192.0.2.2"), line("Third", "192.0.2.3")]),
        );
        assert_eq!(engine.error.as_deref(), Some("E_TIMEOUT"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn android_state_rejects_older_rpc_and_journal_results() {
        let mut cursor = JournalCursor::default();
        let prior = json!({"nonce":"previous","publication":50,"state":"connected"});
        let old = json!({"nonce":"current","publication":1,"state":"connected"});
        let stopped = json!({"nonce":"current","publication":2,"state":"disconnected"});
        assert!(!cursor.accept(&prior, false));
        assert!(!cursor.accept(&json!({"state":"connected"}), true));
        assert!(cursor.accept(&old, true));
        assert!(!cursor.accept(&prior, false));
        assert!(cursor.accept(&stopped, false));
        assert!(!cursor.accept(&old, true));
        assert!(cursor.accept(&stopped, true));
        assert!(!cursor.accept(&stopped, false));
        assert!(cursor.accept(
            &json!({"nonce":"current","publication":3,"generation":0,"state":"error"}),
            false
        ));
        assert!(!cursor.accept(&stopped, true));
        assert_eq!(cursor.latest, 3);
        // Another choice settles the last error, not the next one.
        let mut cursor = JournalCursor::default();
        let failed = |order: u64| json!({"nonce":"n","publication":order,"state":"error"});
        assert!(cursor.accept(&failed(3), true) && !cursor.settled(&failed(3)));
        cursor.settle();
        assert!(cursor.accept(&failed(3), true) && cursor.settled(&failed(3)));
        assert!(cursor.accept(&failed(4), true) && !cursor.settled(&failed(4)));
    }

    #[test]
    fn core_launch_distinguishes_pid_reuse_and_accepts_previous_helper_status() {
        let old = json!({"corePid":40});
        let first = json!({"corePid":40, "coreLaunch":1});
        let next = json!({"corePid":40, "coreLaunch":2});
        assert_eq!(core_generation(&Value::Null, Some(81)), 81);
        assert_eq!(core_generation(&old, Some(81)), 40);
        assert_ne!(
            core_generation(&first, Some(81)),
            core_generation(&next, Some(81))
        );
    }

    #[test]
    fn a_rule_of_the_first_versions_keeps_its_meaning() {
        let mut settings = NetworkSettings::default();
        settings.rules = vec![ai_free_vpn_model::RouteRule {
            domains: vec!["ext:geosite.dat:cn".into(), "domain:a.example".into()],
            ..Default::default()
        }];
        let stored = serde_json::to_vec(&settings).unwrap();
        assert!(crate::network::validate_stored(&settings).is_err());
        let settings = load_network(&stored, "macos").unwrap();
        assert_eq!(
            settings.rules[0].domains,
            ["geosite:cn", "domain:a.example"]
        );
        assert_eq!(crate::network::validate_stored(&settings), Ok(()));
    }

    #[test]
    fn dormant_desktop_preferences_never_grant_startup_consent() {
        let settings = NetworkSettings {
            auto_connect: true,
            auto_reconnect: true,
            start_at_login: true,
            ..Default::default()
        };
        let legacy = serde_json::to_vec(&settings).unwrap();
        for platform in ["windows", "linux"] {
            let migrated = load_network(&legacy, platform).unwrap();
            assert!(!migrated.auto_connect && !migrated.start_at_login);
            assert_eq!(migrated.auto_reconnect, platform == "linux");
            let saved = stored_network(&settings, platform).unwrap();
            assert_eq!(load_network(&saved, platform).unwrap(), settings);
        }
        assert_eq!(load_network(&legacy, "macos").unwrap(), settings);
        assert!(
            !load_network(&stored_network(&settings, "linux").unwrap(), "windows")
                .unwrap()
                .auto_connect
        );
    }

    #[cfg(all(unix, not(target_os = "android")))]
    #[test]
    fn checks_that_run_at_once_do_not_share_their_input() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("freevpn-checks-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        // Stands for the core: accepts a file that is still the same after a moment.
        let core = root.join("core");
        let script =
            "#!/bin/sh\na=$(cat \"$4\") || exit 23\nsleep 0.1\n[ \"$a\" = \"$(cat \"$4\")\" ]\n";
        fs::write(&core, script).unwrap();
        fs::set_permissions(&core, fs::Permissions::from_mode(0o700)).unwrap();
        // Opening the folder clears what a crash left behind, so all are open before the first.
        let engines: Vec<_> = (0..6)
            .map(|_| Engine::new(PathBuf::new(), root.clone()).unwrap())
            .collect();
        let checks: Vec<_> = engines
            .into_iter()
            .enumerate()
            .map(|(number, mut engine)| {
                engine.core = core.clone();
                std::thread::spawn(move || engine.validate_value(&json!({"number":number})))
            })
            .collect();
        for check in checks {
            assert_eq!(check.join().unwrap(), Ok(()));
        }
        assert_eq!(fs::read_dir(root.join("runtime")).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn a_core_that_hangs_is_stopped_and_counts_as_no_answer() {
        let run = |command: &str, limit: u64| {
            let mut child = Command::new("/bin/sh")
                .args(["-c", command])
                .spawn()
                .unwrap();
            let answer = finished(&mut child, std::time::Duration::from_millis(limit));
            (answer, child.try_wait().unwrap().is_some())
        };
        assert_eq!(run("exit 0", 60_000), (Some(true), true));
        assert_eq!(run("exit 23", 60_000), (Some(false), true));
        assert_eq!(run("exec sleep 60", 50), (None, true));
    }
    #[test]
    fn installed_package_ignores_legacy_component_selection_without_deleting_it() {
        let root =
            std::env::temp_dir().join(format!("opengodai-bundled-core-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let legacy = root.join("active-components.json");
        fs::write(
            &legacy,
            b"invalid legacy selection; must not execute or delete",
        )
        .unwrap();
        fs::write(
            root.join("updates.json"),
            b"{\"core\":{\"cadence\":\"daily\",\"nextUpdate\":1}}",
        )
        .unwrap();
        let resources = root.join("resources");
        let engine = Engine::new(resources.clone(), root.clone()).unwrap();
        assert_eq!(
            engine.core,
            resources
                .join("xray")
                .join(if cfg!(windows) { "xray.exe" } else { "xray" })
        );
        assert_eq!(
            fs::read(legacy).unwrap(),
            b"invalid legacy selection; must not execute or delete"
        );
        assert!(root.join("updates.json").is_file());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn node_probe_configuration_does_not_modify_profile_or_create_tun() {
        let root = std::env::temp_dir().join(format!("aifree-probe-config-{}", std::process::id()));
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        engine.import(r#"{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}}"#,"fixture").unwrap();
        let id = engine.snapshot().profiles[0].id.clone();
        let before = engine.profile_config(&id).unwrap();
        let (_, _, config) = engine.probe_spec(&id, 19001).unwrap();
        assert!(
            config["inbounds"]
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["protocol"] != "tun" && i["listen"] == "127.0.0.1")
        );
        assert_eq!(config["inbounds"][0]["port"], 19001);
        assert_eq!(engine.profile_config(&id).unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn system_vpn_conflict_detects_only_active_or_starting_services() {
        assert_eq!(
            parse_connected_system_vpn("* (Disconnected) id VPN (example) \"v2RayTun\""),
            None
        );
        assert_eq!(
            parse_connected_system_vpn("* (Connected) id VPN (example) \"v2RayTun\""),
            Some("v2RayTun".into())
        );
        assert_eq!(
            parse_connected_system_vpn("* (Connecting) id VPN (example) \"V2BOX\""),
            Some("V2BOX".into())
        );
    }
    #[cfg(unix)]
    #[test]
    fn slow_connection_validation_keeps_state_readable_and_can_be_cancelled() {
        use std::{
            os::unix::fs::PermissionsExt,
            sync::{Arc, Mutex},
            time::{Duration, Instant},
        };
        let root = std::env::temp_dir().join(format!("aifreevpn-cancel-{}", std::process::id()));
        let resources = root.join("resources");
        fs::create_dir_all(resources.join("xray")).unwrap();
        let binary = resources.join("xray/xray");
        fs::write(&binary,format!("#!/bin/sh\nif [ \"$1\" = version ]; then echo 'Xray fixture'; exit 0; fi\ntouch '{}'\nsleep 2\n",root.join("validating").display())).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
        let mut engine = Engine::new(resources, root.join("state")).unwrap();
        engine.import(r#"{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}}"#,"fixture").unwrap();
        let shared = Arc::new(Mutex::new(engine));
        let before = Instant::now();
        assert_eq!(Engine::start_shared(&shared).unwrap().state, "connecting");
        assert!(before.elapsed() < Duration::from_millis(500));
        let started = Instant::now();
        while !root.join("validating").exists() {
            assert!(started.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut current = shared
            .try_lock()
            .expect("validation must not hold Engine lock");
        assert_eq!(current.snapshot().state, "connecting");
        current.stop().unwrap();
        drop(current);
        std::thread::sleep(Duration::from_millis(200));
        let mut current = shared.lock().unwrap();
        assert_eq!(current.snapshot().state, "disconnected");
        assert!(current.child.is_none());
        drop(current);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn failed_profile_saves_restore_memory_and_disk() {
        let root =
            std::env::temp_dir().join(format!("aifreevpn-write-failure-{}", std::process::id()));
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let source =
            r#"{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}}"#;
        engine.import(source, "original").unwrap();
        let old = fs::read(root.join("profiles.json")).unwrap();
        let id = engine.store.selected.clone().unwrap();
        fs::rename(root.join("profiles.json"), root.join("profiles.backup")).unwrap();
        fs::create_dir(root.join("profiles.json")).unwrap();
        assert!(engine.rename(&id, "changed").is_err());
        assert_eq!(engine.store.profiles[0].summary.name, "original");
        assert!(engine.remove(&id).is_err());
        assert_eq!(engine.store.profiles.len(), 1);
        let mode = engine.store.mode.clone();
        assert!(engine.set_mode("socks").is_err());
        assert_eq!(engine.store.mode, mode);
        assert!(engine.select(&id).is_err());
        assert_eq!(engine.store.selected, Some(id));
        assert!(
            engine
                .import(&source.replace("192.0.2.1", "192.0.2.2"), "new")
                .is_err()
        );
        assert_eq!(engine.store.profiles.len(), 1);
        fs::remove_dir(root.join("profiles.json")).unwrap();
        fs::rename(root.join("profiles.backup"), root.join("profiles.json")).unwrap();
        assert_eq!(fs::read(root.join("profiles.json")).unwrap(), old);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn subscription_failure_rolls_back_profile_changes() {
        let root =
            std::env::temp_dir().join(format!("aifreevpn-source-failure-{}", std::process::id()));
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        engine.import(r#"{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}}"#,"original").unwrap();
        crate::secure_store::write(&root, "sources.json", b"original sources").unwrap();
        let old = fs::read(root.join("profiles.json")).unwrap();
        let id = engine.store.selected.clone().unwrap();
        let result: Result<(), String> = engine.source_transaction(|engine| {
            engine.rename(&id, "transaction changed")?;
            Err("injected source save failure".into())
        });
        assert!(result.is_err());
        assert_eq!(engine.store.profiles[0].summary.name, "original");
        assert_eq!(fs::read(root.join("profiles.json")).unwrap(), old);
        assert_eq!(
            crate::secure_store::read(&root, "sources.json", 1024)
                .unwrap()
                .unwrap()
                .bytes
                .as_slice(),
            b"original sources"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn first_launch_is_empty_and_existing_profiles_are_preserved() {
        let root = std::env::temp_dir().join(format!(
            "aifreevpn-empty-first-launch-{}",
            std::process::id()
        ));
        private_dir(&root).unwrap();
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let snapshot = engine.snapshot();
        assert!(snapshot.profiles.is_empty());
        assert!(snapshot.selected_id.is_none());
        let p=profile("User imported",json!({"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.1","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001"}]}]}})).unwrap();
        let id = p.summary.id.clone();
        let existing = Store {
            profiles: vec![p],
            selected: Some(id.clone()),
            exit: None,
            mode: "tun".into(),
        };
        // The legacy profile belongs to a separate pre-upgrade installation.
        let root = root.join("legacy-install");
        private_dir(&root).unwrap();
        private_write(
            &root.join("profiles.json"),
            &serde_json::to_vec(&existing).unwrap(),
        )
        .unwrap();
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.profiles.len(), 1);
        assert_eq!(snapshot.selected_id, Some(id));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_profiles_sources_dns_and_endpoint_cache_migrate_without_losing_values() {
        let root =
            std::env::temp_dir().join(format!("opengodai-full-migration-{}", std::process::id()));
        private_dir(&root).unwrap();
        private_dir(&root.join("runtime")).unwrap();
        let mut p=profile("User node",json!({"protocol":"trojan","settings":{"servers":[{"address":"192.0.2.1","port":443,"password":"synthetic-vault-secret"}]},"streamSettings":{"security":"tls","tlsSettings":{"serverName":"example.invalid"}}})).unwrap();
        p.subscription_id = Some("source-fixture".into());
        let id = p.summary.id.clone();
        let out = p.outbound.clone();
        let store = Store {
            profiles: vec![p],
            selected: Some(id.clone()),
            exit: None,
            mode: "tun".into(),
        };
        let sources = json!({"sources":[{"url":"https://provider.invalid/sub?token=synthetic-vault-secret","custom_name":true,"summary":{"id":"source-fixture","name":"Private source","count":1,"lastUpdated":null,"error":null,"traffic":{}}}]});
        let network = NetworkSettings {
            dns_server: "https://dns.invalid/query?token=synthetic-vault-secret".into(),
            ..Default::default()
        };
        let cache = json!({"profileId":id,"hash":"fixture","updated":0,"outbounds":[out]});
        let files = [
            ("profiles.json", serde_json::to_value(&store).unwrap()),
            ("sources.json", sources),
            ("network.json", serde_json::to_value(&network).unwrap()),
            ("runtime/endpoint-cache.json", cache),
        ];
        for (name, value) in &files {
            private_write(&root.join(name), &serde_json::to_vec(value).unwrap()).unwrap();
        }
        private_write(
            &root.join("runtime/config-1.json"),
            b"synthetic-vault-secret",
        )
        .unwrap();
        let mut engine = Engine::new(root.join("no-resource"), root.clone()).unwrap();
        assert_eq!(engine.snapshot().selected_id, Some(id));
        assert_eq!(crate::subscriptions::list(&root).unwrap().len(), 1);
        assert_eq!(engine.network.dns_server, network.dns_server);
        for (name, value) in &files {
            let disk = fs::read(root.join(name)).unwrap();
            assert!(
                !disk
                    .windows(b"synthetic-vault-secret".len())
                    .any(|w| w == b"synthetic-vault-secret")
            );
            let loaded = crate::secure_store::read(&root, name, 32 * 1024 * 1024)
                .unwrap()
                .unwrap();
            assert_eq!(
                &serde_json::from_slice::<Value>(&loaded.bytes).unwrap(),
                value
            );
        }
        assert!(!root.join("runtime/config-1.json").exists());
        drop(engine);
        assert!(Engine::new(root.join("no-resource"), root.clone()).is_ok());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn invalid_legacy_subscription_keeps_both_original_files() {
        let root = std::env::temp_dir().join(format!(
            "opengodai-invalid-migration-{}",
            std::process::id()
        ));
        private_dir(&root).unwrap();
        let profiles = br#"{"profiles":[],"selected":null,"mode":"tun"}"#;
        private_write(&root.join("profiles.json"), profiles).unwrap();
        private_write(&root.join("sources.json"), b"invalid subscription data").unwrap();
        assert!(Engine::new(root.join("no-resource"), root.clone()).is_err());
        assert_eq!(fs::read(root.join("profiles.json")).unwrap(), profiles);
        assert_eq!(
            fs::read(root.join("sources.json")).unwrap(),
            b"invalid subscription data"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stale_helper_record_never_claims_verified_protection_after_restart() {
        let root =
            std::env::temp_dir().join(format!("aifreevpn-stale-state-{}", std::process::id()));
        private_dir(&root).unwrap();
        private_write(
            &root.join("profiles.json"),
            br#"{"profiles":[],"selected":null,"mode":"tun"}"#,
        )
        .unwrap();
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        private_write(
            &root.join("runtime/ready.json"),
            br#"{"state":"blocked","guardActive":true,"recoveryPending":true}"#,
        )
        .unwrap();
        private_write(&root.join("runtime/root-session-pending"), b"pending").unwrap();
        let status = engine.snapshot();
        assert!(!status.guard_active);
        assert!(status.recovery_pending);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "Official Xray parser and temporary profile store only; no connections"]
    fn full_graph_roundtrip_and_subscription_groups_survive_refresh() {
        let directory =
            std::env::temp_dir().join(format!("aifreevpn-graph-{}", std::process::id()));
        private_dir(&directory).unwrap();
        private_write(
            &directory.join("profiles.json"),
            br#"{"profiles":[],"selected":null,"mode":"socks"}"#,
        )
        .unwrap();
        let mut engine = Engine::new(PathBuf::new(), directory.clone()).unwrap();
        engine.core = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts/core/xray");
        let source = json!({"remarks":"Fixture full graph","inbounds":[{"tag":"original","protocol":"socks","listen":"127.0.0.1","port":10999}],"dns":{"servers":["1.1.1.1"]},"outbounds":[{"tag":"entry","protocol":"socks","settings":{"servers":[{"address":"192.0.2.10","port":443}]},"streamSettings":{"sockopt":{"dialerProxy":"relay"}}},{"tag":"relay","protocol":"socks","settings":{"servers":[{"address":"192.0.2.11","port":443}]}},{"tag":"direct","protocol":"freedom"}],"routing":{"balancers":[{"tag":"pool","selector":["entry"]}],"rules":[{"type":"field","inboundTag":["original"],"domain":["example.test"],"balancerTag":"pool"}]}});
        let runtime = crate::full_config::runtime(&source, false, &engine.network).unwrap();
        let check = directory.join("fixture.json");
        private_write(&check, &serde_json::to_vec(&runtime).unwrap()).unwrap();
        let result = Command::new(&engine.core)
            .args(["run", "-test", "-config"])
            .arg(&check)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "Fixture parser: {}",
            String::from_utf8_lossy(&result.stdout)
        );
        engine.import(&source.to_string(), "").unwrap();
        assert_eq!(engine.store.profiles.len(), 1);
        let p = &engine.store.profiles[0];
        assert!(p.summary.full_config);
        assert_eq!(p.full_config.as_ref().unwrap(), &source);
        let id = p.summary.id.clone();
        assert_eq!(
            serde_json::from_str::<Value>(&engine.profile_config(&id).unwrap()).unwrap(),
            source
        );
        assert!(engine.import(&source.to_string(), "").is_err());
        engine
            .import_subscription(&source.to_string(), "Source group", "fixture-source")
            .unwrap();
        let id = engine.store.profiles.last().unwrap().summary.id.clone();
        // Lists recognise the source of a complete configuration by the id of its node.
        assert!(ai_free_vpn_model::node_list::supplies_complete(
            &engine.snapshot().profiles,
            "fixture-source"
        ));
        engine
            .batch_profiles(&[id.clone()], Some("Personal group"), false)
            .unwrap();
        engine
            .import_subscription(&source.to_string(), "Source group", "fixture-source")
            .unwrap();
        assert_eq!(
            engine
                .store
                .profiles
                .iter()
                .find(|p| p.summary.id == id)
                .unwrap()
                .summary
                .group,
            "Personal group"
        );
        let reloaded = Engine::new(PathBuf::new(), directory.clone()).unwrap();
        assert_eq!(
            reloaded
                .store
                .profiles
                .iter()
                .find(|p| p.summary.id == id)
                .unwrap()
                .full_config
                .as_ref()
                .unwrap(),
            &source
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn log_redaction_includes_short_passwords_and_nested_credentials() {
        let values = credential_values(
            &json!({"settings":{"servers":[{"password":"abc","users":[{"id":"00000000-0000-4000-8000-000000000001"}]}]},"streamSettings":{"realitySettings":{"publicKey":"synthetic-public-key"}},"encryption":"none"}),
        );
        let mut line =
            "abc / synthetic-public-key / 00000000-0000-4000-8000-000000000001".to_string();
        for secret in values {
            line = line.replace(&secret, "[REDACTED]");
        }
        assert_eq!(line, "[REDACTED] / [REDACTED] / [REDACTED]");
    }
    #[test]
    #[ignore = "Requires bundled official Xray artifact; parsing only, no connections"]
    fn official_xray_accepts_full_tun_routing_and_fragmentation() {
        let resources = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts/core");
        let out = json!({"tag":"proxy","protocol":"vless","settings":{"vnext":[{"address":"192.0.2.1","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"tcp","security":"tls","tlsSettings":{"serverName":"example.invalid"}}});
        let settings = NetworkSettings {
            fragmentation: true,
            exclude_apns: true,
            routing_mode: "bypass_cn".into(),
            rules: ai_free_vpn_model::regions::REGIONS
                .iter()
                .flat_map(|code| ai_free_vpn_model::regions::direct(code, code))
                .collect(),
            ..Default::default()
        };
        crate::network::validate(&settings).unwrap();
        validate_transport_options(&out, &settings).unwrap();
        let mut config = build_config(out, true);
        crate::network::apply(&mut config, &settings);
        let file =
            std::env::temp_dir().join(format!("aifreevpn-core-parse-{}.json", std::process::id()));
        private_write(&file, &serde_json::to_vec(&config).unwrap()).unwrap();
        let result = Command::new(resources.join(if cfg!(windows) { "xray.exe" } else { "xray" }))
            .args(["run", "-test", "-config"])
            .arg(&file)
            .env("XRAY_LOCATION_ASSET", &resources)
            .output()
            .unwrap();
        let _ = fs::remove_file(file);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&[result.stdout, result.stderr].concat())
        );
    }
    #[test]
    fn a_chosen_name_survives_updates_while_other_names_follow_the_provider() {
        let root = std::env::temp_dir().join(format!("freevpn-alias-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let source = |first: &str, second: &str| {
            let line = |name: &str, port: u16| json!({"protocol":"socks","settings":{"servers":[{"address":"192.0.2.10","port":port}]},"_aiFreeVpnImport":{"name":name}});
            json!({"outbounds":[line(first,1080),line(second,1081)]}).to_string()
        };
        let names = |engine: &Engine| -> Vec<String> {
            let lines = engine.store.profiles.iter();
            let lines = lines.filter(|p| !p.summary.automatic);
            lines.map(|p| p.summary.name.clone()).collect()
        };
        engine
            .import_subscription(&source("One", "Two"), "Group", "sub")
            .unwrap();
        let id = |engine: &Engine, name: &str| {
            let mut lines = engine.store.profiles.iter();
            lines
                .find(|p| p.summary.name == name)
                .unwrap()
                .summary
                .id
                .clone()
        };
        let first = id(&engine, "One");
        engine.rename(&first, "Mine").unwrap();
        // The provider renames both lines; only the untouched one follows, however often.
        for next in ["Dos", "Deux"] {
            engine
                .import_subscription(&source("Uno", next), "Group", "sub")
                .unwrap();
            assert_eq!(names(&engine), ["Mine", next]);
        }
        // A name chosen in an older version carries no mark.
        let second = id(&engine, "Deux");
        engine.rename(&second, "Old choice").unwrap();
        for p in &mut engine.store.profiles {
            p.renamed = false;
        }
        engine
            .import_subscription(&source("Uno", "Zwei"), "Group", "sub")
            .unwrap();
        assert_eq!(names(&engine), ["Mine", "Old choice"]);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn automatic_selection_follows_its_subscription_and_is_never_the_default() {
        let root = std::env::temp_dir().join(format!("aifreevpn-automatic-{}", std::process::id()));
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let line = |name: &str, address: &str| json!({"tag":name,"protocol":"vless","settings":{"vnext":[{"address":address,"port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid"}}});
        let source = |lines: &[Value]| json!({ "outbounds": lines }).to_string();
        let three = [
            line("NZL-AKL-A1", "203.0.113.10"),
            line("tcp-NZL-AKL-A1", "203.0.113.11"),
            line("USA-IAD-A1", "203.0.113.12"),
        ];
        // The entry is added beside the lines; the count and the default stay on real lines.
        assert_eq!(
            engine
                .import_subscription(&source(&three), "Example", "sub")
                .unwrap(),
            3
        );
        let names = |engine: &Engine| -> Vec<String> {
            engine
                .store
                .profiles
                .iter()
                .map(|p| p.summary.name.clone())
                .collect()
        };
        assert_eq!(
            names(&engine),
            [auto::NAME, "NZL-AKL-A1", "tcp-NZL-AKL-A1", "USA-IAD-A1"]
        );
        let entry = engine.store.profiles[0].summary.clone();
        assert!(entry.automatic && entry.id == "sub-auto" && entry.group == "Example");
        assert_eq!(
            engine.store.selected,
            Some(engine.store.profiles[1].summary.id.clone())
        );
        assert!(engine.snapshot().profiles[0].automatic);

        engine.select("sub-auto").unwrap();
        // It has no configuration of its own to show, edit or export.
        assert_eq!(
            engine.profile_config("sub-auto").unwrap_err(),
            auto::NO_CONFIG
        );
        assert_eq!(
            engine
                .update_profile_config("sub-auto", &line("x", "203.0.113.30").to_string(), "")
                .unwrap_err(),
            auto::NO_CONFIG
        );
        // A probe runs the same pool on its own port; the identity follows the lines.
        let (_, _, probe) = engine.probe_spec("sub-auto", 19002).unwrap();
        assert_eq!(probe["inbounds"][0]["port"], 19002);
        assert_eq!(probe["routing"]["balancers"][0]["fallbackTag"], "line-001");
        assert_eq!(
            probe["observatory"]["subjectSelector"],
            json!(["line-000", "line-001", "line-002"])
        );
        let identity = engine.probe_identity("sub-auto").unwrap();
        // The statistics reader learns the lines of a running pool and nothing otherwise.
        assert!(engine.traffic_source().lines.is_empty());
        engine.auto_lines = vec![("line-000".into(), "NZL-AKL-A1".into())];
        assert_eq!(
            engine.traffic_source().lines,
            [("line-000".to_owned(), "NZL-AKL-A1".to_owned())]
        );
        engine.auto_lines.clear();

        // Removing a line by hand takes it out of the pool without touching the entry.
        let removed = engine.store.profiles[3].summary.id.clone();
        engine.remove(&removed).unwrap();
        assert_ne!(engine.probe_identity("sub-auto").unwrap(), identity);
        let (_, _, probe) = engine.probe_spec("sub-auto", 19002).unwrap();
        assert_eq!(
            probe["observatory"]["subjectSelector"],
            json!(["line-000", "line-001"])
        );

        // A refresh keeps the selection; one line left needs no entry and takes the selection.
        engine
            .import_subscription(&source(&three), "Example", "sub")
            .unwrap();
        assert_eq!(engine.store.selected.as_deref(), Some("sub-auto"));
        assert_eq!(engine.store.profiles.len(), 4);
        assert_eq!(
            engine
                .import_subscription(&source(&three[..1]), "Example", "sub")
                .unwrap(),
            1
        );
        assert_eq!(names(&engine), ["NZL-AKL-A1"]);
        assert_eq!(
            engine.store.selected,
            Some(engine.store.profiles[0].summary.id.clone())
        );

        // Detaching keeps the lines and drops the entry that read them through the source.
        engine
            .import_subscription(&source(&three), "Example", "sub")
            .unwrap();
        engine.select("sub-auto").unwrap();
        engine.detach_subscription("sub").unwrap();
        assert_eq!(
            names(&engine),
            ["NZL-AKL-A1", "tcp-NZL-AKL-A1", "USA-IAD-A1"]
        );
        assert!(
            engine
                .store
                .profiles
                .iter()
                .all(|p| p.subscription_id.is_none())
        );
        assert_eq!(
            engine.store.selected,
            Some(engine.store.profiles[0].summary.id.clone())
        );

        // An older store without the marker reads as ordinary nodes.
        let stored: Store = serde_json::from_value(json!({"profiles":[{"summary":{"id":"a","name":"A","city":"","country":"VPN","protocol":"VLESS","transport":"RAW"},"outbound":line("A","203.0.113.40")}],"selected":"a","mode":"socks"})).unwrap();
        assert!(!stored.profiles[0].summary.automatic);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore = "Requires bundled official Xray artifact; parsing only, no connections"]
    fn official_xray_accepts_automatic_selection() {
        let resources = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("artifacts/core");
        let line = |name: &str, address: &str, security: &str| {
            let mut stream = json!({"network":"tcp","security":security});
            if security == "tls" {
                stream["tlsSettings"] = json!({"serverName":"example.invalid"});
            }
            let mut made = profile(name, json!({"protocol":"vless","settings":{"vnext":[{"address":address,"port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":stream})).unwrap();
            made.subscription_id = Some("sub".into());
            made
        };
        // The line without TLS or encryption is one the core refuses to load. It belongs to
        // the subscription all the same, and the pool has to leave it out by itself.
        let lines = vec![
            line("NZL-AKL-A1", "192.0.2.1", "tls"),
            line("tcp-NZL-AKL-A1", "192.0.2.2", "tls"),
            line("USA-IAD-A1", "192.0.2.3", "none"),
        ];
        let entry = auto::entry("sub", "Example", &lines).unwrap();
        let mut store = Store {
            profiles: vec![entry.clone()],
            selected: None,
            exit: None,
            mode: "socks".into(),
        };
        store.profiles.extend(lines);
        let lines = auto::members(&store, &entry);
        assert_eq!(lines.len(), 2);
        // Every mode is tried before failing, and the core's own words are kept: it writes a
        // refusal to standard output, not to standard error.
        let mut refused = Vec::new();
        for (tun, fragmentation) in [(false, false), (true, false), (true, true)] {
            let settings = NetworkSettings {
                fragmentation,
                exclude_apns: true,
                routing_mode: "bypass_cn".into(),
                ..Default::default()
            };
            let (mut config, _) = auto::graph(&lines, tun, &settings).unwrap();
            crate::traffic_stats::configure(&mut config).unwrap();
            let file = std::env::temp_dir().join(format!(
                "aifreevpn-auto-parse-{}-{tun}-{fragmentation}.json",
                std::process::id()
            ));
            private_write(&file, &serde_json::to_vec(&config).unwrap()).unwrap();
            let result =
                Command::new(resources.join(if cfg!(windows) { "xray.exe" } else { "xray" }))
                    .args(["run", "-test", "-config"])
                    .arg(&file)
                    .env("XRAY_LOCATION_ASSET", &resources)
                    .output();
            let _ = fs::remove_file(file);
            let result = result.unwrap();
            if !result.status.success() {
                refused.push(format!(
                    "tun={tun} fragmentation={fragmentation}\n{}{}",
                    String::from_utf8_lossy(&result.stdout),
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
        }
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }
    #[test]
    fn a_resolved_server_is_shown_the_host_the_core_would_have_chosen() {
        let shown = |stream: Value| {
            let outbound = json!({"protocol":"vless","settings":{"address":"localhost","port":443},"streamSettings":stream});
            let stream = resolve_outbound(outbound).unwrap()["streamSettings"].clone();
            let network = stream["network"].as_str().unwrap();
            match network {
                "grpc" => stream["grpcSettings"]["authority"].clone(),
                "websocket" => stream["wsSettings"]["host"].clone(),
                _ => stream[format!("{network}Settings")]["host"].clone(),
            }
        };
        for network in ["ws", "websocket", "httpupgrade", "xhttp", "grpc"] {
            let tls = json!({"network":network,"security":"tls","tlsSettings":{"serverName":"name.example"}});
            assert_eq!(shown(tls), "name.example", "{network}");
            let unnamed = json!({"network":network,"security":"tls","tlsSettings":{}});
            assert_eq!(shown(unnamed), "localhost", "{network}");
            assert_eq!(shown(json!({"network":network})), "localhost", "{network}");
        }
        let reality = |network: &str| json!({"network":network,"security":"reality","realitySettings":{"serverName":"front.example"}});
        assert_eq!(shown(reality("xhttp")), "front.example");
        assert_eq!(shown(reality("grpc")), "localhost");
        // A host of the node itself stays, and a separate download has its own names.
        let own = json!({"network":"xhttp","security":"tls","tlsSettings":{"serverName":"name.example"},"xhttpSettings":{"host":"own.example","extra":{"downloadSettings":{"address":"localhost","port":443,"network":"xhttp","security":"tls","tlsSettings":{"serverName":"down.example"}}}}});
        let outbound = json!({"protocol":"vless","settings":{"address":"localhost","port":443},"streamSettings":own});
        let settings =
            resolve_outbound(outbound).unwrap()["streamSettings"]["xhttpSettings"].clone();
        assert_eq!(settings["host"], "own.example");
        let download = &settings["extra"]["downloadSettings"];
        assert_eq!(download["xhttpSettings"]["host"], "down.example");
    }
    #[test]
    fn rules_that_wait_for_their_data_hold_back_the_connection_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("freevpn-waiting-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let node = json!({"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}});
        engine.import(&node.to_string(), "Node").unwrap();
        let sha256 = crate::digest::hash(b"not on this device");
        let file = format!("route-{sha256}.dat");
        engine.network.rules = vec![ai_free_vpn_model::RouteRule {
            domains: vec![format!("ext:{file}:AD")],
            action: "block".into(),
            ..Default::default()
        }];
        engine.network.routing_assets = vec![ai_free_vpn_model::RoutingAsset {
            file: file.clone(),
            sha256,
            url: "https://data.example.invalid/geosite.dat".into(),
        }];
        let named = |config: &Value| crate::routing_assets::references(config).contains(&file);
        let id = engine.store.profiles[0].summary.id.clone();
        assert!(named(&engine.route(false).unwrap().0));
        assert!(!named(&engine.probe_spec(&id, 20900).unwrap().2));
        assert!(!engine.judging(&engine.network).rules[0].enabled);
        assert!(engine.network.rules[0].enabled);
        // An edited node goes on to the core, which this test does not have.
        let edited = node.to_string().replace("192.0.2.1", "192.0.2.2");
        let answer = engine.update_profile_config(&id, &edited, "Node");
        assert_eq!(answer.unwrap_err(), "无法执行官方 Xray 配置校验");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_node_list_the_next_start_would_refuse_is_not_saved() {
        let root = std::env::temp_dir().join(format!("freevpn-limit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let node = json!({"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}});
        engine.import(&node.to_string(), "Kept").unwrap();
        engine.store.profiles[0].import_metadata = Some(json!("x".repeat(STORE_LIMIT)));
        let refused = engine.rename(&engine.store.profiles[0].summary.id.clone(), "Other");
        assert!(crate::preferences::known(&refused.unwrap_err()));
        assert_eq!(engine.store.profiles[0].summary.name, "Kept");
        let mut again = Engine::new(PathBuf::new(), root.clone()).unwrap();
        assert_eq!(again.snapshot().profiles[0].name, "Kept");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn android_receives_its_options_without_the_rules() {
        let root = std::env::temp_dir().join(format!("freevpn-options-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        engine.network.bypass_add = vec!["org.example.app".into()];
        engine.network.rules = (0..200)
            .map(|index| ai_free_vpn_model::RouteRule {
                domains: (0..40)
                    .map(|n| format!("domain:{index}-{n}.example.invalid"))
                    .collect(),
                ..Default::default()
            })
            .collect();
        let whole = serde_json::to_string(&engine.network).unwrap();
        let sent = engine.mobile_options().to_string();
        assert!(whole.len() > 65_536 && sent.len() < 1024, "{}", sent.len());
        // Every key the service reads, by the name it reads.
        let service = [
            include_str!(
                "../../native/android/src/main/kotlin/ai/freevpn/engine/VpnEngineService.kt"
            ),
            include_str!("../../native/android/src/main/kotlin/ai/freevpn/engine/XrayNative.kt"),
        ]
        .concat();
        let sent: Value = serde_json::from_str(&sent).unwrap();
        for key in sent.as_object().unwrap().keys() {
            assert!(service.contains(&format!("\"{key}\"")), "{key}");
        }
        for part in service.split("options.opt").skip(1) {
            let name = part.split('"').nth(1).unwrap_or_default();
            if part.contains('(') && !part.starts_with("JSONArray(key)") {
                assert!(!sent[name].is_null(), "{name}");
            }
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn duplicate_identity_ignores_display_name_and_original_tag() {
        let out = json!({"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.1","port":443,"users":[{"id":"test"}]}]}});
        let mut second = out.clone();
        second["tag"] = json!("another");
        assert_eq!(
            profile("A", out).unwrap().summary.id,
            profile("B", second).unwrap().summary.id
        );
    }
    #[test]
    fn socks_never_listens_on_external_interfaces() {
        let config = build_config(json!({"protocol":"vless"}), false);
        assert_eq!(config["inbounds"][0]["listen"], "127.0.0.1");
        assert_eq!(config["inbounds"][0]["settings"]["auth"], "noauth");
    }
    #[test]
    fn endpoint_resolution_is_parallel_cancellable_and_the_batch_is_bounded() {
        let mut outbounds: Vec<Value> = (0..4)
            .map(|i| json!({"tag": format!("line-{i:03}"), "protocol":"vless"}))
            .collect();
        let started = std::time::Instant::now();
        resolve_endpoint_outbounds(
            &mut outbounds,
            true,
            std::time::Duration::from_secs(2),
            || false,
            |mut out| {
                std::thread::sleep(std::time::Duration::from_millis(120));
                out["resolved"] = json!(true);
                Ok(out)
            },
        )
        .unwrap();
        assert!(started.elapsed() < std::time::Duration::from_millis(400));
        assert!(outbounds.iter().all(|out| out["resolved"] == true));

        let mut outbounds = vec![json!({"tag":"line-000","protocol":"vless"})];
        let started = std::time::Instant::now();
        let result = resolve_endpoint_outbounds(
            &mut outbounds,
            true,
            std::time::Duration::from_secs(5),
            || started.elapsed() > std::time::Duration::from_millis(100),
            |out| {
                std::thread::sleep(std::time::Duration::from_millis(500));
                Ok(out)
            },
        );
        assert_eq!(result.unwrap_err(), "E_CANCELLED");
        assert!(started.elapsed() < std::time::Duration::from_millis(300));

        let mut outbounds = vec![json!({"tag":"line-000","protocol":"vless"})];
        let result = resolve_endpoint_outbounds(
            &mut outbounds,
            true,
            std::time::Duration::from_millis(80),
            || false,
            |out| {
                std::thread::sleep(std::time::Duration::from_millis(500));
                Ok(out)
            },
        );
        assert_eq!(result, Ok(()));
        assert!(outbounds[0].is_null());
    }
    #[test]
    fn manually_removing_lines_retires_automatic_selection_below_two() {
        let root =
            std::env::temp_dir().join(format!("aifreevpn-auto-prune-{}", std::process::id()));
        let mut engine = Engine::new(PathBuf::new(), root.clone()).unwrap();
        let line = |name: &str, address: &str| json!({"tag":name,"protocol":"vless","settings":{"vnext":[{"address":address,"port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"network":"raw","security":"tls","tlsSettings":{"serverName":"example.invalid"}}});
        let source = |lines: &[Value]| json!({"outbounds": lines}).to_string();
        let three = [
            line("A", "203.0.113.10"),
            line("B", "203.0.113.11"),
            line("C", "203.0.113.12"),
        ];
        engine
            .import_subscription(&source(&three), "Example", "sub")
            .unwrap();
        let line_ids: Vec<String> = engine
            .store
            .profiles
            .iter()
            .filter(|p| !p.summary.automatic)
            .map(|p| p.summary.id.clone())
            .collect();
        let auto = engine
            .store
            .profiles
            .iter()
            .find(|p| p.summary.automatic)
            .unwrap()
            .summary
            .id
            .clone();
        engine.select(&auto).unwrap();
        engine.remove(&line_ids[0]).unwrap();
        assert!(engine.store.profiles.iter().any(|p| p.summary.automatic));
        engine.remove(&line_ids[1]).unwrap();
        assert!(!engine.store.profiles.iter().any(|p| p.summary.automatic));
        assert_eq!(engine.store.profiles.len(), 1);
        assert_eq!(engine.store.selected.as_deref(), Some(line_ids[2].as_str()));

        // The same rule covers the batch removal path.
        engine
            .import_subscription(&source(&three), "Example", "sub")
            .unwrap();
        engine.select(&auto).unwrap();
        engine
            .batch_profiles(&[line_ids[0].clone(), line_ids[1].clone()], None, true)
            .unwrap();
        assert!(!engine.store.profiles.iter().any(|p| p.summary.automatic));
        assert_eq!(engine.store.selected.as_deref(), Some(line_ids[2].as_str()));
        fs::remove_dir_all(root).unwrap();
    }
}

fn resolve_outbound(mut outbound: Value) -> Result<Value, String> {
    use std::net::{IpAddr, ToSocketAddrs};
    fn resolve(host: &str, port: u16) -> Result<IpAddr, String> {
        if let Ok(ip) = host.parse() {
            return Ok(ip);
        }
        let host = host.to_owned();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = (host.as_str(), port)
                .to_socket_addrs()
                .map(|r| r.collect::<Vec<_>>());
            let _ = send.send(result);
        });
        let addresses = receive
            .recv_timeout(std::time::Duration::from_secs(8))
            .map_err(|_| "代理服务器域名解析超时，尚未接管系统网络")?
            .map_err(|_| "代理服务器域名解析失败，尚未接管系统网络")?;
        addresses
            .iter()
            .find(|a| a.is_ipv4())
            .or_else(|| addresses.first())
            .map(|a| a.ip())
            .ok_or_else(|| "代理服务器没有可用地址".into())
    }
    fn endpoint(value: &mut Value) -> Result<Option<String>, String> {
        let Some(original) = value["address"].as_str().map(str::to_owned) else {
            return Ok(None);
        };
        let port = value["port"]
            .as_u64()
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p > 0)
            .ok_or("代理服务器端口无效")?;
        let ip = resolve(&original, port)?;
        value["address"] = json!(ip.to_string());
        Ok(original.parse::<IpAddr>().is_err().then_some(original))
    }
    fn stream(value: &mut Value, original: Option<&str>) -> Result<(), String> {
        let own_original = if let Some(address) = value["address"].as_str().map(str::to_owned) {
            let port = value["port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .filter(|p| *p > 0)
                .unwrap_or(443);
            value["address"] = json!(resolve(&address, port)?.to_string());
            address.parse::<IpAddr>().is_err().then_some(address)
        } else {
            None
        };
        let host = own_original.as_deref().or(original);
        if let Some(host) = host {
            if value["security"] == "tls"
                && value["tlsSettings"]["serverName"]
                    .as_str()
                    .is_none_or(str::is_empty)
            {
                value["tlsSettings"]["serverName"] = json!(host);
            }
            let kind = exit::transport(value);
            // Without a host the core shows the server name, and the address only without one.
            let named = |settings: &str| {
                let name = value[settings]["serverName"].as_str();
                name.filter(|name| !name.is_empty()).map(str::to_owned)
            };
            let shown = match value["security"].as_str() {
                Some("tls") => named("tlsSettings"),
                Some("reality") if kind != "grpc" => named("realitySettings"),
                _ => None,
            };
            let shown = shown.unwrap_or_else(|| host.to_owned());
            let transport = match kind.as_str() {
                "xhttp" => Some("xhttpSettings"),
                "splithttp" => Some("splithttpSettings"),
                "ws" | "websocket" => Some("wsSettings"),
                "httpupgrade" => Some("httpupgradeSettings"),
                _ => None,
            };
            if let Some(transport) = transport {
                let has_host = value[transport]["headers"]
                    .as_object()
                    .is_some_and(|headers| {
                        headers.keys().any(|key| key.eq_ignore_ascii_case("host"))
                    });
                if !has_host && value[transport]["host"].as_str().is_none_or(str::is_empty) {
                    value[transport]["host"] = json!(shown);
                }
            }
            if kind == "grpc"
                && value["grpcSettings"]["authority"]
                    .as_str()
                    .is_none_or(str::is_empty)
            {
                value["grpcSettings"]["authority"] = json!(shown);
            }
        }
        for kind in ["xhttpSettings", "splithttpSettings"] {
            if let Some(settings) = value.get_mut(kind) {
                if let Some(download) = settings.get_mut("downloadSettings") {
                    stream(download, None)?;
                }
                if let Some(download) = settings
                    .get_mut("extra")
                    .and_then(|extra| extra.get_mut("downloadSettings"))
                {
                    stream(download, None)?;
                }
            }
        }
        Ok(())
    }
    let mut original = None;
    if outbound["protocol"] == "wireguard" {
        if let Some(peers) = outbound["settings"]["peers"].as_array_mut() {
            for peer in peers {
                let endpoint = peer["endpoint"]
                    .as_str()
                    .ok_or("WireGuard endpoint 无效")?
                    .to_owned();
                let (host, port) = endpoint
                    .rsplit_once(':')
                    .ok_or("WireGuard endpoint 必须含端口")?;
                let port = port
                    .parse::<u16>()
                    .ok()
                    .filter(|p| *p > 0)
                    .ok_or("WireGuard endpoint 端口无效")?;
                let ip = resolve(host.trim_matches(['[', ']']), port)?;
                peer["endpoint"] = json!(std::net::SocketAddr::new(ip, port).to_string());
            }
        }
    } else if outbound["settings"]["address"].is_string() {
        original = endpoint(&mut outbound["settings"])?;
    } else {
        for kind in ["vnext", "servers"] {
            if let Some(servers) = outbound["settings"][kind].as_array_mut() {
                for server in servers {
                    let host = endpoint(server)?;
                    if original.is_none() {
                        original = host;
                    }
                }
            }
        }
    }
    if let Some(settings) = outbound.get_mut("streamSettings") {
        stream(settings, original.as_deref())?;
    }
    Ok(outbound)
}

/// Resolve the server endpoints in parallel so one slow name does not hold up every other
/// line. The whole batch shares one deadline and observes a cancelled connection while it
/// waits. A resumed or cancelled caller can return before a blocked resolver thread exits;
/// that thread only owns a cloned outbound and its result is discarded.
fn resolve_endpoint_outbounds(
    outbounds: &mut [Value],
    automatic: bool,
    deadline: std::time::Duration,
    cancelled: impl Fn() -> bool,
    resolve: impl Fn(Value) -> Result<Value, String> + Send + Sync + 'static,
) -> Result<(), String> {
    let indices: Vec<usize> = outbounds
        .iter()
        .enumerate()
        .filter(|(_, out)| {
            // The first hop looks up the address of the exit. Asking here would tell the local
            // resolver about it and could bring back a forged answer.
            crate::full_config::ENDPOINT_PROTOCOLS.contains(&out["protocol"].as_str().unwrap_or(""))
                && !exit::behind(out)
        })
        .map(|(index, _)| index)
        .collect();
    if indices.is_empty() {
        return Ok(());
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    let resolve = std::sync::Arc::new(resolve);
    for &index in &indices {
        let sender = sender.clone();
        let outbound = outbounds[index].clone();
        let resolve = resolve.clone();
        std::thread::spawn(move || {
            let _ = sender.send((index, resolve(outbound)));
        });
    }
    drop(sender);
    let mut resolved: Vec<Option<Result<Value, String>>> =
        (0..outbounds.len()).map(|_| None).collect();
    let mut answered = 0usize;
    let started = std::time::Instant::now();
    while answered < indices.len() {
        if cancelled() {
            return Err("E_CANCELLED".into());
        }
        match receiver.recv_timeout(std::time::Duration::from_millis(25)) {
            Ok((index, result)) => {
                resolved[index] = Some(result);
                answered += 1;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if started.elapsed() < deadline => {}
            Err(_) => break,
        }
    }
    for index in indices {
        let result = resolved[index]
            .take()
            .unwrap_or_else(|| Err("代理服务器域名解析超时，尚未接管系统网络".into()));
        match result {
            Ok(value) => outbounds[index] = value,
            Err(_) if automatic && outbounds[index]["tag"].as_str().is_some_and(auto::is_line) => {
                outbounds[index] = Value::Null;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
/// Whether a generated configuration is an automatic selection over several lines.
pub(crate) fn is_pool(config: &Value) -> bool {
    config["outbounds"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|out| out["tag"].as_str().is_some_and(auto::is_line))
}
fn credential_values(value: &Value) -> Vec<String> {
    fn visit(value: &Value, result: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    let key = key.to_ascii_lowercase();
                    if (key.contains("password")
                        || matches!(
                            key.as_str(),
                            "auth" | "pass" | "token" | "authorization" | "cookie"
                        )
                        || key == "id"
                        || key.contains("key")
                        || key == "encryption"
                        || key == "secret")
                        && value.as_str().is_some_and(|s| !s.is_empty() && s != "none")
                    {
                        result.push(value.as_str().unwrap().into())
                    } else {
                        visit(value, result)
                    }
                }
            }
            Value::Array(values) => {
                for v in values {
                    visit(v, result)
                }
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    visit(value, &mut result);
    result.sort_by_key(|s| std::cmp::Reverse(s.len()));
    result.dedup();
    result
}

fn validate_transport_options(out: &Value, network: &NetworkSettings) -> Result<(), String> {
    if network.fragmentation {
        if !["tls", "reality"].contains(&out["streamSettings"]["security"].as_str().unwrap_or("")) {
            return Err("TLS 分片需要 TLS 或 REALITY 节点".into());
        }
        if out["streamSettings"]["sockopt"]["dialerProxy"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
        {
            return Err("节点已有链式拨号配置，不能同时启用全局 TLS 分片".into());
        }
    }
    Ok(())
}
