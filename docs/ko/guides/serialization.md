---
title: 직렬화
description: Python 객체와 YamlDocument 인스턴스를 YAML 문자열로 변환 — 기본 직렬화, 순환 보존
tags:
  - docs
status: new
---

Python 객체와 `YamlDocument` 인스턴스를 YAML 문자열로 변환합니다.

## 기본 직렬화

### `YamlDocument.to_yaml()`

```python title="to_yaml()"
doc = pyrs_yaml.parse("key: value")
yaml_str = doc.to_yaml()  # (1)!
print(yaml_str)  # key: value\n
```

1. `to_yaml()`는 모든 주석, 앵커, 서식을 보존하며 직렬화합니다.

#### `YamlDocument.to_yaml_with_options()`

```python title="to_yaml_with_options()"
doc = pyrs_yaml.parse("key: value")

# 사용자 정의 들여쓰기와 문서 마커
yaml_str = doc.to_yaml_with_options(
    indent_size=4,  # 들여쓰기 레벨당 4 공백
    explicit_start=True,  # 시작에 "---" 추가
    explicit_end=True,  # 끝에 "..." 추가
    sort_keys=True,  # 키를 알파벳 순으로 정렬
)
```

주석이 자기 줄에 실리지 못하고 바로 위가 `&a` / `!tag` 헤더 줄일 때 `note_placement`가 자리를 결정합니다:

```python title="note_placement"
yaml_str = doc.to_yaml_with_options(note_placement="note_first")  # 기본값: 헤더 위에
yaml_str = doc.to_yaml_with_options(note_placement="header_first")  # 헤더와 본문 사이 빈자리에
```

`note_first`가 기본값인 이유는 읽기도 이미 그 자리에 두기 때문이며, 그래서 첫 출력이 곧 고정점입니다. `header_first`는 이 플래그가 생기기 전에 작성자가 택한 자리이고, 그 형태에서는 고정점이 아닙니다 — 다시 읽으면 주석이 올라갑니다. 다른 값은 조용히 기본값으로 취급하지 않고 `YamlSerializeError`로 거부합니다.

#### PyYAML 호환 직렬화

```python title="PyYAML 호환 직렬화"
# dict를 YAML 문자열로 변환
yaml_str = pyrs_yaml.safe_dump({"database": {"host": "localhost", "port": 5432}})

# safe_dumps (별칭)도 사용 가능
yaml_str = pyrs_yaml.safe_dumps({"key": "value"})
```

## Python 객체를 YAML로 변환

### `from_dict()`

```python title="from_dict()"
yaml_str = pyrs_yaml.from_dict({"name": "Alice", "age": 30, "tags": ["admin", "user"]})
```

#### `from_json()`

```python title="from_json()"
yaml_str = pyrs_yaml.from_json('{"key": "value"}')
```

#### `dump_file()`

```python title="dump_file()"
# Python 객체를 직접 YAML 파일에 쓰기
pyrs_yaml.dump_file({"config": {"debug": True, "log_level": "info"}}, "output.yaml")
```

## 출력 형식

pyrs-yaml는 여러 대상으로 직렬화할 수 있습니다.

=== "문자열"

    ```python title="YAML 문자열"
    yaml_str = pyrs_yaml.safe_dump({"key": "value"})
    ```

=== "파일"

    ```python title="YAML 파일"
    pyrs_yaml.dump_file({"key": "value"}, "output.yaml")
    ```

=== "문서"

    ```python title="YamlDocument"
    doc = pyrs_yaml.parse("key: value")
    yaml_str = doc.to_yaml()
    ```

## 지원되는 입력 타입

| Python 타입 | YAML 출력 |
|------------|----------|
| :material-language-python: `dict` | YAML 매핑 |
| :material-format-list-numbered: `list` | YAML 시퀀스 |
| :material-format-text: `str` | Plain 또는 따옴표 스칼라 |
| :material-numeric: `int` | Plain 정수 |
| :material-decimal: `float` | Plain 부동소수점 |
| :material-toggle-switch: `bool` | `true` / `false` |
| :material-null: `None` | `null` |

## 순환 보존

```python title="순환 보존"
# 핵심 장점: 포맷이 보존됨
original = """
# 서버 설정
server:
  host: 0.0.0.0
  port: 8080  # 메인 포트

database: &db
  host: localhost

api:
  <<: *db
"""

# parse()는 기본적으로 병합 키를 해석한다; 이 예에서는 `<<: *db`를 그대로 유지한다
doc = pyrs_yaml.parse(original, resolve_merges=False)
output = doc.to_yaml()

# 주석, 앵커, 병합 키가 보존됨
assert "# 서버 설정" in output
assert "&db" in output
assert "<<: *db" in output
```

---

### 참고 항목

- [YAML 파싱](parsing.md) — 문자열, 파일, 여러 문서 파싱
- [라운드트립](round-trip.md) — 주석과 앵커 보존
- [PyYAML 호환](pyyaml-compat.md) — 직접 교체 가능한 API
