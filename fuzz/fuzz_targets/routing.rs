#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = ai_free_vpn_parser::routing::validate_asset(data,&["CN"]);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = ai_free_vpn_parser::routing::prepare(text, &|_| Ok(b"\x0a\x06\x0a\x04TEST".to_vec()));
    }
});
