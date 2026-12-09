---
title: 커맨드라인 인터페이스
lang: ko-KR
description: pyrs-yaml CLI를 사용해 터미널에서 YAML 파일을 라운드트립 충실도로 포맷, 쿼리, 편집, 검증, 변환합니다.
tags:
  - docs
status: new
---

## 커맨드라인 인터페이스

pyrs-yaml은 선택적 커맨드라인 도구 `pyrs-yaml`을 제공합니다. 라이브러리의 핵심 기능——라운드트립 포매팅, JSONPath 쿼리, 제자리 편집, 스키마 검증, 형식 변환——을 터미널에서 바로 사용할 수 있습니다.

!!! note "요구 사항"
    CLI에는 선택적 `cli` extra와 **Python >= 3.10**이 필요합니다. 라이브러리 자체는 계속해서 이전 인터프리터를 지원합니다.

### 설치

=== "pip"

    ```bash
    pip install "pyrs-yaml[cli]"
    ```

=== "uv"

    ```bash
    uv add --optional cli pyrs-yaml
    ```

설치 확인:

```bash
pyrs-yaml --version
```

### 명령 개요

| 명령 | 용도 |
|------|------|
| [`fmt`](#cmd-fmt) | 주석·앵커·순서를 보존하며 재포매팅 |
| [`get`](#cmd-get) | JSONPath 표현식으로 값 조회 |
| [`set`](#cmd-edit) | 경로 위치의 값 설정 |
| [`delete`](#cmd-edit) | 경로 위치의 노드 삭제 |
| [`rename`](#cmd-edit) | 매핑 키 이름 변경 |
| [`sort-keys`](#cmd-edit) | 경로 위치의 매핑 키 정렬 |
| [`move`](#cmd-edit) | 서브트리를 다른 기존 경로로 이동 |
| [`frontmatter`](#cmd-frontmatter) | Markdown 프론트매터를 YAML로 추출 |
| [`validate`](#cmd-validate) | 스키마 기준으로 YAML 검증 |
| [`to-json`](#cmd-convert) | YAML → JSON 변환 |
| [`from-json`](#cmd-convert) | JSON → YAML 변환 |
| [`compliance`](#cmd-compliance) | YAML Test Suite 준수율 리포트 |

파일 인수가 `-`이거나 생략되면 **stdin**에서 읽고, `-o/--output` 또는 `-i/--inplace`가 없는 한 결과는 **stdout**에 출력됩니다. 스트림 입력은 [`-A/--all-docs`](#multi-doc)으로 처리합니다.

YAML을 읽는 모든 하위 명령은 `--duplicate-keys`를 받습니다 — `fmt`, `get`, `set`, `delete`, `rename`, `sort-keys`, `move`, `validate`, `to-json`, `to-toml`, `to-jsonc`, `to-json5`. 이는 하나의 매핑에 YAML이 같은 키로 세는 키가 둘 있을 때 읽는 쪽의 답입니다: `as_is`(기본값), `error`, `last_wins`, `first_wins` 중 하나. 넷 밖의 값은 stderr에서 네 값을 밝히며 종료 코드 `1`로 거부되고, `as_is`나 `error`에서 중복을 읽기를 거부하는 것은 `YamlDuplicateKeyError`입니다.

```bash
$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys last_wins    # 나중 쌍이 우선합니다
2

$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys first_wins   # 앞선 쌍이 우선합니다
1

$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys newest       # 넷 중 하나가 아님
error: unknown duplicate_keys "newest"; expected as_is, error, last_wins or first_wins
```

여기서 `twins.yaml`은 일반 중복 `a: 1` / `a: 2`를 담고, `as_is`나 `error`로 읽는 것은 위에서 밝힌 거부입니다. `last_wins`는 라이브러리의 `allow_duplicate_keys=True`가 뜻하는 바이고, `as_is`가 신원 등급마다 무엇에 답하는지는 [중복 키](../features.md)를 참고하세요.

### 포매팅(`fmt`) { #cmd-fmt }

`fmt`는 라운드트립 AST를 통해 문서를 다시 직렬화합니다——주석, 앵커, 키 순서, 스타일이 모두 유지됩니다:

```bash
$ echo "a:    1 # keep me" | pyrs-yaml fmt -
a: 1  # keep me
```

주요 옵션:

```bash
pyrs-yaml fmt config.yaml --indent 4        # 4칸 들여쓰기
pyrs-yaml fmt config.yaml --inplace         # 파일 제자리 재작성 (-i)
pyrs-yaml fmt config.yaml -o formatted.yaml # 다른 파일에 출력
```

### 쿼리(`get`) { #cmd-get }

`get`은 [JSONPath](editing.md) 스타일 표현식을 평가하고 일치하는 각 노드를 출력합니다:

```bash
$ pyrs-yaml get deploy.yaml '$.servers[0].host'
db.example.com

$ pyrs-yaml get deploy.yaml '$..name' --format text   # 깊이 탐색
web
db

$ pyrs-yaml get deploy.yaml '$.servers[*]'            # 서브트리는 YAML로 출력 (기본값)
```

`--format/-f`로 출력 형식을 지정합니다: `yaml`(기본값), `json`, `text`(스칼라 값 그대로).

### 편집(`set`, `delete`, `rename`) { #cmd-edit }

편집 명령의 경로는 정확히 하나의 노드를 가리켜야 합니다(와일드카드 불가):

```bash
# VALUE는 YAML로 파싱됩니다——숫자, 불리언, 중첩 구조도 그대로 사용할 수 있습니다
pyrs-yaml set config.yaml "$.retries" 5
pyrs-yaml set config.yaml "$.tags" '[a, b]'
pyrs-yaml set config.yaml "$.token" '12345' --string          # 문자열로 강제
pyrs-yaml set config.yaml "$.a.b.c" new --create-missing      # 부모 자동 생성

pyrs-yaml delete config.yaml "$.legacy_key"
pyrs-yaml rename config.yaml "$.old_name" new_name

pyrs-yaml set config.yaml "$.port" 8080 --inplace             # 파일 제자리 수정

pyrs-yaml sort-keys config.yaml                               # 루트 매핑 키 정렬
pyrs-yaml sort-keys config.yaml "$.meta"                      # 중첩된 매핑 하나 정렬
pyrs-yaml move deploy.yaml "$.staging" "$.environments.dev"   # 서브트리 이동
```

편집 시 주변 메타데이터는 보존됩니다——편집한 노드 위나 행 내부의 주석은 그대로 남습니다.

"경로는 정확히 하나의 노드"는 *쌍* 하나를 뜻하고, 문서에는 같은 키를 적는 두 쌍이 들어 있을 수 있습니다 — 읽기가 남기는 태그나 앵커로만 구별됩니다. 무엇을 할지 묻는 명령은 `delete`입니다: `--on-duplicate`은 `one`(기본값, 경로가 해결하는 쌍), `all`(그 키가 답할 수 있는 모든 쌍, 그래서 출력에서도 그 이름이 사라집니다), `error`(둘 이상 남아 있는 동안 거부) 중 하나를 받습니다.

```bash
$ cat dup.yaml
a: 1
!!str a: 2
b: 3

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate all
b: 3

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate error
error: cannot delete '$.a': edit failed: duplicate-key-target

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate both
error: cannot delete '$.a': edit failed: unknown on_duplicate "both"; expected one, all or error
```

키마다 쌍이 하나인 문서에서 `--on-duplicate error`는 no-op입니다 — 중복이 실제로 남아 있을 때만 거부가 발생합니다. `set`, `rename`, `sort-keys`, `move`는 `one` 동작을 유지하고 그런 플래그를 받지 않습니다.

참고:

- 부모가 존재하면 `set`는 `--create-missing` 없이도 경로의 최종 키를 추가합니다. 이 플래그는 **중간** 키가 누락된 경우에만 필요합니다.
- `sort-keys`는 `path`의 매핑(기본값: 루트) 키만 정렬하며 재귀적이지 않습니다.
- `move`의 대상은 이미 존재해야 하며 그 값이 이동된 서브트리로 대체됩니다. 양쪽 모두 와일드카드를 허용하지 않습니다.

### 검증(`validate`) { #cmd-validate }

`validate`는 JSON Schema 파일을 기준으로 문서를 검사합니다. `--schema`는 `--schema-file`의 별칭이며, 둘 다 주지 않으면 구문 검사만 수행합니다:

```bash
pyrs-yaml validate app.yaml --schema-file schema.json
pyrs-yaml validate app.yaml --schema schema.json        # 동일한 매개변수
```

평가는 Python의 `jsonschema`에 위임되므로 파일은 표준 JSON Schema 문서입니다:

```json
{
  "type": "object",
  "properties": {"port": {"type": "integer"}},
  "required": ["port"]
}
```

성공 시 조용히 종료 코드 `0`으로 끝나고, 실패 시 참조 엔진의 메시지를 stderr에 출력하고 종료 코드 `1`로 끝납니다——CI에서 활용하기 좋습니다. 측정 결과: 통과하는 문서는 두 스트림 어느 쪽에도 아무것도 쓰지 않고 `0`으로 끝나고, 스키마가 거부하는 문서는 stderr에 `error: 'port' is a required property`를 출력하고 `1`로 끝나며, 파싱되지 않는 문서는 같은 종료 코드로 `error: YAML parse error: mapping values are not allowed in this context at char 4 line 1 column 5`를 출력합니다.

JSON이 아닌 스키마 파일 — 읽는 사람이 집어드는 YAML 철자 — 은 텍스트를 읽는 시점에 거부되고, 그 거부는 `YamlValidateError`이므로 명령은 `error: schema text must be JSON (Expecting value: line 1 column 1 (char 0)); pass the schema as a dict if it is not JSON`을 출력하고 `1`로 끝납니다(콘솔 스크립트로 측정: stderr는 이 한 줄, stdout은 빈 채로 남습니다).

JSON인 스키마는 여전히 평가 엔진에 의존합니다 — 평가가 Python의 `jsonschema`에 위임되는데 이 프로젝트가 배포하는 무엇도 그 패키지를 설치하지 않기 때문입니다; 기본 의존성은 `typing-extensions` 하나이고 extras는 `cli`, `pydantic`, `settings`입니다. 그런 설치에서는 명령이 `error: JSON Schema evaluation needs the jsonschema package, which this distribution does not install; install it with pip install jsonschema (…)`를 출력하고 `1`로 끝납니다; 거부는 `YamlValidateError`이므로 다른 실패와 같은 `except YamlValidateError` 절로 나갑니다. 이 줄은 이 개발 venv에 평가 엔진이 설치되어 있어서, 테스트 스위트가 쓰는 재현인 `sys.modules["jsonschema"] = None`로 프로세스 안에서 측정했습니다 — 그때 괄호 안의 import 세부는 `import of jsonschema halted; None in sys.modules`로 읽힙니다. [예외 — YamlValidateError](../api/exceptions.md#yamlvalidateerror)를 참고하세요.

스칼라 해석용 스키마와 `Document.validate()` API는 [사용자 정의 스키마](custom-schema.md)를 참고하세요.

### 변환(`to-json`, `from-json`) { #cmd-convert }

양방향 명령 모두 파이프라인과 자연스럽게 조합됩니다:

```bash
$ pyrs-yaml to-json config.yaml
{
  "b": {
    "c": 2
  }
}

$ echo '{"name": "x"}' | pyrs-yaml from-json -
name: x
```

### 다중 문서 스트림 { #multi-doc }

`-A/--all-docs`를 붙이면 첫 문서만이 아니라 `---`로 구분된 전체 문서 스트림을 입력으로 처리합니다:

```bash
pyrs-yaml fmt stream.yaml -A                              # 모든 문서 재포매팅
pyrs-yaml get stream.yaml '$..name' --format text -A      # 문서 전역 쿼리
pyrs-yaml to-json stream.yaml -A                          # 문서의 JSON 배열 출력
pyrs-yaml set stream.yaml "$.retries" 5 -A                # 모든 문서 편집
pyrs-yaml move stream.yaml "$.src" "$.nested" -A          # 경로가 해결되는 문서에서 이동
pyrs-yaml validate stream.yaml --schema-file s.yaml -A    # 실패 시 "document N" 보고
```

지원 명령: `fmt`, `get`, `set`, `delete`, `rename`, `sort-keys`, `move`, `validate`, `to-json`. 출력은 표준 `---` 구분자로 연결됩니다. 편집 명령은 경로가 해석되는 각 문서에 적용되며, 어느 문서에서도 일치하지 않을 때만 실패합니다.

### Markdown 프론트매터(`frontmatter`) { #cmd-frontmatter }

```bash
$ pyrs-yaml frontmatter post.md
title: Hello

$ pyrs-yaml frontmatter post.md --body-out body.md   # 본문도 분리 출력
```

프론트매터가 없으면 종료 코드 `1`로 끝납니다. 라이브러리 API는 [Markdown 프론트매터](frontmatter.md)를 참고하세요.

### YAML Test Suite 준수율(`compliance`) { #cmd-compliance }

```bash
pyrs-yaml compliance [--json] [SUITE_DIR]
```

[yaml-test-suite](https://github.com/yaml/yaml-test-suite) 코퍼스에 대해 파서를 실행하고(기본 체크아웃 위치: `./Reference/yaml-test-suite`) 섹션별 합격/불합격 통계를 출력합니다——다른 YAML 구현과 pyrs-yaml을 비교 평가할 때 유용합니다.

### 다른 CLI(`pyq`)와의 차이 { #diffs-pyq }

`pyrs-yaml`과 `pyq`는 13개의 동사를 공유합니다——`fmt`, `get`, `set`, `delete`,
`rename`, `sort-keys`, `move`, `frontmatter`, `validate`, `to-json`, `from-json`,
`to-toml`, `from-toml`——하지만 어느 쪽도 다른 쪽의 대체품이 아닙니다. 두 도구를
함께 스크립트로 다루기 전에 알아둘 차이가 세 가지 있습니다:

- **인수 순서.** 이 CLI는 파일을 먼저 받습니다. `pyq`는 경로를 먼저, 파일을
  마지막에 받습니다:

    ```bash
    pyrs-yaml set config.yaml "$.port" 8080
    pyq set '.port' 8080 config.yaml
    ```

    같은 FILE 대 PATH 위치 차이는 `get`, `delete`, `rename`, `sort-keys`, `move`에도
    적용됩니다.
- **플래그.** `--string`, `--on-duplicate`, `--duplicate-keys`와 `--format`/`-f`/`-o`는
  `pyrs-yaml`에만 존재합니다. `--raw`, `--json`, `--no-doc`와 필터 동사(`select`,
  `sort`, `unique`, …)는 `pyq`에만 존재합니다.
- **경로 구문.** `pyrs-yaml get`은 깊이 탐색(`$..host`)을 포함한 완전한 JSONPath를
  평가합니다. `pyq get`은 JSONPath-lite 셀렉터를 쓰며, 필터 동사로 같은 대상에
  도달합니다.

### 종료 코드

| 코드 | 의미 |
|------|------|
| `0` | 성공 |
| `1` | 런타임 오류——입력을 읽을 수 없음, 파싱 실패, 매치 없음, 검증 실패 |
| `2` | 사용법 오류——알 수 없는 명령 또는 옵션 |

!!! tip "스크립트 활용"
    오류는 stderr로, 데이터는 stdout으로 나오므로 `pyrs-yaml`은 파이프라인과 깔끔하게 조합됩니다: `pyrs-yaml get deploy.yaml '$..host' | sort -u`.
