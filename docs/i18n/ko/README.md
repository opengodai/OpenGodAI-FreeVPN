<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

**[OpenGodAI (@opengodai)](https://github.com/opengodai)**가 혼자 독립적으로 개발하고 유지 관리합니다. 타사 구성 요소의 저작권과 라이선스는 그대로 유지됩니다.

다양한 기기에서 사용할 수 있는 9개 언어 지원 VPN 클라이언트입니다.

**0.1.16** · [기기에 맞는 다운로드](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

저장소와 GitHub 릴리스는 비공개입니다. 다운로드하려면 권한이 부여된 GitHub 계정이 필요합니다.

## 현재 기능

기능은 설치 버전과 플랫폼 지원에 따라 달라집니다.

- 연결: 노드와 구독을 통합 관리하고 가져오기, 검색, 그룹, 전체 노드 지연 시간 일괄 측정을 지원합니다.
- 작업 공간: 네트워크 진단, 실시간 트래픽, 가상 브라우저를 제공합니다.
- 설정: 네트워크, DNS, 라우팅, 테마, 9개 언어를 지원하며 앱 정보, 업데이트, 개인정보를 함께 제공합니다.
- 국가 및 지역 깃발은 원래 비율을 유지합니다. 연결을 실행하지 않고 알과 비둘기를 드래그할 수 있습니다.
- 데스크톱 트레이에서 노드를 전환하며 현재 노드의 연결 확인이 완료되면 녹색으로 표시합니다.

## 기기에 맞는 다운로드

| 운영체제 | 프로세서 | 버전 | 설치 파일 |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

설치 전 운영체제, 프로세서 및 버전 요구 사항을 확인하세요.

## 설치 및 업데이트

**macOS:** macOS 13.0+ · DMG를 열거나 ZIP 압축을 푼 뒤 앱을 응용 프로그램 폴더로 옮기세요.

**Android:** Android 8.0+ · ARM64 APK를 설치하고 시스템 안내에 따라 설치 및 VPN 권한을 허용하세요. 새 빌드는 새 서명을 사용합니다. 기존 앱을 삭제하고 다시 설치하기 전에 설정을 내보내세요.

**Windows:** 기기에 맞는 x64 또는 ARM64 설치 프로그램을 선택하고 안내에 따라 설치하세요.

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

### macOS 연결 안내

macOS 버전은 OpenGodAI 로컬 네트워크 도우미로 터널을 만들고 필요한 경로를 설정합니다. 도우미를 설치하거나 처음 실행할 때 macOS에서 관리자 권한을 요청할 수 있습니다. 이 연결은 **시스템 설정 > VPN**에 별도 프로파일로 등록되지 않으므로 OpenGodAI가 해당 목록에 표시되지 않습니다. 경로 충돌을 막으려면 연결 전에 실행 중인 다른 VPN을 끄세요.

## 연결 시작

1. 본인 소유 또는 사용 허가를 받은 노드를 가져오거나 제공업체의 구독 링크를 추가하세요.
2. 노드를 선택하면 바로 연결합니다. 알이나 비둘기를 눌러 연결 또는 해제하고, 다른 노드를 선택하면 해제 후 다시 연결합니다.
3. Android 시스템 뒤로 가기는 키보드, 대화상자 및 저장하지 않은 변경을 먼저 처리한 뒤 상위 페이지로 이동합니다. 홈에서는 앱을 백그라운드로 보냅니다.

미리 설치된 노드나 내장 회원 구매·결제 기능은 없습니다. 노드 요금과 기기 제한은 공급자 약관을 따릅니다.

## 화면 이미지

0.1.16 · 연결 · 작업 공간 · 설정

<table><tr><th>연결</th><th>작업 공간</th><th>설정</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="연결"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="작업 공간"></td><td><img src="../../../docs/images/settings.png" width="260" alt="설정"></td></tr></table>

## 개인정보 처리방침

광고와 사용 원격측정이 없습니다. VPN 계층은 방문·DNS 로그를 저장하지 않으며 브라우저 데이터, 필요한 네트워크 요청, 삭제 방법은 개인정보 정책에서 설명합니다.

각 기기는 사용에 필요한 노드, 구독 및 개인 설정을 보관합니다.

노드, 구독, DNS 및 기타 외부 서비스의 데이터 처리는 해당 제공업체의 개인정보 처리방침을 따릅니다.

[개인정보 처리방침](../../../docs/i18n/ko/PRIVACY.md)

## 소스 및 라이선스

프로젝트 자체 코드는 AGPL-3.0-only를 따릅니다. 타사 구성 요소는 각 라이선스와 고지를 유지합니다. 바이너리에는 해당 소스, 라이선스 및 검증 파일을 제공하며 비공개 저장소도 수신자의 오픈소스 권리를 없애지 않습니다.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [소스 및 라이선스](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [변경 기록](../../../docs/i18n/ko/CHANGELOG.md)

## 피드백

권한이 있는 비공개 경로로 OS, 아키텍처, 앱 버전과 오류 코드를 보내세요. 암호, 전체 구독 링크, 노드 자격 증명이나 개인 키는 보내지 마세요.

연락 이메일: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [개발자 성명](../../../docs/i18n/ko/AUTHORS.md) · [이용약관](../../../docs/i18n/ko/TERMS.md)
