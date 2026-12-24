#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(value) = ai_free_vpn_parser::parse_offline(text) {
            let encoded = serde_json::to_string(&value).unwrap();
            let (exported, _) = ai_free_vpn_parser::export_text(&encoded, "json").unwrap();
            // Exports use the form the current core loads; nothing else may change.
            let mut expected = value;
            ai_free_vpn_parser::flatten_config(&mut expected);
            assert_eq!(
                ai_free_vpn_parser::parse_offline(&exported).unwrap(),
                expected
            );
        }
    }
});
