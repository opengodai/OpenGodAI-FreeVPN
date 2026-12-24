//! Offline UI acceptance using built WASM and synthetic IPC data only.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    path::Path,
};

struct Fixture {
    child: Child,
    stop: Arc<AtomicBool>,
    directory: PathBuf,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.directory);
    }
}
#[test]
#[ignore = "Offline Chrome UI acceptance; requires the release WASM build"]
fn built_ui_all_panels_and_languages_offline() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let dist = source.join("dist");
    let output = source.join(format!("audit/ui-offline-{}", std::process::id()));
    fs::create_dir_all(&output).unwrap();
    let catalog: Vec<[String; 9]> =
        serde_json::from_str(include_str!("../../crates/ui/src/translations.json")).unwrap();
    let label =
        |text: &str, index: usize| catalog.iter().find(|r| r[0] == text).unwrap()[index].clone();
    let mut fixture_snapshot = ai_free_vpn_model::Snapshot::default();
    fixture_snapshot.platform = "macos-fixture".into();
    fixture_snapshot.capabilities =
        ai_free_vpn_model::capabilities::Capabilities::for_platform("macos");
    fixture_snapshot.core_version = "Xray 26.12.22".into();
    fixture_snapshot.profiles = vec![ai_free_vpn_model::ProfileSummary {
        id: "fixture-node".into(),
        name: "我的节点 · 示例线路".into(),
        city: "Auckland".into(),
        country: "NZ".into(),
        protocol: "VLESS".into(),
        transport: "TCP / REALITY".into(),
        group: "日常使用".into(),
        full_config: false,
        automatic: false,
    }];
    fixture_snapshot.selected_id = Some("fixture-node".into());
    let snapshot = serde_json::to_string(&fixture_snapshot).unwrap();
    let product: Value = serde_json::from_str(include_str!("../../docs/product.json")).unwrap();
    let policy_date = product["policyDate"].to_string();

    let virtual_profile = serde_json::to_string(&VirtualProfile::default()).unwrap();
    let bridge = format!(
        r#"<script>
window.fixture={{policyDate:{policy_date},snapshot:{snapshot},language:'zh-CN',calls:[],errors:[],callbacks:new Map(),callbackId:0}};
console.error=(...args)=>fixture.errors.push(args.map(x=>x?.stack||String(x)).join(' '));
window.__TAURI_INTERNALS__={{transformCallback:(fn)=>{{const id=++fixture.callbackId;fixture.callbacks.set(id,fn);return id;}},unregisterCallback:(id)=>fixture.callbacks.delete(id),invoke:async(command,args)=>{{
 fixture.calls.push(command);
 switch(command){{
 case 'get_latency':case 'measure_latency':return {{measuredAtMs:fixture.measuredAtMs??Date.now(),method:"http-warm-median-3-v1",latencyMs:fixture.latencyMs??null,errorCode:fixture.latencyCode??null,profileId:fixture.latencyProfile??fixture.snapshot.selectedId,connectionMode:fixture.snapshot.mode}};
 case 'get_snapshot':return fixture.snapshot;
 case 'connect':fixture.snapshot.state='connected';return fixture.snapshot;
 case 'disconnect':fixture.snapshot.state='disconnected';return fixture.snapshot;
 case 'select_profile':fixture.snapshot.selectedId=args.id;return fixture.snapshot;
 case 'activate_profile':fixture.snapshot.selectedId=args.id;fixture.snapshot.state='connected';fixture.snapshot.operation={{requestId:(fixture.snapshot.operation?.requestId||0)+1,phase:'ready',targetId:args.id,verified:true,errorCode:null}};return fixture.snapshot;
 case 'probe_profiles':await new Promise(r=>setTimeout(r,fixture.probeDelay||0));return fixture.snapshot.profiles.map(p=>({{id:p.id,measuredAtMs:fixture.measuredAtMs??Date.now(),method:"http-warm-median-3-v1",latencyMs:fixture.probeMs||37,errorCode:null}}));
 case 'cancel_node_probes':return null;
 case 'set_mode':fixture.snapshot.mode=args.mode;return fixture.snapshot;
 case 'save_network':fixture.snapshot.network=args.settings;return fixture.snapshot;
 case 'remove_profile':fixture.snapshot.profiles=fixture.snapshot.profiles.filter(p=>p.id!==args.id);fixture.snapshot.selectedId=null;return fixture.snapshot;
 case 'get_app_language':return fixture.language;
 case 'set_app_language':fixture.language=args.language;return null;
 case 'get_updates':if(fixture.failUpdates)throw Error('E_FIXTURE_UPDATES');return {{core:{{cadence:'manual',installed:'26.12.22'}},data:{{cadence:'manual',installed:'bundled'}},rollbackAvailable:false,appVersion:'0.1.0'}};
 case 'open_repository':case 'open_releases':await new Promise(r=>setTimeout(r,fixture.externalDelay||0));if(fixture.failExternal)throw Error('E_FIXTURE_EXTERNAL');return null;
 case 'get_session_stats':return fixture.session??{{available:false,complete:true,connections:0,blocked:0,dnsQueries:0,dnsServers:[],rules:[],hosts:[],policies:[]}};
 case 'get_route_presets':case 'get_traffic_history':return [];
 case 'get_routing_data':return fixture.geodata??{{items:[],progress:{{phase:'',file:0,files:0,received:0,total:null,bytesPerSecond:0}}}};
 case 'update_routing_data':await new Promise(r=>fixture.finishDownload=r);return fixture.snapshot;
 case 'cancel_routing_download':case 'close_backup':return null;
 case 'set_final_exit':{{const node=fixture.snapshot.profiles.find(p=>p.id===args.id);fixture.snapshot.finalExit=node?{{id:node.id,name:node.name,available:true,behind:node.id!==fixture.snapshot.selectedId}}:null;return fixture.snapshot;}}
 case 'export_backup':fixture.exported=args;return true;
 case 'open_backup':return 'OpenGodAI-FreeVPN-backup-2026-12-24.ogvpn';
 case 'unlock_backup':if(args.password!=='correct horse')throw Error('密码不正确，或备份文件已损坏');return {{created:1766500000,app:'0.1.20',platform:'windows',nodes:31,subscriptions:12,rules:8,presets:2,leftOut:1,waiting:2}};
 case 'restore_backup':fixture.snapshot.network.mtu=1400;return {{snapshot:fixture.snapshot,language:null,theme:null,leftOut:0,waiting:2,keptStart:false}};
 case 'get_subscriptions':return fixture.subscriptions??=[{{id:'fixture-source',name:'离线订阅',count:1,lastUpdated:null,error:null,traffic:{{upload:null,download:null,total:null,expire:null}},updateIntervalHours:null,cadence:'manual',nextUpdate:null,requestOptions:{{userAgent:'',allowInsecure:false}}}}];
 case 'set_all_subscription_schedules':for(const s of fixture.subscriptions)s.cadence=args.cadence;return structuredClone(fixture.subscriptions);
 case 'refresh_subscription':if(fixture.slow)await new Promise(done=>setTimeout(done,fixture.slow));if(args.id==='in-use')throw Error('正在使用的线路有变化，断开连接后再更新此订阅');{{const failed=args.id==='broken'?'订阅下载失败，请检查网址和网络':null;fixture.subscriptions.find(s=>s.id===args.id).error=failed;if(failed)throw Error(failed);return structuredClone(fixture.subscriptions);}}
 case 'add_subscription':throw Error('订阅下载失败，请检查网址和网络');
 case 'get_speed_status':return {{phase:'idle',completedBytes:0,totalBytes:0,currentMbps:null,elapsedMs:0,error:null}};
 case 'get_virtual_profile':return {virtual_profile};
 case 'tor_status':return {{installed:true,bundled:true,version:'16.0.2'}};
 case 'import_clipboard':case 'import_file':case 'import_qr':return {snapshot};
 default:throw new Error('Unexpected test command: '+command);
 }}
}}}};
</script>"#
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let http_port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let server_stop = stop.clone();
    // A second, independent first-run page must also work on a clean checkout.
    let mut empty = fixture_snapshot.clone();
    empty.selected_id = None;
    empty.profiles.clear();
    let empty = serde_json::to_string(&empty).unwrap();
    let empty_bridge = format!(
        r#"
        window.__TAURI_INTERNALS__ = {{
            transformCallback: () => 0,
            unregisterCallback: () => {{}},
            invoke: async (cmd) => {{
                switch (cmd) {{
                    case 'get_snapshot': return {empty};
                    case 'get_app_language': return 'zh-CN';
                    case 'get_subscriptions': case 'get_route_presets': return [];
                    case 'get_virtual_profile': return {virtual_profile};
                    case 'get_latency': return {{latencyMs:null,measuredAtMs:0}};
                    case 'import_clipboard': throw new Error('E_IMPORT_EMPTY');
                    default: throw new Error('E_UNSUPPORTED');
                }}
            }}
        }};
    "#
    );
    let server = std::thread::spawn(move || {
        while !server_stop.load(Ordering::Relaxed) {
            if let Ok((mut stream, _)) = listener.accept() {
                stream.set_nonblocking(false).unwrap();
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut bytes = [0; 8192];
                let n = stream.read(&mut bytes).unwrap_or(0);
                let text = String::from_utf8_lossy(&bytes[..n]);
                let file = text
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("/")
                    .split('?')
                    .next()
                    .unwrap_or("/")
                    .trim_start_matches('/');
                let empty_preview = file == "empty-preview.html";
                let file = if file.is_empty() || empty_preview {
                    "index.html"
                } else {
                    file
                };
                if (file.contains('/')
                    && !file.starts_with("fonts/")
                    && !file.starts_with("flags/"))
                    || file.contains("..")
                {
                    continue;
                }
                let Ok(mut body) = fs::read(dist.join(file)) else {
                    continue;
                };
                let mime = if file.ends_with(".wasm") {
                    "application/wasm"
                } else if file.ends_with(".js") {
                    "application/javascript"
                } else if file.ends_with(".css") {
                    "text/css"
                } else if file.ends_with(".ttf") {
                    "font/ttf"
                } else if file.ends_with(".svg") {
                    "image/svg+xml"
                } else if file.ends_with(".png") {
                    "image/png"
                } else {
                    "text/html"
                };
                if file == "index.html" {
                    let bridge = if empty_preview {
                        format!("<script>{empty_bridge}</script>")
                    } else {
                        bridge.clone()
                    };
                    body = String::from_utf8(body)
                        .unwrap()
                        .replace("<body>", &format!("<body>{bridge}"))
                        .into_bytes();
                }
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    });
    let directory = std::env::temp_dir().join(format!("aifreevpn-ui-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let benchmark_started = Instant::now();
    let child = Command::new(browser().unwrap())
        .arg(format!("--user-data-dir={}", directory.display()))
        .args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--no-first-run",
            "--disable-background-networking",
            "--disable-sync",
            "--proxy-server=socks5://127.0.0.1:9",
            "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1",
            "about:blank",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _cleanup = Fixture {
        child,
        stop: stop.clone(),
        directory: directory.clone(),
    };
    let start = Instant::now();
    let descriptor = loop {
        if let Ok(s) = fs::read_to_string(directory.join("DevToolsActivePort")) {
            break s;
        }
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut lines = descriptor.lines();
    let port = lines.next().unwrap();
    let endpoint = format!("ws://127.0.0.1:{port}{}", lines.next().unwrap());
    let mut c = Cdp::open(&endpoint).unwrap();
    let targets = c.call("Target.getTargets", json!({}), None).unwrap();
    let id = targets["targetInfos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["type"] == "page")
        .unwrap()["targetId"]
        .as_str()
        .unwrap();
    let attached = c
        .call(
            "Target.attachToTarget",
            json!({"targetId":id,"flatten":true}),
            None,
        )
        .unwrap();
    let session = attached["sessionId"].as_str().unwrap();
    c.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":1120,"height":820,"deviceScaleFactor":2,"mobile":false}),
        Some(session),
    )
    .unwrap();
    c.call(
        "Page.navigate",
        json!({"url":format!("http://127.0.0.1:{http_port}/")}),
        Some(session),
    )
    .unwrap();
    fn eval(c: &mut Cdp, session: &str, code: &str) -> Value {
        let r = c
            .call(
                "Runtime.evaluate",
                json!({"expression":code,"returnByValue":true,"awaitPromise":true}),
                Some(session),
            )
            .unwrap();
        assert!(r.get("exceptionDetails").is_none(), "{code}: {r}");
        r["result"]["value"].clone()
    }
    let start = Instant::now();
    while !eval(
        &mut c,
        session,
        "Boolean(document.querySelector('nav button[aria-label]'))",
    )
    .as_bool()
    .unwrap_or(false)
    {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "UI failed: {}",
            eval(
                &mut c,
                session,
                "({text:document.body.innerText,errors:window.fixture?.errors})"
            )
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    if std::env::var_os("OPENGODAI_UI_BENCHMARK_ONLY").is_some() {
        let elapsed_ms = benchmark_started.elapsed().as_secs_f64() * 1000.0;
        let wasm_ms = start.elapsed().as_secs_f64() * 1000.0;
        let processes = Command::new("ps")
            .args(["-axo", "pid=,ppid=,rss="])
            .output()
            .unwrap();
        let rows: Vec<Vec<u64>> = String::from_utf8_lossy(&processes.stdout)
            .lines()
            .map(|line| {
                line.split_whitespace()
                    .filter_map(|v| v.parse().ok())
                    .collect()
            })
            .filter(|row: &Vec<u64>| row.len() == 3)
            .collect();
        let mut owned = std::collections::BTreeSet::from([_cleanup.child.id() as u64]);
        loop {
            let before = owned.len();
            for row in &rows {
                if owned.contains(&row[1]) {
                    owned.insert(row[0]);
                }
            }
            if before == owned.len() {
                break;
            }
        }
        let rss_kib: u64 = rows
            .iter()
            .filter(|row| owned.contains(&row[0]))
            .map(|row| row[2])
            .sum();
        let report = json!({"scope":"isolated Chromium and shared release WASM, synthetic IPC; not native Tauri shell startup", "browserToUiReadyMs":elapsed_ms, "navigationToUiReadyMs":wasm_ms, "browserProcessTreeRssMiB":rss_kib as f64/1024.0});
        fs::write(
            std::env::var("OPENGODAI_BENCHMARK_OUTPUT").unwrap(),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
        return;
    }
    fn pause() {
        std::thread::sleep(Duration::from_millis(85));
    }
    fn click(c: &mut Cdp, session: &str, label: &str) {
        eval(
            c,
            session,
            &format!(
                "(()=>{{const b=[...document.querySelectorAll('nav button,.menu-row,.node-detail-button,.node-probe-action')].filter(b=>b.getClientRects().length).find(b=>b.getAttribute('aria-label')==={}||(b.querySelector('strong')?.textContent||b.textContent.trim())==={});if(!b)throw Error('Missing destination '+{});b.click();return true}})()",
                json!(label),
                json!(label),
                json!(label)
            ),
        );
        pause();
    }
    fn language(c: &mut Cdp, session: &str, code: &str) {
        eval(
            c,
            session,
            "document.querySelector('.header-language .language-trigger').click()",
        );
        pause();
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelectorAll('.language-popup [role=option] img').length"
            ),
            9
        );
        eval(
            c,
            session,
            &format!(
                "document.querySelector('.language-popup [data-language={} ]').click()",
                code
            ),
        );
        pause();
    }
    /// Five rules are in view, the others follow sideways or all at once.
    fn statistics(c: &mut Cdp, session: &str, width: u32) {
        let before = eval(c, session, "fixture.snapshot.state");
        let rules: Vec<_> = (0..12)
        .map(|n| json!({"kind":"rule","label":format!("rule-{n}.example"),"policy":"proxy","count":120 - n}))
        .collect();
        let hosts: Vec<_> = (0..9)
        .map(|n| json!({"host":format!("host-{n}.a-rather-long-name.example.com"),"policy":"direct","count":90 - n}))
        .collect();
        let data = json!({"available":true,"complete":true,"connections":9940,"blocked":7,"dnsQueries":31,"dnsServers":["1.1.1.1"],"rules":rules,"hosts":hosts,"policies":[{"name":"LINE-1","bytes":3_000_000},{"name":"direct","bytes":1_000_000}]});
        eval(
            c,
            session,
            &format!("fixture.session={data};fixture.snapshot.state='connected'"),
        );
        click(c, session, "连接");
        let start = Instant::now();
        click(c, session, "统计");
        while eval(c, session, "document.querySelectorAll('.rule-card').length") != 12 {
            assert!(start.elapsed() < Duration::from_secs(12), "no statistics");
            pause();
        }
        let seen = "(()=>{const s=document.querySelector('.rule-strip').getBoundingClientRect();return [...document.querySelectorAll('.rule-card')].filter(e=>{const r=e.getBoundingClientRect();return r.left>=s.left-1&&r.right<=s.right+1}).map(e=>e.querySelector('strong').textContent)})()";
        let first = eval(c, session, seen);
        assert_eq!(first.as_array().unwrap().len(), 5, "{width}: {first}");
        assert_eq!(first[0], "rule-0.example");
        eval(
            c,
            session,
            "(()=>{const s=document.querySelector('.rule-strip');s.scrollTo({left:s.scrollWidth,behavior:'instant'});return true})()",
        );
        pause();
        let last = eval(c, session, seen);
        assert_eq!(last.as_array().unwrap().len(), 5, "{width}: {last}");
        assert_eq!(last[4], "rule-11.example");
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelectorAll('#session-hosts li').length"
            ),
            5
        );
        eval(
            c,
            session,
            "(()=>{document.querySelectorAll('.view-all').forEach(e=>e.click());return true})()",
        );
        pause();
        assert_eq!(
            eval(
                c,
                session,
                "(()=>{const p=document.querySelector('.workspace');return [document.querySelectorAll('#session-hosts li').length,document.querySelector('.rule-strip')===null,p.scrollWidth<=p.clientWidth,[...document.querySelectorAll('.use-list li>*')].every(e=>e.getBoundingClientRect().right<=innerWidth)]})()"
            ),
            json!([9, true, true, true]),
            "{width}"
        );
        eval(
            c,
            session,
            &format!("fixture.session=undefined;fixture.snapshot.state={before}"),
        );
        click(c, session, "连接");
        std::thread::sleep(Duration::from_millis(1700));
    }
    /// Clicks a visible button of the page by its text.
    fn press(c: &mut Cdp, session: &str, text: &str) {
        let text = json!(text);
        eval(
            c,
            session,
            &format!(
                "(()=>{{const b=[...document.querySelectorAll('.workspace button')].filter(b=>b.getClientRects().length).find(b=>b.textContent.trim()==={text});if(!b)throw Error('Missing button '+{text});if(b.disabled)throw Error('Disabled button '+{text});b.click();return true}})()"
            ),
        );
        pause();
    }
    /// Types into the visible password fields in their order.
    fn passwords(c: &mut Cdp, session: &str, values: &[&str]) {
        let values = json!(values);
        eval(
            c,
            session,
            &format!(
                "(()=>{{const fields=[...document.querySelectorAll('.backup-page input[type=password]')];{values}.forEach((v,i)=>{{fields[i].value=v;fields[i].dispatchEvent(new Event('input',{{bubbles:true}}))}});return true}})()"
            ),
        );
        pause();
    }
    /// Another node as the exit, first without and then with a running connection.
    fn final_exit(c: &mut Cdp, session: &str, output: &Path) {
        eval(
            c,
            session,
            "(()=>{fixture.kept=structuredClone(fixture.snapshot);const base=fixture.snapshot.profiles[0];const more=(id,name,country,extra)=>({...base,id,name,country,...extra});fixture.snapshot.profiles.push(more('exit-a','JPN-TYO-A1','JP',{}),more('exit-auto','自动选线','VPN',{automatic:true}),more('exit-full','完整 Xray 配置','VPN',{fullConfig:true}));return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        click(c, session, "连接");
        click(c, session, "最终出口");
        let state = "({hops:[...document.querySelectorAll('.exit-path li')].map(e=>e.textContent.trim()),options:[...document.querySelectorAll('.exit-options .node-title')].map(e=>e.textContent),chosen:document.querySelector('.exit-options [aria-checked=true] .node-title')?.textContent})";
        // Neither a pool nor a complete configuration can stand behind a node.
        let own = "我的节点 · 示例线路";
        assert_eq!(
            eval(c, session, state),
            json!({"hops":["此设备",own,"网站"],"options":["不使用最终出口",own,"JPN-TYO-A1"],"chosen":"不使用最终出口"})
        );
        let choose = |c: &mut Cdp, name: &str| {
            eval(
                c,
                session,
                &format!(
                    "(()=>{{fixture.before=fixture.calls.length;[...document.querySelectorAll('.exit-options .node-row')].find(e=>e.querySelector('.node-title').textContent==={}).click();return true}})()",
                    json!(name)
                ),
            );
            std::thread::sleep(Duration::from_millis(500));
            eval(
                c,
                session,
                "({page:document.querySelector('.app-shell').dataset.page,calls:fixture.calls.slice(fixture.before).filter(c=>['connect','disconnect','set_final_exit'].includes(c))})",
            )
        };
        assert_eq!(
            choose(c, "JPN-TYO-A1"),
            json!({"page":"connect","calls":["set_final_exit"]})
        );
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('[data-destination=exit] .current-node-name').textContent"
            ),
            "JPN-TYO-A1"
        );
        shot(c, session, output, "final-exit-home.png");
        click(c, session, "最终出口");
        assert_eq!(
            eval(c, session, state)["hops"],
            json!(["此设备", own, "JPN-TYO-A1", "网站"])
        );
        shot(c, session, output, "final-exit.png");
        // The exit itself needs no second hop.
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.selectedId='exit-a';fixture.snapshot.finalExit.behind=false;return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            eval(c, session, state)["hops"],
            json!(["此设备", "JPN-TYO-A1", "网站"])
        );
        // A running connection is taken down, changed and brought back.
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.selectedId='fixture-node';fixture.snapshot.state='connected';return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            choose(c, "不使用最终出口"),
            json!({"page":"connect","calls":["disconnect","set_final_exit","connect"]})
        );
        // A lost exit is named as such, and a complete configuration has no use for one.
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.finalExit={id:'gone',name:'Gone',available:false};return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('[data-destination=exit] .menu-value').textContent"
            ),
            "不可用"
        );
        click(c, session, "最终出口");
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('.exit-page .inline-error').textContent"
            ),
            "最终出口节点已不存在；请重新选择，或关闭最终出口"
        );
        eval(c, session, "fixture.snapshot.selectedId='exit-full'");
        // A chosen exit without a first node is no direct way.
        eval(
            c,
            session,
            "(()=>{fixture.first=fixture.snapshot.selectedId;fixture.snapshot.selectedId=null;fixture.snapshot.finalExit={id:'exit-a',name:'JPN-TYO-A1',country:'JP',available:true,behind:false};return true})()",
        );
        click(c, session, "连接");
        std::thread::sleep(Duration::from_millis(1100));
        click(c, session, "最终出口");
        pause();
        assert_eq!(
            eval(
                c,
                session,
                "[...document.querySelectorAll('.exit-path li')].map(e=>e.textContent)"
            ),
            json!(["此设备", "选择节点", "JPN-TYO-A1", "网站"])
        );
        shot(c, session, output, "exit-without-node.png");
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.selectedId=fixture.first;return true})()",
        );
        // A node that cannot lead to the exit is drawn in front of it, with the reason.
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.selectedId=fixture.snapshot.profiles[0].id;Object.assign(fixture.snapshot.finalExit,{behind:false,unfit:true});return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            eval(
                c,
                session,
                "[document.querySelectorAll('.exit-path li').length,document.querySelector('.exit-page .inline-error').textContent]"
            ),
            json!([4, "此节点不能用作最终出口，请选择其他节点"])
        );
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.selectedId=fixture.first;fixture.snapshot.finalExit.unfit=false;return true})()",
        );
        // Stored last, a complete configuration still leads the default order of the nodes.
        click(c, session, "连接");
        click(c, session, "节点与订阅");
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            eval(
                c,
                session,
                "[...document.querySelectorAll('.node-row .node-title')].map(e=>e.textContent)"
            ),
            json!(["完整 Xray 配置", own, "JPN-TYO-A1", "自动选线"])
        );
        click(c, session, "连接");
        std::thread::sleep(Duration::from_millis(1100));
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('[data-destination=exit]')===null"
            ),
            true
        );
        eval(
            c,
            session,
            "(()=>{fixture.snapshot=fixture.kept;fixture.calls=fixture.calls.filter(c=>!['connect','disconnect'].includes(c));return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
    }
    /// While the guard keeps the network closed, the big button tries again. Only the button of
    /// the notice releases the guard. With an exit, the virtual browser takes the exit's city.
    fn guard(c: &mut Cdp, session: &str, output: &Path) {
        let calls =
            "fixture.calls.slice(fixture.before).filter(c=>['connect','disconnect'].includes(c))";
        for (state, active, pending) in [
            ("blocked", true, false),
            ("disconnected", false, true),
            ("error", false, true),
        ] {
            for (button, called) in [
                (".dove-control", "connect"),
                (".guard-banner button", "disconnect"),
            ] {
                eval(
                    c,
                    session,
                    &format!(
                        "(()=>{{fixture.kept=structuredClone(fixture.snapshot);Object.assign(fixture.snapshot,{{state:'{state}',guardActive:{active},recoveryPending:{pending}}});fixture.before=fixture.calls.length;return true}})()"
                    ),
                );
                click(c, session, "连接");
                std::thread::sleep(Duration::from_millis(1100));
                let label = "document.querySelector('.dove-control').getAttribute('aria-label')";
                assert_eq!(eval(c, session, label), "连接 VPN", "{state}");
                if state == "blocked" && called == "connect" {
                    shot(c, session, output, "guard-held.png");
                }
                eval(
                    c,
                    session,
                    &format!("document.querySelector('{button}').click()"),
                );
                pause();
                assert_eq!(eval(c, session, calls), json!([called]), "{state} {button}");
                eval(
                    c,
                    session,
                    "(()=>{fixture.snapshot=fixture.kept;fixture.calls=fixture.calls.slice(0,fixture.before);return true})()",
                );
                std::thread::sleep(Duration::from_millis(1100));
            }
        }
        for (state, wanted) in [
            ("connected", false),
            ("disconnecting", false),
            ("error", true),
        ] {
            eval(
                c,
                session,
                &format!(
                    "(()=>{{fixture.kept=structuredClone(fixture.snapshot);Object.assign(fixture.snapshot,{{state:'{state}',guardActive:true,recoveryPending:true}});return true}})()"
                ),
            );
            std::thread::sleep(Duration::from_millis(1100));
            let shown = "document.querySelector('.guard-banner')!==null";
            assert_eq!(eval(c, session, shown), wanted, "{state}");
            eval(
                c,
                session,
                "(()=>{fixture.snapshot=fixture.kept;return true})()",
            );
        }
        eval(
            c,
            session,
            "(()=>{fixture.kept=structuredClone(fixture.snapshot);const base={...fixture.snapshot.profiles[0],city:'自定义节点',country:'VPN'};Object.assign(fixture.snapshot,{selectedId:'near',finalExit:{id:'far',name:'USA-IAD-A1',country:'US',available:true,behind:true},profiles:[{...base,id:'near',name:'NZL-AKL-A1'},{...base,id:'far',name:'USA-IAD-A1'}]});return true})()",
        );
        click(c, session, "工作台");
        click(c, session, "虚拟浏览器");
        std::thread::sleep(Duration::from_millis(1100));
        eval(
            c,
            session,
            "(()=>{document.querySelectorAll('.feature-pane details').forEach(d=>d.open=true);return true})()",
        );
        let zone = "[...document.querySelectorAll('.feature-pane input')].map(e=>e.value).find(v=>/^(Pacific|America|Asia)\\//.test(v))||''";
        // A city without a known time zone changes nothing and says so.
        for (name, behind, wanted) in [
            ("USA-IAD-A1", true, "America/New_York"),
            ("JPN-TYO-A1", true, "Asia/Tokyo"),
            ("Unknown", true, "Asia/Tokyo"),
            ("Unknown", false, "Pacific/Auckland"),
        ] {
            eval(
                c,
                session,
                &format!(
                    "(()=>{{fixture.snapshot.finalExit.behind={behind};fixture.snapshot.profiles[1].name='{name}';return true}})()"
                ),
            );
            std::thread::sleep(Duration::from_millis(1100));
            press(c, session, "使用出口节点城市位置");
            assert_eq!(eval(c, session, zone), wanted, "{name}");
            let said = "document.querySelector('.error-banner')?.textContent.startsWith('无法识别此节点的城市')??false";
            assert_eq!(eval(c, session, said), behind && name == "Unknown");
        }
        eval(
            c,
            session,
            "(()=>{fixture.snapshot=fixture.kept;return true})()",
        );
        // The page holds unsaved changes, so leaving it asks first.
        click(c, session, "连接");
        eval(
            c,
            session,
            "[...document.querySelectorAll('button')].filter(b=>b.getClientRects().length).find(b=>b.textContent.trim()==='放弃并离开').click()",
        );
        std::thread::sleep(Duration::from_millis(1100));
    }
    fn backup(c: &mut Cdp, session: &str, output: &Path) {
        click(c, session, "设置");
        click(c, session, "备份与恢复");
        let disabled = "[...document.querySelectorAll('.backup-page button')].find(b=>b.textContent.trim()==='保存备份文件').disabled";
        for (values, blocked) in [
            (["short", "short"], true),
            (["long enough", "long enougH"], true),
            (["long enough", "long enough"], false),
        ] {
            passwords(c, session, &values);
            assert_eq!(eval(c, session, disabled), blocked, "{values:?}");
        }
        press(c, session, "保存备份文件");
        assert_eq!(
            eval(
                c,
                session,
                "[fixture.exported.password,document.querySelector('.backup-page .success-message').textContent,document.querySelector('.backup-page input[type=password]').value]"
            ),
            json!(["long enough", "备份已保存", ""])
        );
        press(c, session, "选择备份文件");
        passwords(c, session, &["", "", "wrong"]);
        press(c, session, "打开备份");
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('[role=alert]').textContent"
            ),
            "密码不正确，或备份文件已损坏"
        );
        passwords(c, session, &["", "", "correct horse"]);
        press(c, session, "打开备份");
        let facts = eval(
            c,
            session,
            "[...document.querySelectorAll('.backup-facts dd')].map(e=>e.textContent).slice(1)",
        );
        assert_eq!(facts, json!(["Windows · 0.1.20", "31", "12", "8"]));
        // What this device lacks is said before anything is replaced.
        let said = "document.querySelector('.backup-page').textContent";
        let text = eval(c, session, said).as_str().unwrap().to_owned();
        assert!(text.contains("1 个节点的内容无效") && text.contains("2 条分流规则需要的地理数据"));
        shot(c, session, output, "backup-opened.png");
        // Nothing happens before the second step, and leaving it changes nothing.
        press(c, session, "恢复此备份");
        let restored = "fixture.calls.filter(c=>c==='restore_backup').length";
        assert_eq!(eval(c, session, restored), 0);
        press(c, session, "取消");
        assert_eq!(eval(c, session, restored), 0);
        press(c, session, "恢复此备份");
        press(c, session, "替换当前数据");
        assert_eq!(eval(c, session, restored), 1);
        let text = eval(
            c,
            session,
            "document.querySelector('.backup-page').textContent",
        );
        let text = text.as_str().unwrap();
        assert!(text.contains("备份已恢复") && text.contains("2 条分流规则需要的地理数据"));
        eval(c, session, "fixture.snapshot.network.mtu=1500");
        click(c, session, "连接");
        assert_eq!(
            eval(c, session, "fixture.calls.includes('close_backup')"),
            true
        );
        std::thread::sleep(Duration::from_millis(1100));
    }
    /// The bar follows the bytes, can be stopped, and is gone when nothing runs.
    /// One plan and one button for all subscriptions.
    fn subscriptions(c: &mut Cdp, session: &str, output: &Path) {
        let tab = "[...document.querySelectorAll('button')].filter(b=>b.getClientRects().length).find(b=>b.textContent.trim()==='订阅').click()";
        eval(
            c,
            session,
            "(()=>{fixture.slow=600;fixture.kept=fixture.subscriptions;const base=fixture.subscriptions[0];const more=(id,cadence)=>({...structuredClone(base),id,name:id,cadence});fixture.subscriptions=[more('first','manual'),more('second','weekly'),more('broken','manual'),more('in-use','manual')];return true})()",
        );
        click(c, session, "连接");
        click(c, session, "节点与订阅");
        eval(c, session, tab);
        std::thread::sleep(Duration::from_millis(500));
        let plan = "document.querySelector('.subscription-all select').value";
        // Different plans have no common value to show. Choosing one gives it to all of them.
        assert_eq!(eval(c, session, plan), "mixed");
        eval(
            c,
            session,
            "(()=>{const s=document.querySelector('.subscription-all select');s.value='daily';s.dispatchEvent(new Event('change',{bubbles:true}));return true})()",
        );
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(eval(c, session, plan), "daily");
        assert_eq!(
            eval(c, session, "fixture.subscriptions.map(s=>s.cadence)"),
            json!(["daily", "daily", "daily", "daily"])
        );
        shot(c, session, output, "subscriptions-all.png");
        // Updating reads the list again, which would drop request options that are not saved.
        let locked = "[document.querySelector('.subscription-all select').disabled,document.querySelector('.subscription-all button').disabled,document.querySelector('.subscription-all').textContent.includes('请求设置有未保存的修改')]";
        for (agent, wanted) in [("MyAgent/1.0", true), ("", false)] {
            eval(
                c,
                session,
                &format!(
                    "(()=>{{const i=document.querySelector('.subscription-card input[maxlength=\"512\"]');i.value='{agent}';i.dispatchEvent(new Event('input',{{bubbles:true}}));return true}})()"
                ),
            );
            pause();
            assert_eq!(eval(c, session, locked), json!([wanted, wanted, wanted]));
        }
        eval(
            c,
            session,
            "[...document.querySelectorAll('.subscription-all button')].find(b=>b.textContent==='全部更新').click()",
        );
        // The work goes on when the page is left, and the next visit shows how far it is.
        std::thread::sleep(Duration::from_millis(300));
        click(c, session, "连接");
        std::thread::sleep(Duration::from_millis(500));
        click(c, session, "节点与订阅");
        eval(c, session, tab);
        pause();
        let running = eval(
            c,
            session,
            "[document.querySelector('.subscription-all button').textContent.startsWith('正在更新 '),document.querySelector('.subscription-all button').disabled]",
        );
        assert_eq!(running, json!([true, true]));
        std::thread::sleep(Duration::from_millis(2500));
        assert_eq!(
            eval(
                c,
                session,
                "[fixture.calls.filter(c=>c==='refresh_subscription').length,document.querySelector('.subscription-pane .success-message').textContent,document.querySelector('.subscription-all button').textContent]"
            ),
            json!([
                4,
                "已更新 2 条订阅 · 1 条更新失败，原有节点已保留 · 1 条正在使用，断开连接后再更新",
                "全部更新"
            ])
        );
        // A closed card says that its last update failed, and a failure is never called a success.
        let marked = "[...document.querySelectorAll('.subscription-card summary small')].map(e=>e.textContent.includes('更新失败'))";
        assert_eq!(eval(c, session, marked), json!([false, false, true, false]));
        let said = "[document.querySelector('.error-banner')?.textContent||'',document.querySelector('.subscription-pane .success-message')?.textContent||'']";
        for step in ["update", "add"] {
            let act = if step == "update" {
                "(()=>{fixture.slow=0;[...document.querySelectorAll('.subscription-card')][2].open=true;[...document.querySelectorAll('.subscription-card')][2].querySelector('.card-actions button').click();return true})()"
            } else {
                "(()=>{document.querySelector('.header-add').click();return true})()"
            };
            eval(c, session, act);
            pause();
            if step == "add" {
                eval(
                    c,
                    session,
                    "(()=>{const i=document.querySelector('.subscription-create input[type=password]');i.value='https://example.invalid/sub';i.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
                );
                pause();
                eval(
                    c,
                    session,
                    "document.querySelector('.subscription-create .primary-button').click()",
                );
            }
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(
                eval(c, session, said),
                json!(["订阅下载失败，请检查网址和网络", ""]),
                "{step}"
            );
        }
        // The address stays in the form for another try.
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelector('.subscription-create input[type=password]').value"
            ),
            "https://example.invalid/sub"
        );
        eval(
            c,
            session,
            "(()=>{for(const i of document.querySelectorAll('.subscription-create input')){i.value='';i.dispatchEvent(new Event('input',{bubbles:true}))}document.querySelector('.header-add').click();return true})()",
        );
        pause();
        eval(
            c,
            session,
            "(()=>{fixture.subscriptions=fixture.kept;fixture.slow=0;return true})()",
        );
        click(c, session, "连接");
    }
    fn geodata(c: &mut Cdp, session: &str, output: &Path) {
        eval(
            c,
            session,
            "(()=>{fixture.snapshot.network.rules=[1,2].map(n=>({name:'Rule '+n,domains:['domain:'+n+'.example.invalid'],ips:[],port:'',network:'',action:'block',enabled:true}));fixture.geodata={items:[{name:'geosite.dat',host:'data.example.invalid',bytes:4096}],waiting:[],progress:{phase:'',file:0,files:0,received:0,total:null,bytesPerSecond:0}};return true})()",
        );
        std::thread::sleep(Duration::from_millis(1100));
        click(c, session, "设置");
        click(c, session, "分流规则");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            eval(
                c,
                session,
                "document.querySelectorAll('.geodata-transfer').length"
            ),
            0
        );
        press(c, session, "更新地理数据");
        eval(
            c,
            session,
            "(()=>{Object.assign(fixture.geodata.progress,{phase:'download',file:1,files:2,received:3145728,total:12582912,bytesPerSecond:1572864});return true})()",
        );
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!(
            eval(
                c,
                session,
                "(()=>{const t=document.querySelector('.geodata-transfer');return [t.querySelector('progress').value,t.querySelector('[role=status]').textContent]})()"
            ),
            json!([0.25, "正在下载 1/2 · 3.0 MB / 12.0 MB · 1.5 MB/s"])
        );
        // In view and in reach wherever the page stands, although the form itself is locked.
        for place in ["0", "1e6"] {
            assert_eq!(
                eval(
                    c,
                    session,
                    &format!(
                        "(()=>{{document.querySelector('.workspace').scrollTop={place};const b=document.querySelector('.geodata-transfer button').getBoundingClientRect();const e=document.elementFromPoint(b.x+b.width/2,b.y+b.height/2);return e?.closest('.geodata-transfer button')!==null&&document.querySelector('fieldset').disabled}})()"
                    )
                ),
                true,
                "{place}"
            );
        }
        shot(c, session, output, "geodata-progress.png");
        eval(
            c,
            session,
            "(()=>{document.querySelector('.geodata-transfer button').click();return true})()",
        );
        pause();
        assert_eq!(
            eval(
                c,
                session,
                "fixture.calls.includes('cancel_routing_download')"
            ),
            true
        );
        eval(
            c,
            session,
            "(()=>{fixture.geodata.progress.phase='';fixture.finishDownload();return true})()",
        );
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!(
            eval(
                c,
                session,
                "[document.querySelectorAll('.geodata-transfer').length,document.querySelector('.geodata-card .success-message').textContent]"
            ),
            json!([0, "地理数据已是最新"])
        );
        // The page is left while the data arrives. Opened again, it still follows the download,
        // and the buttons to save come back when it ends.
        press(c, session, "更新地理数据");
        eval(
            c,
            session,
            "(()=>{Object.assign(fixture.geodata.progress,{phase:'download',file:1,files:1,received:1048576,total:4194304,bytesPerSecond:0});return true})()",
        );
        click(c, session, "连接");
        click(c, session, "设置");
        click(c, session, "分流规则");
        let seen = "[document.querySelector('.geodata-transfer [role=status]')?.textContent??'',document.querySelector('.network-settings fieldset').disabled,getComputedStyle(document.querySelector('.network-settings .sticky-actions')).visibility]";
        for (received, text) in [("2097152", "2.0 MB"), ("3145728", "3.0 MB")] {
            eval(
                c,
                session,
                &format!("(()=>{{fixture.geodata.progress.received={received};return true}})()"),
            );
            std::thread::sleep(Duration::from_millis(1500));
            assert_eq!(
                eval(c, session, seen),
                json!([format!("正在下载 1/1 · {text} / 4.0 MB"), true, "hidden"])
            );
        }
        eval(
            c,
            session,
            "(()=>{fixture.geodata.progress.phase='';fixture.finishDownload();return true})()",
        );
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(eval(c, session, seen), json!(["", false, "visible"]));
        // Without the file nothing connects. Only the person switches the rule off.
        let button = "[...document.querySelectorAll('.geodata-card button')].map(b=>b.textContent)";
        assert_eq!(eval(c, session, button), json!(["更新地理数据"]));
        eval(
            c,
            session,
            "(()=>{fixture.geodata.items[0].bytes=null;fixture.geodata.waiting=[1];return true})()",
        );
        click(c, session, "连接");
        click(c, session, "设置");
        click(c, session, "分流规则");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            eval(c, session, button),
            json!(["更新地理数据", "停用这些规则"])
        );
        shot(c, session, output, "geodata-missing.png");
        press(c, session, "停用这些规则");
        assert_eq!(
            eval(
                c,
                session,
                "fixture.snapshot.network.rules.map(r=>r.enabled)"
            ),
            json!([true, false])
        );
        eval(
            c,
            session,
            "(()=>{fixture.geodata=undefined;fixture.snapshot.network.rules=[];return true})()",
        );
        click(c, session, "连接");
    }
    fn shot(c: &mut Cdp, session: &str, output: &Path, name: &str) {
        let value = c
            .call(
                "Page.captureScreenshot",
                json!({"format":"png","captureBeyondViewport":false}),
                Some(session),
            )
            .unwrap();
        fs::write(
            output.join(name),
            STANDARD.decode(value["data"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
    }
    let locales = ["zh-CN", "zh-TW", "en", "fr", "de", "nl", "es", "vi", "ko"];
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.dove-lifecycle').dataset.stage"
        ),
        "egg"
    );
    for (network, visual) in [
        ("connecting", "hatching"),
        ("connected", "dove"),
        ("disconnecting", "closing"),
        ("disconnected", "egg"),
    ] {
        eval(
            &mut c,
            session,
            &format!("fixture.snapshot.state='{network}'"),
        );
        std::thread::sleep(Duration::from_millis(1800));
        assert_eq!(
            eval(
                &mut c,
                session,
                "document.querySelector('.dove-lifecycle').dataset.stage"
            ),
            visual
        );
        if visual == "dove" {
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "Number(getComputedStyle(document.querySelector('.dove-born')).opacity)>0.95"
                ),
                true
            );
            let before = eval(
                &mut c,
                session,
                "document.querySelector('.earth-land').getAttribute('d')",
            );
            std::thread::sleep(Duration::from_millis(350));
            assert_ne!(
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.earth-land').getAttribute('d')"
                ),
                before,
                "Connected globe must keep rotating"
            );
        }
        if visual == "egg" {
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelector('#egg-off-cutout text').textContent"
                ),
                "OFF"
            );

            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "Number(getComputedStyle(document.querySelector('.dove-egg')).opacity)>0.95"
                ),
                true
            );
        }
        shot(&mut c, session, &output, &format!("lifecycle-{visual}.png"));
    }
    // Vector flags load as images; both keyboard Escape and native Back close
    // the list without navigating away, and return focus to its trigger.
    eval(
        &mut c,
        session,
        "document.querySelector('.header-language .language-trigger').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.language-popup img')].every(i=>i.complete&&i.naturalWidth>0)&&document.querySelectorAll('.language-popup img').length===9"
        ),
        true
    );
    shot(&mut c, session, &output, "language-vector-flags.png");
    eval(
        &mut c,
        session,
        "document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowDown',bubbles:true}))",
    );
    assert_eq!(
        eval(&mut c, session, "document.activeElement.dataset.language"),
        "zh-TW"
    );
    eval(
        &mut c,
        session,
        "document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!document.querySelector('.language-popup')&&document.activeElement.matches('.language-trigger')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.header-language .language-trigger').click()",
    );
    pause();
    eval(
        &mut c,
        session,
        "window.dispatchEvent(new Event('opengodai-back',{cancelable:true}))",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!document.querySelector('.language-popup')&&document.querySelector('.app-shell').dataset.page==='connect'"
        ),
        true
    );
    // A failed reachability check must stay readable when the language changes.
    eval(&mut c, session, "fixture.snapshot.error='E_CONNECT'");
    std::thread::sleep(Duration::from_millis(1650));
    // Real three-destination navigation, with no AI menu or input surface.
    for (index, locale) in locales.iter().enumerate() {
        language(&mut c, session, locale);
        for root in ["连接", "统计", "工作台", "设置"] {
            click(&mut c, session, &label(root, index));
            if root == "连接" {
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.error-banner')?.textContent"
                    ),
                    format!("{} (E_CONNECT)", label("连接尚未验证", index))
                );
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "(()=>{const r=document.querySelector('.intent-home>.connection-resources'),a=document.querySelector('.network-aura').getBoundingClientRect(),m=document.querySelector('.ambient-metrics').getBoundingClientRect();return !!r&&r.getBoundingClientRect().top>=a.bottom&&r.getBoundingClientRect().bottom<=m.top})()"
                    ),
                    true
                );
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "[...document.querySelectorAll('.connection-resources .menu-value')].map(e=>e.textContent)"
                    ),
                    json!(["1", label("不使用", index)])
                );
            }
            if root == "设置" {
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.settings-search input').placeholder"
                    ),
                    label("搜索设置", index)
                );
                eval(
                    &mut c,
                    session,
                    "(()=>{const q=document.querySelector('.settings-search input');q.value='  dns  ';q.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
                );
                pause();
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "[...document.querySelectorAll('.settings-menu .menu-row')].map(e=>e.dataset.destination)"
                    ),
                    json!(["dns"])
                );
                click(&mut c, session, &label("DNS 设置", index));
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.app-shell').dataset.page"
                    ),
                    "dns"
                );
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.workspace-heading .back-button').click()",
                );
                pause();
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.app-shell').dataset.page"
                    ),
                    "settings"
                );
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.settings-search input').value"
                    ),
                    "  dns  "
                );
                eval(
                    &mut c,
                    session,
                    "(()=>{const q=document.querySelector('.settings-search input');q.value='__no_setting_matches__';q.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
                );
                pause();
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelector('.settings-empty').textContent"
                    ),
                    label("没有匹配的设置", index)
                );
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.settings-search button').click()",
                );
                pause();
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.querySelectorAll('.settings-menu .menu-row').length"
                    ),
                    5
                );
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "document.activeElement===document.querySelector('.settings-search input')"
                    ),
                    true
                );
            }
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelectorAll('.intent-dock,.ai-config,.ai-pane,.intent-thread').length"
                ),
                0
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "fixture.calls.some(c=>['get_ai_settings','run_ai','get_ai_models'].includes(c))"
                ),
                false
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.documentElement.scrollWidth<=innerWidth"
                ),
                true
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelectorAll('.rail button').length"
                ),
                4
            );
            if root == "工作台" || root == "设置" {
                c.call(
                    "Emulation.setDeviceMetricsOverride",
                    json!({"width":360,"height":860,"deviceScaleFactor":2,"mobile":true}),
                    Some(session),
                )
                .unwrap();
                pause();
                assert_eq!(
                    eval(
                        &mut c,
                        session,
                        "(()=>{const p=document.querySelector('.workspace');return p.scrollWidth<=p.clientWidth&&[...document.querySelectorAll('.menu-row')].every(e=>{const r=e.getBoundingClientRect();return r.width>=48&&r.height>=48&&r.left>=0&&r.right<=innerWidth})})()"
                    ),
                    true,
                    "{locale}/{root}"
                );
                if root == "设置" {
                    assert_eq!(
                        eval(
                            &mut c,
                            session,
                            "(()=>{const r=document.querySelector('.settings-search').getBoundingClientRect();return r.left>=19&&r.right<=innerWidth-19})()"
                        ),
                        true
                    );
                }
                shot(
                    &mut c,
                    session,
                    &output,
                    &format!(
                        "menus-{locale}-{}.png",
                        if root == "工作台" {
                            "workbench"
                        } else {
                            "settings"
                        }
                    ),
                );
                c.call(
                    "Emulation.setDeviceMetricsOverride",
                    json!({"width":1120,"height":820,"deviceScaleFactor":2,"mobile":false}),
                    Some(session),
                )
                .unwrap();
                pause();
            }
        }
    }
    eval(&mut c, session, "fixture.snapshot.error=null");
    language(&mut c, session, "zh-CN");

    click(&mut c, session, "连接");
    std::thread::sleep(Duration::from_millis(1650));
    assert_eq!(
        eval(&mut c, session, "!document.querySelector('.error-banner')"),
        true
    );
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "订阅");
    eval(
        &mut c,
        session,
        "document.querySelector('.workspace-heading .back-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.app-shell').dataset.page"
        ),
        "connect"
    );
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "订阅");
    eval(
        &mut c,
        session,
        "document.querySelector('.header-add').click()",
    );
    pause();
    eval(
        &mut c,
        session,
        "(()=>{const f=document.querySelector('.subscription-create input');f.value='Unsaved fixture';f.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
    );
    pause();
    eval(
        &mut c,
        session,
        "document.querySelector('.workspace-heading .back-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.confirm-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.confirm-dialog .secondary-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.subscription-create input').value"
        ),
        "Unsaved fixture"
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.workspace-heading .back-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.confirm-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.confirm-dialog .secondary-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.subscription-create input').value"
        ),
        "Unsaved fixture"
    );
    eval(
        &mut c,
        session,
        "(()=>{const f=document.querySelector('.subscription-create input');f.value='';f.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
    );
    pause();
    eval(
        &mut c,
        session,
        "document.querySelector('.subscription-create .secondary-button').click();document.querySelector('.workspace-heading .back-button').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.app-shell').dataset.page"
        ),
        "connect"
    );
    click(&mut c, session, "设置");
    click(&mut c, session, "关于与更新");
    // Summaries describe the actual saved mode; full profiles own their routing.
    eval(
        &mut c,
        session,
        "fixture.snapshot.mode='socks';fixture.snapshot.profiles[0].fullConfig=true",
    );
    std::thread::sleep(Duration::from_millis(1100));
    click(&mut c, session, "设置");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('[data-destination=network] .menu-value').textContent"
        ),
        "SOCKS5"
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('[data-destination=routing] .menu-value')"
        ),
        false
    );
    eval(
        &mut c,
        session,
        "fixture.snapshot.mode='tun';fixture.snapshot.profiles[0].fullConfig=false",
    );
    std::thread::sleep(Duration::from_millis(1100));
    click(&mut c, session, "关于与更新");
    // Tunnel mode is actionable only while stopped and without conflicting flags.
    eval(
        &mut c,
        session,
        "fixture.savedModeState=fixture.snapshot.state;fixture.snapshot.state='disconnected'",
    );
    std::thread::sleep(Duration::from_millis(1100));
    click(&mut c, session, "设置");
    click(&mut c, session, "网络设置");
    click(&mut c, session, "隧道设置");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.connection-mode').disabled"
        ),
        false
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.check-row span')].some(e=>e.textContent==='TLS 握手分片')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "(()=>{const mode=document.querySelector('.connection-mode');mode.value='socks';mode.dispatchEvent(new Event('change',{bubbles:true}));return true})()",
    );
    pause();
    assert_eq!(eval(&mut c, session, "fixture.snapshot.mode"), "socks");
    eval(
        &mut c,
        session,
        "(()=>{const mode=document.querySelector('.connection-mode');mode.value='tun';mode.dispatchEvent(new Event('change',{bubbles:true}));return true})()",
    );
    pause();
    eval(&mut c, session, "fixture.snapshot.network.killSwitch=true");
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.connection-mode option[value=socks]').disabled"
        ),
        true
    );
    assert_eq!(
        eval(&mut c, session, "fixture.snapshot.network.killSwitch"),
        true
    );
    eval(
        &mut c,
        session,
        "fixture.snapshot.network.killSwitch=false;fixture.snapshot.state=fixture.savedModeState",
    );
    std::thread::sleep(Duration::from_millis(1100));
    click(&mut c, session, "设置");
    click(&mut c, session, "分流规则");
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.check-row span')].some(e=>e.textContent==='Apple 推送直连规则')"
        ),
        true
    );
    click(&mut c, session, "设置");
    click(&mut c, session, "网络设置");
    click(&mut c, session, "连接行为");
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.check-row span')].some(e=>/TLS 握手分片|Apple 推送直连规则/.test(e.textContent))"
        ),
        false
    );
    click(&mut c, session, "设置");
    click(&mut c, session, "关于与更新");
    let alignment = eval(
        &mut c,
        session,
        "(()=>{const a=document.querySelector('.about-page').getBoundingClientRect(),w=document.querySelector('.workspace'),b=w.getBoundingClientRect();return {left:a.left,width:a.width,workspaceLeft:b.left,workspaceWidth:b.width,clientWidth:w.clientWidth,clientLeft:w.clientLeft,align:getComputedStyle(document.querySelector('.about-links')).alignSelf}})()",
    );
    assert!(
        (alignment["left"].as_f64().unwrap() + alignment["width"].as_f64().unwrap() / 2.
            - alignment["workspaceLeft"].as_f64().unwrap()
            - alignment["clientLeft"].as_f64().unwrap()
            - alignment["clientWidth"].as_f64().unwrap() / 2.)
            .abs()
            < 2.,
        "{alignment}"
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.workspace-heading').textContent.includes('XRAY /')"
        ),
        false
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.about-facts div:first-child dd').length"
        ),
        1
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.about-links').textContent.includes('仅使用 XTLS')"
        ),
        false
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.update-component')].every(e=>e.getBoundingClientRect().height<280)"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const a=document.querySelector('.update-link'),b=document.querySelector('[data-destination=privacy]'),r=a.getBoundingClientRect(),s=b.getBoundingClientRect();return document.querySelectorAll('.update-link').length===1&&a.href==='https://github.com/opengodai/OpenGodAI-FreeVPN/releases'&&Math.abs(r.left-s.left)<1&&Math.abs(r.width-s.width)<1&&Math.abs(r.height-s.height)<1})()"
        ),
        true
    );
    shot(&mut c, session, &output, "updates-centered.png");
    eval(
        &mut c,
        session,
        "fixture.releaseBefore=fixture.calls.filter(c=>c==='open_releases').length;document.querySelector('.update-link').click();document.querySelector('.update-link').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='open_releases').length-fixture.releaseBefore"
        ),
        1
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.some(c=>['get_updates','update_component','set_update_schedule','rollback_components'].includes(c))"
        ),
        false
    );
    // Prevent duplicate external launches, and ignore failures after leaving.
    click(&mut c, session, "设置");
    click(&mut c, session, "关于与更新");
    eval(
        &mut c,
        session,
        "fixture.externalDelay=350;fixture.failExternal=true;fixture.externalBefore=fixture.calls.filter(c=>c==='open_releases').length;const b=document.querySelector('.update-link');b.click();b.click()",
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='open_releases').length-fixture.externalBefore"
        ),
        1
    );
    click(&mut c, session, "工作台");
    std::thread::sleep(Duration::from_millis(450));
    assert_eq!(
        eval(&mut c, session, "!!document.querySelector('[role=alert]')"),
        false
    );
    eval(
        &mut c,
        session,
        "fixture.externalDelay=0;fixture.failExternal=false;document.querySelector('.rail button[aria-label=\"连接\"]').click()",
    );
    pause();
    eval(
        &mut c,
        session,
        "document.querySelector('.header-add').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.import-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "window.dispatchEvent(new Event('opengodai-back',{cancelable:true}))",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.import-dialog')"
        ),
        false
    );
    click(&mut c, session, "设置");
    click(&mut c, session, "关于与更新");
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const h=document.querySelector('.workspace-heading').getBoundingClientRect(),p=document.querySelector('.about-page').getBoundingClientRect();return Math.abs(h.left-p.left)<2&&Math.abs(h.width-p.width)<2})()"
        ),
        true
    );
    let title_centered = "(()=>{const h=document.querySelector('.workspace-heading h2').getBoundingClientRect(),w=document.querySelector('.workspace'),r=w.getBoundingClientRect();return Math.abs(h.left+h.width/2-r.left-w.clientLeft-w.clientWidth/2)<2})()";
    assert_eq!(eval(&mut c, session, title_centered), true);
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "订阅");
    assert_eq!(eval(&mut c, session, title_centered), true);
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const p=document.querySelector('.subscription-pane').getBoundingClientRect(),w=document.querySelector('.workspace'),r=w.getBoundingClientRect();return Math.abs(p.left+p.width/2-r.left-w.clientLeft-w.clientWidth/2)<2&&p.width<=720})()"
        ),
        true
    );
    shot(&mut c, session, &output, "subscriptions-aligned.png");
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "节点");
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const p=document.querySelector('.node-pane-active'),r=p.getBoundingClientRect(),mid=r.left+p.clientLeft+p.clientWidth/2;return ['.sidebar-heading h1','.search-box','.node-list'].every(s=>{const b=p.querySelector(s).getBoundingClientRect();return Math.abs(b.left+b.width/2-mid)<2})&&p.querySelector('.search-box').getBoundingClientRect().width<=672})()"
        ),
        true
    );
    shot(&mut c, session, &output, "nodes-aligned.png");
    eval(
        &mut c,
        session,
        "fixture.probeDelay=900;fixture.probeMs=37;fixture.calls=[];fixture.probeSelected=fixture.snapshot.selectedId",
    );
    click(&mut c, session, "检测全部延迟");
    click(&mut c, session, "取消检测");
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.node-latency')].every(e=>!e.textContent.trim())"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.includes('cancel_node_probes')"
        ),
        true
    );
    eval(&mut c, session, "fixture.probeDelay=20");
    click(&mut c, session, "检测全部延迟");
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.node-latency')].some(e=>e.textContent==='37 ms')"
        ),
        true
    );
    eval(&mut c, session, "fixture.measuredAtMs=Date.now()-31000");
    click(&mut c, session, "检测全部延迟");
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "[...document.querySelectorAll('.node-latency')].every(e=>!e.textContent.trim())"
        ),
        true
    );
    eval(&mut c, session, "fixture.measuredAtMs=null");
    click(&mut c, session, "检测全部延迟");
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.snapshot.selectedId===fixture.probeSelected"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.node-editor,.batch-tools').length"
        ),
        0
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "getComputedStyle(document.querySelector('.workspace')).display"
        ),
        "none"
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.node-sidebar .node-list').getBoundingClientRect().width<=672"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.node-edit-action').click();document.querySelector('.node-row').click();true",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.batch-tools .value-tag').textContent"
        ),
        "已选择 1 个"
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.node-edit-action').click();true",
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.batch-tools').length"
        ),
        0
    );
    eval(
        &mut c,
        session,
        "fixture.inspectedSelection=fixture.snapshot.selectedId;fixture.snapshot.profiles.push({...fixture.snapshot.profiles[0],id:'fixture-inspect',name:'离线备选',city:'Tokyo',country:'JP'})",
    );
    std::thread::sleep(Duration::from_millis(1400));
    eval(
        &mut c,
        session,
        "document.querySelectorAll('.node-detail-button')[1].click();true",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.node-identity h3').textContent"
        ),
        "离线备选"
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.snapshot.selectedId===fixture.inspectedSelection"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.batch-tools').length"
        ),
        0
    );
    shot(
        &mut c,
        session,
        &output,
        "desktop-node-detail-separated.png",
    );
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "节点");
    shot(&mut c, session, &output, "desktop-nodes-list-only.png");
    eval(
        &mut c,
        session,
        "fixture.snapshot.state='connected';fixture.calls=[]",
    );
    std::thread::sleep(Duration::from_millis(1200));
    eval(
        &mut c,
        session,
        "document.querySelectorAll('.node-row')[1].click();true",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>['activate_profile','disconnect','select_profile','connect'].includes(c))"
        ),
        json!(["activate_profile"])
    );
    assert_eq!(
        eval(&mut c, session, "fixture.snapshot.selectedId"),
        "fixture-inspect"
    );
    assert_eq!(eval(&mut c, session, "fixture.snapshot.state"), "connected");
    eval(
        &mut c,
        session,
        "fixture.snapshot.state='disconnected';fixture.snapshot.selectedId=fixture.inspectedSelection;fixture.calls=[]",
    );
    eval(
        &mut c,
        session,
        "fixture.snapshot.profiles=fixture.snapshot.profiles.filter(p=>p.id!=='fixture-inspect')",
    );
    click(&mut c, session, "连接");
    assert_eq!(
        eval(&mut c, session, "!document.querySelector('.intent-dock')"),
        true
    );
    shot(
        &mut c,
        session,
        &output,
        "desktop-home-composer-clearance.png",
    );
    // The same UI must not advertise a control that its native driver cannot
    // implement. Exercise desktop variants and SOCKS without real OS changes.
    for (platform, mode) in [
        ("macos", "tun"),
        ("windows", "tun"),
        ("linux", "tun"),
        ("macos", "socks"),
    ] {
        let caps =
            ai_free_vpn_model::capabilities::Capabilities::for_platform(platform).for_mode(mode);
        eval(
            &mut c,
            session,
            &format!(
                "fixture.snapshot.platform='{platform}-fixture';fixture.snapshot.mode='{mode}';fixture.snapshot.capabilities={}",
                serde_json::to_string(&caps).unwrap()
            ),
        );
        std::thread::sleep(Duration::from_millis(1100));
        click(&mut c, session, "设置");
        click(&mut c, session, "网络设置");
        if !caps.supports_kill_switch
            && !caps.supports_always_on
            && !caps.supports_background_reconnect
            && !caps.supports_start_at_login
            && !caps.supports_auto_connect
            && !caps.supports_disconnect_on_sleep
        {
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "!!document.querySelector('[data-destination=behavior]')"
                ),
                false
            );
            click(&mut c, session, "连接");
            continue;
        }
        click(&mut c, session, "连接行为");
        for (label, expected) in [
            ("系统断网保护（macOS TUN）", caps.supports_kill_switch),
            ("登录时启动应用", caps.supports_start_at_login),
            (
                "核心异常退出或线路没有响应时自动重连",
                caps.supports_background_reconnect,
            ),
            ("系统睡眠时断开连接", caps.supports_disconnect_on_sleep),
            ("应用启动时自动连接所选节点", caps.supports_auto_connect),
        ] {
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    &format!(
                        "[...document.querySelectorAll('.check-row span')].some(e=>e.textContent==={})",
                        serde_json::to_string(label).unwrap()
                    )
                ),
                json!(expected),
                "{platform}/{mode}: {label}"
            );
        }
        click(&mut c, session, "连接");
    }
    eval(
        &mut c,
        session,
        &format!(
            "fixture.snapshot.mode='tun';fixture.snapshot.platform='android-fixture';fixture.snapshot.capabilities={}",
            serde_json::to_string(
                &ai_free_vpn_model::capabilities::Capabilities::for_platform("android")
            )
            .unwrap()
        ),
    );
    pause();
    let ready = Instant::now();
    while eval(
        &mut c,
        session,
        "document.querySelector('.app-shell').classList.contains('android')",
    ) != true
    {
        assert!(ready.elapsed() < Duration::from_secs(5));
        pause();
    }
    let pages = [
        ("connect", vec!["连接"]),
        ("tools", vec!["工作台"]),
        ("settings", vec!["设置"]),
        ("nodes", vec!["连接", "节点与订阅", "节点"]),
        (
            "node-detail",
            vec!["连接", "节点与订阅", "节点", "节点详情"],
        ),
        ("subscriptions", vec!["连接", "节点与订阅", "订阅"]),
        ("exit", vec!["连接", "最终出口"]),
        ("diagnostics", vec!["工作台", "网络诊断"]),
        ("traffic", vec!["统计"]),
        ("virtual", vec!["工作台", "虚拟浏览器"]),
        ("network", vec!["设置", "网络设置"]),
        ("dns", vec!["设置", "网络设置", "DNS 设置"]),
        ("tunnel", vec!["设置", "网络设置", "隧道设置"]),
        ("behavior", vec!["设置", "网络设置", "连接行为"]),
        ("routing", vec!["设置", "分流规则"]),
        ("appearance", vec!["设置", "外观与语言"]),
        ("backup", vec!["设置", "备份与恢复"]),
        ("about", vec!["设置", "关于与更新"]),
        ("privacy", vec!["设置", "关于与更新", "隐私协议"]),
        ("terms", vec!["设置", "关于与更新", "使用条款"]),
        ("developer", vec!["设置", "关于与更新", "开发者声明"]),
    ];
    for width in [360, 412] {
        c.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":width,"height":860,"deviceScaleFactor":2,"mobile":true}),
            Some(session),
        )
        .unwrap();
        if width == 360 {
            final_exit(&mut c, session, &output);
            guard(&mut c, session, &output);
            backup(&mut c, session, &output);
            subscriptions(&mut c, session, &output);
            geodata(&mut c, session, &output);
        }
        for (theme_index, theme) in [(0, "dark"), (1, "light")] {
            click(&mut c, session, "设置");
            click(&mut c, session, "外观与语言");
            eval(
                &mut c,
                session,
                &format!(
                    "(()=>{{document.querySelectorAll('.theme-option')[{theme_index}].click();return true}})()"
                ),
            );
            pause();
            statistics(&mut c, session, width);
            for (slug, path) in &pages {
                for item in path {
                    click(&mut c, session, item);
                }
                eval(
                    &mut c,
                    session,
                    "(()=>{const p=document.querySelector('.node-sidebar.mobile-visible')||document.querySelector('.workspace');p.scrollTop=0;return true})()",
                );
                let state = eval(
                    &mut c,
                    session,
                    r#"(()=>{const visible=e=>e&&e.getClientRects().length&&getComputedStyle(e).display!=='none';const tabs=[...document.querySelectorAll('.rail button')].filter(visible);const p=document.querySelector('.node-sidebar.mobile-visible')||document.querySelector('.workspace');const widths=tabs.map(e=>e.getBoundingClientRect().width);return {tabs:tabs.map(e=>e.textContent),equal:Math.max(...widths)-Math.min(...widths)<2,overflow:p.scrollWidth>p.clientWidth,targets:tabs.every(e=>e.getBoundingClientRect().width>=48&&e.getBoundingClientRect().height>=48),gesture:Math.min(...tabs.map(e=>innerHeight-e.getBoundingClientRect().bottom)),dock:!!visible(document.querySelector('.intent-dock')),error:document.querySelector('[role=alert]')?.textContent||''}})()"#,
                );
                assert_eq!(
                    state["tabs"],
                    json!(["连接", "统计", "工作台", "设置"]),
                    "{state}"
                );
                assert_eq!(state["equal"], true, "{state}");
                assert_eq!(state["targets"], true, "{state}");
                assert_eq!(state["overflow"], false, "{width}/{theme}/{slug}:{state}");
                assert_eq!(state["dock"], false);
                assert!(state["gesture"].as_f64().unwrap() >= 24.);
                assert_eq!(state["error"], "", "{slug}:{state}");
                if *slug == "privacy" {
                    assert_eq!(
                        eval(
                            &mut c,
                            session,
                            "document.querySelectorAll('.privacy-page h3').length"
                        ),
                        9
                    );
                    assert_eq!(
                        eval(
                            &mut c,
                            session,
                            "(()=>{const t=document.querySelector('.privacy-page').textContent;return t.includes('OpenGodAI@gmail.com')&&t.includes('proxycheck.io')&&t.includes('Cloudflare')&&t.includes(fixture.policyDate)})()"
                        ),
                        true
                    );
                }
                shot(
                    &mut c,
                    session,
                    &output,
                    &format!("android-{width}-{theme}-{slug}.png"),
                );
                if *slug == "routing" {
                    let rows = "document.querySelectorAll('.route-row').length";
                    let before = eval(&mut c, session, rows).as_u64().unwrap();
                    eval(
                        &mut c,
                        session,
                        "(()=>{const s=document.querySelector('.direct-regions select');s.value='RU';s.dispatchEvent(new Event('change',{bubbles:true}));return true})()",
                    );
                    pause();
                    assert_eq!(eval(&mut c, session, rows), before + 2);
                    assert_eq!(
                        eval(
                            &mut c,
                            session,
                            "[...document.querySelectorAll('.direct-regions option')].map(e=>e.value).sort()"
                        ),
                        json!(["", "CN", "IR"])
                    );
                    eval(
                        &mut c,
                        session,
                        "(()=>{document.querySelector('.sticky-actions .secondary-button').click();return true})()",
                    );
                    pause();
                    assert_eq!(eval(&mut c, session, rows), before);
                }
                if ["virtual", "subscriptions", "routing"].contains(slug) {
                    eval(
                        &mut c,
                        session,
                        "(()=>{document.querySelectorAll('details').forEach(e=>e.open=true);return true})()",
                    );
                    pause();
                    assert_eq!(
                        eval(
                            &mut c,
                            session,
                            "document.querySelector('.workspace').scrollWidth<=document.querySelector('.workspace').clientWidth"
                        ),
                        true
                    );
                    shot(
                        &mut c,
                        session,
                        &output,
                        &format!("android-{width}-{theme}-{slug}-expanded.png"),
                    );
                }
            }
        }
    }
    // Theme is persistent and follows live system changes; no silent preference loss.
    click(&mut c, session, "设置");
    click(&mut c, session, "外观与语言");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelectorAll('.theme-option')[2].click();return true})()",
    );
    pause();
    for (scheme, expected) in [("dark", "rgb(27, 27, 27)"), ("light", "rgb(241, 241, 241)")] {
        c.call(
            "Emulation.setEmulatedMedia",
            json!({"features":[{"name":"prefers-color-scheme","value":scheme}]}),
            Some(session),
        )
        .unwrap();
        pause();
        assert_eq!(
            eval(
                &mut c,
                session,
                "getComputedStyle(document.querySelector('.app-shell')).backgroundColor"
            ),
            expected
        );
    }
    eval(
        &mut c,
        session,
        "(()=>{document.querySelectorAll('.theme-option')[0].click();return true})()",
    );
    pause();
    assert_eq!(
        eval(&mut c, session, "localStorage.getItem('ai-free-vpn.theme')"),
        "dark"
    );
    // The approved dove is a true alpha asset, not a black tile hidden by blend modes.
    let alpha = eval(
        &mut c,
        session,
        "(async()=>{const i=new Image();i.src='/brand-dove-transparent.png';await i.decode();const c=document.createElement('canvas');c.width=i.naturalWidth;c.height=i.naturalHeight;const x=c.getContext('2d');x.drawImage(i,0,0);return {corner:x.getImageData(0,0,1,1).data[3],opposite:x.getImageData(c.width-1,c.height-1,1,1).data[3],body:x.getImageData(Math.floor(c.width*.5),Math.floor(c.height*.55),1,1).data[3]}})()",
    );
    assert_eq!(alpha["corner"], 0, "{alpha}");
    assert_eq!(alpha["opposite"], 0, "{alpha}");
    assert!(alpha["body"].as_u64().unwrap() >= 250, "{alpha}");
    // Drag the lifecycle control beyond the globe without dispatching a VPN
    // operation; it remains on screen and keeps its place across state changes.
    click(&mut c, session, "连接");
    let origin = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.dove-control').getBoundingClientRect();fixture.dragBefore=fixture.calls.filter(c=>['connect','disconnect'].includes(c)).length;return {x:r.x+r.width/2,y:r.y+r.height/2}})()",
    );
    fn move_control(c: &mut Cdp, session: &str, x: f64, y: f64) {
        let from = eval(
            c,
            session,
            "(()=>{const r=document.querySelector('.dove-control').getBoundingClientRect();return{x:r.x+r.width/2,y:r.y+r.height/2}})()",
        );
        for (kind, px, py, buttons) in [
            (
                "mousePressed",
                from["x"].as_f64().unwrap(),
                from["y"].as_f64().unwrap(),
                1,
            ),
            ("mouseMoved", x, y, 1),
            ("mouseReleased", x, y, 0),
        ] {
            c.call(
                "Input.dispatchMouseEvent",
                json!({"type":kind,"x":px,"y":py,"button":"left","buttons":buttons,"clickCount":1}),
                Some(session),
            )
            .unwrap();
        }
        pause();
    }
    let bounds = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.workspace').getBoundingClientRect();return{left:r.left,top:r.top,right:r.right,bottom:r.bottom}})()",
    );
    move_control(
        &mut c,
        session,
        bounds["right"].as_f64().unwrap() - 2.,
        bounds["bottom"].as_f64().unwrap() - 2.,
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const r=document.querySelector('.dove-control').getBoundingClientRect(),w=document.querySelector('.workspace').getBoundingClientRect(),a=document.querySelector('.network-aura').getBoundingClientRect();return r.right<=w.right&&r.bottom<=w.bottom&&r.top>a.bottom&&getComputedStyle(document.querySelector('.dove-control')).position==='fixed'})()"
        ),
        true
    );
    shot(&mut c, session, &output, "dove-dragged-outside-globe.png");
    move_control(
        &mut c,
        session,
        bounds["left"].as_f64().unwrap() + 2.,
        bounds["top"].as_f64().unwrap() + 2.,
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const r=document.querySelector('.dove-control').getBoundingClientRect(),w=document.querySelector('.workspace').getBoundingClientRect();return r.left>=w.left&&r.top>=w.top&&fixture.calls.filter(c=>['connect','disconnect'].includes(c)).length===fixture.dragBefore})()"
        ),
        true
    );
    move_control(
        &mut c,
        session,
        origin["x"].as_f64().unwrap(),
        origin["y"].as_f64().unwrap(),
    );
    // The visible dove is a native button: tap connects, tap disconnects, Enter connects.

    click(&mut c, session, "连接");
    let center = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.dove-control').getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2}})()",
    );
    let x = center["x"].as_f64().unwrap();
    let y = center["y"].as_f64().unwrap();
    for (kind, at_y, buttons) in [("mousePressed", y, 1), ("mouseReleased", y, 0)] {
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":x,"y":at_y,"button":"left","buttons":buttons,"clickCount":1}),
            Some(session),
        )
        .unwrap();
    }
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='connect').length"
        ),
        1
    );
    for (kind, at_y, buttons) in [("mousePressed", y, 1), ("mouseReleased", y, 0)] {
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":x,"y":at_y,"button":"left","buttons":buttons,"clickCount":1}),
            Some(session),
        )
        .unwrap();
    }
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='disconnect').length"
        ),
        1
    );
    assert_eq!(
        eval(&mut c, session, "fixture.snapshot.state"),
        "disconnected"
    );
    // macOS does not focus buttons on mouse click; keyboard users enter with focus.
    eval(
        &mut c,
        session,
        "document.querySelector('.dove-control').focus();true",
    );
    assert_eq!(
        eval(&mut c, session, "document.activeElement.tagName"),
        "BUTTON"
    );
    for kind in ["keyDown", "keyUp"] {
        let mut event = json!({"type":kind,"key":"Enter","code":"Enter","windowsVirtualKeyCode":13,"nativeVirtualKeyCode":36});
        if kind == "keyDown" {
            event["text"] = json!("\r");
            event["unmodifiedText"] = json!("\r");
        }
        c.call("Input.dispatchKeyEvent", event, Some(session))
            .unwrap();
    }
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='connect').length"
        ),
        2
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.dove-control').getAttribute('aria-pressed')"
        ),
        "true"
    );
    shot(&mut c, session, &output, "tap-connected.png");
    eval(
        &mut c,
        session,
        "document.querySelector('.dove-control').click()",
    );
    pause();
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "节点");
    // Swipe reveals contextual deletion and does not select or delete a node.
    let front = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.node-list .swipe-front').getBoundingClientRect();return{x:r.right-36,y:r.y+r.height/2}})()",
    );
    let x = front["x"].as_f64().unwrap();
    let y = front["y"].as_f64().unwrap();
    for (kind, at_x, buttons) in [
        ("mousePressed", x, 1),
        ("mouseMoved", x - 76., 1),
        ("mouseReleased", x - 76., 0),
    ] {
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":at_x,"y":y,"button":"left","buttons":buttons,"clickCount":1}),
            Some(session),
        )
        .unwrap();
    }
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.node-list .swipe-surface').classList.contains('revealed')"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='remove_profile').length"
        ),
        0
    );
    shot(&mut c, session, &output, "node-swipe-reveal.png");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.node-list .swipe-action button').click();return true})()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.confirm-dialog')"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.activeElement===document.querySelector('.confirm-dialog .secondary-button')"
        ),
        true
    );
    shot(&mut c, session, &output, "node-swipe-confirm.png");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.confirm-dialog .secondary-button').click();return true})()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "fixture.calls.filter(c=>c==='remove_profile').length"
        ),
        0
    );
    click(&mut c, session, "连接");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.header-add').click();return true})()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.import-methods button').length"
        ),
        3
    );
    shot(&mut c, session, &output, "right-add-import-sheet.png");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.import-close').click();return true})()",
    );
    pause();
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "订阅");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.header-add').click();return true})()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.subscription-create')"
        ),
        true
    );
    shot(&mut c, session, &output, "subscription-right-add.png");
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.subscription-create .secondary-button').click();return true})()",
    );
    pause();
    let rect = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.feature-pane .swipe-front').getBoundingClientRect();return{x:r.right-36,y:r.top+24}})()",
    );
    let x = rect["x"].as_f64().unwrap();
    let y = rect["y"].as_f64().unwrap();
    for (kind, at_x, buttons) in [
        ("mousePressed", x, 1),
        ("mouseMoved", x - 76., 1),
        ("mouseReleased", x - 76., 0),
    ] {
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":at_x,"y":y,"button":"left","buttons":buttons,"clickCount":1}),
            Some(session),
        )
        .unwrap();
    }
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.feature-pane .swipe-surface').classList.contains('revealed')"
        ),
        true
    );
    shot(&mut c, session, &output, "subscription-swipe.png");
    // Dirty network drafts retain their content on cancel and require explicit saving.

    click(&mut c, session, "设置");
    click(&mut c, session, "网络设置");
    click(&mut c, session, "DNS 设置");
    eval(
        &mut c,
        session,
        "(()=>{const i=document.querySelector('.feature-pane input');i.value='https://example.invalid/dns';i.dispatchEvent(new Event('input',{bubbles:true}));return true})()",
    );
    pause();
    click(&mut c, session, "工作台");
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.confirm-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.confirm-dialog .secondary-button').click();return true})()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.feature-pane input').value"
        ),
        "https://example.invalid/dns"
    );
    eval(
        &mut c,
        session,
        "(()=>{document.querySelector('.sticky-actions .primary-button').click();return true})()",
    );
    pause();
    click(&mut c, session, "工作台");
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.confirm-dialog')"
        ),
        false
    );
    // City geography uses every configured profile, clusters same-city nodes and
    // never turns a selected/disconnected node into a connected map marker.
    click(&mut c, session, "连接");
    eval(
        &mut c,
        session,
        r#"(()=>{const base=fixture.snapshot.profiles[0];fixture.snapshot.profiles=[{...base,id:'map-akl',city:'Auckland',country:'NZ'},{...base,id:'map-akl-2',city:'奥克兰',country:'NZ'},{...base,id:'map-tyo',name:'东京',city:'Tokyo',country:'JP'},{...base,id:'map-iad',name:'阿什本',city:'Ashburn',country:'US'},{...base,id:'map-unknown',name:'未标注城市',city:'自定义节点',country:'VPN'}];fixture.snapshot.selectedId='map-iad';fixture.snapshot.state='disconnected';return true})()"#,
    );
    std::thread::sleep(Duration::from_millis(1650));
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city').length"
        ),
        3
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-inventory,.earth-legend,.earth-node').length"
        ),
        0
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.earth-city[data-city=Auckland] title').textContent.includes('2')"
        ),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city.selected').length"
        ),
        0
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city.connected').length"
        ),
        0
    );
    assert_eq!(
        eval(&mut c, session, "document.fonts.check('14px Figtree')"),
        true
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "getComputedStyle(document.querySelector('.app-shell')).getPropertyValue('--accent').trim()"
        ),
        "#f1f1f1"
    );
    eval(
        &mut c,
        session,
        "fixture.latencyMs=42.7;fixture.latencyCode=null",
    );
    for (state, marker) in [
        ("connecting", "connecting"),
        ("connected", "connected"),
        ("error", "failed"),
    ] {
        eval(
            &mut c,
            session,
            &format!("fixture.snapshot.state='{state}'"),
        );
        std::thread::sleep(Duration::from_millis(1650));
        assert_eq!(
            eval(
                &mut c,
                session,
                &format!("document.querySelectorAll('.earth-city.{marker}').length")
            ),
            1
        );
        assert_eq!(
            eval(
                &mut c,
                session,
                &format!(
                    "document.querySelector('.earth-city.{marker}').getAttribute('data-city')"
                )
            ),
            "Ashburn"
        );
        if state == "connected" {
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "[...document.querySelectorAll('.ambient-metrics>div>span')].map(e=>e.textContent)"
                ),
                json!(["下载速率", "延迟", "上传速率"])
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.latency-metric strong').textContent"
                ),
                "43 ms"
            );
            // A user action refreshes measurement; local cache polling never measures.
            eval(
                &mut c,
                session,
                "fixture.latencyMs=76.4;fixture.snapshot.traffic.downloadBps=2048;fixture.snapshot.traffic.uploadBps=1024",
            );
            eval(
                &mut c,
                session,
                "document.querySelector('.latency-refresh').click()",
            );
            pause();
            eval(
                &mut c,
                session,
                "fixture.manualCount=fixture.calls.filter(c=>c==='measure_latency').length",
            );
            std::thread::sleep(Duration::from_millis(6250));
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "fixture.manualCount>0&&fixture.calls.filter(c=>c==='measure_latency').length===fixture.manualCount"
                ),
                true
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.latency-metric strong').textContent"
                ),
                "76 ms"
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "[...document.querySelectorAll('.ambient-metrics>div strong')].map(e=>e.textContent)"
                ),
                json!(["2.0 KB/s", "76 ms", "1.0 KB/s"])
            );
            assert_eq!(
                eval(
                    &mut c,
                    session,
                    "document.querySelector('.ambient-metrics').scrollWidth<=document.querySelector('.ambient-metrics').clientWidth"
                ),
                true
            );
        }
        shot(
            &mut c,
            session,
            &output,
            &format!("earth-dark-{marker}.png"),
        );
    }
    eval(
        &mut c,
        session,
        "fixture.latencyMs=null;fixture.latencyCode='E_TIMEOUT'",
    );
    eval(&mut c, session, "fixture.snapshot.state='connected'");

    std::thread::sleep(Duration::from_millis(1650));
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.latency-metric strong').textContent"
        ),
        "—"
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.latency-code').textContent"
        ),
        "E_TIMEOUT"
    );
    let coast_before = eval(
        &mut c,
        session,
        "document.querySelector('.earth-land').getAttribute('d')",
    );
    let origin = eval(
        &mut c,
        session,
        "(()=>{const r=document.querySelector('.earth-stage').getBoundingClientRect();return {x:r.left+30,y:r.top+r.height*.6}})()",
    );
    let x = origin["x"].as_f64().unwrap();
    let y = origin["y"].as_f64().unwrap();
    for (kind, at_x, buttons) in [
        ("mousePressed", x, 1),
        ("mouseMoved", x + 75., 1),
        ("mouseReleased", x + 75., 0),
    ] {
        c.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":at_x,"y":y,"button":"left","buttons":buttons,"clickCount":1}),
            Some(session),
        )
        .unwrap();
    }
    pause();
    assert_ne!(
        eval(
            &mut c,
            session,
            "document.querySelector('.earth-land').getAttribute('d')"
        ),
        coast_before
    );
    let horizontal = eval(
        &mut c,
        session,
        "document.querySelector('.earth-land').getAttribute('d')",
    );
    for (kind, at_y, buttons) in [
        ("mousePressed", y, 1),
        ("mouseMoved", y + 100., 1),
        ("mouseReleased", y + 100., 0),
    ] {
        c.call("Input.dispatchMouseEvent",json!({"type":kind,"x":x+75.,"y":at_y,"button":"left","buttons":buttons,"clickCount":1}),Some(session)).unwrap();
    }
    pause();
    assert_ne!(
        eval(
            &mut c,
            session,
            "document.querySelector('.earth-land').getAttribute('d')"
        ),
        horizontal
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.intent-home').textContent.includes('拖动地球旋转')"
        ),
        false
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.header-language .language-trigger').getBoundingClientRect().height>=44"
        ),
        true
    );
    // Capture the home without a duplicate node inventory panel.
    click(&mut c, session, "设置");
    click(&mut c, session, "外观与语言");
    eval(
        &mut c,
        session,
        "document.querySelectorAll('.theme-option')[1].click()",
    );
    pause();
    click(&mut c, session, "连接");
    shot(&mut c, session, &output, "earth-light-connected.png");
    // Removing the last configured node of a city removes that city entirely.
    eval(
        &mut c,
        session,
        "fixture.snapshot.profiles=fixture.snapshot.profiles.filter(p=>!['map-tyo','map-unknown'].includes(p.id))",
    );
    std::thread::sleep(Duration::from_millis(1650));
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city[data-city=Tokyo]').length"
        ),
        0
    );
    eval(
        &mut c,
        session,
        "fixture.snapshot.profiles=[];fixture.snapshot.selectedId=null;fixture.snapshot.state='disconnected'",
    );
    std::thread::sleep(Duration::from_millis(1650));
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city,.earth-inventory,.earth-legend,.intent-heading,.aura-status').length"
        ),
        0
    );
    shot(&mut c, session, &output, "empty-home-no-demo-nodes.png");
    click(&mut c, session, "设置");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.language-setting').length"
        ),
        0
    );
    click(&mut c, session, "外观与语言");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.language-setting .language-trigger').getBoundingClientRect().height>=44"
        ),
        true
    );
    assert_eq!(eval(&mut c, session, "fixture.errors"), json!([]));
    // A clean first-run snapshot has no subscriptions, measurements or selected node.
    c.call(
        "Page.navigate",
        json!({"url":format!("http://127.0.0.1:{http_port}/empty-preview.html")}),
        Some(session),
    )
    .unwrap();
    let ready = Instant::now();
    while !eval(&mut c, session, "location.pathname==='/empty-preview.html'&&!window.fixture&&!!document.querySelector('.earth-globe')")
        .as_bool()
        .unwrap_or(false)
    {
        assert!(ready.elapsed() < Duration::from_secs(12));
        pause();
    }
    assert_eq!(
        eval(
            &mut c,
            session,
            "window.__TAURI_INTERNALS__.invoke('get_snapshot',{}).then(s=>({count:s.profiles.length,selected:s.selectedId}))"
        ),
        json!({"count":0,"selected":null})
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "window.__TAURI_INTERNALS__.invoke('get_subscriptions',{})"
        ),
        json!([])
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.earth-city,.earth-inventory,.earth-legend,.intent-heading').length"
        ),
        0
    );
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelector('.latency-metric strong').textContent"
        ),
        "—"
    );
    shot(&mut c, session, &output, "preview-empty-home.png");
    eval(
        &mut c,
        session,
        "document.querySelector('.dove-control').click();true",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.import-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.import-dialog button').click();true",
    );
    click(&mut c, session, "连接");
    click(&mut c, session, "节点与订阅");
    click(&mut c, session, "节点");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.node-row').length"
        ),
        0
    );
    shot(&mut c, session, &output, "preview-empty-nodes.png");
    click(&mut c, session, "工作台");
    let list_type = eval(
        &mut c,
        session,
        "(()=>{const title=getComputedStyle(document.querySelector('.menu-copy strong')),sub=getComputedStyle(document.querySelector('.menu-page h3'));return {title:title.fontSize,weight:title.fontWeight,sub:sub.fontSize}})()",
    );
    click(&mut c, session, "设置");
    assert_eq!(
        eval(
            &mut c,
            session,
            "(()=>{const title=getComputedStyle(document.querySelector('.menu-copy strong')),sub=getComputedStyle(document.querySelector('.menu-page h3'));return {title:title.fontSize,weight:title.fontWeight,sub:sub.fontSize}})()"
        ),
        list_type
    );
    shot(
        &mut c,
        session,
        &output,
        "settings-matched-workbench-type.png",
    );
    for (theme, index) in [("dark", 0), ("light", 1)] {
        click(&mut c, session, "设置");
        click(&mut c, session, "外观与语言");
        eval(
            &mut c,
            session,
            &format!("document.querySelectorAll('.theme-option')[{index}].click()"),
        );
        pause();
        click(&mut c, session, "连接");
        eval(
            &mut c,
            session,
            "(()=>{const add=document.querySelector('.header-add');add.focus();add.click();return true})()",
        );
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(
            eval(
                &mut c,
                session,
                "(()=>{const r=document.querySelector('.import-dialog').getBoundingClientRect();return Math.abs(r.x+r.width/2-innerWidth/2)<1&&Math.abs(r.y+r.height/2-innerHeight/2)<1&&r.height<320&&r.left>=16&&r.right<=innerWidth-16})()"
            ),
            true
        );
        assert_eq!(
            eval(
                &mut c,
                session,
                "document.querySelectorAll('.import-methods button').length"
            ),
            3
        );
        shot(
            &mut c,
            session,
            &output,
            &format!("import-centered-{theme}.png"),
        );
        eval(
            &mut c,
            session,
            "document.querySelector('.import-close').click()",
        );
        pause();
        assert_eq!(
            eval(
                &mut c,
                session,
                "document.activeElement===document.querySelector('.header-add')"
            ),
            true
        );
    }
    eval(
        &mut c,
        session,
        "document.querySelector('.header-add').click()",
    );
    pause();
    eval(
        &mut c,
        session,
        "document.querySelector('.import-heading h2').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.import-dialog')"
        ),
        true
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.import-backdrop').click()",
    );
    pause();
    assert_eq!(
        eval(
            &mut c,
            session,
            "!!document.querySelector('.import-dialog')"
        ),
        false
    );
    eval(
        &mut c,
        session,
        "document.querySelector('.header-add').click()",
    );
    pause();
    eval(
        &mut c,
        session,
        "document.querySelector('.import-methods button').click()",
    );
    pause();
    let failure = eval(
        &mut c,
        session,
        "document.querySelector('.import-dialog .import-error').textContent",
    );
    assert!(failure.as_str().unwrap().starts_with('E'));
    assert!(!failure.as_str().unwrap().contains("离线"));
    shot(&mut c, session, &output, "import-failed-with-code.png");
    eval(
        &mut c,
        session,
        "document.querySelector('.import-close').click()",
    );
    pause();
    click(&mut c, session, "工作台");
    assert_eq!(
        eval(
            &mut c,
            session,
            "document.querySelectorAll('.logs-panel,.log-lines,.traffic-history').length"
        ),
        0
    );
    stop.store(true, Ordering::Relaxed);
    drop(c);
    let _ = server.join();
}
