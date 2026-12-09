---
title: Features
lang: ko-KR
description: pyrs-yaml의 주요 기능 — YAML 1.2 준수, 순환 파싱, 성능, 커스텀 AST, PyYAML 호환성 등
tags:
  - docs
status: new
---

pyrs-yaml는 PyYAML의 **직접 교체**로 설계되었으며, PyYAML이 없는 강력한 기능을 추가합니다.

## YAML 1.2 준수

**granit-parser**로 구동되며, YAML 테스트 스위트에서 **99.75% 통과율 (405/406)**을 달성.

## 완벽한 순환 파싱

PyYAML과 달리, pyrs-yaml는 **모든 서식과 메타데이터를 유지**합니다:

- **주석** — 독립 주석과 인라인 주석
- **앵커** (`&name`)와 **별칭** (`*name`)
- **태그** (`!!str`, `!!int` 등)
- **촙핑 지시자** (`|-`, `|+`, `>-`, `>+`)
- **스칼라 스타일** (일반, 단일 따옴표, 이중 따옴표, 리터럴, 접은 형식)
- **흐름/블록 서식** — `[]`/`{}`와 블록 스타일 유지

## 성능

!!! note "벤치마크 환경"
    CodSpeed CI는 시뮬레이션 모드(실제 시간이 아닌 명령 수)로 실행됩니다. 아래 수치는 2026-11-04에 `scripts/bench_snapshot.py`가 배치 측정으로 기록한 값입니다. 상대 속도는 참고용이며 인터프리터, 하드웨어, 문서에 따라 달라집니다.

Rust 백엔드는 PyYAML보다 파싱 **27–40배**, 직렬화 **276–316배 빠릅니다**:

<!-- bench: layout=operations format=yaml operation=parse,serialize,roundtrip size=large -->
| Operation | pyrs-yaml | PyYAML |
|-----------|-----------|--------|
| Parse (large) | 69 µs | 2.3 ms |
| Serialize (large) | 4.8 µs | 1.3 ms |
| Round-trip | 77 µs | 3.9 ms |

## 커스텀 AST

**CustomNode** AST는 YAML 구조를 완전히 제어할 수 있게 합니다:

- 프로그래밍 방식으로 노드 검사 및 수정
- 사용자 정의 메타데이터 (주석, 앵커, 태그) 추가
- 서식을 완전히 제어하면서 YAML를 처음부터 구축
- 고급 사용 사례: 템플릿 엔진, 구성 생성자, 코드 포맷터

## PyYAML 호환성

익숙한 API로 직접 교체 가능：

```python title="PyYAML 호환 API"
import pyrs_yaml as yaml  # Use as 'yaml' for easy migration

yaml.safe_load(yaml_text)
yaml.safe_dump(data)
yaml.safe_loads(yaml_text)
yaml.safe_dumps(data)
```

## 행 구분 JSON

`load_json_lines`는 NDJSON / `.jsonl`을 읽습니다 — 줄마다 완전한 문서 하나 — 그리고 요청한 줄만 해석하는 `JsonLines` 반복자를 돌려줍니다. 큰 샤드에서도 한 번에 살아 있는 기록은 하나이고, 스트림 전체를 올려 두지 않습니다:

```python title="load_json_lines"
import pyrs_yaml

records = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n')
next(records)  # {'a': 1}
list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n'))  # [{'a': 1}, {'b': 2}]
```

각 값은 그 줄에 대해 `load_json`이 돌려주는 것과 같습니다. 형식이 정의하지 않는 줄 — 빈 줄, 주석만 있는 줄, 다음 줄이 따라와야 완성되는 값 — 은 전체 입력 속 자기 위치를 밝히는 `YamlParseError`를 발생시키고 커서는 움직이지 않으므로, 거부된 기록이 다시 보고됩니다. `load_json` 자체는 스트림이 아니라 문서 하나를 받습니다: 두 번째 줄은 뒤에 남는 문자입니다. 정확한 거부는 [행 구분 JSON](guides/formats.md#json-lines)을 참고하세요.

## 비동기 I/O

`asyncio`를 통한 논블로킹 직렬화 및 파싱:

```python title="비동기 덤프 및 로드"
import asyncio
import pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dump_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

사용 가능한 함수: `safe_dump_async`, `safe_load_async`, `safe_loads_async`.

## JSON Schema 검증

JSON Schema를 기반으로 파싱된 YAML 문서 검증：

```python title="JSON Schema 검증"
doc = pyrs_yaml.parse("name: Alice\nage: 30")
doc.validate({"type": "object", "properties": {"name": {"type": "string"}}})

# Schema as JSON string
doc.validate('{"type": "object", "required": ["name"]}')
```

검증 실패 시 `YamlValidateError`를 발생시킵니다.

평가 엔진은 별도 설치입니다. `jsonschema`는 pyrs-yaml의 의존성이 아닙니다 — 기본 설치는 `typing-extensions`에만 의존하고 extras는 `cli`, `pydantic`, `settings`입니다 — 그래서 검증 전에 `pip install jsonschema`를 실행하세요. import 가능한 평가 엔진이 없으면 `validate()`는 `jsonschema` 이름을 밝히는 맨 `ModuleNotFoundError`가 아니라 그 설치 경로를 밝히는 `YamlValidateError`를 발생시킵니다. 스키마가 통과시켰을 문서에서도 마찬가지입니다. 평가 엔진이 배포물에 없는 것은 이 표면의 알려진 경계이지 이번 릴리스의 결함이 아니며, 프로젝트 자신의 평가 엔진을 만드는 것은 별개의 설계 문제입니다. 위 예시의 스키마 텍스트는 JSON입니다: YAML로 철자한 스키마는 받아들이는 형식을 밝히는 `YamlValidateError`로 거부됩니다 — 그런 스키마는 `dict`로 전달하세요.

## 중복 키

기본적으로 중복 매핑 키는 `YamlDuplicateKeyError`를 발생시킵니다:

```python title="중복 키 오류"
pyrs_yaml.parse("key: first\nkey: second")
# pyrs_yaml.YamlDuplicateKeyError: duplicate key: key
```

`allow_duplicate_keys=True`를 전달하면 **마지막 값**이 유지됩니다:

```python title="중복 키 허용"
doc = pyrs_yaml.parse("key: first\nkey: second", allow_duplicate_keys=True)
doc.get("key")  # "second"
```

이 스위치는 `parse`, `safe_load`, `safe_loads`, `parse_file`, `parse_all_docs`, `YAML(allow_duplicate_keys=True)`에 적용됩니다. 순환 모드에서 중복 키가 허용된 문서는 마지막 키-값 쌍을 출력하여 직렬화됩니다.

이 선택을 이름으로 밝히는 것이 `duplicate_keys`입니다. `"as_is"`(기본값, 위 등급별 답), `"error"`(기본이 접는 null 키와 병합 키까지 모두 거부), `"last_wins"`(`allow_duplicate_keys=True`의 뜻), `"first_wins"`(앞선 쌍의 값을 지키고 접히는 쪽의 주석과 앵커 정의는 남는 열쇠로 옮김) 중 하나를 고릅니다. 두 표기는 겹치는 층이 아니라 나란한 대체이므로 함께 넘기면 거부됩니다. YAML을 읽는 모든 CLI 하위 명령도 같은 선택을 받습니다(`--duplicate-keys`).

## 직렬화 옵션

`to_yaml_with_options()`는 들여쓰기과 줄 바꿈을 제어합니다:

```python title="직렬화 옵션"
yaml_str = doc.to_yaml_with_options(
    indent_size=2,  # 기본 들여쓰기 (유형별 옵션 생략 시 사용)
    width=80,  # 줄 바꿈 너비; 0은 줄 바꿈 비활성화
    indent_mapping=4,  # 블록 매핑 레벨별 들여쓰기
    indent_sequence=2,  # 블록 시퀀스 레벨별 들여쓰기
    indent_offset=0,  # 전체 문서의 기본 오프셋
    note_placement="note_first",  # "note_first"(기본값) 또는 "header_first"
)
```

`indent_mapping` / `indent_sequence` / `indent_offset`를 생략하면 각각 `indent_size` / `indent_size` / `0`이 되므로 `indent_size=4`도 모든 레벨을 4만큼 들여씁니다.

`note_placement`는 주석이 자기 줄에 실리지 못하고 바로 위가 `&a` / `!tag` 헤더 줄일 때 그 주석의 자리를 정합니다: `note_first`(기본값)는 주석을 그 헤더 위에 씁니다 — 읽기도 거기 두므로 첫 출력 자체가 고정점입니다; `header_first`는 헤더를 위에 남기고 그 형태에서는 고정점이 아닙니다. 다른 값은 `YamlSerializeError`를 발생시킵니다. 자세한 풀이는 [직렬화](guides/serialization.md)를 참고하세요.

## 커스텀 태그 핸들러

사용자 정의 YAML 태그에 대한 핸들러를 등록하여 스칼라 값을 변환합니다:

=== "데코레이터"

    ```python
    import pyrs_yaml


    @pyrs_yaml.register_tag("!custom")
    def custom_handler(node):
        return f"custom:{node}"


    doc = pyrs_yaml.parse("name: !custom value")
    doc.get("name")  # "custom:value"
    ```

=== "명령형"

    ```python
    import pyrs_yaml


    pyrs_yaml.register_tag("!custom", lambda node: node.upper())

    doc = pyrs_yaml.parse("name: !custom value")
    doc.get("name")  # "custom:value"
    ```

- 같은 태그에 대한 여러 핸들러는 `priority` 오름차순으로 실행됩니다. `YamlTagSkip`을 발생시키면 다음 핸들러에 위임됩니다.
- 핸들러는 문자열을 반환해야 합니다. 그렇지 않으면 `YamlTagError`가 발생합니다.
- `remove_tag("!custom")`와 `clear_tag_handlers()`로 핸들러를 해제합니다.

## 커뮤니티 플러그인

직렬화 및 역직렬화에 통합되는 사용자 정의 YAML 노드 유형을 정의합니다:

```python title="CustomType 플러그인"
import pyrs_yaml
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


# 명령형 또는 데코레이터로 등록
pyrs_yaml.register_type("!timestamp", TimestampType())

# 로드: 태그가 지정된 스칼라 → Python 객체
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# 덤프: Python 객체 → 태그가 지정된 스칼라
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out contains: !!timestamp 2026-08-11T10:30:00
```

**내장 플러그인** (import 시 등록):
`!!timestamp` → `datetime`와 `datetime.date`(텍스트가 정합니다), `!time` → `datetime.time`,
`!uuid` → `uuid.UUID`, `!decimal` → `decimal.Decimal`, `!!binary` → `bytes`,
`!regex` → `re.Pattern`, `!set` → `str`

**선택적 서드파티 플러그인** (라이브러리가 설치된 경우 자동 등록):
`!duration` → `pendulum.Duration`, `!arrow` → `arrow.Arrow`, `!ulid` → `ulid.ULID`

| 메서드 | 설명 |
|--------|------|
| `can_parse(node)` | 이 유형이 지정된 AST 노드를 처리하는지 여부 |
| `from_yaml(value)` | YAML 문자열 → Python 객체로 변환 |
| `to_yaml(obj)` | Python 객체 → YAML 문자열로 변환 |
| `validate(obj)` | Python 객체를 검증합니다 (`bool` 반환) |

## Pydantic 통합

Pydantic 모델로 YAML을 직접 파싱하거나 모델을 YAML로 직렬화:

```python title="Pydantic 통합"
from pydantic import BaseModel
import pyrs_yaml


class User(BaseModel):
    name: str
    age: int


# Pydantic 모델로 YAML 파싱
user = pyrs_yaml.parse_as(User, "name: Alice\nage: 30")
print(user.name)  # Alice

# 모델을 YAML 문자열로 직렬화
yaml_str = pyrs_yaml.dump_pydantic(user)
print(yaml_str)
```

### pydantic-settings

`PyrsYamlConfigSettingsSource`는 `pydantic_settings.YamlConfigSettingsSource`의 드롭인 대체품입니다. 동일한 `BaseSettings` + `SettingsConfigDict(yaml_file=...)` 워크플로에 연결되지만 PyYAML 대신 pyrs-yaml로 파싱합니다. 값은 YAML 1.2 코어 스키마를 따르며(예: `on`은 문자열로 유지), pyrs-yaml의 성능을 설정 로딩에도 활용할 수 있습니다.

```python title="pydantic-settings 소스"
from pydantic_settings import BaseSettings, SettingsConfigDict
import pyrs_yaml


class Settings(BaseSettings):
    app_name: str

    model_config = SettingsConfigDict(yaml_file="config.yaml")

    @classmethod
    def settings_customise_sources(
        cls, settings_cls, init_settings, env_settings, dotenv_settings, file_secret_settings
    ):
        return (
            init_settings,
            env_settings,
            dotenv_settings,
            file_secret_settings,
            pyrs_yaml.PyrsYamlConfigSettingsSource(settings_cls),
        )


settings = Settings()  # pyrs-yaml로 config.yaml에서 로드
```

`pip install "pyrs-yaml[settings]"`로 설치합니다 (Python 3.10+ 필요).

## 점진적 재파싱

다른 옵션으로 저장된 소스 텍스트를 제자리에서 재파싱：

```python title="점진적 재파싱"
doc = pyrs_yaml.parse("x: on")
print(doc.get("x"))  # "on" (string, core schema)

doc.reparse(schema="yaml1.1")
print(doc.get("x"))  # True (bool, yaml1.1 schema)
```

## 제자리 편집

파싱된 문서를 **서식 메타데이터를 전혀 잃지 않고** 편집합니다 — 주석, 앵커, 태그, 스칼라 스타일, 흐름/블록 스타일이 모두 유지됩니다:

```python title="제자리 편집"
doc = pyrs_yaml.parse("""
server:
  host: localhost  # bind address
  ports:
    - 8080
""")

doc.set("$.server.host", "0.0.0.0")  # (1)!
doc.insert("$.server.ports", 0, 80)  # (2)!
doc.append("$.server.ports", 443)  # (3)!
doc.rename("$.server", "srv")  # (4)!
del doc["server"]  # 또는: doc.delete("$.server")
```

1. :material-arrow-down: `set`은 경로의 값을 교체하며 인라인 주석을 유지합니다.
2. :material-arrow-down: `insert`는 시퀀스 인덱스 위치에 요소를 삽입합니다.
3. :material-arrow-down: `append`는 시퀀스 끝에 추가합니다.
4. :material-arrow-down: `rename`은 매핑 키를 제자리에서 이름 변경하며 위치와 주석을 유지합니다.

- **경로 API** — JSONPath 스타일 경로(`$.a.b[0]`), 루트 슈가(`doc["k"] = v`, `del doc["k"]`)
- **노드 API** — `doc.node().find(path)`는 `Node` 객체를 반환하며 `set_value` / `insert` / `append` / `delete` / `rename`과 트리 탐색(`parent`, `children`, `walk`, `filter`)을 지원
- **원자성** — 실패한 편집은 문서(리비전 포함)를 변경하지 않습니다
- **메타데이터 보존** — 교체된 스칼라는 주석/앵커/태그/따옴표를 유지; 이름이 변경된 키는 위치와 주석을 유지
- **별칭 인식** — 별칭 자신의 경로 설정은 그 자리를 교체; 별칭*을 통한* 편집은 `YamlEditError` 발생

자세한 내용은 [제자리 편집 가이드](guides/editing.md)를 참조하세요.

## NumPy ndarray 지원

pyrs-yaml는 모든 차원의 `numpy.ndarray` 객체를 직접 YAML로 직렬화할 수 있습니다:

```python title="NumPy ndarray 직렬화"
import numpy as np
import pyrs_yaml

# 1-D array
arr = np.array([1, 2, 3], dtype="int32")
yaml_str = pyrs_yaml.safe_dump(arr)
# - 1
# - 2
# - 3

# 2-D matrix
matrix = np.array([[1, 2], [3, 4]], dtype="float64")
yaml_str = pyrs_yaml.safe_dump(matrix)
# -
#   - 1.0
#   - 2.0
# -
#   - 3.0
#   - 4.0

# Round-trip
loaded = pyrs_yaml.safe_load(yaml_str)
assert loaded == [[1.0, 2.0], [3.0, 4.0]]
```

### 지원되는 dtype

| 타입 | Rust 백엔드 | YAML 출력 |
|------|------------|----------|
| `int8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<i8/i16/i32/i64>` | 일반 정수（음수 시 따옴표） |
| `uint8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<u8/u16/u32/u64>` | 일반 정수 |
| `float32/64` | `PyUntypedArray` → `PyArrayDyn<f32/f64>` | 일반 실수（음수 시 따옴표） |
| `complex64/128` | `PyUntypedArray` → `PyArrayDyn<Complex64/Complex32>` | `(re+imj)` 문자열 |
| `bool` | `PyUntypedArray` → `PyArrayDyn<bool>` | `true` / `false` |
| `nan` / `inf` | — | `NaN` / `.inf` / `-.inf` |

!!! warning "블록 시퀀스의 음수 스칼라"
    YAML 1.2 블록 시퀀스는 `-`로 시작하는 일반 스칼라를 포함할 수 없습니다. 음수 값은 자동으로 따옴표가 추가됩니다.

#### 참고사항

- **제로 복사**: `numpy` Rust crate의 `PyUntypedArray`를 사용하여 타입이 지워진 배열 접근을 수행한 후, 올바른 타입의 `PyArrayDyn<T>`에 디스패치하여 제로 복사 슬라이스 반복을 수행
- **GIL 해제**: 슬라이스 반복은 GIL 외부에서 실행되어 큰 배열에서 최대 성능을 발휘
- **음수**: YAML 1.2 블록 시퀀스에는 `-`로 시작하는 일반 스칼라를 포함할 수 없습니다. 음수 값은 자동으로 따옴표가 추가되며 순환 파싱 시 올바르게 파싱됩니다
- **0차원 배열**: 1차원으로 리셰이프되어 단일 항목 리스트로 직렬화
- **복소수**: YAML에는 네이티브 복소수 타입이 없습니다. `(re+imj)` 문자열로 직렬화됩니다. `safe_load`는 Python `complex`가 아닌 문자열로 반환
- **Markdown frontmatter 추출** — `read_markdown()` 블로그/콘텐츠 도구용
- **JSON ↔ YAML 변환** — `from_json()` / `from_dict()`
- **다중 문서 파싱** — `parse_all_docs()`
- **국제화 오류 메시지** — `set_language("ko")` 이중 언어 오류용
- **타입 힌트** — IDE 지원을 위한 완전한 `.pyi` 스텁

## 지원되는 YAML 구조

| 기능 | 지원 |
|------|------|
| YAML 1.2 사양 | :material-check: 완전 |
| 주석 (독립) | :material-check: 유지 |
| 주석 (인라인) | :material-check: 유지 |
| 앵커 및 별칭 | :material-check: 유지 |
| 태그 (명시적) | :material-check: 유지 |
| 블록 스칼라 (`|`, `>`) | :material-check: 유지 |
| 촙핑 지시자 | :material-check: 유지 |
| 흐름 컬렉션 (`{}`, `[]`) | :material-check: 유지 |
| 병합 키 (`<<`) | :material-check: 해결 |
| 복합 키 | :material-check: 지원 |
| 이스케이프 시퀀스 | :material-check: 지원 |
| 다중 문서 | :material-check: 지원 |
| **비동기 I/O** | **:material-check: `safe_*_async`** |
| **JSON Schema 검증** | **:material-check: `doc.validate()`** |
| **점진적 재파싱** | **:material-check: `doc.reparse()`** |
| **제자리 편집** | **:material-check: `doc.set()` / `insert()` / `append()` / `delete()` / `rename()`** |
| **JSON 내보내기** | **:material-check: `doc.to_json()`** |
| **Metadata editing** | **:material-check:  `Node.set_comment()` / `set_anchor()` / `set_tag()`** |
| **Style/format control** | **:material-check:  `Node.set_scalar_style()` / `set_flow_style()` / `set_chomping()`** |
| **Deep editing** | **:material-check:  `doc.set_many()` / `sort_keys()` / `Node.move()` / `copy()`** |
| **Schema file IO** | **:material-check:  `load_schema()` / `list_schemas()`** |
