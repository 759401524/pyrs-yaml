---
title: Comparison with Other Libraries
lang: ko-KR
description: pyrs-yaml을 PyYAML 및 ruamel.yaml과 비교 — 성능, 기능, 마이그레이션 경로
tags:
  - docs
status: new
---

pyrs-yaml을 가장 인기 있는 두 Python YAML 라이브러리와, Rust 기반 읽기 라이브러리인 `yaml-rs`·`ryaml`과 비교합니다.

## 성능 비교

### Parse 속도 (대규모 YAML, ~2 KB)

<!-- bench: layout=libraries format=yaml operation=parse size=large -->
| 라이브러리 | 시간 | 속도 |
|---------|------|---------|
| **pyrs-yaml** | 69 µs | — |
| PyYAML | 2.3 ms | 34× slower |
| ruamel.yaml | 5.5 ms | 80× slower |
| yaml-rs | 26 µs | 2.6× faster |
| ryaml | 74 µs | 1.1× slower |

#### Serialize 속도 (대규모 YAML, ~2 KB)

<!-- bench: layout=libraries format=yaml operation=serialize size=large -->
| 라이브러리 | 시간 | 속도 |
|---------|------|---------|
| **pyrs-yaml** | 4.8 µs | — |
| PyYAML | 1.3 ms | 276× slower |
| ruamel.yaml | 3.0 ms | 634× slower |
| yaml-rs | 16 µs | 3.4× slower |
| ryaml | 42 µs | 8.8× slower |

#### Round-Trip 속도 (대규모 YAML, ~2 KB)

<!-- bench: layout=libraries format=yaml operation=roundtrip size=large -->
| 라이브러리 | 시간 | 속도 |
|---------|------|---------|
| **pyrs-yaml** | 77 µs | — |
| PyYAML | 3.9 ms | 51× slower |
| ruamel.yaml | 8.2 ms | 107× slower |
| yaml-rs | 47 µs | 1.6× faster |
| ryaml | 118 µs | 1.5× slower |

## 네이티브 객체만 만드는 Rust 파서와의 트레이드오프

pyrs-yaml은 **라운드트립 AST**(주석·앵커·태그·소스 span이 load→edit→dump 이후에도 보존됨)를 유지하는 YAML 라이브러리 중 가장 빠릅니다. 플레인 Python 객체로만 역직렬화하고 라운드트립 편집을 **제공하지 않는** Rust 파서(위 표의 `yaml-rs`)와 비교하면 결과는 갈립니다.

- **직렬화:** pyrs-yaml이 같은 픽스처에서 약 3.2~4.1배 빠름(위 표 참조).
- **`YamlDocument`로 파싱:** `yaml-rs`가 만들지 않는 더 풍부한 라운드트립 구조를 만들기 때문에 pyrs-yaml이 `yaml-rs`보다 약 2.5배 느립니다. 이는 의도된 설계 트레이드입니다—추가 작업이 주석/앵커/순서 보존을 만들어내며, 없애야 할 회귀가 아닙니다.

YAML을 *읽기*만 하고·파스의 마지막 속도가 필요하고·변경 사항을 원본 서식으로 되쓸 일이 전혀 없다면 `yaml-rs` 같은 네이티브 전용 파서를, 라운드트립 충실도가 중요하면 pyrs-yaml을 선택하세요—그 경우에도 PyYAML보다 파싱 27~40배, 직렬화 276~316배 빠릅니다.

## 기능 비교

| 기능 | pyrs-yaml | PyYAML | ruamel.yaml |
|---------|-----------|--------|-------------|
| **YAML 1.2 준수** | :material-check: | :material-check: | :material-check: |
| **주석 (standalone)** | :material-check: | :material-close: | :material-check: |
| **주석 (inline)** | :material-check: | :material-close: | :material-check: |
| **Anchor/alias** | :material-check: | :material-check: | :material-check: |
| **Tag (explicit)** | :material-check: | :material-check: | :material-check: |
| **Block scalar** | :material-check: | :material-check: | :material-check: |
| **Flow collection** | :material-check: | :material-check: | :material-check: |
| **Merge key (<<)** | :material-check: | :material-check: | :material-check: |
| **복잡한 키** | :material-check: | :material-check: | :material-check: |
| **Round-trip 보존** | :material-check: | :material-close: | :material-check: |
| **Python 바인딩** | :material-check: | :material-check: | :material-check: |
| **ABI3 (py3.8+)** | :material-check: | :material-close: | :material-close: |
| **Type stubs (.pyi)** | :material-check: | :material-close: | :material-close: |
| **i18n 오류 메시지** | :material-check: | :material-close: | :material-close: |
| **Rust 백엔드** | :material-check: | :material-close: | :material-close: |
| **성능** | :material-rocket-launch: 가장 빠름 | :material-snail: 느림 | :material-snail: 느림 |

## 요약

### pyrs-yaml을 선택할 때

- **성능이 중요합니다** — PyYAML보다 파싱 27~40×, 직렬화 276~316× 빠름
- **Round-trip 보존이 중요합니다** — 주석, anchor, tag 보존
- **PyYAML 호환성을 원합니다** — 즉시 교체 가능한 API
- **Type hints가 필요합니다** — 완전한 `.pyi` stubs
- **단일 wheel을 원합니다** — ABI3로 Python 3.8~3.15 지원

#### PyYAML을 선택할 때

- 이미 사용하고 있으며 round-trip 보존이 필요하지 않은 경우
- 기존 코드와의 최대 호환성이 필요한 경우
- 성능이 중요한 고려사항이 아닌 경우

#### ruamel.yaml을 선택할 때

- 가장 기능 완성도가 높은 YAML 파서가 필요한 경우
- 복잡한 YAML 조작을 수행하는 경우
- 성능이 중요한 고려사항이 아닌 경우 (가장 느린 옵션)

## 마이그레이션 경로

```python title="마이그레이션 단계"
# Step 1: Install
pip install pyrs-yaml

# Step 2: Replace import
# Before:
import yaml

# After:
import pyrs_yaml as yaml

# Step 3: Test
# Run your existing tests to verify compatibility
```

대부분의 코드는 변경 없이 작동합니다. 주요 차이점:

1. Round-trip 출력은 주석과 서식을 보존합니다
2. 오류 메시지가 더 상세하며 지역화할 수 있습니다
3. 성능이 크게 향상됩니다
