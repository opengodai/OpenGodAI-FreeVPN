#!/bin/sh
# Isolated configuration and loopback fixtures. No system tunnel or user profile.
set -eu
cd "$(dirname "$0")/.."
cargo test --locked -p ai-free-vpn --lib -- --ignored --test-threads=1 \
  full_graph_roundtrip_and_subscription_groups_survive_refresh \
  official_xray_accepts_full_tun_routing_and_fragmentation \
  official_xray_accepts_automatic_selection \
  official_core_rejects_ad_dns_without_querying_upstream \
  official_core_reports_real_loopback_traffic
