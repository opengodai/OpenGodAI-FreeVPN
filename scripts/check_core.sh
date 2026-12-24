#!/bin/sh
# Isolated configuration and loopback fixtures. No system tunnel or user profile.
set -eu
cd "$(dirname "$0")/.."
cargo test --locked -p ai-free-vpn --lib -- --ignored --test-threads=1 \
  full_graph_roundtrip_and_subscription_groups_survive_refresh \
  official_xray_accepts_full_tun_routing_and_fragmentation \
  official_xray_accepts_automatic_selection \
  official_core_moves_new_connections_to_the_fastest_line_that_answers \
  official_core_connects_without_the_lines_it_refuses \
  official_core_runs_with_the_routing_data_it_was_checked_with \
  official_core_guarded_pool_leaves_out_lines_to_this_computer \
  official_core_reaches_the_final_exit_only_through_the_selected_node \
  official_core_uses_the_exit_directly_when_it_is_the_selected_node \
  official_core_moves_the_way_to_the_exit_with_the_automatic_selection \
  official_xray_accepts_the_final_exit_in_every_mode \
  official_core_rejects_ad_dns_without_querying_upstream \
  official_core_reports_real_loopback_traffic
