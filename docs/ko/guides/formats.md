---
title: TOML, JSON, CSV/TSV, INI 형식
lang: ko-KR
description: pyrs-yaml로 TOML·JSON·CSV/TSV·INI를 주고받되 편집 가능한 표현은 YAML 하나로 유지하는 가이드.
tags:
  - docs
status: new
---

TOML·JSON·CSV/TSV·INI 읽기/쓰기 — 허브는 YAML.

## 허브-스포크 모델

pyrs-yaml은 여러 설정 형식을 지원하지만, **편집 가능한 표현은 YAML뿐**입니다.
라운드트립 편집(주석·앵커·제자리 splice)은 YAML 전용이고, 교환 형식은
입출력 변환을 담당합니다:

```text
load_toml / load_ini / load_csv / JSON 텍스트 ──▶ 값과 YAML ──▶ parse() / edit() / dump
to_toml  ◀── YAML 텍스트 ◀──────────────────────────────┘
```

## JSON: 이미 네이티브

YAML 1.2는 JSON의 상위 집합이므로 모든 JSON 문서는 YAML을 받는 곳이라면
어디서나 그대로 로드됩니다. 별도 API가 필요 없습니다:

```python title="JSON 입력"
import pyrs_yaml

data = pyrs_yaml.safe_load('{"a": [1, 2], "b": true}')
# {'a': [1, 2], 'b': True}
```

전용 `json` 스키마([사용자 정의 스키마](custom-schema.md) 참조)는 스칼라
해석을 JSON 호환 규칙으로 제한하고, `from_json`과 CLI `to-json`이 명시적
변환을 제공합니다.

### 행 구분 JSON: `load_json_lines` { #json-lines }

`.jsonl` / NDJSON 파일은 JSON 문서 하나가 아니므로, 문서 하나를 인수로
받는 곳에서는 어디도 그것을 읽지 않습니다 — 기록 두 개짜리 파일에
`load_json`을 쓰면 둘째 줄을 뒤에 남는 문자로 거부합니다. 읽는 경로는
`load_json_lines`이고, `__next__`마다 문서 하나를 해결하는 `JsonLines`
반복자를 돌려주므로 한 번에 한 줄만 살아 있습니다:

```python title="JSON Lines"
import pyrs_yaml

records = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n')
next(records)  # {'a': 1}
list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n'))
# [{'a': 1}, {'b': 2}]
```

각 값은 그 줄에 대해 `load_json`이 돌려주는 것과 같고, 스트림은 엔진의
계약을 지킵니다 — 형식이 정의하지 않는 줄은 전체 입력 속 자기 위치를 밝힌
`YamlParseError`를 발생시키고 커서는 움직이지 않으므로, 다시 물으면 다음
기록이 아니라 같은 기록을 보고합니다.

```python title="거부된 줄이 하는 말"
list(pyrs_yaml.load_json_lines('{"a": 1}\n\n'))
# pyrs_yaml.YamlParseError: a blank line carries no document in
# a line-delimited JSON stream at line 2 column 1

next(pyrs_yaml.load_json_lines("// note\n"))
# pyrs_yaml.YamlParseError: expected a JSON value at line 1 column 1

next(pyrs_yaml.load_json_lines('{"a": 1,\n'))
# pyrs_yaml.YamlParseError: expected a quoted object key at line 1 column 9
```

빈 줄은 어느 자리에 있든 거부됩니다 — 파일 끝에 남는 추가 한 줄도
포함합니다. `{"a": 1}\n\n`에 `[]`로 답하는 스트림은 저자가 어느 줄을
버리려 했는지 추측하는 것이기 때문입니다. 한 줄에 완성된 값 하나가
있으면 필요하고 충분합니다: 구분자도 없고, 꼬리 쉼표도 없고, 줄마다 문서
하나입니다.

## TOML

JSON 변환 가계와 같은 형태의 함수 셋:

```python title="TOML 입출력"
import pyrs_yaml

# TOML 텍스트 -> Python 값(중간 문서 없는 고속 경로)
config = pyrs_yaml.load_toml('s = "true"\nn = 42\n')
# {'s': 'true', 'n': 42}   <- TOML 문자열은 재해석되지 않음: "true"는 문자열 유지

# TOML 텍스트 -> YAML 텍스트(이후 일반 편집 가능)
yaml_text = pyrs_yaml.from_toml('title = "app"\nport = 8080\n')
# 'title: "app"\nport: 8080\n'

# YAML 텍스트 -> TOML 텍스트
toml_text = pyrs_yaml.to_toml("name: app\ncount: 3\nnested:\n  a: 1\n  b: two\n")
# 'name = "app"\ncount = 3\nnested = { a = 1, b = "two" }\n'
```

!!! note "날짜/시각"

    TOML datetime은 내장 `!!timestamp` 플러그인을 거쳐 진짜
    `datetime.datetime` 객체가 됩니다:

    ```python
    pyrs_yaml.load_toml("when = 2026-01-02T03:04:05Z\n")
    # {'when': datetime.datetime(2026, 1, 2, 3, 4, 5, tzinfo=datetime.timezone.utc)}
    ```

### `to_toml`이 거부하는 것

TOML로 표현할 수 없는 YAML 구조는 데이터를 몰래 잃는 대신 안정적인
메시지의 `ValueError`를 던집니다:

- null 값(TOML에는 null이 없음)
- 테이블이 아닌 문서(루트가 스칼라나 배열)
- 앵커 / 별칭, 그리고 `!!timestamp` 이외의 태그
- 비스칼라 맵 키

## CSV / TSV

문서가 아니라 표입니다. 헤더 행이 열 이름을 정하고, 각 데이터 레코드는 매핑이
됩니다. 셀은 YAML 코어 스키마로 유형이 정해져 `42`는 정수, `true`는 불리언이
됩니다. 다만 전달되는 것은 언제나 셀의 **원문**이므로 CSV → YAML → CSV 왕복은
각 셀의 원문을 보존합니다. 바이트 단위 일치는 **정규 표기 부분 집합**에서만
성립합니다(아래 동작 설명 참조): 전체가 빈 레코드는 재판독 시 건너뛰어지므로
한 번의 텍스트 등식은 전역 계약이 아니며, 파이프라인은 한 번의 정규화 후에
고정점에 수렴합니다:

```python title="CSV 입력"
import pyrs_yaml

table = pyrs_yaml.load_csv("name,port\nweb-1,8080\n")
# [{'name': 'web-1', 'port': 8080}]

yaml_text = pyrs_yaml.from_csv("name,port\nweb-1,8080\n")
# - name: web-1\n  port: 8080\n
```

동작 요점:

- 구분자는 기본이 `,`, TSV는 `\t`이며 `;`와 `|`도 받습니다(Python 쪽은
  `delimiter=`, `pyq`는 `--input csv|tsv`);
- 따옴표는 RFC 4180을 따릅니다 — 따옴표 안에는 구분자와 줄바꿈이 들어갈 수
  있고 `""`는 따옴표 하나를 뜻합니다;
- 맨 앞의 UTF-8 BOM은 제거되고 CRLF와 LF를 모두 받습니다;
- 빈 셀은 null이며, 앞자리가 0인 셀은 철자를 그대로 유지합니다(`007`은 `007`
  그대로) 정수로 해석됩니다;
- 엔진 자체 왕복은 **정규 표기 부분 집합에서만** 바이트 단위로 동일합니다 — CRLF 파일은
  입력에서 읽은 줄 바꿈으로 되돌려 쓰고, 앞의 BOM은 비교 전에 제거합니다. YAML
  **텍스트**를 거치면 세 가지가 정규화됩니다 — CRLF는 LF가 되고, BOM은 제거되어
  되돌려 쓰이지 않으며, 빈 셀과 `null`로 적힌 셀은 같은 문서가 됩니다
  (YAML의 null 표기는 한 종류뿐이라). **행 전체**가 빈 레코드는 재판독 시
  건너뛰어지므로 한 번의 텍스트 등식은 전역 계약이 아니며, 파이프라인은
  한 번의 정규화 후에 고정점에 수렴합니다;
- 여기서 따옴표는 구문이지 타입 선언이 아닙니다. `"true"`로 적힌 셀은 불리언으로 추론되므로
  따옴표는 텍스트 경유로 보존되지 않습니다. 모든 셀을 문자열로 유지하려면 `--no-infer`
  (또는 `infer=False`)를 사용하세요. 숫자나 날짜처럼 보이는 문자열도 마찬가지입니다;
- 헤더와 열 수가 다른 행, 같은 열 이름이 겹친 헤더는 **위치를 붙여 거부**되며
  조용히 채우거나 고치지 않습니다;
- TSV는 탭 구분으로 바꾼 같은 엔진이지 별도 형식이 아닙니다.

쓰기 역시 같은 방향이며 CSV가 담을 수 없는 것은 거부합니다 — 셀 안의 중첩
매핑은 CSV로 표현할 자리가 없습니다:

```python title="YAML에서 CSV로"
import pyrs_yaml

csv_text = pyrs_yaml.to_csv("- name: web-1\n  port: 8080\n")
# name,port\nweb-1,8080\n
```

## XML

양방향입니다. XML을 YAML로 변환하고 `to_xml`로 편집된 허브를 다시 쓸 수 있습니다.
요소, 속성, 주석, 처리 명령, 문자 데이터는 유지되고 XML 선언, BOM, CDATA 구분자,
엔티티 표기, 자기 닫힘 형식, 속성 인용 부호 스타일, 속성 간 공백은 정규화됩니다.
따라서 약속은 트리 수준의 고정점이며 바이트 단위 일치가 아닙니다.

```python title="XML 입력"
import pyrs_yaml

values = pyrs_yaml.load_xml('<root id="7"><name>Ada</name></root>')
# {'root': {'+@id': '7', 'name': 'Ada'}}

yaml_text = pyrs_yaml.from_xml("<root><item>a</item><item>b</item></root>")
# root:\n  item:\n    - a\n    - b\n

xml_text = pyrs_yaml.to_xml(yaml_text)
# <root><item>a</item><item>b</item></root>
```

동작 메모:

- 예약 키는 `+` 접두사를 씁니다: `+@attr`, `+content`, 주석은 `+c_<n>`,
  처리 명령은 `+p_<n>`. 속성이 없는 텍스트 전용 요소는 그대로 스칼라입니다.
- `007`, `true`, `null` 같은 문자 데이터는 문자열로 남아 YAML 허브를 지나도
  유형이 몰래 바뀌지 않습니다.
- DTD, `<!ENTITY`, 선언되지 않은 `&name;` 는 안정적인 `E-XML-*` 코드로 거부됩니다.
  엔티티 확장도 외부 참조도 없습니다.
- `comments=False` / `pi=False` (CLI에서는 `--no-comments` / `--no-pi`)로 해당 부분을
  버릴 수 있습니다.
- CLI는 `pyq from-xml`로 읽고 `pyq to-xml`로 허브를 다시 씁니다.
- 쓸 수 없는 형태는 `xml-serialize-error`의 `E-XML-015`..`E-XML-018`로 거부되고,
  읽기 거부는 그대로 `xml-parse-error`를 씁니다.
- 왕복은 트리 수준(`R(W(t)) == C(t)`, N1–N8)과 텍스트 수준 고정점
  (`W(R(W(R(x)))) == W(R(x))`)이며 바이트 단위가 아닙니다.

## INI

INI는 이제 양방향입니다. `pyrs-ini`가 `ini_to_node` 엔진으로 읽고
`to_ini(yaml)`(CLI는 `pyq to-ini`)로 YAML 허브를 결정론적 정규 표기로 다시 씁니다.
INI에는 공식 문법이 없으므로 이 표기는 표준이 아니라 관례입니다:

```python title="INI 입력"
import pyrs_yaml

config = pyrs_yaml.load_ini("[server]\nHost = 127.0.0.1\nPort = 8080\n")
# {'server': {'Host': '127.0.0.1', 'Port': '8080'}}
```

```python title="YAML 허브에서 INI로"
import pyrs_yaml

yaml_text = "server:\n  Host: 127.0.0.1\n  Port: '8080'\n"
ini_text = pyrs_yaml.to_ini(yaml_text)
# '[server]\nHost = 127.0.0.1\nPort = 8080\n'
```

동작 메모:

- 키 대소문자는 보존됩니다(`host`가 아니라 `Host`); 읽기 시 섹션, `;`/`#` 주석,
  여러 줄 값은 엄격 모드의 `configparser.RawConfigParser` 의미론을 따릅니다 —
  중복 키나 섹션 헤더 누락은 `ValueError`를 발생시킵니다;
- 모든 값은 문자열입니다. 타입이 필요하면 직접 변환하거나 YAML을 거치세요;
- CLI는 `pyq from-ini`로 읽고 `pyq to-ini`로 허브를 다시 씁니다;
- 쓸 수 없는 형태(매핑이 아닌 루트, 시퀀스, 줄바꿈을 포함한 키나 값)는
  `ini-serialize-error`의 `E-INI-001`..`E-INI-004`로 거부됩니다;
- 바이트 단위 왕복은 명시적으로 **보장하지 않습니다**: 주석 줄 전체, `=` 또는 `:`의
  선택과 임의의 주변 공백, 들여쓴 연속 줄, 빈 값과 후행 공백, CRLF 줄 끝,
  `[DEFAULT]` 섹션, reader 버전에 묶인 줄 끝 주석은 모두 같은 트리로 정규화되므로
  writer는 원래 바이트를 복원할 수 없습니다. UTF-8 BOM과 따옴표로 감싼 값은 반례가
  아닙니다 — BOM은 허용 범위 밖이고 따옴표는 데이터입니다;
- 왕복은 트리 수준(`R(W(t)) == C_R(t)`, 닫힌 N1–N6)과 텍스트 수준 고정점
  (`W(R(W(R(x)))) == W(R(x))`)이며 바이트 단위가 아닙니다. 들여쓴 연속 줄(규칙 A3)은
  닫힌 범위 밖입니다 — 표준 라이브러리 reader는 받아들이지만 writer가 사용하는
  Rust `ini_to_node` reader는 받아들이지 않습니다;
- `[DEFAULT]` 섹션이 있으면 Python `load_ini`는 상속된 키를 각 섹션에 추가해 읽습니다.
  이는 Python 측 C1 약속이 **아닙니다**: C1은 상속하지 않는 Rust `ini_to_node` 트리에
  대해 정의됩니다.

```python title="INI에서 YAML로"
import pyrs_yaml

yaml_text = pyrs_yaml.safe_dump(pyrs_yaml.load_ini("[s]\nport = 8080\n"))
# s:\n  port: '8080'\n
```

## 관련 문서

- [사용자 정의 스키마](custom-schema.md) — `json` 스칼라 해석 스키마
- [명령줄 인터페이스](cli.md) — `to-json` / `from-json` / `to-csv` / `from-csv` 하위 명령
- [라운드트립 보존](round-trip.md) — YAML이 편집 허브인 이유
