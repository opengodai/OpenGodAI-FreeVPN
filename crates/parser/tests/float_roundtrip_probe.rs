use serde_json::json;
#[test]
fn json_float_roundtrip_survives_export() {
    let value = json!({"outbounds": 5.555555555555555e73});
    let encoded = serde_json::to_string_pretty(&value).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    assert_eq!(parsed, value, "{encoded}");
}
