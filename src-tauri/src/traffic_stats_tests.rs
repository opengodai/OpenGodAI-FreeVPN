use super::*;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
#[test]
#[ignore = "Runs official Xray against loopback HTTP fixture only; no node connections"]
fn official_core_reports_real_loopback_traffic() {
    let root = std::env::temp_dir().join(format!("aifreevpn-traffic-check-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("artifacts/core/xray");
    let http = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let http_port = http.local_addr().unwrap().port();
    let body = vec![b'x'; 12345];
    let expected = body.len();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = http.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut b = [0; 4096];
        assert!(socket.read(&mut b).unwrap() > 0);
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        socket.write_all(&body).unwrap();
    });
    let reserve = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let socks = reserve.local_addr().unwrap().port();
    drop(reserve);
    let mut config = crate::engine::build_config(
        json!({"tag":"proxy","protocol":"freedom","settings":{}}),
        false,
    );
    config["inbounds"][0]["port"] = json!(socks);
    let api = configure(&mut config).unwrap();
    let file = root.join("config.json");
    crate::engine::private_write(&file, &serde_json::to_vec(&config).unwrap()).unwrap();
    let child = Command::new(&core)
        .args(["run", "-config"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    struct Cleanup(std::process::Child, PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }
    let _cleanup = Cleanup(child, root);
    let start = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", socks)).is_err() {
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(25));
    }
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .proxy(reqwest::Proxy::all(format!("socks5h://127.0.0.1:{socks}")).unwrap())
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let reply = client
        .get(format!("http://127.0.0.1:{http_port}/fixture"))
        .send()
        .unwrap()
        .bytes()
        .unwrap();
    assert_eq!(reply.len(), expected);
    server.join().unwrap();
    std::thread::sleep(Duration::from_millis(150));
    let (up, down) = entrances(
        &counters(&Source {
            port: Some(api),
            generation: 1,
            state: "connected".into(),
            lines: vec![],
            policies: vec![],
        })
        .unwrap(),
    );
    assert!(up > 0, "No actual inbound uplink counter");
    assert!(
        down >= expected as u64,
        "Downloaded bytes must come from actual core counters: {down}"
    );
}
