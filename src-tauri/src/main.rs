#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if ai_free_vpn_lib::helper_entry() {
        return;
    }
    ai_free_vpn_lib::run();
}
