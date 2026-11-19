# OpenGodAI FreeVPN 原生平台集成

本项目由 OpenGodAI（[@opengodai](https://github.com/opengodai)）一人独立开发并维护。第三方原生库保留其原有版权和许可证。客户安装包、设备架构与当前验证范围统一见[主 README](../README.md)。

## 当前平台状态

- **macOS**：0.1.13 提供 `apple-m5` 优化的 M5 系列 ARM64 包，M5、M5 Pro、M5 Max、M5 Ultra 共用，已在 M5 Max 验证实际连接、断开、节点切换和 HTTPS。受限 root 助手完成首次安装授权后，日常连接无需反复输入密码。
- **Android**：0.1.13 提供 ARM64 APK。原生桥、系统返回按钮及边缘返回手势、状态栏安全区、节点页与组件更新页已在隔离模拟器中验证；不同品牌真机仍待验收。
- **Windows**：0.1.13 提供 x64 和原生 ARM64 安装包，两种架构分别使用匹配的官方核心及 Wintun 资源。详见 [Windows 监督进程说明](windows/README.md)。
- **Linux**：0.1.13 提供 ARM64、x64 的 DEB 与 RPM。DEB 使用 Ubuntu 24.04 验证，RPM 使用 Fedora 45 检查安装与启动；实际 VPN 隧道待验收。
- **iOS / iPadOS**：保留早期扩展与插件工程，尚未完成新版功能对齐、有效签名和真机连接验证，不提供可安装发布版本。

Android 原生层使用官方 XTLS libXray 26.11.9 和 Xray-core TUN inbound。iOS 早期工程也以该官方库为集成目标。Rust/Tauri 管理主程序，Kotlin 与 Swift 仅承担相应的系统接口，不重新实现代理协议，也不使用独立的第三方 tun2socks 程序。

## 目录与依赖

- `android/`：VpnService、socket 保护回调、串行生命周期及必要的安全存储。
- `ios/PacketTunnel/`：早期 NetworkExtension provider、描述符获取、核心生命周期与 IPC。
- `ios/host/project.yml`：早期 iOS 主程序与扩展工程定义，其旧版本号不代表当前发布版本。
- `../plugins/vpn/`：Rust 插件注册及 Tauri 原生适配。
- `licenses/`：上游许可，Xray-core 为 MPL-2.0，libXray 为 MIT。

通过 `scripts/native/fetch_libxray.sh mobile` 获取锁定的官方资源；解压前必须完成 SHA-256 校验。`toolchain-lock.json` 记录版本和源码修订。供应商资源、SDK、本地构建输出和凭据不提交仓库。

## 构建和验收

完整 Android APK 使用 `scripts/mobile/android_apk.sh`。其模板使用 API 37、NDK 30；具体版本以 Gradle 模板及工具链记录为准。独立 Kotlin 编译脚本另有 API 36 环境要求，不能将该编译检查当作完整 APK 发布。

```sh
scripts/native/build_ios_extension.sh iphoneos ai.opengod.freevpn.PacketTunnel
scripts/native/check_ios_plugin.sh
JAVA_HOME=/path/to/jdk ANDROID_HOME=/path/to/sdk scripts/native/check_android.sh
```

以上属于编译检查；无签名的 iOS 扩展不等于可安装应用。Android 原生验收入口和所需模拟器条件见 [Android 验收说明](android/tests/README.md)。

历史检查快照保存在 `build-verification.json`，其中的日期和检查结论仅适用于当时的构建。当前发布状态以主 README 和对应发布说明为准。

## 数据与权限边界

Android HTTPS 使用系统信任库；rustls-platform-verifier 在 HTTP 工作线程启动前初始化。API 密钥及可恢复 VPN 配置使用 Android Keystore 保护，恢复状态不作为访问或流量历史。隔离浏览器进程没有 Tauri 命令桥；始终开启和断网阻断使用 Android 系统设置。

客户端核心日志与持久流量历史已关闭。权限助手、各平台签名和源码分发要求见 [SECURITY.md](../SECURITY.md)、[PRIVACY.md](../PRIVACY.md) 及 [NOTICE](../NOTICE)。
