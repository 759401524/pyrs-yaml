---
title: YAML 파싱
lang: ko-KR
description: pyrs-yaml로 YAML을 파싱하는 모든 방법 — 기본 파싱, PyYAML 호환 파싱, 입력 타입, 오류 처리
tags:
  - docs
status: new
---

이 가이드는 pyrs-yaml로 YAML를 파싱하는 모든 방법을 설명합니다.

## 기본 파싱

### YAML 문자열 파싱

```python title="문자열 파싱"
import pyrs_yaml

doc = pyrs_yaml.parse("key: value")  # (1)!
print(doc.get("key"))  # value
```

1. `parse()`는 [`YamlDocument`](../api/yaml-document.md)를 반환하며 주석, 앵커, 서식을 보존합니다.

#### 옵션 파싱

```python title="옵션 파싱"
# 병합 키 해석 비활성화 (<<: *alias를 그대로 유지)
doc = pyrs_yaml.parse(yaml_text, resolve_merges=False)
```

#### YAML 파일 파싱

```python title="파일 파싱"
doc = pyrs_yaml.parse_file("config.yaml")
print(doc.get("name"))
```

#### 여러 문서 파싱

```python title="여러 문서 파싱"
# --- 구분자로 분리된 YAML
yaml_text = """
---
name: first
---
name: second
"""

docs = pyrs_yaml.parse_all_docs(yaml_text)
print(len(docs))  # 2
print(docs[0].get("name"))  # first
print(docs[1].get("name"))  # second
```

!!! note "한 번의 호출은 문서 하나"
    `parse`, `parse_file`, `safe_load`는 문서 하나만 읽습니다. 두 번째 문서가 포함된 입력은
    `multi-document-input`으로 시작하는 `YamlParseError`로 거부되고, 그 문서가 시작되는
    위치가 메시지에 담깁니다. 이전에는 스트림 안의 하나를 반환하고 나머지를 버렸습니다.
    즉 `a: 1\n---\nb: 2`는 `b: 2`를, `a: 1\n---`는 `null`을 반환했습니다. 스트림 전체를
    읽으려면 `parse_all_docs`와 `safe_loads`를, 이벤트를 읽으려면 `parse_stream`을 사용합니다.
    PyYAML과 ruamel.yaml도 같은 단일 문서 호출에서는 이 입력을 거부합니다. 앞의 `---`,
    뒤의 `...`, `%YAML` 지시문은 각각 여전히 문서 하나로 읽힙니다.

## PyYAML 호환 파싱

!!! tip "PyYAML 호환 파싱"
    `safe_load()` / `safe_loads()`는 PyYAML과 동일한 API로 네이티브 Python 타입을 반환합니다.

```python title="PyYAML 호환 파싱"
# 네이티브 Python 타입을 반환 (dict, list, str, int 등)
data = pyrs_yaml.safe_load("key: value")
print(data)  # {'key': 'value'}

# 여러 문서
docs = pyrs_yaml.safe_loads("a: 1\n---\nb: 2")
print(len(docs))  # 2
```

## 지원되는 입력 타입

pyrs-yaml는 세 가지 입력 형태를 지원합니다.

- :material-language-python: **`str`** — 표준 YAML 문자열
- :material-binary: **`bytes`** — 유효한 UTF-8 인코딩 바이트
- :material-format-list-bulleted: **`str` BOM 포함** — 올바르게 처리됨

=== "str"

    ```python title="str 입력"
    doc = pyrs_yaml.parse("key: value")
    ```

=== "bytes"

    ```python title="bytes 입력"
    doc = pyrs_yaml.parse(b"key: value")
    ```

## 오류 처리

```python title="오류 처리"
try:
    doc = pyrs_yaml.parse("invalid: yaml: [")
except pyrs_yaml.YamlParseError as e:
    print(f"파싱 오류: {e}")
```

## 지원되는 데이터 타입

pyrs-yaml는 모든 YAML 1.2 스칼라 타입을 올바르게 파싱합니다.

| 타입 | 예시 | Python 타입 |
|------|------|------------|
| :material-format-text: 문자열 | `hello` | `str` |
| :material-numeric: 정수 | `42`, `0x1A`, `0o77` | `int` |
| :material-decimal: 부동소수점 | `3.14`, `1.23e-4` | `float` |
| :material-toggle-switch: 부울 | `true`, `false` | `bool` |
| :material-null: 널 | `null`, `~` | `None` |
| :material-infinity: 무한대 | `.inf`, `-.inf` | `float` |
| :material-alphabetical: NaN | `.nan` | `float` |

---

### 참고 항목

- [직렬화](serialization.md) — 문서를 YAML 문자열로 변환
- [제자리 편집](editing.md) — 서식을 잃지 않고 편집
- [사용자 정의 스키마](custom-schema.md) — 사용자 정의 타입 해석 규칙 정의
