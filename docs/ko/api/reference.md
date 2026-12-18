---
title: 모듈 참조
lang: ko-KR
description: pyrs_yaml 모듈의 전체 API 참조 — 코어 함수, PyYAML 호환 함수, 변환 함수, 예외 등
tags:
  - docs
status: new
---

`pyrs_yaml` 모듈의 전체 API 참조입니다.

!!! tip "버전 호환성"
    pyrs-yaml은 ABI3 휠로 빌드되어 Python 3.8부터 3.15까지 단일 휠로 지원합니다.

## :material-code-braces: 코어 함수

### `parse()`

YAML 문자열 또는 바이트를 파싱하여 `YamlDocument`로 변환합니다.

```python
parse(yaml: str | bytes, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**매개변수:**

- `yaml` — `str` 또는 `bytes` YAML 콘텐츠
- `resolve_merges` — 파싱 후 병합 키 (`<<: *alias`)를 해석할지 여부 (기본값: `True`)
- `schema` — 스키마 이름 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 또는 등록된 사용자 정의 이름), 또는 인라인 스키마 dict ([YAML 스키마 언어](#yaml-schema-language) 참조)
- `max_depth` — 최대 중첩 깊이 (기본값: `1000`)
- `allow_duplicate_keys` — 중복 매핑 키를 허용할지 여부 (기본값: `None`, `"as_is"`와 동일)
- `duplicate_keys` — 하나의 매핑에 YAML 이 같은 키로 세는 키가 둘 있을 때 읽는 쪽이 어떻게 행동하는지 (기본값: `"as_is"`). `"as_is"` 는 신원 등급마다 그동안과 같은 답을 준다: 스칼라 충돌과 일반/인용 표기의 충돌은 거부되고, 두 번째 null 키와 병합 키는 첫 자리에 접히며, 태그는 모든 값에서 두 키를 갈라 놓는다. `"error"` 는 기본이 면제하는 등급도 거부한다. `"last_wins"`는 나중 쌍에 조용히 접는데, 이것이 `allow_duplicate_keys=True` 의 뜻이다. `"first_wins"` 는 앞선 쌍의 값을 지키고, 접히는 쪽의 주석과 앵커 정의는 남는 열쇠로 옮긴다. 이 항목과 `allow_duplicate_keys` 를 함께 넘기면 우선순위로 정하지 않고 거부한다.

`"error"`가 키를 거부하면 발생하는 `YamlDuplicateKeyError`에 `path`, `line`, `col`도 붙습니다.
`path`는 `$`를 루트로 하는 JSONPath 형식(`$.outer[0].k`)이고 위치는 0부터 시작합니다. `str(exc)`는
키 이름만 담은 지역화 메시지로 남습니다. JSON 주석 분리 키는 객체의 닫는 중괄호를, YAML 태그/복합 키는
컨테이너 시작을 가리키며 두 경우 모두 경로는 정확합니다.

- `honor_version_directive` — 명시된 `%YAML` 지시문에 대한 버전 협상 (기본값: `False`). `True`이면 `%YAML 1.1`을 선언한 문서를 YAML 1.1 프로파일로 해석하고 지시문도 다시 씁니다. 명시한 `schema`가 여전히 우선합니다.

**반환값:** 파싱된 YAML를 포함하는 `YamlDocument`

**발생:**

- `YamlParseError` — 잘못된 YAML 구문
- `YamlTypeError` — 지정된 스키마를 찾을 수 없음
- `TypeError` — 입력이 `str` 또는 `bytes`가 아님

**예시:**

```python
doc = pyrs_yaml.parse("key: value")
doc = pyrs_yaml.parse(b"key: value")
doc = pyrs_yaml.parse(yaml_str, schema="json")
doc = pyrs_yaml.parse(
    "addr: 0xFF", schema={"extends": "core", "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}]}
)
```

### `parse_file()`

YAML 파일을 파싱합니다.

```python
parse_file(path: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**매개변수:**

- `path` — YAML 파일 경로

**반환값:** `YamlDocument`

**발생:**

- `IOError` — 파일을 찾을 수 없거나 읽을 수 없음
- `YamlParseError` — 잘못된 YAML

**예시:**

```python
doc = pyrs_yaml.parse_file("config.yaml")
```

### `parse_all_docs()`

문자열에서 여러 YAML 문서를 파싱합니다.

```python
parse_all_docs(yaml: str, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[YamlDocument]
```

**매개변수:**

- `yaml` — `str` 또는 `bytes` YAML 콘텐츠
- `resolve_merges` — 파싱 후 병합 키 (`<<: *alias`)를 해석할지 여부 (기본값: `True`)
- `schema` — 스키마 이름 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 또는 등록된 사용자 정의 이름), 또는 인라인 스키마 dict ([YAML 스키마 언어](#yaml-schema-language) 참조)
- `max_depth` — 최대 중첩 깊이 (기본값: `1000`)
- `allow_duplicate_keys` — 중복 매핑 키를 허용할지 여부 (기본값: `None`, `"as_is"`와 동일)
- `duplicate_keys` — 하나의 매핑에 YAML 이 같은 키로 세는 키가 둘 있을 때 읽는 쪽이 어떻게 행동하는지 (기본값: `"as_is"`). `"as_is"` 는 신원 등급마다 그동안과 같은 답을 준다: 스칼라 충돌과 일반/인용 표기의 충돌은 거부되고, 두 번째 null 키와 병합 키는 첫 자리에 접히며, 태그는 모든 값에서 두 키를 갈라 놓는다. `"error"` 는 기본이 면제하는 등급도 거부한다. `"last_wins"`는 나중 쌍에 조용히 접는데, 이것이 `allow_duplicate_keys=True` 의 뜻이다. `"first_wins"` 는 앞선 쌍의 값을 지키고, 접히는 쪽의 주석과 앵커 정의는 남는 열쇠로 옮긴다. 이 항목과 `allow_duplicate_keys` 를 함께 넘기면 우선순위로 정하지 않고 거부한다.
- `honor_version_directive` — 명시된 `%YAML` 지시문에 대한 버전 협상 (기본값: `False`). `True`이면 `%YAML 1.1`을 선언한 문서를 YAML 1.1 프로파일로 해석하고 지시문도 다시 씁니다. 명시한 `schema`가 여전히 우선합니다.

**반환값:** `YamlDocument` 객체 목록

**예시:**

```python
docs = pyrs_yaml.parse_all_docs("a: 1\n---\nb: 2")
```

## :material-swap-horizontal: PyYAML 호환 함수

### `safe_load()`

YAML를 파싱하여 네이티브 Python 타입을 반환합니다.

```python
safe_load(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> dict[Any, Any] | list[Any]
```

**매개변수:**

- `yaml` — `str` 또는 `bytes` YAML 콘텐츠
- `schema` — 스키마 이름 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 또는 등록된 사용자 정의 이름), 또는 인라인 스키마 dict ([YAML 스키마 언어](#yaml-schema-language) 참조)
- `max_depth` — 최대 중첩 깊이 (기본값: `1000`)
- `allow_duplicate_keys` — 중복 매핑 키를 허용할지 여부 (기본값: `None`, `"as_is"`와 동일)
- `duplicate_keys` — 하나의 매핑에 YAML 이 같은 키로 세는 키가 둘 있을 때 읽는 쪽이 어떻게 행동하는지 (기본값: `"as_is"`). `"as_is"` 는 신원 등급마다 그동안과 같은 답을 준다: 스칼라 충돌과 일반/인용 표기의 충돌은 거부되고, 두 번째 null 키와 병합 키는 첫 자리에 접히며, 태그는 모든 값에서 두 키를 갈라 놓는다. `"error"` 는 기본이 면제하는 등급도 거부한다. `"last_wins"`는 나중 쌍에 조용히 접는데, 이것이 `allow_duplicate_keys=True` 의 뜻이다. `"first_wins"` 는 앞선 쌍의 값을 지키고, 접히는 쪽의 주석과 앵커 정의는 남는 열쇠로 옮긴다. 이 항목과 `allow_duplicate_keys` 를 함께 넘기면 우선순위로 정하지 않고 거부한다.
- `honor_version_directive` — 명시된 `%YAML` 지시문에 대한 버전 협상 (기본값: `False`). `True`이면 `%YAML 1.1`을 선언한 문서를 YAML 1.1 프로파일로 해석하고 지시문도 다시 씁니다. 명시한 `schema`가 여전히 우선합니다.

**다음과 동일:** PyYAML의 `yaml.safe_load()`

**예시:**

```python
data = pyrs_yaml.safe_load("key: value")  # {'key': 'value'}
```

### `safe_loads()`

여러 YAML 문서를 파싱합니다.

```python
safe_loads(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[dict[Any, Any] | list[Any]]
```

**매개변수:**

- `yaml` — `str` 또는 `bytes` YAML 콘텐츠
- `schema` — 스키마 이름 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 또는 등록된 사용자 정의 이름), 또는 인라인 스키마 dict ([YAML 스키마 언어](#yaml-schema-language) 참조)
- `max_depth` — 최대 중첩 깊이 (기본값: `1000`)
- `allow_duplicate_keys` — 중복 매핑 키를 허용할지 여부 (기본값: `None`, `"as_is"`와 동일)
- `duplicate_keys` — 하나의 매핑에 YAML 이 같은 키로 세는 키가 둘 있을 때 읽는 쪽이 어떻게 행동하는지 (기본값: `"as_is"`). `"as_is"` 는 신원 등급마다 그동안과 같은 답을 준다: 스칼라 충돌과 일반/인용 표기의 충돌은 거부되고, 두 번째 null 키와 병합 키는 첫 자리에 접히며, 태그는 모든 값에서 두 키를 갈라 놓는다. `"error"` 는 기본이 면제하는 등급도 거부한다. `"last_wins"`는 나중 쌍에 조용히 접는데, 이것이 `allow_duplicate_keys=True` 의 뜻이다. `"first_wins"` 는 앞선 쌍의 값을 지키고, 접히는 쪽의 주석과 앵커 정의는 남는 열쇠로 옮긴다. 이 항목과 `allow_duplicate_keys` 를 함께 넘기면 우선순위로 정하지 않고 거부한다.
- `honor_version_directive` — 명시된 `%YAML` 지시문에 대한 버전 협상 (기본값: `False`). `True`이면 `%YAML 1.1`을 선언한 문서를 YAML 1.1 프로파일로 해석하고 지시문도 다시 씁니다. 명시한 `schema`가 여전히 우선합니다.

**다음과 동일:** PyYAML의 `yaml.safe_loads()`

### `safe_dump()`

Python 객체를 YAML로 직렬화합니다.

```python
safe_dump(data: dict[str, Any] | list[Any] | ndarray, share_aliases: bool = False) -> str
```

**다음과 동일:** PyYAML의 `yaml.safe_dump()`
**`share_aliases`:** `True`이면 객체 그래프에서 두 번 이상 도달하는 dict/list/tuple은 첫 출력에서
`&id001`을, 이후 참조에서 `*id001`을 받습니다. 기본값(`False`)은 하위 트리를 두 번 기록하며 추가
대가가 없습니다. 두 모드 모두 순환을 `YamlMaxDepthError`로 거부합니다. 전체 의미론은 직렬화
가이드를 참조하십시오.

**지원되는 입력 타입:** `dict`, `list`, `str`, `int`, `float`, `bool`, `None`, 그리고 **`numpy.ndarray`** (모든 차원과 숫자 dtype: `int8/16/32/64`, `uint8/16/32/64`, `float32/64`, `complex64/128`, `bool`)

### `safe_dumps()`

`safe_dump()`의 별칭입니다.

```python
safe_dumps(data: dict[str, Any] | list[Any] | ndarray) -> str
```

## :material-json: 변환 함수

### `from_dict()`

Python dict를 YAML 문자열로 변환합니다. dict 값으로 `numpy.ndarray`도 허용됩니다.

```python
from_dict(data: dict[str, Any], share_aliases: bool = False) -> str
```

### `from_json()`

JSON 문자열을 YAML 문자열로 변환합니다.

```python
from_json(json_str: str) -> str
```

### `to_ini()`

YAML 문서를 결정론적 정규 표기로 INI 텍스트로 렌더링합니다. YAML은 writer가 받아들이는 허브
형태여야 합니다. 즉 섹션의 매핑이고 각 섹션은 문자열 키에서 문자열 값으로의 매핑입니다. INI에는
따옴표 문법이 없으므로 쓸 때 스칼라 스타일은 제거됩니다. INI가 담을 수 없는 형태(매핑이 아닌 루트,
시퀀스, 줄바꿈을 포함한 키나 값)는 안정적인 `E-INI-*` 코드가 붙은 지역화된
`ini-serialize-error`로 거부됩니다. 연속 줄(규칙 A3)은 닫힌 범위 밖이고 바이트 단위 왕복은
보장하지 않습니다. `[DEFAULT]` 섹션이 있으면 Python `load_ini`는 상속 키를 추가해 읽지만 이는
Python 측 C1 약속이 아닙니다.

```python
to_ini(yaml: str) -> str
```

[TOML, JSON, CSV/TSV, INI 형식](../guides/formats.md) §INI 및 `pyq to-ini`를 참조하세요.

### `load_json()`

엄격 JSON을 Python 값으로 구문 분석합니다. `duplicate_keys`는 이스케이프 해독 후 이름으로 비교하며
중첩 객체까지 검사해 중복 멤버를 어떻게 처리할지 정합니다. `None`과 `"as_is"`는 JSON 방언 기본값
(마지막 값이 첫 위치에서 이기며 거부하지 않음), `"last_wins"`는 그 동작의 명시, `"first_wins"`는
첫 값과 그 위치를 지키고 버려진 쪽의 주석을 남는 값으로 옮기며, `"error"`는
`YamlDuplicateKeyError`를 던집니다. `error`와 `first_wins`는 바이트 빠른 경로를 건너뛰고 AST
구문 분석을 한 번만 수행하며, 이벤트 스트림은 이 선택을 읽지 않습니다.

```python
load_json(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_jsonc()`

JSONC(`//` 및 `/* … */` 주석이 있는 JSON)를 Python 값으로 구문 분석합니다. `duplicate_keys`는
같은 네 값을 받으며 JSON 계열과 같은 뜻입니다. `None` / `"as_is"`는 방언 기본값(뒤 값이 이기고
거부하지 않음), `"last_wins"`는 명시, `"first_wins"`는 앞 값을 지키고 접힌 쪽의 주석을 옮기며,
`"error"`는 해독된 키 이름이 담긴 `YamlDuplicateKeyError`를 던집니다. `error`와 `first_wins`만
바이트 빠른 경로를 건너뛰고, 모든 값에서 주석은 그대로 허용되고 후행 쉼표는 거부됩니다.

```python
load_jsonc(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_json5()`

JSON5를 Python 값으로 구문 분석합니다. `duplicate_keys`는 같은 네 값을 받습니다. `None` /
`"as_is"`는 방언 기본값(뒤 값이 이기고 거부하지 않음), `"last_wins"`는 명시, `"first_wins"`는 첫
값을 지키며, `"error"`는 `YamlDuplicateKeyError`를 던집니다. 키 이름은 JSON5 이스케이프 해독 후
비교하므로 `key`, `'\x6bey'`, `"\u006bey"`는 같은 키이며 식별자 키와 홑따옴표 키도 대상입니다.
`error`와 `first_wins`는 두 바이트 빠른 경로를 모두 건너뛰고, JSON5 문법 확장은 기존대로 동작합니다.

```python
load_json5(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `dump_file()`

Python 객체를 YAML로 직렬화하여 파일에 씁니다. `dict`, `list` 또는 `numpy.ndarray`를 허용합니다.

```python
dump_file(data: Any, path: str, share_aliases: bool = False) -> None
```

## :material-pillar: Pydantic 통합

### `dump_pydantic()`

Pydantic 모델을 YAML 문자열로 직렬화합니다.

```python
dump_pydantic(model: BaseModel) -> str
```

`model_dump(mode='json')`를 사용하여 문자열 타입을 유지한 다음(예: `"10001"` 우편번호는 문자열로 유지), `safe_dump`에 위임합니다.

**발생:**

- `ImportError` — pydantic이 설치되지 않음
- `TypeError` — `model`이 Pydantic `BaseModel` 인스턴스가 아님

**예시:**

```python
from pydantic import BaseModel
import pyrs_yaml


class User(BaseModel):
    name: str
    age: int


yaml_str = pyrs_yaml.dump_pydantic(User(name="Alice", age=30))
```

### `parse_as()`

YAML 문자열을 파싱하고 Pydantic 모델에 대해 검증합니다.

```python
parse_as(model: type[BaseModel], src: str, **yaml_kwargs: Any) -> BaseModel
```

**매개변수:**

- `model` — Pydantic `BaseModel` 하위 클래스
- `src` — 파싱할 YAML 문자열
- `**yaml_kwargs` — `YAML()` 생성자로 전달되는 키워드 인자

**발생:**

- `ImportError` — pydantic이 설치되지 않음
- `TypeError` — `model`이 Pydantic `BaseModel` 하위 클래스가 아님
- `pydantic.ValidationError` — 파싱된 데이터가 모델 검증에 실패

**예시:**

```python
user = pyrs_yaml.parse_as(User, "name: Alice\nage: 30")
print(user.name)  # Alice
```

### `PyrsYamlConfigSettingsSource`

pydantic-settings YAML 소스를 pyrs-yaml로 구현한 클래스. `pydantic_settings.YamlConfigSettingsSource`의 드롭인 대체품으로, PyYAML 대신 pyrs-yaml을 파서로 사용합니다.

```python
PyrsYamlConfigSettingsSource(
    settings_cls: type[BaseSettings],
    yaml_file: ConfigFileSourceType | None = DEFAULT_PATH,
    yaml_file_encoding: str | None = None,
    yaml_config_section: str | None = None,
    deep_merge: bool = False,
)
```

`SettingsConfigDict(yaml_file=...)`(또는 직접 전달)로 선언된 YAML 파일에서 설정을 로드한 뒤 pyrs-yaml 파서(YAML 1.2 코어 스키마)로 해석합니다. 환경 변수·dotenv 덮어쓰기, `yaml_config_section`(점 표기 경로 지원), 여러 파일의 `deep_merge`, `yaml_file_encoding` 등 다른 pydantic-settings 기능은 `YamlConfigSettingsSource`와 동일하게 동작합니다.

**예외:**

- `ImportError` — pydantic-settings가 설치되지 않은 경우(`pyrs-yaml[settings]` 설치)

**예제:**

```python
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
```

> **참고:** 이 클래스는 지연 내보내기됩니다 — `import pyrs_yaml`에 pydantic-settings가 필요 없습니다. pydantic-settings가 설치되지 않은 상태에서 `pyrs_yaml.PyrsYamlConfigSettingsSource`에 접근하면 설치 방법을 안내하는 `ImportError`가 발생합니다.

## :material-tag: 태그 레지스트리 {#tag-registry}

### `register_tag()`

사용자 정의 태그 핸들러를 등록합니다. 데코레이터와 명령형 두 형식을 모두 지원합니다.

```python
register_tag(name: str, handler: Callable | None = None, priority: int = 0) -> Callable
```

**예시:**

=== "데코레이터"

    ```python
    @pyrs_yaml.register_tag("!custom")
    def handler(node):
        return f"custom:{node}"
    ```

=== "명령형"

    ```python
    pyrs_yaml.register_tag("!custom", handler_fn, priority=1)
    ```

### `remove_tag()`

태그 핸들러를 제거합니다.

```python
remove_tag(name: str) -> None
```

### `clear_tag_handlers()`

등록된 모든 태그 핸들러를 제거합니다.

```python
clear_tag_handlers() -> None
```

## :material-file-document: YAML 스키마 언어 {#yaml-schema-language}

사용자 정의 스키마를 정의하여 일반 스칼라가 Python 타입으로 해석되는 방식을 제어합니다.

### `register_schema()`

사용자 정의 스키마를 등록합니다.

```python
register_schema(name: str, schema_yaml: str) -> None
```

**매개변수:**

- `name` — 스키마 이름
- `schema_yaml` — YAML 문자열（`extends`, `rules`, `validate` 키 포함）. 인라인 dict는 `YAML(schema=...)`이 받습니다

**예제:**

```python
import pyrs_yaml

# YAML 문자열에서 사용자 정의 스키마 등록
pyrs_yaml.register_schema(
    "hex",
    """
name: hex
extends: core
rules:
  - pattern: ^0x[0-9a-fA-F]+$
    type: int
""",
)

# 사용자 정의 스키마 사용
y = pyrs_yaml.YAML(schema="hex")
doc = y.parse("addr: 0xFF")
assert doc.get("addr") == 255

d = pyrs_yaml.safe_load("addr: 0x1F", schema="hex")
assert d["addr"] == 31
```

### 인라인 스키마 dict

등록하지 않고 dict를 직접 전달:

```python
d = pyrs_yaml.safe_load(
    "addr: 0xFF",
    schema={
        "extends": "core",
        "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}],
    },
)
```

- **`extends`** — 선택적 기본 스키마（`core`, `json`, `failsafe`, `yaml1.1`）
- **`rules`** — 순서가 있는 `{pattern, type}` 목록; 첫 번째 일치 항목이 적용
- **지원 타입** : `null`, `bool`, `int`, `float`, `str`
- 내장 Core 스키마는 계속 제로 비용 `match` 디스패치 사용（영향 없음）
- **파일 I/O** — `load_schema(name, path)`로 YAML 파일에서 스키마 로드; `list_schemas()`로 등록된 모든 스키마 반환

## :material-puzzle: 커뮤니티 플러그인 {#community-plugins}

사용자 정의 YAML 노드 타입을 정의하여 직렬화 및 역직렬화에 통합합니다.

### `CustomType`

사용자 정의 타입의 기본 클래스.

```python
class CustomType:
    python_type: type

    def from_yaml(self, value: str) -> Any: ...
    def to_yaml(self, obj: Any) -> str: ...
    def can_parse(self, node: CustomNode) -> bool: ...
    def validate(self, obj: Any) -> bool: ...
```

### `register_type()`

사용자 정의 타입을 등록합니다.

```python
register_type(name: str, handler: CustomType | None = None) -> None
```

**예제:**

```python
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


pyrs_yaml.register_type("!timestamp", TimestampType())

# 로드: 태그된 스칼라 → Python 객체
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# 덤프: Python 객체 → 태그된 스칼라
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out에 포함됨: !!timestamp 2026-08-11T10:30:00
```

| 메서드 | 설명 |
|--------|------|
| `can_parse(node)` | 이 타입이 주어진 AST 노드를 처리하는지 여부 |
| `from_yaml(value)` | YAML 문자열을 Python 객체로 변환 |
| `to_yaml(obj)` | Python 객체를 YAML 문자열로 변환 |
| `validate(obj)` | Python 객체 검증（`bool` 반환） |

### `remove_type()`

등록된 타입을 제거합니다.

```python
remove_type(name: str) -> None
```

### `clear_type_handlers()`

등록된 모든 타입 핸들러를 제거합니다.

```python
clear_type_handlers() -> None
```

## :material-check-decagram: 컴플라이언스

### `compliance_report()`

YAML 테스트 스위트 컴플라이언스 보고서를 계산합니다.

```python
compliance_report() -> dict
```

YAML 테스트 스위트 통과율과 테스트별 결과를 반환합니다.

## :material-wave: 스트리밍 이벤트

### `parse_stream()`

문서를 점진적으로 파싱하여 원시 이벤트 dict를 생성합니다.

```python
parse_stream(
    yaml: str | bytes, on_event=None, max_depth=1000, *, format="yaml"
) -> StreamIterator | None
```

각 단계마다 이벤트 dict를 생성하는 `StreamIterator`를 반환합니다. `YAML().load_stream()`(Python 값으로 해석)과 달리 원시 토큰 스트림을 노출합니다.

`format`은 누가 이벤트를 만드는지 고릅니다 — `yaml`(기본), `json`, `jsonc`, `json5`, `toml`. 모든 생성자가 같은 어휘를 보고하므로 dict는 언제나 같은 열 키(`type`, `value`, `style`, `anchor`, `tag`, `line`, `column`, `offset`, `end`, `flow`)를 가집니다. `offset`과 `end`는 이벤트 자체 토큰의 소스 바이트 범위이고 — `source.encode()[event["offset"]:event["end"]]`가 그것을 디코딩합니다 — 프로듀서가 위치만 기록하는 자리, 즉 TOML의 모든 이벤트에서는 `end`가 `offset`과 같습니다. `comment` 이벤트에는 열한 번째 키 `owner`가 더 실려, 그 주석이 어느 노드의 어느 칸에 정리되는지 이름 붙입니다. 그 형식이 할 말이 없는 필드는 `None`으로 남습니다. `anchor`도 `alias`도 YAML 고유라 다른 형식에서는 나타나지 않고, TOML의 리터럴 `'…'`은 기본 문자열 `"…"`과 똑같이 읽힙니다 — 어떤 인용표를 쳤는지가 중간 표현식에 남지 않기 때문입니다. JSON이나 TOML 스트림은 문서 하나만 싣고, 승인 여부를 판정하는 스캐너는 트리를 가는 경로가 쓰는 그 스캐너와 같습니다. 키별 표는 [스트리밍 파싱](../guides/streaming.md)을 참고하세요.

### `YamlStream` { #yamlstream }

`YamlStream` 클래스는 `YAML().load_stream()` 및 `YAML().load_stream_file()`이 반환하는 지연 이벤트 반복자입니다. 전체 문서를 메모리에 로드하지 않고 파싱된 이벤트 dict를 한 번에 하나씩 생성합니다.

```python
stream = yaml.load_stream_file("large.yaml")
for event in stream:
    print(event)
```

전체 API 세부 정보는 [`YamlStream`](yaml-instance.md)을 참조하세요.

## :material-clock-fast: 비동기 함수

`asyncio.run_in_executor`를 사용한 비동기 I/O 래퍼. 이벤트 루프 컨텍스트에서 논블로킹.

### `safe_dumps_async()`

Python 객체를 YAML 문자열로 직렬화 (비동기).

```python
async def safe_dumps_async(data: Any) -> str
```

### `safe_dump_async()`

Python 객체를 YAML 형식으로 stdout에 출력 (비동기).

```python
async def safe_dump_async(data: Any) -> None
```

### `safe_loads_async()`

YAML 문자열을 네이티브 Python 객체로 파싱 (비동기).

```python
async def safe_loads_async(yaml: str, schema: str = "core") -> Any
```

### `safe_load_async()`

YAML 문자열을 네이티브 Python 객체로 파싱 (비동기).

```python
async def safe_load_async(yaml: str, schema: str = "core") -> Any
```

**예시:**

```python
import asyncio, pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dumps_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

## :material-page-layout-body: Markdown Front Matter {#markdown-frontmatter}

### `read_markdown()`

Markdown 파일에서 YAML Front Matter를 추출합니다.

```python
read_markdown(path: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

**반환값:** `(frontmatter_dict, content_string)`. Front Matter가 없으면 `frontmatter`는 `None`.

### `read_markdown_str()`

Markdown 문자열에서 YAML Front Matter를 추출합니다.

```python
read_markdown_str(content: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

## :material-translate: i18n 함수 {#i18n-functions}

### `set_language()`

오류 메시지의 언어를 설정합니다.

```python
set_language(lang: str) -> None
```

지원: `"en"`, `"zh-CN"`, `"ja-JP"`, `"ko-KR"`

### `get_language()`

현재 언어를 가져옵니다.

```python
get_language() -> str
```

### `list_languages()`

지원되는 모든 언어를 나열합니다.

```python
list_languages() -> list[str]
```

### `detect_language()`

환경 변수에서 사용자의 선호 언어를 자동 감지합니다.

```python
detect_language() -> str
```

### `negotiate_language()`

BCP 47 언어 협상.

```python
negotiate_language(user_locales: list[str], default: str = "en") -> str
```

## :material-bug: 예외

- `YamlParseError` — YAML 파싱 오류 (`ValueError` 상속)
- `YamlSerializeError` — YAML 직렬화 오류 (`ValueError` 상속)
- `YamlTypeError` — 타입 변환 오류 (`TypeError` 상속)
- `YamlValidateError` — JSON Schema 검증 오류 (`ValueError` 상속)
- `YamlEditError` — 제자리 편집 오류 (`ValueError` 상속)
- `YamlPathError` — YAML 경로 오류 (`ValueError` 상속)
- `YamlDocumentError` — 오래된 `Node` 접근 오류 (`Exception` 상속)
- `YamlDuplicateKeyError` — 중복 매핑 키 오류 (`ValueError` 상속)
- `YamlMaxDepthError` — 최대 중첩 깊이 초과 (`ValueError` 상속)
- `YamlTagError` — 태그 핸들러 오류 (`ValueError` 상속)
- `YamlTagSkip` — 노드를 다음 핸들러로 넘기는 제어 흐름 센티널 (`YamlTagError` 상속)

`Document.validate()`는 이 계열 안에서 답합니다. 규칙 평가는 `jsonschema`에 위임되는데 여기의
무엇도 그 패키지를 설치하지 않습니다 — 패키지는 `typing-extensions`에만 의존하고 extras는
`cli`, `pydantic`, `settings`입니다 — 따라서 검증 전에 `pip install jsonschema`를 실행하세요.
import 가능한 평가 엔진이 없으면 호출은 그 설치 경로를 밝히고 import 오류를 실은
`YamlValidateError`를 발생시킵니다. 스키마가 통과시켰을 문서에서도 마찬가지입니다. 텍스트로
주어진 `schema`는 이 패키지 자신의 길로, 평가 전에 `json.loads`로 읽히고 JSON이 아닌 텍스트는
`YamlValidateError`(`schema text must be JSON (…); pass the schema as a dict if it is not JSON`)로
거부되므로 YAML 철자도 계열 안에 머뭅니다. 평가 엔진이 배포물에 없는 것은 알려진 경계이며
사용자 문서로는 [빠른 시작](../quick-start.md)과
[사용자 정의 스키마](../guides/custom-schema.md)에 적었습니다.

자세한 내용은 [예외](exceptions.md) 페이지를 참조하세요.

## :material-information: 버전

```python
__version__ = "0.20.2"
```

## 자동 생성 API 참조

아래 내용은 `mkdocstrings`가 라이브러리 자체 docstring과 생성된 형식 stub에서 그려 낸 것이므로, 서명은 코드에서 온 것이지 손으로 옮긴 것이 아닙니다.

::: pyrs_yaml
    options:
      members:
        - parse
        - parse_file
        - parse_all_docs
        - parse_stream
        - safe_load
        - safe_loads
        - safe_dump
        - dump_file
        - from_dict
        - from_json
        - from_jsonc
        - from_json5
        - from_toml
        - from_csv
        - from_xml
        - load_json
        - load_jsonc
        - load_json5
        - load_json_lines
        - load_toml
        - load_csv
        - load_xml
        - load_ini
        - to_ini
        - to_toml
        - to_csv
        - to_xml
        - read_markdown
        - read_markdown_str
        - register_tag
        - remove_tag
        - clear_tag_handlers
        - register_type
        - remove_type
        - clear_type_handlers
        - register_schema
        - list_schemas
        - load_schema
        - compliance_report
        - validate_custom_types
        - CustomType
        - JsonLines
        - YamlStream
        - detect_language
        - get_language
        - set_language
        - list_languages
        - negotiate_language
        - discover_plugins
        - get_plugin
        - list_plugins
        - get_discovery_errors
      show_submodules: false
