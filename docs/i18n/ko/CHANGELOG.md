# 변경 기록

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

**[OpenGodAI (@opengodai)](https://github.com/opengodai)**가 혼자 독립적으로 개발하고 유지 관리합니다. 타사 구성 요소의 저작권과 라이선스는 그대로 유지됩니다.

© 2026 OpenGodAI · 연락 이메일: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## 현재 기능

기능은 설치 버전과 플랫폼 지원에 따라 달라집니다.

- 연결: 노드와 구독을 통합 관리하고 가져오기, 검색, 그룹을 지원합니다. 모든 구독을 버튼 하나로 또는 주기적으로 업데이트할 수 있습니다. 데스크톱에서는 모든 노드의 지연 시간을 한 번에 측정할 수 있습니다. 노드를 하나 더 골라 최종 출구로 쓸 수 있습니다.
- 통계: 현재 세션의 속도, 회선별 트래픽, 적용된 규칙과 접속한 도메인을 메모리에서만 표시하고 연결을 끊으면 지웁니다.
- 작업 공간: 네트워크 진단과 가상 브라우저를 제공합니다.
- 설정: 네트워크, DNS, 라우팅, 테마, 9개 언어를 지원하며 앱 정보, 업데이트, 개인정보를 함께 제공합니다. 데이터를 비밀번호로 암호화한 파일에 백업하고 복원할 수 있습니다.
- 국가 및 지역 깃발은 원래 비율을 유지합니다. 연결을 실행하지 않고 알과 비둘기를 드래그할 수 있습니다.
- 데스크톱 트레이에서 노드를 전환하며 현재 노드의 연결 확인이 완료되면 녹색으로 표시합니다.

## 0.1.20 · 2026-12-25

0.1.20에는 0.1.18 이후의 모든 변경 사항이 포함됩니다.

- 최종 출구: 노드를 하나 더 골라 출구로 사용합니다. 트래픽은 먼저 선택한 노드로 간 뒤 최종 출구에서 웹사이트에 접속합니다.
- 백업 및 복원: 노드, 구독, 설정, 라우팅 규칙을 비밀번호로 암호화한 파일 하나에 저장하고 다른 기기에서 복원합니다.
- 통계: 현재 세션의 속도, 회선별 트래픽, 적용된 규칙과 접속한 도메인을 메모리에서만 표시하고 연결을 끊으면 지웁니다.
- 라우팅 규칙: 직접 연결할 지역(중국 본토, 이란, 러시아)을 추가할 수 있습니다. 가져온 지리 데이터를 업데이트할 수 있으며 진행률이 표시되고 취소할 수 있습니다.
- 자동 회선 선택: 회선이 여러 개인 링크 구독은 노드 목록에 같은 이름의 항목이 생깁니다. 이 항목을 선택하면 지연 시간이 가장 짧은 회선을 사용하고, 사용 중인 회선을 표시합니다. 기존 구독은 한 번 업데이트하면 나타납니다.
- 구독 업데이트: 버튼 하나로 모든 구독을 업데이트하거나 모든 구독에 같은 자동 업데이트 주기를 설정할 수 있습니다(Android에서는 앱이 열려 있을 때). 연결 중에도 구독을 추가하고 업데이트할 수 있습니다.
- 더 안정적인 연결: 회선이 응답하지 않으면 알려 주고, 자동 재연결이나 자동 선택을 사용하면 연결을 스스로 복구합니다.
- 수정: 일부 네트워크에서 실패하거나 끝나지 않던 Android 구독 업데이트, 시작되지 않던 macOS 킬 스위치, JSON 내보내기의 숫자 정밀도 손실, 구독 업데이트 후 바뀌던 선택 회선.
- 화면: 앱 아이콘 배경을 검은색으로 바꾸고, 제공업체의 자동 구성을 노드 목록 맨 위에 두고, 오류를 9개 언어로 읽기 쉽게 표시하며, 설정과 휴대폰 화면을 정리했습니다.

| 운영체제 | 설치 파일 |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[기기에 맞는 다운로드](README.md) · [개인정보 처리방침](PRIVACY.md) · [보안 및 검증](SECURITY.md) · [소스 및 라이선스](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)
