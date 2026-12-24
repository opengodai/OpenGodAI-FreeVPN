//! Read-only subset of the official Xray v26.12.22 StatsService protobuf contract.
//! No HandlerService and no reset of counters. Endpoint is always app-owned loopback.
use std::time::Duration;
#[derive(Clone, PartialEq, prost::Message)]
struct Query {
    #[prost(string, tag = "1")]
    pattern: String,
    #[prost(bool, tag = "2")]
    reset: bool,
}
#[derive(Clone, PartialEq, prost::Message)]
struct Stat {
    #[prost(string, tag = "1")]
    name: String,
    #[prost(int64, tag = "2")]
    value: i64,
}
#[derive(Clone, PartialEq, prost::Message)]
struct Response {
    #[prost(message, repeated, tag = "1")]
    stat: Vec<Stat>,
}
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(super) async fn counters(port: u16) -> Result<(u64, u64), String> {
    let mut up = 0u64;
    let mut down = 0u64;
    for (name, n) in query(port, "inbound>>>").await? {
        match name.as_str() {
            "inbound>>>vpn-in>>>traffic>>>uplink" | "inbound>>>proxy-in>>>traffic>>>uplink" => {
                up = up.saturating_add(n)
            }
            "inbound>>>vpn-in>>>traffic>>>downlink" | "inbound>>>proxy-in>>>traffic>>>downlink" => {
                down = down.saturating_add(n)
            }
            _ => (),
        }
    }
    Ok((up, down))
}
/// Counter names and values that contain `pattern`. Read-only; nothing is reset.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(super) async fn query(port: u16, pattern: &str) -> Result<Vec<(String, u64)>, String> {
    let endpoint = tonic::transport::Endpoint::from_shared(format!("http://127.0.0.1:{port}"))
        .map_err(|_| "核心统计端口无效")?
        .connect_timeout(Duration::from_secs(1))
        .timeout(Duration::from_secs(1));
    let channel = endpoint.connect().await.map_err(|_| "核心统计暂不可用")?;
    let mut client = tonic::client::Grpc::new(channel).max_decoding_message_size(65536);
    client.ready().await.map_err(|_| "核心统计暂不可用")?;
    let result: tonic::Response<Response> = client
        .unary(
            tonic::Request::new(Query {
                pattern: pattern.into(),
                reset: false,
            }),
            tonic::codegen::http::uri::PathAndQuery::from_static(
                "/xray.app.stats.command.StatsService/QueryStats",
            ),
            tonic_prost::ProstCodec::default(),
        )
        .await
        .map_err(|_| "核心统计暂不可用")?;
    result
        .into_inner()
        .stat
        .into_iter()
        .map(|stat| {
            Ok((
                stat.name,
                u64::try_from(stat.value).map_err(|_| "核心统计值无效")?,
            ))
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_official_core_grpc_read_only_counters() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../artifacts/core");
        let mut config = serde_json::json!({"log":{"loglevel":"none"},"inbounds":[],"outbounds":[{"protocol":"blackhole","tag":"block"}]});
        let port = crate::traffic_stats::configure(&mut config).unwrap();
        let file =
            std::env::temp_dir().join(format!("aifreevpn-stats-grpc-{}.json", std::process::id()));
        crate::engine::private_write(&file, &serde_json::to_vec(&config).unwrap()).unwrap();
        let mut process = std::process::Command::new(root.join("xray"))
            .args(["run", "-c"])
            .arg(&file)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut observed = None;
        for _ in 0..50 {
            if let Ok(values) = runtime.block_on(counters(port)) {
                observed = Some(values);
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = process.kill();
        let _ = process.wait();
        let _ = std::fs::remove_file(file);
        assert_eq!(observed, Some((0, 0)));
    }
}
