<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

**[OpenGodAI (@opengodai)](https://github.com/opengodai)**가 혼자 독립적으로 개발하고 유지 관리합니다. 타사 구성 요소의 저작권과 라이선스는 그대로 유지됩니다.

Rust, Tauri, Leptos 및 공식 Xray-core를 사용하는 크로스 플랫폼 VPN 클라이언트입니다. 인터페이스는 여기에 나열된 9개 언어를 지원합니다.

**0.1.13** · [기기에 맞는 다운로드](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

저장소와 GitHub 릴리스는 비공개입니다. 다운로드하려면 권한이 부여된 GitHub 계정이 필요합니다.

## 기기에 맞는 다운로드

| 운영체제 | 프로세서 | 설치 파일 | 검증 범위 |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | M5 계열 명령어와 호환되며 M5 Max에서 실제 연결을 검증했습니다. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | 명시된 최소 버전은 Android 7.0이며 64비트 ARM64 시스템이 필요합니다. 에뮬레이터 검증 완료, 실제 기기 검증 대기 중입니다. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | 빌드, 서명 및 아키텍처 검사를 완료했으며 실제 Windows 기기 실행 검증은 대기 중입니다. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 빌드, 서명 및 아키텍처 검사를 완료했으며 실제 Windows 기기 실행 검증은 대기 중입니다. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB는 Ubuntu 24.04, RPM 설치 및 시작은 Fedora 45에서 확인했습니다. 실제 VPN 터널 검증은 대기 중입니다. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB는 Ubuntu 24.04, RPM 설치 및 시작은 Fedora 45에서 확인했습니다. 실제 VPN 터널 검증은 대기 중입니다. |

Mac 패키지는 apple-m5 대상으로 빌드되어 M5, M5 Pro, M5 Max, M5 Ultra가 함께 사용합니다. 파일명의 M5-Max는 최초 검증 기기를 뜻하며 모든 모델을 실물로 테스트한 것은 아닙니다. M1~M4 등 다른 칩은 호환 보장 범위가 아닙니다. Intel Mac 패키지와 설치 가능한 iOS/iPadOS 릴리스는 없습니다. Linux는 DEB와 RPM만 제공하며 AppImage는 없습니다. RPM에는 glibc 2.39 이상과 WebKitGTK 4.1 등의 의존성이 필요하며 모든 RPM 배포판이 검증된 것은 아닙니다.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## 설치 및 업데이트

**macOS:** DMG를 열거나 ZIP을 풀어 앱을 응용 프로그램 폴더에 넣습니다. 최초 설치나 앱 코드 변경 후에는 제한된 VPN 도우미 설치 권한이 필요하며 이후 일반 연결에서 암호를 반복 요청하지 않습니다. 현재 서명은 공증되지 않아 시스템 신뢰 경고가 나올 수 있습니다.

**Android:** ARM64 APK를 설치하고 설치 출처 및 VPN 권한을 확인합니다. 같은 앱 ID와 호환되는 서명으로 업데이트하고 먼저 앱을 삭제하거나 데이터를 지우지 마세요.

**Windows:** x64 또는 ARM64 설치 프로그램을 선택합니다. 로컬 자체 서명 인증서이므로 SmartScreen이나 권한 요청이 표시될 수 있습니다.

**Linux:** 배포판과 프로세서에 맞는 아래 명령 하나를 선택하세요. 그래픽 데스크톱과 명시된 의존성이 필요합니다.

```sh
# x64
sudo apt install ./OpenGodAI-FreeVPN-Linux-x64.deb
# ARM64
sudo apt install ./OpenGodAI-FreeVPN-Linux-arm64.deb

# RPM: x64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-x64.rpm
# RPM: ARM64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-arm64.rpm
```

## 연결 시작

1. 작업 공간에서 소유하거나 사용 권한이 있는 노드를 가져오거나 공급자의 구독 링크를 추가합니다.
2. 노드를 선택하면 바로 연결합니다. 알이나 비둘기를 눌러 연결 또는 해제하고, 다른 노드를 선택하면 해제 후 다시 연결합니다.
3. Android 시스템 뒤로 가기는 키보드, 대화상자 및 저장하지 않은 변경을 먼저 처리한 뒤 상위 페이지로 이동합니다. 홈에서는 앱을 백그라운드로 보냅니다.

미리 설치된 노드나 내장 회원 구매·결제 기능은 없습니다. 노드 요금과 기기 제한은 공급자 약관을 따릅니다.

## 화면 이미지

0.1.13 검증에서 얻은 Linux ARM64 기본 실행 화면과 Android 에뮬레이터의 노드·구성 요소 업데이트 화면입니다. 간체 중국어 인터페이스이며 고객 노드나 계정은 없습니다. Windows나 다른 기기 검증을 의미하지 않습니다.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="화면 이미지 · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="화면 이미지 · Android"></p>

## 개인정보 처리방침

광고, 광고 SDK, 사용 원격 측정 및 자동 충돌 업로드가 없습니다. 방문 기록, DNS 질의, 코어 로그, 연결 이벤트 또는 트래픽 세션 기록을 저장하지 않습니다. 로그는 강제로 꺼져 있으며 현재 통계와 제한된 그래프는 메모리에만 보관하고 연결 해제 시 지웁니다.

가져온 설정, 구독, 환경설정, 보안 키 및 네트워크 복구에 필요한 상태는 보관합니다. 업데이트로 알려진 이전 로그를 삭제하지만 SSD나 백업의 완전 삭제를 보장하지 않습니다. 각 기기는 자체 설정을 저장합니다.

구독, DNS, VPN 노드, 연결 검증, 진단 및 업데이트는 해당 서비스에 접속합니다. 운영체제와 외부 공급자는 자체 데이터 정책이 있습니다. 현재 구현은 독립적인 무로그 감사를 받지 않았습니다. 외부 계정, 주문 및 결제는 공급자의 정책을 따릅니다.

[개인정보 처리방침](../../../docs/i18n/ko/PRIVACY.md)

## 보안 및 검증

릴리스 파일에는 SHA-256 목록과 Ed25519 OpenPGP 서명이 있습니다. 신뢰할 수 있는 경로로 공개 키 지문을 먼저 확인한 뒤 전체 릴리스 폴더의 기본·추가 목록을 검증하세요. 파일 옆에서 받은 키만으로 독립적인 신뢰가 생기지는 않습니다. Android는 기존 APK 서명, Mac은 미공증 ad-hoc 서명, Windows는 공인 CA가 없는 자체 서명 Authenticode를 사용하며 Linux는 서명된 릴리스 목록으로 검증합니다.

제한된 기본 IPC, CSP, 설정 검사 및 별도 권한 도우미를 사용합니다. 구성 요소는 TLS와 공식 SHA-256으로 검사하지만 운영체제와 상위 공급자에 대한 신뢰는 여전히 필요합니다. 소스 공개와 서명으로 모든 수정이나 재패키징을 막을 수는 없습니다. 독립 보안 감사는 완료되지 않았습니다. 개인 키는 저장소 밖에 암호화해 보관하며 배포하지 않습니다.

[보안 및 검증](../../../docs/i18n/ko/SECURITY.md)

## 소스 및 라이선스

0.1.12 이후 자체 변경은 AGPL-3.0-only를 사용하며 기존 MIT 권리와 타사 고지를 보존합니다. 바이너리를 제공할 때 해당 소스, 라이선스와 검증 파일도 함께 제공해야 합니다. 비공개 저장소가 수신자의 오픈소스 권리를 없애지는 않습니다.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [소스 및 라이선스](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [변경 기록](../../../docs/i18n/ko/CHANGELOG.md)

## 피드백

권한이 있는 비공개 경로로 OS, 아키텍처, 앱 버전과 오류 코드를 보내세요. 암호, 전체 구독 링크, 노드 자격 증명이나 개인 키는 보내지 마세요.

[빌드 및 개발 안내](../../../docs/DEVELOPMENT.md)
