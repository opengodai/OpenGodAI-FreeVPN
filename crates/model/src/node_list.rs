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
        _ => {}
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
