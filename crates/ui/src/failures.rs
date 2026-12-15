//! Operation error codes only; no event history is collected.
use serde_json::Value;
pub(crate) fn initialize() {}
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
pub(crate) fn record(operation: &str, cause: &str, _secrets: &[String]) -> String {
    code(operation, cause)
}
pub(crate) fn display(cause: &str) -> String {
    display_for("operation", cause)
}
pub(crate) fn display_for(operation: &str, cause: &str) -> String {
    if cause.is_empty() {
        return String::new();
    }
    // A running listener can still fail the external reachability check.
    // Only append known, application-owned codes to translated messages.
    let connection = match cause {
        "E_CONNECT" | "E_CONNECT_TIMEOUT" => Some(crate::i18n::tr("连接尚未验证")),
        "E_CORE_EXIT" => Some(crate::i18n::tr("内核进程已退出")),
        "E_GUARD_ACTIVE" => Some(crate::i18n::tr(
            "断网保护已保留。重试连接，或主动解除保护以恢复普通网络。",
        )),
        "E_RECOVERY_PENDING" => Some(crate::i18n::tr(
            "系统网络需要恢复，请重试连接或恢复普通网络。",
        )),
        _ => None,
    };
    if let Some(message) = connection {
        return format!("{message} ({cause})");
    }
    let message = match cause {
        "E_ROUTE_DOMAIN_FORMAT" => Some("域名规则格式无效。请检查域名及前缀，每行填写一项。"),
        "E_ROUTE_ASSET_QUOTA" => Some("规则缓存已满，请删除不再使用的预设后重试。"),
        "E_ROUTE_ASSET_DOWNLOAD" | "E_ROUTE_ASSET_HTTP" => Some("规则数据下载失败，原配置未修改。"),
        "E_ROUTE_ASSET_DIGEST" | "E_ROUTE_ASSET_MISSING" => Some("规则数据校验失败，请重新导入。"),
        code if code.starts_with("E_ROUTE_") => {
            Some("路由配置未应用，请检查格式、数据源或网络后重试。")
        }
        "E_VPN_ACTIVE" => Some("其他 VPN 正在运行，请先断开后再连接。"),
        "E_HELPER_INSTALL" | "E_HELPER_IDENTITY" => Some("系统授权未完成，请重试连接并允许授权。"),
        _ => None,
    };
    if let Some(message) = message {
        return crate::i18n::tr(message);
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
    fn connection_feedback_keeps_safe_support_codes() {
        assert_eq!(display("E_CONNECT"), "连接尚未验证 (E_CONNECT)");
        assert_eq!(display("E_CORE_EXIT"), "内核进程已退出 (E_CORE_EXIT)");
        assert!(display("E_GUARD_ACTIVE").starts_with("断网保护已保留。"));
        assert!(display("E_RECOVERY_PENDING").starts_with("系统网络需要恢复"));
        assert!(!display("E_CONNECT provider text").contains("provider"));
    }
    #[test]
    fn codes_are_stable_and_preserve_explicit_codes() {
        assert_eq!(code("connect", "timeout"), code("connect", "timeout"));
        assert_ne!(code("connect", "timeout"), code("import_file", "timeout"));
        assert_eq!(code("get_latency", "E_TIMEOUT"), "E_TIMEOUT");
        assert!(!display("provider returned a long message").contains("provider"));
    }
}
