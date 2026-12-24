//! Minimal official-core runtime graph construction.
use super::*;
pub fn build_config(mut outbound: Value, tun: bool) -> Value {
    ai_free_vpn_parser::flatten(&mut outbound);
    let inbound = if tun {
        let mut settings = json!({"name":if cfg!(target_os="macos") { "utun66" } else { "aifreevpn0" }, "mtu":1500,
            "gateway":["172.28.0.1/30", "fdfe:dcba:9876::1/126"], "dns":["1.1.1.1", "2606:4700:4700::1111"],
            "autoSystemRoutingTable":["0.0.0.0/0", "::/0"], "autoOutboundsInterface":"auto"});
        if cfg!(target_os = "linux") {
            settings["autoSystemDnsToGateway"] = json!(true);
        }
        if cfg!(windows) {
            settings["autoSystemWfpBlockLeak"] = json!(["dns", "misconfigtun"]);
        }
        json!({"tag":"vpn-in", "protocol":"tun", "settings":settings})
    } else {
        json!({"tag":"vpn-in", "listen":"127.0.0.1", "port":10880,"protocol":"socks","settings":{"auth":"noauth","udp":true}})
    };
    json!({"log":{"loglevel":"none"}, "dns":{"servers":["https://1.1.1.1/dns-query"],"tag":"internal-dns"},
    "inbounds":[inbound], "outbounds":[outbound, {"tag":"direct","protocol":"freedom"}, {"tag":"dns-out","protocol":"dns"}],
    "routing":{"domainStrategy":"AsIs","rules":[
        {"type":"field","inboundTag":["vpn-in"],"port":"53","outboundTag":"dns-out"},
        {"type":"field","inboundTag":["vpn-in","internal-dns"],"outboundTag":"proxy"}
    ]}})
}
