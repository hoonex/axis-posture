<img src="assets/mark.svg" alt="엑시스 · AXIS" width="48" height="48">

# 엑시스 · A X I S

> **균형의 중심, 바른 자세의 축**

Windows에서 일반 웹캠(또는 Astra 깊이 카메라)으로 상반신 자세와 고개 움직임을 실시간 3D로 비교하고, 흐트러짐이 지속될 때만 부드럽게 알려 주는 100% 네이티브 Rust · OpenGL 3.30 데스크톱 앱입니다.

**[웹에서 바로 체험하기 (GitHub Pages)](https://hoonex.github.io/axis-posture/)** · **[Windows x64 다운로드 (v0.3.1)](https://github.com/hoonex/axis-posture/releases/latest/download/Axis-Windows-x64.zip)** · [사용 안내·시연 자료](https://github.com/hoonex/axis-posture/releases/latest/download/Axis-Guide-ko.zip) · [릴리스 목록](https://github.com/hoonex/axis-posture/releases) · [시연 순서](docs/시연.md)

![엑시스 다크 모드 실시간 3D 홈 화면](docs/images/home-dark.png)

## v0.3.1 주요 업데이트

- **GitHub Pages 웹 버전 (`Web Edition`) 분리 배포**: 별도 설치 없이 브라우저에서 바로 실시간 3D 자세 비교, 웹캠 추적(100% 브라우저 로컬 처리), 다크 모드 원형 파동 전환, 달력 기간 리포트·CSV 내보내기를 체험할 수 있습니다. 데스크톱 창 제어 버튼(`− □ ×`)을 제거하고 우측 상단에 **`Windows 앱 설치`** 전용 다운로드 버튼을 배치했습니다. → **[웹 버전 열기](https://hoonex.github.io/axis-posture/)**
- **달력 기반 기간 선택기 (`연·월·일` 자유 범위 지정)**: 리포트의 `기간 설정` 버튼을 직관적인 달력 아이콘과 스프링 팝오버로 업그레이드해 연도(`«`/`»`)·월(`‹`/`›`)·12개월 빠른 점프·시작/종료 날짜 범위 선택 및 기록 보유일 표시를 지원합니다.
- **상단 내비게이션 단순화 & 동심원 캡슐 곡률 정밀 보정**: 상단 중앙 탭을 `실시간 측정 · 자세 리포트 · 설정` 3축으로 정리하고, 우측 유틸리티 캡슐의 닫기(`×`)·테마 버튼이 외곽 반원과 완벽한 동심원을 이루도록 곡률과 여백을 맞췄습니다.
- **리퀴드 글래스 슬라이더 & 16:9 모니터 미리보기 정밀화**: 슬라이더 양 끝점 중앙 정렬 및 드래그 놓은 위치 기준 부드러운 스냅 이동, 16:9 스튜디오 디스플레이 모서리 동심원 라운딩과 3레이어 배경 대비, 다크 모드 초승달 아이콘을 개선했습니다.
- **풀 다크 모드 & 원형 리퀴드 글래스 파동 전환 · 키노트 3D 부팅**: 클릭 지점부터 스넬 굴절·색분산 파동이 번지며 라이트 ↔ 다크 모드로 전환되고, CNC 새틴 실버 3D 로고와 `엑시스 | A X I S` 브랜드 락업이 재생됩니다.
- **백그라운드 트레이 측정 & 3D 넛지 / 간단 텍스트 알림**: 창을 닫거나 최소화해도 시스템 트레이에서 측정을 이어가며, 30초 지속 이탈 시 지정한 화면 모서리에 3D 넛지 팝업 또는 간단 텍스트 배너를 띄웁니다.

![엑시스 라이트 모드 홈 화면](docs/images/home-light.png)

| 다크 모드 설정 (16:9 디스플레이 · 리퀴드 글래스) | 다크 모드 최근 7일 리포트 |
| :---: | :---: |
| ![다크 모드 설정 화면](docs/images/settings-dark.png) | ![다크 모드 최근 7일 리포트](docs/images/report-dark.png) |

| 최근 30일 습관 히트맵 | 다크 모드 3D 부팅 로고 |
| :---: | :---: |
| ![최근 30일 습관 히트맵](docs/images/report-month.png) | ![다크 모드 부팅 로고](docs/images/splash-dark.png) |

## 처음 사용하기

1. **[Axis-Windows-x64.zip](https://github.com/hoonex/axis-posture/releases/latest/download/Axis-Windows-x64.zip)**을 받아 **모두 압축 풀기**를 선택하세요.
2. 압축을 푼 `Axis` 폴더 안의 **엑시스.exe**를 실행하세요. 옆의 `engine` 폴더가 함께 있어야 하며, WebView2·웹 서버·별도 Python 설치는 필요하지 않습니다.
3. 첫 실행의 5단계 가이드에서 알림 위치와 분석 속도를 고른 뒤 **실시간 자세 측정 시작**을 누르세요. 카메라 없이도 상단 **체험 · 비교** 탭에서 9가지 자세 예시와 나란히 비교·구조 보기를 바로 체험할 수 있습니다.

## 주요 기능

| 기능 | 설명 |
| --- | --- |
| 실시간 3D 자세 비교 | 개인별 2초 기준 자세를 파란 윤곽선으로 겹쳐 보여 주고, 0–100 균형 점수와 3부위 신호등(목·어깨·상체)으로 1초 만에 상태를 파악합니다. |
| 3D 넛지 & 백그라운드 | 순간 움직임은 무시하고 30초 지속 이탈 시에만 지정한 화면 모서리에 3D 넛지(또는 간단 텍스트 알림)를 띄우며, 복귀 시 3초 후 자동 종료됩니다. |
| 자세 리포트 & CSV | 영상과 좌표는 저장하지 않고 세션 요약 통계만 로컬에 보관해 일간·주간·월간 그래프와 CSV 내보내기를 제공합니다. |
| 체험 · 나란히 비교 | 두 3D 모델을 같은 배율·시점으로 비교하고, **구조 보기**로 골반·허리뼈·등뼈·목뼈 연결과 **변화 기록** 60초 타임라인을 확인할 수 있습니다. |

![머리만 내민 경우와 몸통도 숙인 경우의 각도 비교](docs/images/pin.png)

![수직 자세와 상체를 숙인 자세의 구조 비교](docs/images/compare.png)

![합성 입력으로 재현한 변화 기록과 3D 자세](docs/images/review.png)

> 위 화면은 합성 예시입니다. 모든 카메라 영상은 이 PC 메모리에서만 처리되며 파일로 저장하거나 외부로 전송하지 않습니다. 개별 척추뼈 위치와 목 부담(d/L)은 설명용 모델이며 의료 진단에 사용할 수 없습니다.

## 구조

- **네이티브 앱 (Rust)**: `eframe` · `egui` · `glow` OpenGL 3.30 Core 셰이더(3D 마네킹, 실시간 리퀴드 글래스 굴절, 원형 테마 파동 전환, CNC 실버 로고)와 Win32 네이티브 시스템 트레이·데스크톱 넛지 팝업으로 구성됩니다.
- **카메라 엔진 (Python 3.12)**: 별도 프로세스에서 DirectShow/OpenCV 30 FPS 프리뷰와 MediaPipe Pose Full + Face Mesh 랜드마크 추출을 수행하며 표준 입출력으로 통신합니다.
- **폰트**: Pretendard (SIL Open Font License 1.1)가 바이너리에 내장되어 별도 설치 없이 깔끔하게 렌더링됩니다.

## 재빌드

Windows x64, Python 3.12, Rust MSVC, Visual Studio C++ Build Tools 및 Windows SDK가 필요합니다. Astra 깊이 기능을 포함하려면 빌드 PC의 `Documents\CameraStudio` 아래에 OpenNI 어댑터와 `vendor\openni2`가 있어야 합니다.

```powershell
py -3.12 -m venv .venv
.venv\Scripts\python.exe -m pip install -r requirements.txt pyinstaller==6.22.3
powershell.exe -NoProfile -ExecutionPolicy Bypass -File build.ps1 -Package
```

## 검증

```powershell
cargo test --release --locked
cargo build --release --locked
powershell.exe -NoProfile -ExecutionPolicy Bypass -File tests/native.ps1
.venv\Scripts\python.exe -m unittest discover -s tests -v
.venv\Scripts\python.exe analysis.py forward together
```

## 3D 자산

[KinemIQ Free Game Animations v1.0](https://github.com/Kinemiq/free-game-animations/releases/tag/v1.0)의 `KinemIQ_Mannequin.glb` 메시를 [CC0](https://github.com/Kinemiq/free-game-animations#licence) 조건으로 사용했습니다. 상체를 추출해 표면을 다듬고 자세 변형과 색상 표시를 새로 구현했습니다. 원본 GLB SHA-256: `3D1306E089F6374DC48FA6EB1354E94BD2EF4A8B1A90886AE23821CBFDA93D3D`.
