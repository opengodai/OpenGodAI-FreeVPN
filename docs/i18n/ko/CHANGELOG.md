# 변경 기록

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

**[OpenGodAI (@opengodai)](https://github.com/opengodai)**가 혼자 독립적으로 개발하고 유지 관리합니다. 타사 구성 요소의 저작권과 라이선스는 그대로 유지됩니다.

## 0.1.13 · 2026-11-20

플랫폼 추가: Windows ARM64와 Linux ARM64/x64 RPM을 추가하고 9개 언어 문서, 단독 개발자 표기 및 화면 이미지를 동기화했습니다. 설치된 Mac과 기존 패키지는 변경하지 않았습니다.

| 운영체제 | 설치 파일 | 검증 범위 |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | 빌드, 서명 및 아키텍처 검사를 완료했으며 실제 Windows 기기 실행 검증은 대기 중입니다. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB는 Ubuntu 24.04, RPM 설치 및 시작은 Fedora 45에서 확인했습니다. 실제 VPN 터널 검증은 대기 중입니다. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB는 Ubuntu 24.04, RPM 설치 및 시작은 Fedora 45에서 확인했습니다. 실제 VPN 터널 검증은 대기 중입니다. |

Mac 패키지는 apple-m5 대상으로 빌드되어 M5, M5 Pro, M5 Max, M5 Ultra가 함께 사용합니다. 파일명의 M5-Max는 최초 검증 기기를 뜻하며 모든 모델을 실물로 테스트한 것은 아닙니다. M1~M4 등 다른 칩은 호환 보장 범위가 아닙니다. Intel Mac 패키지와 설치 가능한 iOS/iPadOS 릴리스는 없습니다. Linux는 DEB와 RPM만 제공하며 AppImage는 없습니다. RPM에는 glibc 2.39 이상과 WebKitGTK 4.1 등의 의존성이 필요하며 모든 RPM 배포판이 검증된 것은 아닙니다.

릴리스 파일에는 SHA-256 목록과 Ed25519 OpenPGP 서명이 있습니다. 신뢰할 수 있는 경로로 공개 키 지문을 먼저 확인한 뒤 전체 릴리스 폴더의 기본·추가 목록을 검증하세요. 파일 옆에서 받은 키만으로 독립적인 신뢰가 생기지는 않습니다. Android는 기존 APK 서명, Mac은 미공증 ad-hoc 서명, Windows는 공인 CA가 없는 자체 서명 Authenticode를 사용하며 Linux는 서명된 릴리스 목록으로 검증합니다.

[기기에 맞는 다운로드](README.md) · [개인정보 처리방침](PRIVACY.md) · [보안 및 검증](SECURITY.md) · [소스 및 라이선스](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)
