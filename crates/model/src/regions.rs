//! Regions whose own sites can stay outside the tunnel.
use crate::RouteRule;

/// Only regions the bundled geodata covers: the core refuses to start on any other.
pub const REGIONS: [&str; 3] = ["CN", "IR", "RU"];

fn address(code: &str) -> String {
    format!("geoip:{}", code.to_ascii_lowercase())
}

/// True when a rule for this region is already listed.
pub fn listed(rules: &[RouteRule], code: &str) -> bool {
    rules.iter().any(|r| r.ips.contains(&address(code)))
}

/// Two rules, because conditions inside one rule must all match.
pub fn direct(code: &str, name: &str) -> [RouteRule; 2] {
    let domains = match code {
        "IR" => vec!["domain:ir".into(), "geosite:category-ir".into()],
        "RU" => vec![
            "domain:ru".into(),
            "domain:xn--p1ai".into(),
            "geosite:category-ru".into(),
        ],
        _ => vec!["geosite:cn".into()],
    };
    let rule = |domains, ips| RouteRule {
        name: name.into(),
        domains,
        ips,
        action: "direct".into(),
        ..Default::default()
    };
    [rule(domains, vec![]), rule(vec![], vec![address(code)])]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_region_is_listed_once_its_addresses_are() {
        let rules = direct("RU", "Russia");
        assert!(listed(&rules, "RU") && !listed(&rules, "IR"));
        assert!(rules.iter().all(|r| r.enabled && r.action == "direct"));
        assert!(
            rules
                .iter()
                .all(|r| r.domains.is_empty() != r.ips.is_empty())
        );
    }
}
