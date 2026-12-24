//! The two forms of a proxy outbound's `settings`.
//!
//! Nodes are stored in the nested form (`vnext` or `servers`), because node identifiers are
//! derived from it. Xray 26.12.22 accepts only the flat form, with the address, port and account
//! directly in `settings`; earlier releases accept it too. Conversion happens at the edges.
use serde_json::{Map, Value, json};

fn nested_key(protocol: &str) -> Option<&'static str> {
    match protocol {
        "vless" | "vmess" => Some("vnext"),
        "trojan" | "shadowsocks" | "socks" | "http" => Some("servers"),
        _ => None,
    }
}

fn protocol(outbound: &Value) -> String {
    outbound["protocol"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Rewrites one outbound to what the current core loads. Anything that does not describe exactly
/// one server and at most one account is left alone, so the core reports it.
pub fn flatten(outbound: &mut Value) {
    let protocol = protocol(outbound);
    let Some(key) = nested_key(&protocol) else {
        return;
    };
    if let Some(settings) = outbound.get_mut("settings").and_then(Value::as_object_mut)
        && let Some([Value::Object(server)]) = settings
            .get(key)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
    {
        let mut server = server.clone();
        let account = match server.remove("users") {
            None | Some(Value::Null) => Some(Map::new()),
            Some(Value::Array(mut users)) if users.len() <= 1 => match users.pop() {
                None => Some(Map::new()),
                Some(Value::Object(user)) => Some(user),
                Some(_) => None,
            },
            Some(_) => None,
        };
        if let Some(account) = account {
            settings.remove(key);
            settings.extend(server);
            settings.extend(account);
        }
    }
    if ["vless", "vmess"].contains(&protocol.as_str()) {
        multiplex(outbound);
    }
}

/// The former outbound-level `mux` is ignored by the current core. Its limits moved into the
/// proxy settings, where zero stands for "off" and negative numbers are refused.
fn multiplex(outbound: &mut Value) {
    let Some(mux) = outbound.as_object_mut().and_then(|out| out.remove("mux")) else {
        return;
    };
    if mux["enabled"] != true || !outbound["settings"]["multiplex"].is_null() {
        return;
    }
    // Earlier releases raised every limit from 0 to 128 up to 128.
    let limit = match mux["concurrency"].as_i64().unwrap_or(0) {
        value if value < 0 => 0,
        value => value.max(128),
    };
    let udp = mux["xudpConcurrency"].as_i64().unwrap_or(0).max(0);
    if limit == 0 && udp == 0 {
        return;
    }
    let mut multiplex = json!({"maxInnerConns":limit,"xudpMaxInnerConns":udp});
    if let Some(value) = mux["xudpProxyUDP443"].as_str().filter(|v| !v.is_empty()) {
        multiplex["xudpProxyUDP443"] = json!(value);
    }
    outbound["settings"]["multiplex"] = multiplex;
}

/// The nested form of an outbound that arrived in the flat one.
pub(crate) fn nest(outbound: &Value) -> Value {
    let mut outbound = outbound.clone();
    let protocol = protocol(&outbound);
    let Some(key) = nested_key(&protocol) else {
        return outbound;
    };
    let Some(settings) = outbound["settings"].as_object() else {
        return outbound;
    };
    if !settings.get("address").is_some_and(Value::is_string) {
        return outbound;
    }
    let mut account = settings.clone();
    let address = account.remove("address");
    let port = account.remove("port");
    let mut server = if ["trojan", "shadowsocks"].contains(&protocol.as_str()) {
        Value::Object(account)
    } else if account.is_empty() {
        json!({})
    } else {
        json!({"users":[account]})
    };
    server["address"] = json!(address);
    server["port"] = json!(port);
    let mut nested = Map::new();
    nested.insert(key.into(), json!([server]));
    outbound["settings"] = Value::Object(nested);
    outbound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(mut outbound: Value) -> Value {
        flatten(&mut outbound);
        outbound
    }

    #[test]
    fn every_nested_proxy_becomes_flat_once() {
        let vless = flat(
            json!({"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.1","port":443,"users":[{"id":"u","encryption":"none","flow":"f"}]}]}}),
        );
        assert_eq!(
            vless["settings"],
            json!({"address":"192.0.2.1","port":443,"id":"u","encryption":"none","flow":"f"})
        );
        assert_eq!(flat(vless.clone()), vless);
        let trojan = flat(
            json!({"protocol":"trojan","settings":{"servers":[{"address":"a.example","port":443,"password":"p"}]}}),
        );
        assert_eq!(
            trojan["settings"],
            json!({"address":"a.example","port":443,"password":"p"})
        );
        let http = flat(
            json!({"protocol":"http","settings":{"headers":{"X":"1"},"servers":[{"address":"a.example","port":80,"users":[{"user":"n","pass":"p"}]}]}}),
        );
        assert_eq!(
            http["settings"],
            json!({"headers":{"X":"1"},"address":"a.example","port":80,"user":"n","pass":"p"})
        );
        let socks = flat(
            json!({"protocol":"socks","settings":{"servers":[{"address":"a.example","port":80}]}}),
        );
        assert_eq!(socks["settings"], json!({"address":"a.example","port":80}));
    }

    #[test]
    fn what_cannot_be_flat_and_other_protocols_stay_as_they_are() {
        for outbound in [
            json!({"protocol":"trojan","settings":{"servers":[{"address":"a"},{"address":"b"}]}}),
            json!({"protocol":"vless","settings":{"vnext":[{"address":"a","users":[{"id":"1"},{"id":"2"}]}]}}),
            json!({"protocol":"vless","settings":{"vnext":[]}}),
            json!({"protocol":"wireguard","settings":{"peers":[]}}),
            json!({"protocol":"freedom"}),
        ] {
            assert_eq!(flat(outbound.clone()), outbound);
        }
    }

    #[test]
    fn enabled_multiplexing_moves_into_the_settings() {
        let made = |mux: Value| {
            flat(json!({"protocol":"vless","mux":mux,"settings":{"address":"a","port":1,"id":"u"}}))
        };
        let both = made(
            json!({"enabled":true,"concurrency":8,"xudpConcurrency":16,"xudpProxyUDP443":"allow"}),
        );
        assert_eq!(
            both["settings"]["multiplex"],
            json!({"maxInnerConns":128,"xudpMaxInnerConns":16,"xudpProxyUDP443":"allow"})
        );
        assert!(both.get("mux").is_none());
        let udp = made(json!({"enabled":true,"concurrency":-1,"xudpConcurrency":16}));
        assert_eq!(
            udp["settings"]["multiplex"],
            json!({"maxInnerConns":0,"xudpMaxInnerConns":16})
        );
        for off in [
            json!({"enabled":false,"concurrency":8}),
            json!({"enabled":true,"concurrency":-1,"xudpConcurrency":-1}),
        ] {
            assert!(made(off)["settings"]["multiplex"].is_null());
        }
    }

    #[test]
    fn a_flat_node_exports_the_same_link_as_the_nested_one() {
        for link in [
            "vless://00000000-0000-4000-8000-000000000001@a.example:443?type=tcp&security=tls&encryption=none&sni=a.example#n",
            "trojan://pw@a.example:443?type=tcp&security=tls&sni=a.example#n",
            "ss://YWVzLTI1Ni1nY206cHc@a.example:8388#n",
            "socks5://n:p@a.example:1080#n",
        ] {
            let nested = crate::share_links::parse(link).unwrap();
            assert_eq!(
                crate::share_links::export(&flat(nested.clone())).unwrap(),
                crate::share_links::export(&nested).unwrap(),
                "{link}"
            );
        }
    }
}
