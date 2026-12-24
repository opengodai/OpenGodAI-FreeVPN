//! Turns the privileged helper's English diagnostics into messages this application translates.
//!
//! The helper writes a fixed set of sentences. Several of them mean the same thing to a person
//! and have the same remedy, so they share one message. Anything else is passed on unchanged.
const USED: &str = "上一次的 VPN 进程或虚拟网卡仍在使用，请稍后重试或重启电脑";
const ADAPTER: &str = "VPN 虚拟网卡没有就绪，请重试；若仍失败请重启电脑";
const START: &str = "VPN 核心启动后立即退出，请更换线路后重试";
const RESTORE: &str = "网络设置没有完全恢复，恢复记录已保留；请再次断开或重启应用";
const FILES: &str = "VPN 核心文件没有通过完整性校验，请重新安装应用";
const CONFIG: &str = "线路配置没有通过权限助手的安全检查，未启动连接";
const ADMIN: &str = "启动 VPN 需要管理员授权";

/// The first group with a matching fragment wins; the order puts specific fragments first.
const GROUPS: [(&str, &[&str]); 8] = [
    ("E_CORE_EXIT", &["core exited unexpectedly"]),
    (
        START,
        &["exited before creating", "stopped during VPN init"],
    ),
    (
        USED,
        &[
            "supervisor is still active",
            "supervisor is active",
            "is still active; recovery",
            "already in use",
            "did not close",
            "did not exit",
            "could not be reaped",
        ],
    ),
    (ADAPTER, &["did not become ready"]),
    (
        RESTORE,
        &[
            "restoration failed",
            "Cannot finish network recovery",
            "Cannot finish Windows recovery",
            "recovery record",
            "recovery was retained",
            "manual recovery is required",
            "adapter ownership changed",
            "process cleanup",
        ],
    ),
    (ADMIN, &["dministrator authorization"]),
    (
        FILES,
        &[
            "official",
            "manifest",
            "attestation",
            "formal core pin",
            "GeoSite pin",
            "GeoIP pin",
            "Update snapshot",
            "update snapshot",
        ],
    ),
    (
        CONFIG,
        &[
            "Xray JSON",
            "Xray configuration",
            "privileged outbound",
            "Privileged configuration",
            "outing resources",
            "inbound required",
            "Outbounds required",
            "dedicated TUN interface",
            "loopback",
            "Helper input is too large",
            "routes are required",
            "protection are required",
            "protection is required",
        ],
    ),
];

pub(crate) fn present(message: &str) -> String {
    GROUPS
        .iter()
        .find(|(_, fragments)| fragments.iter().any(|part| message.contains(part)))
        .map_or(message, |(text, _)| text)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helper_sentences_become_translated_messages() {
        for (message, expected) in [
            ("The VPN core exited unexpectedly.", "E_CORE_EXIT"),
            ("The Windows VPN core exited unexpectedly.", "E_CORE_EXIT"),
            ("Xray exited before creating the VPN interface.", START),
            ("The dedicated VPN interface is already in use.", USED),
            (
                "The previous VPN process is still active; recovery was retained.",
                USED,
            ),
            ("The VPN interface did not become ready.", ADAPTER),
            (
                "The Windows VPN adapter and both default routes did not become ready.",
                ADAPTER,
            ),
            (
                "DNS restoration failed; the root recovery record was retained. Retry disconnect or restart the app.",
                RESTORE,
            ),
            ("Administrator authorization required.", ADMIN),
            (
                "Root update attestation requires administrator authorization.",
                ADMIN,
            ),
            (
                "The executable is not the one in the official archive.",
                FILES,
            ),
            ("Unsupported privileged outbound.", CONFIG),
        ] {
            assert_eq!(present(message), expected, "{message}");
        }
        for (text, _) in GROUPS {
            assert!(
                text.starts_with("E_") || crate::preferences::known(text),
                "{text}"
            );
        }
        // Codes and messages that are already translated stay as they are.
        for kept in [
            "E_VPN_ACTIVE",
            "VPN 核心已停止，断网保护保持生效；可重试连接或解除保护",
        ] {
            assert_eq!(present(kept), kept);
        }
    }
}
