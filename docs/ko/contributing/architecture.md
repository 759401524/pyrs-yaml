---
title: 아키텍처
lang: ko-KR
description: pyrs-yaml의 12개 크레이트 워크스페이스, 4개 의존 계층, YAML 허브를 중심으로 한 6개 엔진, 그리고 설명의 노후화를 막는 게이트.
tags:
  - docs
status: new
---

<!-- workspace-crates: pyrs-ast, pyrs-event, pyrs-schema, pyrs-csv, pyrs-ini, pyrs-xml, pyrs-json, pyrs-toml, pyrs-yaml-core, pyrs-yaml, pyrs-yaml-cli, pyrs-direct-gate -->

## 아키텍처

pyrs-yaml는 PyO3 바인딩과 `pyq` CLI를 갖춘 순수 Rust 엔진 묶음입니다. YAML이 유일하게 편집
가능한 허브이며, 다른 형식은 모두 텍스트를 허브로 투사했다가 다시 되돌리는 교환 스포크입니다.
워크스페이스는 4개 계층에 속한 12개 크레이트로 이루어지고, 모든 의존성은 아래 방향만 가리킵니다.

### 네 계층

- **L0 — 어휘.** `pyrs-ast`가 노드 모델과 공용 오류를 소유하고, `pyrs-schema`가 엔진에
  의존하지 않는 스칼라 규칙을 소유합니다.
- **L1 — 이벤트.** `pyrs-event`가 생산자가 내보내고 빌더가 읽는 이벤트 어휘를 정의합니다.
- **L2 — 엔진.** `pyrs-yaml-core`가 YAML 허브이고, `pyrs-json`, `pyrs-toml`, `pyrs-csv`,
  `pyrs-ini`, `pyrs-xml`이 교환 스포크입니다.
- **L3 — 가장자리.** `pyrs-yaml`이 Python 바인딩이고 `pyrs-yaml-cli`가 `pyq` 명령입니다.

여기서 중요한 것은 방향뿐입니다. 한 계층은 바로 아래 계층을 사용할 수 있지만 그 반대는
불가능하므로 의존성 그래프에는 순환이 없습니다. 개별 의존성 간선은
`scripts/check_rust_python_decoupling.py`가 매니페스트에서 도출합니다. 아래 그림은 독자를
위한 투영이며 게이트의 입력이 아닙니다.

```mermaid title="네 계층, 한 방향"
graph TB
    L3["L3 · 가장자리 — pyrs-yaml, pyrs-yaml-cli"]
    L2["L2 · 엔진 — pyrs-yaml-core, pyrs-json, pyrs-toml, pyrs-csv, pyrs-ini, pyrs-xml"]
    L1["L1 · 이벤트 — pyrs-event"]
    L0["L0 · 어휘 — pyrs-ast, pyrs-schema, pyrs-direct-gate"]
    L3 --> L2
    L2 --> L1
    L1 --> L0
```

## 워크스페이스 구조

루트 `Cargo.toml`이 선언한 12개 멤버를 계층별로 묶은 표입니다.

| 크레이트 | 계층 | 역할 |
|:--|:--|:--|
| `pyrs-ast` | L0 | `CustomNode`, `NodeMap`과 공용 오류. AST는 여기 정의된다 |
| `pyrs-schema` | L0 | 엔진에 의존하지 않는 스칼라 해석 규칙 |
| `pyrs-direct-gate` | L0 | YAML 직접 로드 적격 판정. 엔진과 분리해 코드 생성을 안정화 |
| `pyrs-event` | L1 | 이벤트 어휘. AST의 스칼라 스타일과 태그를 재사용한다 |
| `pyrs-yaml-core` | L2 | YAML 허브: 파서, 왕복 직렬화기, 주석 보존 편집, 스플라이스 |
| `pyrs-json` | L2 | JSON, JSONC, JSON5. 트리 없는 이벤트 생산자 포함 |
| `pyrs-toml` | L2 | TOML. 트리 없는 이벤트 생산자 포함 |
| `pyrs-csv` | L2 | 네이티브 CSV와 TSV |
| `pyrs-ini` | L2 | INI 읽기와 쓰기 |
| `pyrs-xml` | L2 | 양방향 XML |
| `pyrs-yaml` | L3 | PyO3 바인딩. `cdylib`와 `lib` 둘 다로 빌드 |
| `pyrs-yaml-cli` | L3 | `pyq` 명령. 엔진에 직접 연결 |

위의 `workspace-crates:` 마커가 기계적으로 검증되는 선언입니다. 아키텍처 최신성 게이트는
이 집합과 매니페스트를 비교하고, 모든 크레이트 이름이 이 페이지 본문에 나타나는 것을 요구합니다.
표와 그림은 같은 집합의 독자용 투영입니다. 한쪽만 고치는 것이 바로 게이트가 거부하는
드리프트입니다.

## 공용 어휘

AST는 `pyrs-ast`에 정의되어 있고 다른 곳에는 없습니다. `CustomNode`, `NodeMap`, 공용 오류
타입이 모두 그 크레이트에 있으며 YAML 코어는 두 번째 AST를 갖지 않습니다.
`crates/pyrs-yaml-core/src/lib.rs:37`에서는 `pub use pyrs_ast::{ast, error};`로 다시
내보내기만 합니다. 따라서 노드 모델의 변경은 `pyrs-ast`에서 시작됩니다.

`pyrs-schema`는 파서나 엔진을 끌어들이지 않고 스칼라 해석 규칙을 담으므로 단독으로 재사용할
수 있습니다. `pyrs-event`는 이벤트 어휘를 정의하고 AST의 `ScalarStyle`과 `Tag`를 재사용합니다.
그 덕분에 이벤트 생산자와 노드 빌더가 스칼라의 의미에 대해 같은 판단을 내릴 수 있습니다.

## 여섯 엔진, 하나의 허브

| 엔진 | 크레이트 | 형식 | 역할 |
|:--|:--|:--|:--|
| YAML | `pyrs-yaml-core` | YAML | 편집 가능한 허브. 완전한 왕복과 편집 |
| JSON | `pyrs-json` | JSON, JSONC, JSON5 | 트리 없는 이벤트 생산자를 갖는 교환 스포크 |
| TOML | `pyrs-toml` | TOML | 트리 없는 이벤트 생산자를 갖는 교환 스포크 |
| CSV | `pyrs-csv` | CSV, TSV | 네이티브 교환 스포크 |
| INI | `pyrs-ini` | INI | 양방향 교환 스포크 |
| XML | `pyrs-xml` | XML | 양방향 교환 스포크 |

허브는 파서, 왕복 직렬화기, 주석 보존 편집 프리미티브, 스플라이스 기반 텍스트 조립을
소유합니다. 메모리 매핑 읽기 경로는 기본값이 아닌 선택적 기능입니다. 국제화 메시지와
런타임 스키마 경로는 `std`에서만 동작합니다. CSV와 TSV는 각 엔진에서 네이티브로 처리하고,
INI와 XML은 공유 AST 위의 양방향 교환 스포크이며, JSON과 TOML 엔진은 트리를 만들지 않고
이벤트를 내보내는 생산자도 제공합니다.

```mermaid title="편집 가능한 허브 하나, 교환 스포크 다섯"
graph LR
    JSON["pyrs-json<br/>JSON / JSONC / JSON5"] --> HUB["pyrs-yaml-core<br/>YAML 허브"]
    TOML["pyrs-toml<br/>TOML"] --> HUB
    CSV["pyrs-csv<br/>CSV / TSV"] --> HUB
    INI["pyrs-ini<br/>INI, 양방향"] --> HUB
    XML["pyrs-xml<br/>XML, 양방향"] --> HUB
    HUB --> BIND["pyrs-yaml<br/>Python API"]
    HUB --> CLI["pyrs-yaml-cli<br/>pyq"]
```

값은 항상 왕복합니다. 재현되지 않는 것은 특정 TOML 전용 서식일 뿐입니다. 세부 내용과
고정된 테스트 이름은 이 페이지가 아니라 `docs/dev/boundaries.md`에 있습니다.

## 의존 방향

불변식은 L3 → L2 → L1 → L0이며 거꾸로 순환하지 않습니다. Rust와 Python의 분리는 주장이
아니라 측정입니다. `scripts/check_rust_python_decoupling.py`가 매니페스트에서 Python 런타임
크레이트를 도출하고, prek 훅과 CI가 그 결과를 강제합니다. `no_std` 소속 집합도 같은 방식으로
도출됩니다. 크레이트는 자신의 크레이트 루트에서 `#![no_std]`를 선언하면 소속되며,
`tests/test_no_std_gate.py`와 `AGENTS.md`가 검사합니다. 이 페이지에서는 `no_std` 크레이트
목록을 일부러 손으로 적지 않습니다. 두 번째 목록은 두 번째로 노후화할 수 있는 것이기
때문입니다.

## 텍스트에서 객체로, 그리고 다시

왕복 경로는 문서 그래프를 유지합니다. 파싱은 `pyrs-ast::CustomNode`를 쓰고, 이벤트는
`pyrs-event`가 이름을 붙이며, 스칼라 타입은 `pyrs-schema`가 결정합니다.

```mermaid title="파싱 흐름"
graph TD
    A["YAML 텍스트"] --> B["원시 텍스트에서 주석과 앵커 탐색"]
    B --> C["granit-parser → 이벤트"]
    C --> D["pyrs-event 이벤트 어휘"]
    D --> E["pyrs-ast::CustomNode 구성"]
    E --> F["pyrs-schema가 스칼라 타입 해석"]
    F --> G["필요하면 병합 키 해석"]
    G --> H["왕복 가능한 문서"]
```

직렬화는 같은 노드 모델을 따라갑니다.

```mermaid title="직렬화 흐름"
graph TD
    A["pyrs-ast::CustomNode"] --> B["앵커와 태그 기록"]
    B --> C["키와 값 기록"]
    C --> D["인라인 주석 기록"]
    D --> E["자식 노드 재귀 처리"]
    E --> F["YAML 텍스트"]
```

Python 객체 경로는 다릅니다. `safe_load`는 각 별칭을 일반 Python 객체로 펼치고, `safe_dump`는
`CustomNode`가 아니라 Python 객체 그래프를 따라가므로 두 경로 모두 앵커, 별칭, 주석 슬롯을
유지하지 않습니다. 왕복 경로(`parse(...).to_yaml()`)는 이를 유지합니다. 두 동작은 모두
`docs/dev/boundaries.md`에 고정되어 있으며 어느 쪽을 바꾸기 전에 읽어야 할 곳입니다.

## Python 바인딩과 CLI

`pyrs-yaml`이 바인딩 크레이트입니다. 휠용 `cdylib`와 다른 Rust 사용자를 위한 `lib`
타깃을 가지며, PyO3 타입은 `INPUT_TYPE`/`OUTPUT_TYPE`을 구현하고 시그니처 타입은 큰따옴표로
씁니다. 비용이 큰 순수 Rust 작업——파싱, 편집, AST 직렬화——은 `py.detach` 안에서 실행하고,
Python 객체 순회가 지배적인 작업은 인라인으로 둡니다. `numpy` Cargo 피처가 게이트하는 것은
ndarray *경로*이며 의존성이 아닙니다. 이 크레이트는 Rust 테스트 계층이 없고
`[lib] test = false`를 선언합니다.

`pyrs-yaml-cli`가 `pyq`입니다. 바인딩이 아니라 엔진에 직접 의존하므로 CLI를 수정해도
Python 확장을 다시 빌드할 필요가 없습니다.

## 성능과 경계

복잡도에 관한 주장은 측정값이 아니라 알고리즘의 성질입니다.

| 연산 | 복잡도 | 비고 |
|:--|:--|:--|
| 파싱 | O(n) | YAML 이벤트를 한 번 순회 |
| 직렬화 | O(n) | 노드 트리를 한 번 순회 |
| 왕복 | O(n) | 파싱과 직렬화 |
| 병합 해석 | O(n × m) | n개 문서, 문서당 m개 병합 |
| 주석 추출 | O(n) | 원시 텍스트를 한 번 순회 |

모든 수치에는 명령이 뒷받침되므로 여기서는 반복하지 않습니다. 의존성 폐쇄 집합 계수와
증분 컴파일 탐색은 `docs/dev/boundaries.md`의 "What the split actually buys, counted"에 있고,
테스트 계층 비교는 같은 파일의 "The Rust test tier against the Python runtime"에 있습니다.
오래된 수치를 인용하지 말고 그 절의 `cargo tree`와 미리 데워 둔 `cargo check` 명령으로
다시 측정하십시오. 명령 수 하한은 `docs/dev/perf.md`와 `.ci/ir-baseline.json`에 있으며,
고정된 도구 체인에서 `python scripts/ir_gate.py`가 강제합니다.

| 주장 | 진실의 근거 | 명령 |
|:--|:--|:--|
| 크레이트별 의존성 폐쇄 집합 | `docs/dev/boundaries.md`의 "What the split actually buys, counted" | `cargo tree -p <crate> -e normal --prefix none` |
| 증분 재검사 비용 | 같은 절 | `cargo check --workspace`를 데운 뒤 주석 한 줄을 추가하고 `Checking` 단위를 센다 |
| Rust 테스트와 Python 런타임 | `docs/dev/boundaries.md`의 "The Rust test tier against the Python runtime" | `cargo test --workspace --no-run` 후 PE 가져오기 표 확인 |
| 명령 수 하한 | `docs/dev/perf.md`와 `.ci/ir-baseline.json` | 고정 도구 체인에서 `python scripts/ir_gate.py` |

## 이러한 주장의 근거

| 주장 | 진실의 근거 | 게이트 |
|:--|:--|:--|
| 11개 워크스페이스 크레이트 | 루트 `Cargo.toml` | `scripts/check_architecture_freshness.py` |
| `no_std` 소속 | 크레이트 루트의 `#![no_std]` 선언 | `tests/test_no_std_gate.py`와 `AGENTS.md` |
| 형식 계열 | `scripts/quality_matrix.py`의 `FORMAT_ROWS` | `scripts/check_doc_freshness.py` |
| Rust/Python 분리 | 각 크레이트의 `Cargo.toml` | `scripts/check_rust_python_decoupling.py` |
| 엔진 경계 | characterization 테스트 | `docs/dev/boundaries.md`와 pytest |
| Ir 명령 수 하한 | `.ci/ir-baseline.json` | `scripts/ir_gate.py` |
