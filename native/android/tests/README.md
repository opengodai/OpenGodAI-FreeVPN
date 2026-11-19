# Android 原生验收

OpenGodAI FreeVPN 由 OpenGodAI（[@opengodai](https://github.com/opengodai)）独立开发维护。当前仅发布 ARM64 APK；以下测试运行在隔离 ARM64 模拟器中，不代表所有品牌真机均已验收。

## 测试模式

| 命令参数 | 覆盖范围 |
| --- | --- |
| `fixtures` | 十项隔离检查：导入与持久化、AI 功能移除、系统 VPN/TUN 与统计、语言与布局、可见导入按钮、连接页状态、无内置 Tor、品牌图标及导航 |
| `alignment` | 四项检查：节点页头与搜索区、安全区和组件更新、页面层级、订阅返回，以及系统返回与未保存修改处理；返回手势检查包含在其中 |
| `visual-state` | 连接页、图标、无 AI 表面及系统 VPN 状态检查 |
| `navigation` | 订阅页返回工作台 |
| `icon` | 已安装的自适应图标与通知图标 |
| `camera-fixture` | 模拟相机画面中的二维码解码与导入 |
| `akl-iad` | 单独授权的真实节点检查，不属于默认测试 |

例如：

```sh
scripts/mobile/android_acceptance.sh alignment
scripts/mobile/android_acceptance.sh fixtures
```

0.1.13 的四项布局与导航检查已通过，并在启用系统手势导航后验证了屏幕边缘返回。原生返回依次处理键盘、弹窗、未保存修改及上级页面；连接首页返回会将 Activity 放入后台。

图标检查覆盖透明前景、自适应背景颜色、鸽子位置与占比、九色尾羽和通知位图。Android 自适应背景由系统规定，不能将“前景透明”描述为所有启动器最终背景均透明。

## 相机模拟输入

```sh
emulator -avd YOUR_ARM64_TEST_AVD -camera-back imagefile:/absolute/project/native/android/tests/assets/camera-feed.png
scripts/mobile/android_acceptance.sh camera-fixture
```

`camera-feed.png` 与 `qr.png` 使用保留的文档地址测试配置。测试通过真实扫码按钮、相机 Activity 和结果回调验证导入；模拟画面不等于物理手机的镜头测试。

## 真实节点与数据保护

默认 fixtures 使用隔离测试配置，不联系真实节点。`akl-iad` 模式需要另行提供私有配置 `/data/local/tmp/ai-free-vpn-nodecheck.json`，不得将凭据打入 APK、提交源码或写入报告。

当前真实测试授权仅覆盖 AKL 和 IAD，不得探测 LAX。编译结果、模拟器检查及物理设备验收须分别记录；通过模拟器测试不能标记为真机已通过。安装包和设备要求见[主 README](../../../README.md)。
