//! Presentation-only node filtering and ordering. Stored order and selection are unchanged.
use crate::{ProfileSummary, connection::NodeProbe};

pub fn matches(p: &ProfileSummary, query: &str, group: &str) -> bool {
    let query = query.trim().to_lowercase();
    [
        &p.name,
        &p.city,
        &p.country,
        &p.protocol,
        &p.transport,
        &p.group,
    ]
    .iter()
    .any(|value| value.to_lowercase().contains(&query))
        && match group {
            "all" => true,
            "none" => p.group.is_empty(),
            g => g.strip_prefix("g:").is_some_and(|g| g == p.group),
        }
}

pub fn fresh_latency(reading: &NodeProbe, now: u64) -> Option<f64> {
    if reading.error_code.is_some()
        || reading.measured_at_ms == 0
        || reading.measured_at_ms > now
        || now - reading.measured_at_ms >= 30_000
    {
        return None;
    }
    reading.latency_ms.filter(|ms| ms.is_finite() && *ms >= 0.0)
}

/// Whether a subscription supplies a complete configuration, such as a provider's automatic one.
/// A node id starts with the id of the subscription it came from, followed by a hyphen.
pub fn supplies_complete(profiles: &[ProfileSummary], subscription: &str) -> bool {
    profiles.iter().any(|p| {
        p.full_config
            && p.id
                .strip_prefix(subscription)
                .is_some_and(|rest| rest.starts_with('-'))
    })
}

/// Unless another order is asked for, complete configurations come first. They choose among their
/// own lines and stand for a whole subscription. Everything else keeps its stored order.
pub fn order(profiles: &mut [ProfileSummary], sort: &str, readings: &[NodeProbe], now: u64) {
    match sort {
        "name" => profiles.sort_by_cached_key(|p| p.name.to_lowercase()),
        "protocol" => {
            profiles.sort_by_cached_key(|p| (p.protocol.to_lowercase(), p.name.to_lowercase()))
        }
        "latency" => {
            let values: std::collections::HashMap<_, _> = readings
                .iter()
                .filter_map(|r| fresh_latency(r, now).map(|ms| (r.id.as_str(), ms)))
                .collect();
            profiles.sort_by(
                |a, b| match (values.get(a.id.as_str()), values.get(b.id.as_str())) {
                    (Some(a), Some(b)) => a.total_cmp(b),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    _ => std::cmp::Ordering::Equal,
                },
            );
        }
        _ => profiles.sort_by_key(|p| !p.full_config),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(id: &str, protocol: &str) -> ProfileSummary {
        ProfileSummary {
            id: id.into(),
            name: id.into(),
            protocol: protocol.into(),
            city: "Perth".into(),
            country: "AU".into(),
            transport: "tcp".into(),
            group: "Work".into(),
            full_config: false,
            automatic: false,
        }
    }
    fn reading(id: &str, ms: f64, time: u64) -> NodeProbe {
        NodeProbe {
            id: id.into(),
            latency_ms: Some(ms),
            measured_at_ms: time,
            method: "http".into(),
            error_code: None,
        }
    }
    #[test]
    fn search_metadata_and_group() {
        let p = profile("Alpha", "VMess");
        assert!(matches(&p, "  vmESS ", "g:Work"));
        assert!(matches(&p, "tcp", "all"));
        assert!(!matches(&p, "Perth", "none"));
    }
    #[test]
    fn complete_configurations_lead_the_default_order_only() {
        let ids = |nodes: &[ProfileSummary]| nodes.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        let mut stored = vec![
            profile("b", "x"),
            profile("a", "x"),
            profile("sub-full-1", "x"),
            profile("c", "x"),
            profile("sub-full-0", "x"),
        ];
        stored[2].full_config = true;
        stored[4].full_config = true;
        // The application's own automatic entry stays with the lines it chooses from.
        stored[3].automatic = true;
        for sort in ["default", ""] {
            let mut nodes = stored.clone();
            order(&mut nodes, sort, &[], 0);
            assert_eq!(ids(&nodes), ["sub-full-1", "sub-full-0", "b", "a", "c"]);
        }
        let mut nodes = stored.clone();
        order(&mut nodes, "name", &[], 0);
        assert_eq!(ids(&nodes), ["a", "b", "c", "sub-full-0", "sub-full-1"]);
        let mut nodes = stored.clone();
        order(&mut nodes, "latency", &[reading("c", 9.0, 40_000)], 40_000);
        assert_eq!(ids(&nodes), ["c", "b", "a", "sub-full-1", "sub-full-0"]);
    }
    #[test]
    fn only_the_source_of_a_complete_configuration_supplies_it() {
        let mut nodes = vec![profile("one-full-1", "x"), profile("two-9", "x")];
        nodes[0].full_config = true;
        assert!(supplies_complete(&nodes, "one"));
        for other in ["two", "on", "one-full-1", "three"] {
            assert!(!supplies_complete(&nodes, other), "{other}");
        }
    }
    #[test]
    fn order_only_fresh_successful_latency() {
        let mut nodes = vec![
            profile("a", "x"),
            profile("b", "x"),
            profile("c", "x"),
            profile("d", "x"),
        ];
        let mut failed = reading("d", 1.0, 40_000);
        failed.error_code = Some("E_TIMEOUT".into());
        order(
            &mut nodes,
            "latency",
            &[
                reading("a", 2.0, 10_000),
                reading("b", 50.0, 40_000),
                reading("c", 3.0, 40_000),
                failed,
            ],
            40_000,
        );
        assert_eq!(
            nodes.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["c", "b", "a", "d"]
        );
    }
}
