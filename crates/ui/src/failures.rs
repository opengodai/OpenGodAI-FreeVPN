//! Compact operation errors; detailed, redacted records stay in local session logs.
use leptos::prelude::*;
use serde_json::Value;
use std::cell::RefCell;

#[derive(Clone)]
pub(crate) struct Record {
    pub id: u64,
    pub text: String,
    pub code: String,
}
thread_local! {
 static LOG:RefCell<Option<RwSignal<Vec<Record>>>>=const{RefCell::new(None)};
 static NEXT:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};
}
pub(crate) fn initialize() {
    LOG.with(|log| *log.borrow_mut() = Some(RwSignal::new(vec![])));
}
pub(crate) fn entries() -> Vec<Record> {
    LOG.with(|log| log.borrow().and_then(|s| s.try_get()).unwrap_or_default())
}
pub(crate) fn clear() {
    LOG.with(|log| {
        if let Some(s) = *log.borrow() {
            s.set(vec![]);
        }
    });
}
fn is_code(s: &str) -> bool {
    s.starts_with("E_")
        && s.len() <= 32
        && s.bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
        || s.len() == 9 && s.starts_with('E') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())
}
fn code(operation: &str, cause: &str) -> String {
    if is_code(cause) {
        return cause.into();
    }
    let mut hash = 0x811c9dc5_u32;
    for b in operation.bytes().chain([0]).chain(cause.bytes()) {
        hash = (hash ^ u32::from(b)).wrapping_mul(0x01000193);
    }
    format!("E{hash:08X}")
}
pub(crate) fn secrets(args: &Value) -> Vec<String> {
    fn collect(v: &Value, key: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    collect(v, k, out)
                }
            }
            Value::Array(a) => {
                for v in a {
                    collect(v, key, out)
                }
            }
            Value::String(s) => {
                let key = key.to_ascii_lowercase();
                if !s.is_empty()
                    && [
                        "key",
                        "password",
                        "passwd",
                        "pass",
                        "privatekey",
                        "private_key",
                        "secretkey",
                        "secret_key",
                        "apikey",
                        "api_key",
                        "authorization",
                        "access_token",
                        "psk",
                        "presharedkey",
                        "preshared_key",
                        "token",
                        "uuid",
                        "id",
                        "url",
                        "configjson",
                    ]
                    .contains(&key.as_str())
                {
                    out.push(s.clone());
                }
                if key == "configjson" {
                    if let Ok(v) = serde_json::from_str::<Value>(s) {
                        collect(&v, "", out)
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    collect(args, "", &mut out);
    out.sort_by_key(|s| std::cmp::Reverse(s.len()));
    out
}
fn redact(cause: &str, secrets: &[String]) -> String {
    let mut clean = cause.to_owned();
    for secret in secrets {
        if !secret.is_empty() {
            clean = clean.replace(secret, "[REDACTED]");
        }
    }
    clean
        .split_whitespace()
        .map(|word| {
            let lower = word.to_ascii_lowercase();
            if lower.contains("://")
                || lower.starts_with("sk-")
                || lower.contains("password=")
                || lower.contains("token=")
                || lower.contains("authorization:")
            {
                "[REDACTED]"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub(crate) fn record(operation: &str, cause: &str, secrets: &[String]) -> String {
    let code = code(operation, cause);
    LOG.with(|slot| {
        if let Some(log) = *slot.borrow() {
            if !log.with_untracked(|rows| rows.iter().any(|r| r.code == code)) {
                let id = NEXT.with(|n| {
                    let id = n.get() + 1;
                    n.set(id);
                    id
                });
                let timestamp = js_timestamp();
                let text = format!(
                    "{timestamp}  [{code}] {operation}: {}",
                    redact(cause, secrets)
                );
                log.update(|rows| {
                    rows.push(Record {
                        id,
                        text,
                        code: code.clone(),
                    });
                    if rows.len() > 200 {
                        rows.remove(0);
                    }
                });
            }
        }
    });
    code
}
#[cfg(target_arch = "wasm32")]
fn js_timestamp() -> String {
    js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .unwrap_or_default()
}
#[cfg(not(target_arch = "wasm32"))]
fn js_timestamp() -> String {
    String::new()
}
pub(crate) fn display(cause: &str) -> String {
    display_for("operation", cause)
}
pub(crate) fn display_for(operation: &str, cause: &str) -> String {
    if cause.is_empty() {
        return String::new();
    }
    let code = if is_code(cause) {
        cause.into()
    } else {
        record(operation, cause, &[])
    };
    code
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_stable_and_preserve_explicit_codes() {
        assert_eq!(code("connect", "timeout"), code("connect", "timeout"));
        assert_ne!(code("connect", "timeout"), code("import_file", "timeout"));
        assert_eq!(code("get_latency", "E_TIMEOUT"), "E_TIMEOUT");
        assert!(!display("provider returned a long message").contains("provider"));
    }
    #[test]
    fn log_redacts_credentials_and_urls() {
        let args = serde_json::json!({"key":"private-key-value","url":"https://secret.invalid/?token=private","configJson":"{\"password\":\"node-password\"}"});
        let text = redact(
            "private-key-value node-password https://secret.invalid/?token=private",
            &secrets(&args),
        );
        assert!(!text.contains("private-key-value"));
        assert!(!text.contains("node-password"));
        assert!(!text.contains("secret.invalid"));
    }
}
