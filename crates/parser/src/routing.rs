//! Independently implemented template adapter. GeoData is materialized as ordered
//! compact, hash-addressed resources. Helpers accept only verified managed files.
#[cfg(test)]
use prost::Message;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ASSET: usize = 32 * 1024 * 1024;
pub const MAX_EXPANDED: usize = 4 * 1024 * 1024;
pub const MAX_RULES: usize = 512;
pub fn validate_asset(bytes: &[u8], codes: &[&str]) -> Result<(), String> {
    if bytes.is_empty() || bytes.len() > MAX_ASSET || codes.is_empty() || codes.len() > 1024 {
        return Err("E_ROUTE_ASSET_SIZE".into());
    }
    verify_categories(
        bytes,
        &codes.iter().map(|s| s.to_ascii_uppercase()).collect(),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Template {
    name: String,
    dns: Dns,
    outbounds: Vec<BTreeMap<String, Value>>,
    routing: Routing,
    #[serde(default)]
    geodata: Assets,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dns {
    servers: Vec<Resolver>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolver {
    tag: String,
    address: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Routing {
    domain_strategy: String,
    rules: Vec<Rule>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Rule {
    #[serde(default)]
    rule_tag: String,
    #[serde(default)]
    domain: Vec<String>,
    #[serde(default)]
    ip: Vec<String>,
    #[serde(default)]
    port: Value,
    #[serde(default)]
    network: String,
    #[serde(default)]
    outbound_tag: Option<String>,
    #[serde(default)]
    balancer_tag: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Assets {
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    file: String,
    url: String,
}

// Public Xray GeoData wire format, not a second routing/protocol engine.
#[cfg(test)]
#[derive(Clone, PartialEq, Message)]
struct Entries {
    #[prost(message, repeated, tag = "1")]
    entries: Vec<Entry>,
}
#[cfg(test)]
#[derive(Clone, PartialEq, Message)]
struct Entry {
    #[prost(string, tag = "1")]
    code: String,
    #[prost(bytes = "vec", repeated, tag = "2")]
    records: Vec<Vec<u8>>,
    #[prost(bool, tag = "3")]
    reverse: bool,
}
#[cfg(test)]
#[derive(Clone, PartialEq, Message)]
struct Domain {
    #[prost(int32, tag = "1")]
    kind: i32,
    #[prost(string, tag = "2")]
    value: String,
}
pub struct PreparedTemplate {
    pub routing: Value,
    pub direct_dns: String,
    pub assets: Vec<ResolvedAsset>,
}
pub struct ResolvedAsset {
    pub file: String,
    pub sha256: String,
    pub url: String,
    pub bytes: Vec<u8>,
}
// Scan top-level length-delimited entries without decoding/copying unrelated
// categories. Large providers often include many overlapping complete lists.
fn verify_categories(bytes: &[u8], codes: &BTreeSet<String>) -> Result<(), String> {
    fn number(bytes: &[u8], cursor: &mut usize) -> Result<usize, String> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = *bytes.get(*cursor).ok_or("E_ROUTE_ASSET_FORMAT")?;
            *cursor += 1;
            if shift == 63 && byte > 1 {
                return Err("E_ROUTE_ASSET_FORMAT".into());
            }
            value |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return usize::try_from(value).map_err(|_| "E_ROUTE_ASSET_FORMAT".into());
            }
        }
        Err("E_ROUTE_ASSET_FORMAT".into())
    }
    let mut cursor = 0;
    let mut found = BTreeSet::new();
    while cursor < bytes.len() {
        if number(bytes, &mut cursor)? != 10 {
            return Err("E_ROUTE_ASSET_FORMAT".into());
        }
        let length = number(bytes, &mut cursor)?;
        let end = cursor
            .checked_add(length)
            .filter(|end| *end <= bytes.len())
            .ok_or("E_ROUTE_ASSET_FORMAT")?;
        let entry = &bytes[cursor..end];
        let mut position = 0;
        if number(entry, &mut position)? != 10 {
            return Err("E_ROUTE_ASSET_FORMAT".into());
        }
        let code_length = number(entry, &mut position)?;
        let code_end = position
            .checked_add(code_length)
            .ok_or("E_ROUTE_ASSET_FORMAT")?;
        let code = std::str::from_utf8(
            entry
                .get(position..code_end)
                .ok_or("E_ROUTE_ASSET_FORMAT")?,
        )
        .map_err(|_| "E_ROUTE_ASSET_FORMAT")?;
        if codes.contains(&code.to_ascii_uppercase()) && !found.insert(code.to_ascii_uppercase()) {
            return Err("E_ROUTE_CATEGORY_INVALID".into());
        }
        cursor = end;
    }
    if found != *codes {
        return Err("E_ROUTE_CATEGORY_MISSING".into());
    }
    Ok(())
}
/// How many files a template names.
pub fn sources(text: &str) -> usize {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| value["geodata"]["assets"].as_array().map(Vec::len))
        .unwrap_or_default()
}
pub fn prepare(
    text: &str,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<PreparedTemplate, String> {
    if text.len() > MAX_EXPANDED {
        return Err("E_ROUTE_SIZE".into());
    }
    let template: Template = serde_json::from_str(text).map_err(|_| "E_ROUTE_TEMPLATE")?;
    if template.name.trim().is_empty()
        || template.name.chars().count() > 32
        || template.outbounds.len() != 1
        || !template.outbounds[0].is_empty()
        || template.routing.domain_strategy != "IPIfNonMatch"
        || template.routing.rules.is_empty()
        || template.routing.rules.len() > 512
        || template.dns.servers.len() != 1
        || template.dns.servers[0].tag != "app-dns-direct"
        || template.geodata.assets.len() > 8
    {
        // Multiple entry nodes cannot be mapped to this client's single selected node.
        return Err("E_ROUTE_TEMPLATE_UNSUPPORTED".into());
    }
    let direct_dns = template.dns.servers[0].address.clone();
    let mut sources = BTreeMap::new();
    for asset in template.geodata.assets {
        let url = url::Url::parse(&asset.url).map_err(|_| "E_ROUTE_ASSET_URL")?;
        if asset.file.is_empty()
            || asset.file.len() > 80
            || !asset.file.ends_with(".dat")
            || !asset
                .file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            || asset.file.contains("..")
            || url.scheme() != "https"
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || sources.insert(asset.file, asset.url).is_some()
        {
            return Err("E_ROUTE_ASSET_MANIFEST".into());
        }
    }
    // Verify the complete structure before any downloader can be invoked.
    let mut required: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rule in &template.routing.rules {
        action(rule)?;
        if rule.domain.len() + rule.ip.len() > 1024
            || rule.rule_tag.len() > 256
            || (!rule.port.is_null() && !rule.port.is_string() && !rule.port.is_u64())
            || !["", "tcp", "udp", "tcp,udp"].contains(&rule.network.as_str())
        {
            return Err("E_ROUTE_RULE".into());
        }
        for value in rule.domain.iter().chain(&rule.ip) {
            if let Some((file, code)) = reference(value)? {
                if !sources.contains_key(file) {
                    return Err("E_ROUTE_ASSET_MISSING".into());
                }
                required
                    .entry(file.to_owned())
                    .or_default()
                    .insert(code.to_ascii_uppercase());
            }
        }
    }
    if sources.keys().any(|file| !required.contains_key(file)) {
        return Err("E_ROUTE_UNUSED_ASSET".into());
    }
    use sha2::{Digest, Sha256};
    let mut names = BTreeMap::new();
    let mut resources = vec![];
    let mut total_bytes = 0;
    for (file, codes) in required {
        let bytes = fetch(&sources[&file])?;
        total_bytes += bytes.len();
        if bytes.is_empty() || bytes.len() > MAX_ASSET || total_bytes > 64 * 1024 * 1024 {
            return Err("E_ROUTE_ASSET_SIZE".into());
        }
        // The scanner checks only category identities; official Xray validates
        // every referenced category before a network setting can be committed.
        verify_categories(&bytes, &codes)?;
        let digest: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let name = format!("route-{digest}.dat");
        names.insert(file.clone(), name.clone());
        resources.push(ResolvedAsset {
            file: name,
            sha256: digest,
            url: sources[&file].clone(),
            bytes,
        });
    }
    let mut output = vec![];
    for rule in template.routing.rules {
        let rewrite = |values: &[String]| -> Result<Vec<String>, String> {
            values
                .iter()
                .map(|value| match reference(value)? {
                    Some((file, code)) => Ok(format!(
                        "ext:{}:{code}",
                        names.get(file).ok_or("E_ROUTE_ASSET_MISSING")?
                    )),
                    None => Ok(value.clone()),
                })
                .collect()
        };
        let mut item = json!({"remarks":rule.rule_tag,"outboundTag":action(&rule)?});
        if !rule.domain.is_empty() {
            item["domain"] = json!(rewrite(&rule.domain)?);
        }
        if !rule.ip.is_empty() {
            item["ip"] = json!(rewrite(&rule.ip)?);
        }
        if !rule.port.is_null() {
            item["port"] = rule.port;
        }
        if !rule.network.is_empty() {
            item["network"] = json!(rule.network);
        }
        output.push(item);
    }
    let routing = json!({"domainStrategy":"IPIfNonMatch", "rules":output});
    if serde_json::to_vec(&routing)
        .map_err(|_| "E_ROUTE_SIZE")?
        .len()
        > MAX_EXPANDED
    {
        return Err("E_ROUTE_EXPANSION_LIMIT".into());
    }
    Ok(PreparedTemplate {
        routing,
        direct_dns,
        assets: resources,
    })
}
fn action(rule: &Rule) -> Result<&str, String> {
    match (rule.outbound_tag.as_deref(), rule.balancer_tag.as_deref()) {
        (Some(a @ ("proxy" | "direct" | "block")), None) => Ok(a),
        (None, Some("proxy")) => Ok("proxy"),
        _ => Err("E_ROUTE_ACTION".into()),
    }
}
fn reference(value: &str) -> Result<Option<(&str, &str)>, String> {
    if let Some(rest) = value.strip_prefix("ext:") {
        let (file, code) = rest.split_once(':').ok_or("E_ROUTE_REFERENCE")?;
        if code.is_empty()
            || code.len() > 80
            || !code
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        {
            return Err("E_ROUTE_REFERENCE".into());
        }
        Ok(Some((file, code)))
    } else if value.starts_with("ext-") || value.starts_with('!') {
        Err("E_ROUTE_REFERENCE_UNSUPPORTED".into())
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn template() -> Value {
        json!({"name":"Route", "dns":{"servers":[{"tag":"app-dns-direct","address":"192.0.2.53"}]},"outbounds":[{}],
            "routing":{"domainStrategy":"IPIfNonMatch","rules":[{"ruleTag":"Local","domain":["ext:test.dat:TEST"],"outboundTag":"direct"}]},
            "geodata":{"assets":[{"file":"test.dat","url":"https://example.invalid/test.dat"}]}})
    }
    fn data() -> Vec<u8> {
        Entries {
            entries: vec![Entry {
                code: "TEST".into(),
                reverse: false,
                records: vec![
                    Domain {
                        kind: 2,
                        value: "example.invalid".into(),
                    }
                    .encode_to_vec(),
                ],
            }],
        }
        .encode_to_vec()
    }
    #[test]
    fn resources_remain_compact_and_content_addressed() {
        let result = prepare(&template().to_string(), &|_| Ok(data())).unwrap();
        assert_eq!(result.assets.len(), 1);
        assert_eq!(result.assets[0].bytes, data());
        assert_eq!(
            result.routing["rules"][0]["domain"][0],
            format!("ext:{}:TEST", result.assets[0].file)
        );
        assert_eq!(result.routing["rules"][0]["outboundTag"], "direct");
    }
    #[test]
    fn unknown_fields_and_unsafe_manifest_never_trigger_downloads() {
        for key in ["process", "source", "inboundTag"] {
            let mut value = template();
            value["routing"]["rules"][0][key] = json!(["x"]);
            assert!(prepare(&value.to_string(), &|_| panic!("must not fetch")).is_err());
        }
        let mut value = template();
        value["geodata"]["assets"][0]["file"] = json!("../test.dat");
        assert!(prepare(&value.to_string(), &|_| panic!("must not fetch")).is_err());
    }
    #[test]
    fn malformed_lengths_and_missing_categories_are_rejected() {
        for bytes in [
            vec![10, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255],
            vec![10, 4, 10, 20],
            vec![10, 0],
        ] {
            assert!(verify_categories(&bytes, &BTreeSet::from(["TEST".into()])).is_err());
        }
        assert!(verify_categories(&data(), &BTreeSet::from(["MISSING".into()])).is_err());
    }
    #[test]
    fn dual_actions_or_multiple_nodes_are_never_silently_collapsed() {
        let mut value = template();
        value["routing"]["rules"][0]["balancerTag"] = json!("proxy");
        assert!(prepare(&value.to_string(), &|_| panic!("must not fetch")).is_err());
        let mut value = template();
        value["outbounds"] = json!([{}, {}]);
        assert!(prepare(&value.to_string(), &|_| panic!("must not fetch")).is_err());
    }
}
