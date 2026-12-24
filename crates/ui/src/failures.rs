//! Operation errors as application-owned text or codes; no event history is collected.
use serde_json::Value;
pub(crate) fn initialize() {}
/// What may fill a blank in a backend message.
#[derive(Clone, Copy)]
enum Blank {
    /// A line number.
    Number,
    /// A configuration field name.
    Field,
    /// Another application message or code.
    Message,
}
/// Backend messages with blanks. The application fills every blank itself,
/// so a match never carries provider or server text.
const TEMPLATES: [(&str, &[Blank]); 4] = [
    (
        "第 {} 行不是受支持的 Xray 节点；未导入部分列表",
        &[Blank::Number],
    ),
    ("第 {} 行：{}", &[Blank::Number, Blank::Message]),
    ("{} 必须为数组", &[Blank::Field]),
    ("退出前未能完成网络恢复：{}", &[Blank::Message]),
];
/// Returns what fills the blanks when `cause` is exactly `template` with allowed values.
fn blanks<'a>(cause: &'a str, template: &str, kinds: &[Blank]) -> Option<Vec<&'a str>> {
    let mut fixed = template.split("{}");
    let mut rest = cause.strip_prefix(fixed.next()?)?;
    let mut values = Vec::with_capacity(kinds.len());
    for kind in kinds {
        let next = fixed.next()?;
        let end = if next.is_empty() {
            rest.len()
        } else {
            rest.find(next)?
        };
        let value = &rest[..end];
        let allowed = match kind {
            Blank::Number => {
                (1..=9).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
            }
            Blank::Field => {
                (1..=32).contains(&value.len())
                    && value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            }
            Blank::Message => is_code(value) || crate::i18n::known(value),
        };
        if !allowed {
            return None;
        }
        values.push(value);
        rest = &rest[end + next.len()..];
    }
    (rest.is_empty() && fixed.next().is_none()).then_some(values)
}
/// The message in the current language when the application wrote it; provider text never matches.
fn localized(cause: &str) -> Option<String> {
    if crate::i18n::known(cause) {
        return Some(crate::i18n::tr(cause));
    }
    TEMPLATES.iter().find_map(|(template, kinds)| {
        let values = blanks(cause, template, kinds)?;
        let translated = crate::i18n::tr(template);
        let mut fixed = translated.split("{}");
        let mut text = String::from(fixed.next().unwrap_or_default());
        for ((value, kind), next) in values.iter().zip(*kinds).zip(fixed) {
            match kind {
                Blank::Message => text.push_str(&display(value)),
                _ => text.push_str(value),
            }
            text.push_str(next);
        }
        Some(text)
    })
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
pub(crate) fn record(operation: &str, cause: &str, _secrets: &[String]) -> String {
    // Application-owned messages stay readable; anything else becomes an opaque code.
    if localized(cause).is_some() {
        cause.into()
    } else {
        code(operation, cause)
    }
}
/// Readable text for other stable codes that people commonly meet.
fn general(cause: &str) -> Option<&'static str> {
    Some(match cause {
        "E_STATE_BUSY" => "应用正忙，请稍后重试。",
        "E_TIMEOUT" | "E_CANCELLED_OR_TIMEOUT" => "操作超时，请重试。",
        "E_CANCELLED" => "操作已取消。",
        "E_SUPERSEDED" | "E_ANDROID_SUPERSEDED" => "此操作已被更新的操作取代。",
        "E_CHANGED" => "配置已变化，请重试。",
        "E_NODE_NOT_FOUND" => "找不到所选节点，请重新选择。",
        "E_NOT_CONNECTED" => "请先连接后再试。",
        "E_NETWORK_ROUTE" => "网络不可达",
        "E_UNSUPPORTED" => "当前平台不支持此功能。",
        "E_SWITCH_TIMEOUT" => "切换节点时断开连接超时，请重试。",
        "E_STOP_TIMEOUT" => "断开连接超时，请重试。",
        "E_VPN_STATUS" => "无法读取系统 VPN 状态。",
        "E_REPOSITORY_OPEN" => "无法打开项目页面。",
        "E_ANDROID_PERMISSION" | "E_ANDROID_PERMISSION_DENIED" => {
            "需要 VPN 权限，请在系统提示中允许。"
        }
        "E_ANDROID_PERMISSION_PENDING" => "正在等待 VPN 权限确认。",
        "E_ANDROID_LOCAL_NETWORK" => "此节点位于本地网络，需要允许本地网络权限。",
        "E_ANDROID_CONFIG" | "E_ANDROID_CONFIG_SIZE" => "节点配置无法用于 Android VPN。",
        "E_ANDROID_CORE_START" => {
            "内核未能启动：节点配置无法使用，或本地代理端口已被其他应用占用。"
        }
        "E_ANDROID_PACKAGE_NAME" => {
            "应用包名格式不正确，请每行填写一个完整包名，例如 com.example.app。"
        }
        "E_ANDROID_LINE_SILENT" => "当前线路没有响应，请重新连接或更换线路",
        "E_ANDROID_REVOKED" => "Android 已收回 VPN 权限，可能启动了其他 VPN。请重新连接。",
        "E_ANDROID_STOPPED" => "VPN 内核已停止，请重新连接。",
        "E_ANDROID_STATE_FILE" => "无法保存连接状态，请检查设备的剩余空间。",
        // The service names the stage of a start that failed: E_ANDROID_TUN, E_ANDROID_CORE, …
        code if code.starts_with("E_ANDROID_") => "Android VPN 服务未能运行，请重试连接。",
        code if code.starts_with("E_STORE_") => "加密存储出错，未能读取或保存数据。",
        _ => return None,
    })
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
        "E_CONNECT" | "E_CONNECT_TIMEOUT" | "E_REQUEST" | "E_RESPONSE" | "E_RESPONSE_SIZE"
        | "E_PROXY" => Some(crate::i18n::tr("连接尚未验证")),
        "E_CORE_EXIT" => Some(crate::i18n::tr("内核进程已退出")),
        "E_GUARD_ACTIVE" => Some(crate::i18n::tr(
            "断网保护已保留。重试连接，或主动解除保护以恢复普通网络。",
        )),
        "E_RECOVERY_PENDING" => Some(crate::i18n::tr(
            "系统网络需要恢复，请重试连接或恢复普通网络。",
        )),
        _ => general(cause).map(crate::i18n::tr),
    };
    if let Some(message) = connection {
        return format!("{message} ({cause})");
    }
    let message = match cause {
        "E_ROUTE_DOMAIN_FORMAT" => Some("域名规则格式无效。请检查域名及前缀，每行填写一项。"),
        "E_ROUTE_ASSET_QUOTA" => Some("规则缓存已满，请删除不再使用的预设后重试。"),
        "E_ROUTE_ASSET_DOWNLOAD" | "E_ROUTE_ASSET_HTTP" => Some("地理数据下载失败，原配置未修改。"),
        "E_ROUTE_ASSET_DIGEST" | "E_ROUTE_ASSET_MISSING" => Some("地理数据校验失败，请重新导入。"),
        "E_ROUTE_ASSET_ABSENT" => Some(
            "此设备缺少分流规则需要的地理数据。请在分流规则中更新地理数据，或停用需要它的规则。",
        ),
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
    if let Some(message) = localized(cause) {
        return message;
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
    #[test]
    fn application_messages_stay_readable_and_provider_text_stays_hidden() {
        let owned = "请先断开连接再修改配置";
        assert_eq!(record("rename_profile", owned, &[]), owned);
        assert_eq!(display(owned), owned);
        let foreign = "upstream said: 请先断开连接再修改配置";
        assert!(is_code(&record("rename_profile", foreign, &[])));
        assert!(!display(foreign).contains("upstream"));
    }
    #[test]
    fn blanks_accept_only_application_values() {
        let line = "第 3 行不是受支持的 Xray 节点；未导入部分列表";
        assert_eq!(record("import_clipboard", line, &[]), line);
        assert_eq!(display(line), line);
        let nested = "第 12 行：VLESS 链接缺少服务器地址";
        assert_eq!(record("import_clipboard", nested, &[]), nested);
        assert_eq!(display(nested), nested);
        assert_eq!(
            display("退出前未能完成网络恢复：E_STOP_TIMEOUT"),
            "退出前未能完成网络恢复：断开连接超时，请重试。 (E_STOP_TIMEOUT)"
        );
        assert_eq!(display("domain 必须为数组"), "domain 必须为数组");
        for foreign in [
            "第 3x 行不是受支持的 Xray 节点；未导入部分列表",
            "第  行不是受支持的 Xray 节点；未导入部分列表",
            "第 3 行：provider text",
            "第 3 行：第 4 行：VLESS 链接缺少服务器地址",
            "example.com 必须为数组",
            "退出前未能完成网络恢复：provider text",
        ] {
            assert!(
                is_code(&record("import_clipboard", foreign, &[])),
                "{foreign}"
            );
            assert!(is_code(&display(foreign)), "{foreign}");
        }
    }
    #[test]
    fn messages_follow_the_interface_language() {
        use crate::i18n::{Language, translate};
        let english = translate("请先断开连接再修改配置", Language::English);
        assert_ne!(english, "请先断开连接再修改配置");
        // A message the backend already translated is still application-owned.
        assert_eq!(record("rename_profile", &english, &[]), english);
    }
    #[test]
    fn every_message_and_template_is_in_the_catalog() {
        for (template, kinds) in TEMPLATES {
            assert!(crate::i18n::known(template), "{template}");
            assert_eq!(template.matches("{}").count(), kinds.len(), "{template}");
        }
        for code in [
            "E_STATE_BUSY",
            "E_TIMEOUT",
            "E_CANCELLED",
            "E_SUPERSEDED",
            "E_ANDROID_SUPERSEDED",
            "E_CHANGED",
            "E_NODE_NOT_FOUND",
            "E_NOT_CONNECTED",
            "E_NETWORK_ROUTE",
            "E_UNSUPPORTED",
            "E_SWITCH_TIMEOUT",
            "E_STOP_TIMEOUT",
            "E_VPN_STATUS",
            "E_REPOSITORY_OPEN",
            "E_ANDROID_PERMISSION",
            "E_ANDROID_PERMISSION_DENIED",
            "E_ANDROID_PERMISSION_PENDING",
            "E_ANDROID_LOCAL_NETWORK",
            "E_ANDROID_CONFIG",
            "E_ANDROID_CONFIG_SIZE",
            "E_ANDROID_SERVICE",
            "E_ANDROID_START",
            "E_ANDROID_ENGINE_PROCESS",
            "E_ANDROID_RECOVERY",
            "E_STORE_AUTH",
        ] {
            let message = general(code).unwrap_or_else(|| panic!("{code}"));
            assert!(crate::i18n::known(message), "{message}");
            assert_eq!(
                display(code),
                format!("{} ({code})", crate::i18n::tr(message))
            );
        }
        assert_eq!(display("E_PROBE_STORAGE"), "E_PROBE_STORAGE");
    }
}
