---
title: Changelog
lang: ko-KR
description: pyrs-yaml의 모든 중요 변경 사항 — Keep a Changelog 형식, Semantic Versioning 준수
tags:
  - docs
status: new
---

## 변경 이력

이 파일에는 본 프로젝트의 모든 중요 변경 사항이 기록됩니다.

이 형식은 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)를 기반으로 하며,
이 프로젝트는 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)을 따릅니다.

### [Unreleased]

#### 추가

- **릴리스 노트가 정식 changelog에서 도출됨** —— `publish.yml`이
  `gh release create --generate-notes`를 `scripts/release_notes.py --tag "$TAG" --notes-file`로
  교체해 `CHANGELOG.md`에서 해당 버전의 접힌 블록과 `<summary>`를 추출한다(태그·접기·요약·본문
  누락 시 종료 코드 2). `tests/test_release_notes.py`가 추출과 workflow 연결을 고정하고
  `AGENTS.md`에 OIDC 신뢰 게시와 PyPI 버전별 불변성을 기록했다. 오래된 v0.20.3 summary는
  다음 릴리스에서만 수정할 수 있다.

- **대외 기능 선언이 `FORMAT_ROWS.writer`에서 도출됨** —— 5곳의 storefront, 두 README, 4개 언어의
  홈 및 아키텍처 페이지가 INI와 XML을 양방향으로 선언하여 v0.20.3에 출하된 `to_ini` / `to_xml`
  기록기와 일치한다. `scripts/check_doc_freshness.py`에 R5 규칙을 추가해 `writer=True` 계열에
  읽기 전용·기록기 없음 표현을 금지하고 양방향 표현을 요구한다. `prek.toml` 후크도 해당
  페이지를 검사한다.

### [v0.20.3] — 2026-12-25

<details markdown="1">
<summary>INI 및 XML 쓰기 복원 · 측정 가능한 메모리 안전 경계 · fuzz, CI 및 링크 수정</summary>

#### 추가

- **로컬라이즈된 라이선스 페이지 링크를 변경된 저장소로 업데이트했습니다** ——
  `docs/{en,zh,ja,ko}/license.md`의 MIT/Apache 링크 8개가 여전히 이전 계정을 가리키고
  있었으나 `Malone-Dev-X`로 통일했습니다. `tests/test_repository_links.py`는 추적되는
  텍스트 파일의 이전 저장소/문서 URL을 거부하고 4개 라이선스 페이지를 검증합니다.
  이번 변경에서는 버전을 올리지 않습니다.

- **저장소 및 문서 링크를 변경된 GitHub 계정으로 업데이트했습니다** —— 저장소, 배지, 문서, CodSpeed,
  zread URL이 모두 `Malone-Dev-X`를 가리키며 이전 문서 도메인은 404를 반환합니다. 과거 GitHub actor
  이름과 작성자 이메일은 그대로 유지합니다. 이번 변경에서는 버전을 올리지 않습니다.

- **메모리 안전 경계가 측정 가능한 계약이 되었습니다** — 워크스페이스의 11개 `unsafe`
  블록(SSE2 로드 5개, TOML 포인터 하강 5개, opt-in mmap 읽기 경로 1개)과 다른 곳의
  unsafe를 정당화하는 4개 불변식이 `.ci/memory-boundary.json`에 등록되었습니다.
  `scripts/check_memory_boundary.py`는 줄 번호가 아닌 `(파일, 함수, 순번)`으로 각
  블록을 고정하며 양방향으로 실패합니다: 미등록 블록 추가, 사라진 등록 항목, 깨진
  불변식, `py.detach` 안의 주소 기반 키는 모두 게이트를 붉게 만들고 측정 불가 시
  종료 코드 2를 반환합니다. `tests/test_memory_boundary.py`는 변이 테스트로 모든
  실패 형태를 증명하고 `VALIDATOR_CACHE`의 ABA 방지 강참조를 런타임에 검증합니다.
  새 `memory-boundary` CI 작업은 모든 unsafe 프리미티브를 다루는 5개 표적 Miri
  테스트를 실행하며 병합 판정에 참여합니다.

- **INI 쓰기 복원 개방: `to_ini` 과 `pyq to-ini`** — INI 스포크가 양방향이 되었습니다.
  새 `pyrs-ini` 크레이트가 `ini_to_node` 판독기를 옮기고 결정론적 정규 기록기를
  추가했습니다(`key = value`, 공백 하나, 삽입 순서, LF 줄 끝, BOM 없음, 연속 줄 없음).
  INI에는 공식 문법이 없으므로 이 표기는 표준이 아니라 관례입니다. 계약은 계층형입니다:
  C0는 바이트 단위 왕복을 포기하고(주석, `=`/`:`와 공백, 들여쓴 연속 줄, 빈 값, CRLF,
  `DEFAULT`, 버전에 묶인 줄 끝 주석은 모두 한 트리로 정규화됨), C1은 닫힌 N1–N6
  규칙에서 `R(W(t)) == C_R(t)`를, C2는 `W(R(W(R(x)))) == W(R(x))`를 보장합니다.
  A3 연속 줄은 닫힌 범위 밖이고, `[DEFAULT]`가 있으면 Python `load_ini`는 상속 키를
  추가해 읽지만 이는 Python 측 C1 약속이 아닙니다. 쓸 수 없는 허브 형태는
  `ini-serialize-error`의 `E-INI-001`..`E-INI-004`로 거부됩니다. `parse_ini`와
  `ini_roundtrip` 두 fuzz 표적이 등록되고 시드되었으며 품질 행렬은 이제 INI에
  `fuzz parse=yes`, `round-trip=yes`를 기록하며 parity는 여전히 `n/a`입니다.
  이번 변경에서는 버전을 올리지 않습니다.

- **XML 쓰기 복원 개방: `to_xml` 과 `pyq to-xml`** — XML 스포크가 양방향이 되었습니다.
  `pyrs-xml`에 `no_std` 기록기를 추가해 허브의 단일 루트 `+` 접두사 매핑을 결정적인
  한 줄 XML로 렌더링합니다. 속성은 삽입 순서, 항상 이중 인용 부호, 빈 요소는 `<e/>`입니다.
  왕복은 바이트 단위가 아니라 계층형 계약입니다: C0는 판독기가 정규화하는 일곱 가지
  표기를 명시적으로 포기하고, C1은 닫힌 N1–N8 규칙에서 `R(W(t)) == C(t)`를,
  C2는 `W(R(W(R(x)))) == W(R(x))`와 출력이 항상 판독기에 수용됨을 보장합니다.
  쓸 수 없는 형태는 `E-XML-015`..`E-XML-018`로 거부되고, `is_parse_error()`는
  14개의 읽기 코드와 4개의 쓰기 코드를 구분합니다. Python 바인딩은 네 언어의 새
  `xml-serialize-error`로 후자를 보고합니다. 새 `xml_roundtrip` fuzz, N1–N8 property,
  옵션 행렬, ElementTree 비교, spec 표와 fixture 삼중항이 이 약속을 지킵니다.
  품질 매트릭스의 XML `fuzz round trip`은 `yes`입니다. 이번 변경에서는 버전을 올리지 않습니다.

- **XML에 parse-only fuzz target 추가** — `fuzz/fuzz_targets/parse_xml.rs`는 모든 UTF-8
  바이트 스트림에 두 가지 질문을 던집니다. 기본 제한(깊이 256 / 노드 100만)의
  `from_xml`과, 엄격한 제한(깊이 1 / 노드 3)의 `from_xml_with_options`입니다.
  후자는 몇 바이트만으로도 E-XML-011과 E-XML-012 분기를 도달할 수 있게 합니다.
  두 결과 모두 `let _ =`에 담습니다. DTD/ENTITY 거부를 포함한 형식적 `XmlError`는
  엔진의 답이며 pass이고, 패닉·스택 오버플로·OOM만 버그입니다. UTF-8이 아닌
  바이트는 두 호출 전에 반환합니다. 한 단계 깊이의 seed 세 개가 `+` 접두사 매핑,
  DTD 거부, 다중 바이트 이름과 엔티티의 중첩을 다룹니다. target은
  `fuzz/Cargo.toml`과 CI matrix에 등록되었고, `seed_reach`는 `parse_schema`와
  함께 `EXPLAINED_ABSENT`로 분류합니다. 두 경로 모두 `let _ =`이므로 거부된
  seed도 "두 경로가 무너지지 않는다"는 단언에 도달하기 때문입니다. 품질 매트릭스의
  XML은 이제 fuzz parse가 `yes`이며, 읽기 전용 엔진 자체는 바뀌지 않았습니다.
  이 설명은 v0.20.0 시절의 읽기 전용 엔진에만 해당합니다. XML 쓰기 복원과 C0/C1/C2 계층
  왕복은 같은 릴리스에 추가되었으며 위의 `to_ini` / `to_xml` 항목을 참고하십시오.

- **CSV의 읽기/쓰기 계약을 두 fuzz target이 각각 지킵니다** — `fuzz/fuzz_targets/parse_csv.rs`는
  `from_csv`가 받아들인 트리를 `to_csv_text`가 쓰고 같은 판독기가 다시 읽을 수 있어야 한다고
  요구합니다. 형식적 거부는 pass이며, 쓰기기가 자기 판독기의 트리를 거부하면 버그입니다.
  `csv_roundtrip.rs`는 정규화 이후의 고정점을 요구하며 TOML의 한 라운드 `S1 == S2`가 아니라
  `S2 == S3`와 `A1 == A2`를 주장합니다. 빈 필드는 빈 줄로 기록되고 재판독 시 건너뛰어지므로
  `a\n""\n`은 첫 라운드에서만 흔들립니다. 이제 U+FEFF는 진입점에서 제외할 필요가 없습니다 — writer가
  평문 필드로는 유지할 수 없는 문자로 따옴표를 붙이므로 `bom-first-name.seed`가 건너뛰어지지 않고
  단언에 도달합니다. 품질 매트릭스의 CSV는 fuzz parse와 fuzz round trip이 모두 `yes`이고, 두
  target은 CI matrix, seed, seed_reach에 등록되었습니다.

#### 수정

- **병합 게이트는 명확한 증거가 있는 macOS 대기열 시간 초과 취소만 허용합니다** —— GitHub의
  `toJSON(needs)`는 대기열에서 포기된 매트릭스 leg를 `cancelled`가 아닌 `abandoned`로 보고하여 macOS
  runner가 배정되지 않으면 PR이 막혔습니다. `scripts/check_matrix_verdict.py`가 페이지네이션으로
  run의 모든 jobs를 확인하고 `conclusion=cancelled`, `status=completed`, `runner_name=""`,
  `runner_id=0`, `steps=[]`, `created_at==started_at` 및 840~1560초 대기 조건을 만족하는 macOS leg와
  그로 인한 하위 skip(`release-wheels` 이후의 `compliance-report`, `build` 이후의 `test` 및
  `wheel-smoke`)만 면제합니다. 검사는 `success`로 병합을 풀면서 명시적인 `DEGRADED` 감사 표와
  `::warning`을 출력하며 GREEN이라고 선언하지 않습니다. `ACCEPTED = ("success",)`와 엄격한
  `verdict()` 기준은 그대로이며 실제 failure, 근거 없는 또는 짧은 취소, Linux/Windows 취소는 모두
  RED입니다. 연속 DEGRADED는 이제 단계적 면제 예산(streak 3→4, 4→3, ≥5→2 하한)으로 바뀌어
  예산을 초과할 때만 RED이며, PR #892의 9회 재실행을 교착시킨 하드 차단을 대체합니다.
  이번 변경에서는 버전을 올리지 않습니다.
- **fuzz 라운드가 실제 실행량을 보고하고 libFuzzer 통계를 노출하며 예산을 전부 사용합니다** —
  `scripts/fuzz_rounds.sh`는 기존에 clean 라운드 한 번만 실행하고도 `no crash in 3 round(s)`를
  출력하고 clean 로그를 버린 뒤 `break`했기에, 가장 민감해야 하는 탐색 구간이 예산의 3분의 1만
  소비하고 충돌이 있을 때만 모든 라운드를 돌렸습니다. 이제 실제 실행 라운드 수와 경과 시간을 총
  예산과 함께 보고하고, 매 라운드 로그에서 `INITED`/`stat::`/`exec/s`를 최대 12줄 출력하며,
  clean이어도 설정된 모든 라운드를 실행합니다(새 충돌 입력이 없을 때의 중단 조건은 유지).
  또한 `cargo fuzz` 종료 코드를 포착해 충돌 산출물이 없고 명시적 컴파일/시작 오류가 있으면 로그
  끝을 stderr로 출력하고 종료 코드 3(인프라 장애)으로 실패시켜 조용한 거짓 정상을 명시적인 CI
  실패로 바꿉니다. 그 밖의 비영 종료는 경고로 남습니다. 각 동작은 `tests/test_fuzz_rounds.py`가
  검증합니다. 이번 변경에서는 버전을 올리지 않습니다.
- **wheel-smoke가 OS별 직렬 배치로 변경되었습니다** —— smoke 계층은 기존에 12개의 병렬 leg(OS별
  6개)로 실행되었는데, PR #887에서 `macos-latest, 3.10`이 빈 로그로 5회 연속 취소되는 동안 같은
  실행의 다른 macOS smoke는 11~30초에 완료했습니다. 이제 각 OS는 단일 runner에서 `uv`로 6개의 강등
  버전을 설치하고 순차적으로 모든 방언을 검증하므로 동시성 피크가 12에서 2로 줄었습니다. 모든 cell과
  어설션은 유지되며 커버리지 계약은 불변이고 버전은 삭제되지 않으며, verdict는 `cancelled`를 계속
  거부로 처리합니다. 이번 변경에서는 버전을 올리지 않습니다.
- **Dependabot의 lockfile 면제가 이벤트 트리거가 아닌 PR author를 따릅니다** — coupling
  게이트는 `--allow-lockfile-bumps`를 bot에게만 부여하지만 `ci.yml`은 bot 여부를 `github.actor`
  (run의 *트리거*)로 판단했습니다. 수동 re-run에서는 이 값이 버튼을 누른 사람(#878/#883에서는
  `759401524`)이 되어 플래그가 전달되지 않고, bot의 lockfile 전용 PR이 릴리스 노트가 필요한
  제품 변경으로 취급되어 required coupling check가 계속 빨개지고 automerge가 실행되지 않았습니다.
  이 단계는 이제 `github.event.pull_request.user.login`, 즉 PR author를 읽습니다. 이는 누가
  workflow를 트리거하거나 재실행해도 `dependabot[bot]`로 안정적입니다. 세 가지 알려진 표기
  (`app/dependabot`, `dependabot[bot]`, `dependabot`)를 그대로 유지하며 merge gate가 사용하는
  정확한 집합과 동일합니다. 다른 author는 여전히 릴리스 노트가 필요하고 게이트는 변경 경로가
  모두 lockfile임을 요구하므로 권한 상승이 아닙니다. 버전은 올리지 않습니다.
- **Dependabot의 lockfile 면제가 GitHub가 실제로 보내는 actor에 맞게 동작합니다** — coupling
  게이트는 `--allow-lockfile-bumps`를 bot에게만 부여하지만 `ci.yml`은 REST 표기 `dependabot[bot]`만
  비교했습니다. GitHub는 actor를 `app/dependabot`로 보고하므로 플래그가 전달되지 않아 lockfile만
  변경하는 bump가 모두 릴리스 노트가 필요한 제품 변경으로 취급되고 required check가 계속 빨개져
  PR을 병합할 수 없었습니다. 이 단계는 이제 세 가지 알려진 표기
  (`app/dependabot`, `dependabot[bot]`, `dependabot`)를 받아들입니다. 이는 merge gate가 사용하는
  정확한 집합과 동일합니다. 다른 actor는 여전히 릴리스 노트가 필요합니다. 버전은 올리지 않습니다.
- **병합 전에 `main`이 진행되어도 초록색 의존성 PR이 실패하지 않습니다** — `main`의 브랜치 보호는
  strict이므로 `Test matrix (all legs)`가 성공해도 head가 base의 최신 커밋이어야 병합할 수 있습니다.
  의존성 PR의 CI가 끝난 뒤 다른 PR이 먼저 병합되면 `gh pr merge`는 뒤처진 head를「not up to date」로
  거부하고 automerge run은 exit 2로 끝났습니다. 이 특정 오류에만 한 번 재시도합니다:
  `gh pr update-branch <pr> --rebase`를 실행한 뒤 `gh pr merge <pr> --rebase`를 다시 실행합니다.
  브랜치 갱신은 새 CI를 유발하므로 새 head는 이후 CI completed 이벤트에서 required check를 다시
  통과해야 병합됩니다. 게이트를 우회하는 것이 아니라 게이트를 다시 통과하는 것입니다. 다른 병합
  실패, 갱신 실패, 두 번째 뒤처짐은 여전히 exit 2이며 `--explain`은 병합하거나 갱신하지 않습니다.
  automerge workflow는 이제 `contents: write`와 `pull-requests: write`를 모두 부여합니다.
  PR 브랜치 갱신은 head ref에 쓰기 작업을 하므로 GitHub App token에 해당 scope가 필요합니다.
  이번 변경에서는 버전을 올리지 않습니다.
- **`gh pr view`가 `OPEN`과 `MERGEABLE`을 반환해도 의존성 PR이 자동 병합됨** — 게이트는
  pull request의 state를 소문자 `open`과 비교하고 `mergeable`은 참/거짓으로 판정했습니다.
  그러나 CLI는 이 필드를 열거형 `OPEN`(REST는 `open`)과 `MERGEABLE`/`CONFLICTING`(REST는
  불리언)으로 직렬화합니다. 모든 규칙을 통과한 lockfile 전용 PR #878, #883이 두 번
  거부된 이유입니다. state는 `casefold`로 대소문자를 구분하지 않고 비교하고,
  `mergeable`은 정확한 집합(`mergeable`, `true`, `1`)과 일치시켜 비어 있지 않은
  `CONFLICTING`이 참으로 통과하지 못하게 했습니다. `closed`, `MERGED`, 그 밖의 열거형,
  `false`, 빈 값은 계속 거부되며, 이 두 비교 외의 동작은 바뀌지 않았습니다.
- **Dependabot이 YAML 구문 분석을 회귀시키는 `granit-parser` minor를 더 이상 열지 않음** —
  cargo ignore가 major만 막고 있었기에 `cargo-routine` group PR이
  `granit-parser` 2.0→2.2(minor)를 담았고, 실측 YAML 준수율이 99.5% 기준 아래인
  99.26%로 떨어졌습니다(`DK95#2` / `QB6E#1`의 잘못된 YAML이 수용됨). 이제 두
  cargo entry 모두 `granit-parser`의 major와 minor를 무시합니다. patch는 계속
  도착하고, 3.x 이전은 별도 charter로 다룹니다. 루트 entry는 `pyo3-build-config`도
  모든 버전에서 무시합니다. 0.30은 Python 3.8 하한을 올려 `abi3-py38`와 충돌하며,
  하한 변경은 `pyo3`와 마찬가지로 사람의 결정이 필요합니다. 문제의 PR #879, #880은
  닫았고, lockfile만 바꾸는 `/fuzz` PR #878은 영향받지 않습니다.
- **GitHub이 bot을 `app/dependabot`으로 표기해도 의존성 PR이 자동 병합됨** — 병합 게이트는
  `gh pr view`의 author login을 단일 문자열 `dependabot[bot]`과 비교했으므로 CLI가 반환하는
  `app/dependabot`은 거부되었고, verdict가 success이고 lockfile만 변경해도 Dependabot pull
  request는 열린 채로 남았습니다. 이제 CLI의 `app/dependabot`, REST의 `dependabot[bot]`,
  GraphQL의 `dependabot`이라는 세 가지 알려진 표기를 정확한 집합으로 인식합니다. 알 수 없는
  login(다른 bot 포함)은 계속 거부되며, author 판정 외의 동작은 바뀌지 않았습니다.
- **CI가 `rustup`으로 툴체인을 설치하며 bump 가능한 action ref 제거** — 16개 workflow 툴체인
  step이 이제 러너에 기본 설치된 `rustup`을 직접 호출합니다. 기존 툴체인 action의 ref는
  dependabot이 action 버전으로 오인해 존재하지 않는 버전(예: `1.120`)에 대한 bump를 반복
  제안하며 MSRV 작업을 실패시켰습니다. `1.96` 하한은 이제 `rustup toolchain install`의
  일반 인자일 뿐이어서 bump할 ref가 없습니다. 툴체인 버전, component, target,
  `CARGO_INCREMENTAL=0`은 그대로 유지되어 명령 수·런타임 baseline의 비교 가능성이 보존되며,
  더 이상 필요 없는 dependabot ignore 규칙은 삭제되었습니다 (issue #875).
- **Dependabot이 중복 cargo entry로 모든 업데이트를 잃지 않도록 수정** — 두 cargo entry가 모두
  `main`의 루트 workspace를 대상으로 해 Dependabot이 설정 전체를 거부하고 모든 ecosystem을
  중지했습니다. 이제 fuzz entry는 `/fuzz`만 담당하고, 루트 entry가 정기 업데이트 그룹화와
  granit major ignore를 맡습니다. Python 3.8 하한은 PyO3 전용 `allow`와 `python-floor` label
  대신 merge gate의 `Cargo.toml` 경로 규칙으로 보호됩니다. `python-floor` label은 수동 정지용
  일반 수단으로 남아 있습니다.
- **XML 주석의 정규화 항목 수를 일곱으로 수정** — `pyrs-xml` 모듈 주석 두 곳이
  일곱 항목을 나열하면서 "여섯 항목"이라고 적어, 엔진과 네 로케일 가이드에 맞췄습니다.
  주석만 수정했으며 동작은 변하지 않습니다.
- **XML 문서에 읽기 전용 계약을 반영** — 네 로케일 형식 가이드에 엔진이 이미 적용하던
  일곱 번째 정규화(속성 간 공백)를 추가하고, pyq 가이드 변환 예제에 `pyq from-xml`을,
  front matter에는 CSV/TSV와 XML을 명시했습니다. 엔진 동작은 바뀌지 않았으며 모든 XML
  예제가 문서된 출력 그대로 실행됩니다. 이 읽기 전용 계약은 v0.20.0 시절의 범위를
  뜻합니다. v0.20.3의 양방향 XML 계약과 일곱 가지 정규화는 위의 `to_xml` 항목에 있습니다.
- **U+FEFF라는 이름의 CSV 열이 문서 BOM으로 오인되지 않도록 수정** — `must_quote`는 구분자,
  따옴표, 줄바꿈, 가장자리 공백에는 따옴표를 붙였지만 U+FEFF에는 붙이지 않았습니다.
  그 결과 첫 열 이름 자체가 BOM인 경우 바이트 0에 그대로 기록되어 다음 판독에서 문서 BOM으로
  벗겨지고, 빈 열 이름 두 개가 `E-CSV-003`으로 거부되었습니다(issue #863).
  이제 writer는 필드 어디에 있는 U+FEFF에도 따옴표를 붙입니다(`pyrs-schema`가 YAML 스칼라에
  적용하는 규칙과 동일). 따라서 `"\u{FEFF}",\n1,2\n`는 CSV → AST → CSV → AST 왕복을 견디고,
  진짜 문서 BOM은 여전히 벗겨집니다. 두 CSV fuzz target에서 U+FEFF 입력 제외를 없애고
  BOM seed를 추가했습니다.
- **태그 없는 alias 키가 writer로 하여금 중복 키를 내보내지 않도록 수정** — 두 번째 null 키로
  인해 `push_node`가 앵커 정의를 담은 값의 쌍을 제거하면, `repair_orphaned_anchors`가 그 정의를
  키 위치의 alias에 인라인했습니다. 재구성된 매핑에는 기존 `k`와 인라인된 `&b k`가 함께 남았는데,
  전체 노드 동등성은 앵커로 둘을 구분하지만 판독기는 태그 없는 스칼라 키를 텍스트만으로 식별하므로,
  `to_yaml`은 자기 판독기가 `duplicate key`로 거부하는 텍스트를 출력했습니다(issue #865,
  libFuzzer `yaml_roundtrip` crash-bb3903fa / crash-8cbf0059). 이제 `fold_rewritten_key`는
  태그 없는 스칼라 키에도 merge filter의 `same_emitted_key` 동등성을 적용합니다 — issue #810
  bug A의 tagged 분기와 같은 계열입니다. 31바이트와 45바이트의 1-최소 재현 입력은
  `former-crash-*` seed로 보관됩니다.
- **두 판독기가 동의하는 부분 집합에 대한 INI property tier 추가** — `tests/test_property_ini.py`는
  문자로 시작하는 문법에서 임의의 섹션·키·값을 생성하고 모든 텍스트에 두 가지 불변식을 적용합니다:
  `load_ini`와 이 저장소 외부의 iniconfig 2.1.x 판독기가 같은 트리를 반환해야 하고, 그 트리가
  YAML hub의 `safe_dump` / `safe_load`를 거쳐도 변하지 않아야 합니다. 생성기는 spec table의
  합의된 형태(`=`와 `:`, 대소문자를 유지하는 키, 한 줄 연속, 값 안의 콜론, 빈 값)만 사용하며
  버전에 의존하는 `;` / `#` 끝 주석과 전체 줄 주석은 제외합니다. DEFAULT, 중복 이름, 알몸 줄,
  섹션 헤더 누락은 생성 시점에 배제됩니다. 품질 매트릭스의 INI는 이제 `no`가 아닌
  `property=yes`입니다.
- **INI 구문 규칙을 독립 구현으로 교차 검증** — INI에는 공식 문법이 없으므로
  `tests/test_ini_spec_table.py`가 모든 leg에서 이 저장소 외부에서 유지되는 iniconfig 2.1.x와
  `load_ini`에 합의된 8개 규칙과 명시적으로 고정된 5개 차이를 각각 읽히며 건너뛰지 않습니다.
  품질 매트릭스의 INI `authority`는 이제 `yes`이고 해당 사각지대 등록은 종료되었습니다.
  CLI의 `ini_to_node` mirror는 이번 이중 판독 대상이 아닙니다.
- **병합이 별칭 키로 옮긴 주석이 다시 읽을 때도 그 자리에 유지됩니다** — 이제 리더는 `? *alias`
  키 위에 쓰인 독립 주석을, 작성기가 해당 주석을 출력하는 것과 동일한 슬롯에서 가져옵니다.
  이전에는 병합 단계가 `<<`의 주석을 별칭 키로 옮겼지만, 다시 읽을 때 주석이 대기 상태로 남아
  바로 뒤의 값 스칼라가 가져갔기 때문에, 직렬화할 때마다 주석이 한 단계 더 들여쓰기되어
  `yaml_roundtrip`이 고정점에 도달하지 못했습니다(libFuzzer crash-8fe3f76d). 별칭이 값이나
  시퀀스 항목인 경우는 변경되지 않습니다: 해당 주석은 계속해서 출력할 수 있는 다음
  노드로 넘어갑니다.
- **공개된 INI를 대외 선언에도 반영** — `load_ini`와 `pyq from-ini`는 v0.16.0부터
  공개되었지만, README 형식 marker, 패키지 및 storefront 설명, 지역화된 홈 페이지에는
  INI가 없었습니다. 이제 선언은 INI를 읽기 전용으로 명시하고, 품질 매트릭스는 누락된
  테스트 계층을 `no` / `n/a`로 기록합니다. doc-freshness 게이트도 storefront에서
  빠진 공개 형식을 검출합니다. INI를 읽기 전용으로 명시한 것은 v0.20.0 시절의 범위에
  대한 설명입니다. INI의 양방향 쓰기 복원과 계층 왕복은 같은 릴리스에 추가되었으며 위의
  `to_ini` 항목을 참고하십시오.
- **빈 블록 스칼라가 닫히지 않은 아포스트로프 뒤에서도 chomping 표시를 유지합니다** — 이제 블록 헤더
  스캔은 해당 줄에서 따옴표가 닫힐 때만 인용 영역을 엽니다. `? ` 뒤의 아포스트로프로 끝나는
  일반 키(`< ? ': |+`)는 존재하지 않는 작은따옴표 영역을 열어 `|+`를 삼켰고, 첫 출력이 Clip으로
  다시 읽혀 두 번째에서 `+`가 사라졌습니다(issue #852, libFuzzer crash-354b3046). issue #810
  bug B와 같은 계열입니다(그쪽은 `?` 앞에 비공백이 있어 기존 run check가 거부했습니다).
  실제로 따옴표로 묶인 키는 sigil 앞에서 닫히므로 이전과 같이 건너뜁니다. 발견된 입력 끝의 CR은
  부수적인 요인이며, LF만 있는 형태도 드리프트하고 CRLF 형태는 수렴합니다.

</details>

### [v0.20.2] — 2026-12-15

<details markdown="1">
<summary>wheel 빌드 leg 게시 수정 · `cargo` 없는 parity 건너뜀 · `numpy` 선택적 의존성</summary>

#### 수정

- **`cargo` 나 `numpy` 가 없어도 wheel 빌드 leg 가 실패하지 않습니다** — CLI parity 테스트는
  `cargo` 가 없는 arch 컨테이너에서 수집 오류로 끝나는 대신 모듈 수준에서 깔끔하게 건너뜁니다.
  또한 doc smoke 가 `numpy` 를 선택적 의존성으로 선언하여 free-threaded leg 에서 `numpy` 가
  없어도 오탐지가 아닌 건너뜀으로 기록됩니다.

</details>

### [v0.20.1] — 2026-12-15

<details markdown="1">
<summary>값만 읽는 고속 경로 확대 · JSON 계열 중복 키 정책 · AST 없는 JSON5 경로 · 단일 `pyq`
JSON 엔진 · 로컬 candidate-sync 가드</summary>

#### 추가

- **값만 읽는 YAML 로드가 트리를 만들지 않는 경로 지원 범위 확대** — 따옴표·평면 스칼라·주석
  안의 `&`(예: URL 쿼리 `?a=1&b=2`)나 올바른 단일 문서 종료 표식 `...`에서도 `safe_load` /
  `safe_loads` / `YAML().safe_load*`는 이벤트에서 객체를 직접 만드는 경로를 유지합니다. 결과,
  키 순서, 진단은 바뀌지 않습니다. 실제 앵커, 별칭, 태그, 병합 키, 암묵 키, 여러 문서는 계속
  AST 경로를 사용하며 권위 있는 진단을 제공합니다.

- **Rust `pyq from-json`이 `--duplicate-keys`를 지원합니다** — `as_is`(기본값), `error`,
  `last_wins`, `first_wins`는 엄격 JSON·JSONC·JSON5에서 Python API `load_json*`의 같은
  인자와 일치합니다. `--json`, `--get`, 필터 동사와 함께 쓸 수 있고, `error` 거부 시
  키·JSONPath·0부터 시작하는 위치를 stderr에 출력한 뒤 종료 코드 `1`로 끝나며, 잘못된
  값은 clap이 종료 코드 `2`로 거부합니다. 플래그를 생략하면 동작이 바이트 단위로
  그대로 유지됩니다.

- **Rust `pyq --input jsonc|json5` 판독 경로가 `--duplicate-keys`를 지원합니다** —
  `get`, `diff`, `merge`, `to-json`, `to-toml`, `validate`가 `from-json` 및 Python
  `load_jsonc` / `load_json5` API와 같은 네 가지 정책을 사용할 수 있습니다:
  `as_is`(기본값), `error`, `last_wins`, `first_wins`. 확장자 기반 `auto` 판별로 정책이
  적용되며, stdin에서는 `--input jsonc|json5`를 명시해야 합니다. 이 항목의 원래
  범위 설명(`--input json` 제외, `--all-docs` 영향 없음)은 아래의 통합 엔진 마이그레이션
  공지로 대체되었습니다. JSONC/JSON5에서는 플래그를 생략해도 출력이 바이트 단위로
  그대로 유지됩니다.

#### 변경

- **변경(호환성 깨짐): `pyq`가 JSON 계열 전체를 단일 엔진으로 읽습니다** —
  `--input json|jsonc|json5`가 모두 `pyrs-json`을 거치므로 엄격 JSON에서도 네 가지
  `--duplicate-keys` 정책이 적용됩니다. 기본값은 last-wins(`as_is`)이며 명시적인
  `--input json`, `.json` 파일을 찾은 `--input auto`, stdin에서 `--input json`을
  명시한 세 경로 모두 해당합니다. 중복 키는 기본적으로 더 이상 거부되지 않습니다.
  `error`는 `pyq: JSON parse error: duplicate key: ... at $.path (line N, col N,
  0-indexed)`로 거부하고 구문 오류도 같은 JSON 형식, 종료 코드 `1`, 빈 stdout을
  사용합니다. `--schema`는 JSON 계열에서 효과가 없고, `--all-docs`는 JSON을 단일
  문서로 읽으며 YAML `---` 구분자를 명시적으로 거부합니다. `validate --input json`도
  같은 경로를 따릅니다. 의도한 마이그레이션 영향은 다음과 같습니다:
  (1) 예전에 거부되던 중복 키가 기본적으로 마지막 값을 취하므로 거부를 유지하려면
  `--duplicate-keys error`를 전달해야 합니다;
  (2) `get $ --input json`이 flow 형식(`{"a": 1, "b": 2}`)에서 block 형식
  (`a: 1\nb: 2`)으로 바뀝니다(값은 동일);
  (3) 기존 YAML 판독기가 받아들이던 비 JSON 표기(`0x1F`, `010`, `.5`, 후행 쉼표,
  따옴표 없는 키, 주석)가 `--input json`에서 거부되므로 필요한 경우 `--input json5`를
  사용하세요. Python API 동작은 바뀌지 않으며 숫자는 원본 표기를 유지합니다.

- **중복 키 거부에 키 경로와 소스 위치가 포함됩니다** — `ParseError::DuplicateKey`의 페이로드가
  `DuplicateKeyInfo`로 바뀌었지만 튜플 variant, `Display`, 네 언어 메시지는 바이트 단위로
  동일합니다. 따라서 `str(exc)`와 기존 키 비교는 변하지 않습니다. 거부 시 `YamlDuplicateKeyError`에
  `exc.path`, `exc.line`, `exc.col`이 붙습니다. 경로는 JSONPath 형식(`$.outer[0].k`)이고 행과 열은
  0부터 시작합니다. JSON 주석 접기는 객체의 닫는 중괄호를, YAML 태그/복합 키는 컨테이너 시작을
  가리키며 경로는 정확합니다. 기본, `as_is`, `last_wins`, `first_wins`의 키당 비용은 변하지
  않습니다.

- **`load_json5_medium` 명령 수 게이트를 추가해 #843이 `load_json5`에 넣은 `json5_fast`
  AST 없는 경로를 고정** — 2단 AST 폴백이나 키당 비용 증가가 바닥을 움직입니다. 복합 가드는
  `json5_fast`가 문서를 받고 `json_fast`가 철회해야 통과하므로 잘못된 경로의 측정을 거부합니다.
  binding 하네스는 새 심 `bench_load_json5`로 공유 `MEDIUM_JSON5` 픽스처를 측정하며,
  enforcing image 권위 바닥은 63,873,270명령입니다. 허용 오차는 0.5%로 유지하고
  `session.rs`는 변경하지 않았습니다. 이 바닥은 경로를 지키며, 같은 세션 wall-clock
  3.52배를 재현한다고 주장하지 않습니다.

- **JSON / JSONC / JSON5 로더가 네 가지 중복 키 정책을 모두 지원** — `load_json`, `load_jsonc`,
  `load_json5`가 `duplicate_keys`의 `"as_is"`, `"error"`, `"last_wins"`, `"first_wins"`를 받습니다.
  `as_is`는 방언 기본값으로 마지막 값이 첫 위치에서 이기며 거부하지 않습니다. `first_wins`는 첫
  값을 지키고 접힌 쪽의 주석을 남는 값으로 옮기며, `error`는 해독된 키 이름이 담긴
  `YamlDuplicateKeyError`를 던져 주석으로 갈라진 키의 중복도 잡아냅니다. 두 opt-in 정책은 모든
  바이트 빠른 경로를 건너뛰고 AST 구문 분석을 한 번만 하며, 기본값과 문법은 바뀌지 않았습니다.

- **load_json이 엄격 구문 분석 한 번으로 중복 키를 거부하도록** —
  `load_json(text, duplicate_keys="error")`는 중복 멤버 이름에 `YamlDuplicateKeyError`를 던집니다.
  이름은 이스케이프 해독 후 비교하며 중첩 객체도 검사합니다. 기본값과 나머지 값은 last-wins를
  유지합니다. 옵트인은 AST 없는 빠른 경로를 건너뛰어 엄격 구문 분석을 한 번만 수행하고, 이벤트
  스트림은 그대로이며 중복이 아닌 구문 오류는 기존 `json-parse-error`를 유지합니다.

- **load_json5가 설정용 JSON5를 AST 없이 직접 읽도록** — 유한 바이트 스캐너가 주석, 두 가지 인용
  부호, ASCII 식별자 키, 후행 쉼표, JSON5 숫자 표기를 직접 처리하고, 그 밖의 형태(`\u`, 서로게이트
  쌍, 행 이어쓰기, 비 ASCII 텍스트, 특수 공백, `i64` 초과 정수)는 문서 전체를 AST 경로로 되돌립니다.
  값과 오류 의미는 바뀌지 않습니다. 통제된 9배치 측정에서 83바이트 설정 문서는 폴백의 1.855µs에서
  0.527µs(3.52배)로 줄었고 `pyjson5`의 0.788µs보다 1.50배 빨랐습니다. 두 바이트 스캐너는 이제 AST와
  같은 1000개 컨테이너 한계에서 물러나며, 경로 테스트는 부호 있는 16진 정수를 문자열로 바꾸는
  Emit→YAML 재독해 대신 강제 AST 폴백과 비교합니다. 음수 16진수 사례를 추가해 `-0x1F`가 소스
  문자열이 아닌 `-31`임을 고정합니다.

- **스트림 이벤트가 컨테이너 시작에서 원본의 flow 표기를 전달하도록** — 결정 7a(보류된 YAML
  `from_events` 절반에서 분리): `MappingStart`와 `SequenceStart`에 `flow` 플래그가 있으며, YAML
  생성자는 granit의 `StructureStyle`을 그대로 옮기고, TOML은 인라인 테이블과 배열에, JSON은 문법에
  구분이 없어 항상 `false`를 보고합니다. Python 이벤트 딕셔너리는 모든 이벤트에 이 키를 가집니다.
  방언별 계층 테스트는 중첩을 포함해 트리 순서의 표기가 스트림과 트리에서 일치하는지 확인하고,
  event-stream 설계에 분리를, ledger에 보류된 절반을 기록했습니다. YAML `from_events`는 추가하지
  않았습니다.

- **모든 번역 문서 페이지가 front matter에서 언어를 선언하도록** — 4개 언어의 `site-i18n.md`는 항상
  `lang` 필드를 요구했지만 `docs/{zh,ja,ko}`의 123개 페이지에는 모두 없었고, 이 필드는 명세 자체의
  코드 예제에만 있었습니다. 이제 각 번역 페이지에 `lang: zh-CN`, `lang: ja-JP`, `lang: ko-KR`을
  넣었고, `check_doc_metadata.py`는 태그가 없거나 잘못된 번역 페이지와 `lang` 필드가 있는 표준 영어
  페이지를 거부합니다. 4개 언어 명세 페이지에도 같은 규칙을 명시했습니다. 사이트의 언어 전환은
  디렉터리별로 동작하므로 렌더링된 페이지에서는 잘못된 태그를 알 수 없어, 이는 소스 수준
  게이트입니다.

- **safe_dump가 실제로 공유된 컨테이너의 정체성을 보존할 수 있게, 옵트인** —
  `safe_dump(graph, share_aliases=True)`를 호출하면 객체 그래프에서 두 번 이상 도달하는
  dict/list/tuple은 첫 출력에서 `&id001`을, 이후 참조에서 `*id001`을 받습니다. PyYAML과 ruamel이
  같은 그래프에 대해 출력하는 형태와 일치합니다(기본값은 하위 트리를 두 번 기록하는 기록된 형태
  손실). 기본값은 역사적 출력을 바이트 단위로 유지하며 동일성 스캔을 전혀 실행하지 않습니다:
  enforcing image는 기본 온 버전이 `safe_dump_*`의 Ir를 13-29% 움직임을 측정했고 결정은 옵트인이
  되었습니다. 스칼라는 동일성 테이블에 들어가지 않으므로(Python은 작은 정수와 짧은 문자열을 인턴함)
  공유가 없는 그래프는 두 모드에서 동일합니다. 순환은 두 모드 모두 `YamlMaxDepthError`로 거부됩니다:
  기본값은 깊이 가드에서, 옵트인은 정확한 재진입 지점에서. load 측은 불변이며, 앵커가 있는 문서를
  다시 읽어도 새 객체를 반환합니다. `.pyi`는 새 매개변수를 위해 재생성되었습니다. safe_dump_small의
  Ir floor는 관리자 결정에 따라 enforcing image 실측값(+0.55%)으로 재고정되었습니다. 이는 옵트인
  매개변수의 고유한 API 비용입니다.

- **별칭 노드가 메타데이터(`*name` 토큰의 바이트 span 포함)를 갖도록 변경** —
  `CustomNode::Alias`는 `NodeMeta`가 없는 유일한 변형이었고, 별칭에는 `source_range`와
  주석 슬롯이 없어서 하위의 모든 별칭 특수 처리가 이 결핍으로 거슬러 올라갑니다. 이제 파서는
  구문 분석된 모든 별칭에 `*name` 토큰의 정확한 범위를 기록하고, 레이아웃 계약은 스스로를
  재증명합니다(`size_of::<CustomNode>()`는 128바이트 유지). 정체성도 불변입니다. 별칭은
  여전히 이름만으로 해싱·비교되므로 alias-as-key 접기는 그대로입니다. 동작 적색선도 유지됩니다.
  후행 노트는 계속 소유 키로 re-home되고, 별칭을 키나 항목으로 쓰는 문서는 splice 경로에서
  계속 폴백하며(범위 누락 우연이 아닌 명시적 배제로), 모든 별칭 편집 동사는 루트 경로를
  포함해 `cannot-edit-alias`로 거부됩니다.

- **런타임 증거 게이트가 보정된 허용 오차를 가진 필수 병합 검사로 전환** —— 동일 커밋의
  pinned-runner 섀도우 실행 5회 결과를 바탕으로, 허용 오차를 실행 간 최종 비용 비율의 최악
  시나리오별 상방 편차의 `1.5 ×`(`0.7329`)로 보정했습니다. 최대 편차는 `parse_holdout_ndjson`
  (비용 비율 약 0.26으로 프로세스 시작 지터가 가장 큰 노이즈 원인)가 지배합니다. 작업은 독립적인
  섀도우 workflow에서 `ci.yml`로 옮겨져 `matrix-verdict` 팬인에 합류하고, 섀도우 workflow는
  삭제되었습니다. 베이스라인에는 감사를 위해 보정 방법, 시나리오별 편차, 러너 실행 출처가
  기록됩니다. 선을 넘는 성능 회귀는 이제 보고만 되지 않고 `Test matrix (all legs)`를 실패시킵니다.

- **jq/yq 호환 셸의 네이티브 명령 목록을 clap 명령 트리에 테스트로 고정** —— `compat.rs`의
  `NATIVE_COMMANDS`는 argv의 첫 단어가 pyq 자체 문법인지 jq/yq 표현식인지 판단하지만, 이를 clap
  `Command` enum과 묶는 테스트가 없었습니다. `lib.rs`에만 새 동사를 추가하면 셸이 그것을 표현식으로
  조용히 번역하고 모든 게이트는 계속 초록색으로 남습니다. 새 crate 테스트는 clap의 런타임 API에서
  서브커맨드 집합을 도출하고(네 번째 손으로 복사한 목록은 절대 만들지 않음) 전체 동치를 단언하며,
  실패 메시지에서 어긋난 쪽의 이름을 밝힙니다. cli-parity prek 훅의 대상 파일에도 `compat.rs`를
  추가했습니다.

- **CLI parity 게이트가 두 명령면을 하나로 묶고, 발견한 두 건의 문서 어긋남을 수정** —
  `scripts/check_cli_parity.py`는 Python CLI의 동사를 `app.py`에서 측정하고(cli extra가
  설치되어 있으면 등록된 cyclopts `App`과도 교차 검증), pyq의 동사를 `lib.rs`의 clap
  `Command` enum에서 측정합니다. 손으로 복사한 목록은 비교에 절대 쓰지 않으며, 두 면을
  세 개의 선언 집합(13개 공유, 5개 Python 전용, 9개 pyq 전용)에 맞춥니다. 한쪽이라도
  측정할 수 없으면 종료 코드 2로 거부하며, 이는 결코 통과로 읽히지 않습니다. prek 훅은
  양쪽 CLI 소스에 발동하고, 게이트 자체의 테스트는 합성 트리에서 모든 판정 형태를
  반증합니다. 이를 뒷받침한 감사에서 두 건의 문서 어긋남도 드러났고, 네 언어 모두에서
  수정했습니다: pyq 가이드는 pyq에는 존재하지 않는 `pyq validate --schema`를 기술하고
  있었으며(JSON Schema 검증은 `pyrs-yaml validate --schema`), 지원 범위 표에서는
  pyq만 구현하는 `append`와 `insert`를 Python CLI 열에 표기했습니다. 두 README의
  명령 목록에는 변환 동사 6개와 `completion`이 빠져 있었습니다. 두 가이드에는
  "다른 CLI와의 차이" 절을 추가해 인수 순서, 한쪽에만 있는 플래그, 경로 구문을 설명합니다.
  게이트의 정적-라이브 교차 검증(app.py 데코레이터와 등록된 cyclopts App 대조)에도 이제 전용
  반증 테스트가 있습니다.

- **런타임 증거 게이트가 불완전한 bootstrap 부분 집합을 충돌 대신 거부하도록 변경** —
  `--bootstrap --update --only <시나리오>`는 `--only`로 선택되지 않은 시나리오가 bootstrap
  빈 껍데기에 남겨 둔 빈 ratios 목록 때문에 측정 후 traceback과 함께 비정상 종료되었습니다
  (`ValueError: median of no rounds`). 이제 게이트는 샘플 예산을 소비하기 전에 거부하며, 빈
  채로 남을 시나리오를 모두 나열하고 불완전한 기준선을 절대 기록하지 않습니다. 커밋된 증거의
  손상된 행(타이밍 배열이 없는 샘플, 객체가 아닌 샘플 행, 수치가 아닌 기록 비율) 역시 충돌 대신
  깨끗한 exit 2 거부로 처리됩니다.

- **홀드아웃 입력의 실제 시간 비용을 기록하는 섀도 런타임 증거 게이트를 추가했습니다** — 별도
  워크플로가 프로세스별 샘플, 페이스 프로브로 정규화한 비용 비율, 전체 출처 정보를 산출물로
  보고하며 필수 fan-in에는 참여하지 않습니다. 튜닝용과 홀드아웃 코퍼스는 겹치지 않고 해시로
  검증되며, 시간 측정 없는 재계산 훅이 커밋된 모든 비율을 확인합니다. 강제 적용으로의 전환은
  명시적 스위치가 지킵니다.

- **아키텍처 게이트의 선언 우회 두 가지를 막았습니다** — R2가 이제 크레이트 이름을 완전한
  단어로 대조하므로 `pyrs-yaml`을 `pyrs-yaml-core`나 `pyrs-yaml-cli`에서 빌려 통과할 수
  없습니다. 같은 줄에 두 번째 `workspace-crates:` 마커가 있으면 조용히 무시하지 않고
  측정을 거부합니다.

- **네 언어 아키텍처 문서가 10개 워크스페이스 크레이트를 모두 나열합니다** — 워크스페이스가
  2개에서 10개 크레이트로 늘어난 뒤에도 모든 언어 페이지는 여전히 2개 크레이트 구조를
  그대로 두었습니다. 새 `check_architecture_freshness.py` 게이트가 루트 `Cargo.toml`에서
  크레이트 집합을 도출하고, 네 페이지 각각에 일치하는 `workspace-crates:` 마커를 요구하며,
  마커의 크레이트 이름이 본문에 없으면 거부합니다. prek 훅이 선언과 진실 원천 양쪽을
  검사합니다.

- **공개 설명이 모든 릴리스 형식을 나열합니다** — PyPI, 문서 사이트, crate 매니페스트,
  Rust crate 문서, Python 패키지 docstring이 CSV/TSV와 XML 릴리스 후에도 다섯 형식만
  나열했습니다. 문서 최신성 게이트가 이제 `FORMAT_ROWS`에서 소유 형식을 파생해 각 공개
  설명과 대조하므로, 새 엔진은 모든 독자 대상 설명이 갱신될 때까지 게이트를 붉게 유지합니다.

- **명령 수 게이트가 이제 CSV 브리지를 측정합니다** — 교차 형식 writer 감지를 수동 목록 대신
  `FORMAT_ROWS`에서 파생하도록 바꿔 새 writer family가 자동으로 사각지대 검사에 들어갑니다.
  `to_csv`/`from_csv`를 측정하는 두 시나리오를 추가했고 enforcing image 기준선에도 둘 다
  포함했습니다.

- **텍스트 간 변환이 GIL을 해제합니다** — 여섯 개의 `from_*` 변환기와 `to_toml`/`to_csv`의
  직렬화 구간이 이제 `py.detach` 안에서 실행되어, 큰 변환이 호출 전체 동안 다른 Python 스레드를
  막지 않습니다. Python에서 보이는 시그니처는 바뀌지 않았습니다.

- **가이드 예제가 실제 빌드 산출물과 검증됩니다** — 네 언어 가이드의 Python 코드 블록
  (486개)을 실행하는 게이트를 추가했습니다. 시그네이처 스텁, I/O, 예상 예외 예제는 건너뛰며,
  확장이 없거나 오래된 경우 측정할 수 없다는 이유로 거부합니다.

- **외부 문서의 포맷 설명을 트리와 최근 릴리스에 대조하도록 변경** — 새 `check_doc_freshness.py`
  게이트가 두 README와 최근 릴리스 블록의 명시적 포맷 마커를 `FORMAT_ROWS`가 실제로 가진 엔진과
  비교한다. 출시된 포맷을 아직 진행 중으로 남긴 `ROADMAP.md` Planned 표나 릴리스보다 오래된
  "No scope" 버전도 거부한다. v0.20.0에서 바로 이런 문제가 있었다. CSV/XML은 출시됐는데 README는
  다섯 포맷으로, 로드맵은 여전히 진행 중으로 남아 있었다.

- **Ir 기준선 갱신 시 인용된 하한을 한 번에 다시 지정** — 검사 스크립트의 `--fix`가
  `.ci/ir-baseline.json`에서 `ir-floor:` 표시가 붙은 수치를 다시 쓴다. 키가 있는 시나리오는
  지정된 `@image` 행을, 그 외에는 평면 열을 사용한다. 표시 자체는 바꾸지 않고, 확인할 수 없는
  행은 거부하며, LF로 기록해 줄바꿈 검사에 걸리지 않는다.

- **CSV와 XML에 property tier 추가** — 생성된 CSV는 `from_csv` / `to_csv`를 거쳐 바이트 단위로
  복원되고, 잘못된 입력은 두 판독기가 모두 거부한다. 생성된 XML에서는 `from_xml`과 `load_xml`이
  같은 값 그래프를 반환한다. format matrix의 property 칸이 `no`에서 `yes`로 바뀌고, writer가 없는
  XML의 round-trip은 `n/a`로 남는다.

- **musllinux의 apk 의존성을 태그 전에 검사하도록 변경** — 주간 이미지 드리프트 센티널이
  `alpine:latest`에서 휠 테스트에 필요한 패키지를 실제로 확인하고, 데몬이 없는 검사기가
  `publish.yml`에서 `py3-packaging` 등 필수 패키지가 빠지면 실패한다.

- **알려진 잔여 항목에 소유자와 3개 릴리스 주기의 검토 시점을 추가** — `.ci/known-residuals.json`의
  각 항목이 `QUALITY_MATRIX.md`와 같은 역할 소유자와 종료 조건을 마지막으로 확인한 릴리스를
  기록한다. v0.20.0 검토에서는 다섯 항목 모두 미달이므로 이유를 적어 품질 ledger에 유보했다. 다음
  검토는 v0.23.0이며, 다시 검토할 때까지 게이트가 실패한다.

#### 수정

- **XML 스캐너가 더 이상 제곱 복잡도가 아닙니다** — 줄/열 계산을 매 토큰마다 접두어 전체를
  다시 훑는 대신 전방 동기 지점에서 진행하도록 바꿨습니다. 2만 요소 문서가 약 23초에서
  약 0.07초로 줄었고 오류 위치는 바이트 단위로 동일합니다.

- **P0 문서 불일치 3건 수정** — 설정 튜토리얼의 점 표기 `get()` 호출을 `find()`로 바꿨고
  (`get`은 리터럴 키 조회), i18n 가이드에서 구문 분석 오류가 현지화된다는 설명을 없앴으며,
  로드맵의 실패한 태그 절이 릴리스된 v0.20.0과 모순되지 않게 했습니다.

- **`workflow_dispatch`로 실행한 `Publish`는 `SKIP_PUBLISH`를 표시하고 Release job을 실행하지 않음**
  — tag가 아닌 ref에서는 모든 leg가 green인데 게시 단계만 skipped되어 게시 성공으로 오해할 수
  있었다. 실행 제목을 빌드 canary로 명시하고 Release job은 `refs/tags/`에서만 실행하도록 제한했으며,
  `tests/test_publish_toolchain.py`가 두 조건을 함께 검증한다.

</details>

### [v0.20.0] — 2026-12-05

<details markdown="1">
<summary>CSV/TSV 및 읽기 전용 XML 엔진 · pyq 오타 제안 · 명시적 키 뒤 빈 본문의 chomping</summary>

#### 추가

- **`pyrs-csv`는 YAML 허브가 쓰는 같은 AST를 통해 CSV/TSV를 읽고 쓴다** — `pyrs-json`,
  `pyrs-toml` 옆에 새로 선 엔진 crate. 헤더 행이 매핑의 키가 되고, 각 셀은 YAML 코어 스키마로
  유형이 정해진다(`007`은 `007` 그대로 정수로 해석되고, `true`는 불리언, 빈 셀은 null). 전달되는
  것은 언제나 셀의 **원문**이므로 CSV → YAML → CSV 왕복은 원래 바이트열을 그대로 재현한다. 열 수가
  맞지 않는 행과 중복된 열 이름은 위치를 붙여 거부되며 조용히 보정되지 않는다. 호출 지점은
  `pyq from-csv` / `pyq to-csv`와 `pyrs_yaml.from_csv` / `to_csv` / `load_csv`. TSV는 같은
  엔진의 탭 구분 버전이다. CSV는 여기서 교환 형식이며, 편집 가능한 표현은 여전히 YAML이다.

- **`pyrs-xml`은 공유 AST로 XML을 읽기만 한다** — `pyrs-csv` 옆에 놓인 새
  `#![no_std]` 엔진 crate. 요소, 속성, 주석, 처리 명령, 문자 데이터는 `+` 접두사
  (`+@attr`, `+content`, `+c_<n>`, `+p_<n>`)로 매핑되고 속성이 없는 텍스트 전용
  요소는 그대로 스칼라입니다. `007`, `true` 같은 문자열은 문자열로 남습니다.
  DTD, `<!ENTITY`, 선언되지 않은 참조는 마크업 경계에서 안정적인 `E-XML-*` 코드로
  거부되므로 엔티티 확장과 외부 참조는 구조상 불가능합니다. 호출 지점은
  `pyq from-xml` 과 `pyrs_yaml.from_xml` / `load_xml` 이며 `--no-comments` /
  `--no-pi`, `comments=` / `pi=` 로 해당 부분을 버릴 수 있습니다. 이 슬라이스에는
  기록기가 없어 `to-xml` 과 `to_xml` 은 없습니다.

- **`pyq`는 오타가 난 명령과 어긋난 호환 표현에 가장 가까운 형태를 제안한다** —
  `fro-xml`은 `from-xml`을, `slect(...)`는 `select(...)`를 제안하지만, 의도적으로
  없는 `to-xml`은 이름을 대며 거부할 뿐 제안하지 않는다. 파일 없이 stdin을 읽는
  명령은 stdin이 대화형 단말이면 무한정 기다리는 대신 짧은 도움말을 출력하고 끝난다.
  파이프 입력과 명시적 파일은 그대로다.

#### 변경

- **명시 키 자체가 block sigil를 가져도 빈 body의 chomping을 잃지 않는다** —
  issue #814의 `yaml_roundtrip` 크래시 3건은 모두 `0|,': |+` 형태의 키를 가졌다.
  reader의 명시 키 fallback은 줄의 *첫* `|`를 취해 뒤의 `,': |+`를 헤더 문법이 거부하므로,
  줄 끝의 실제 `|+`는 시도되지 않고 빈 body가 Clip으로 읽혔다(매 라운드 1바이트씩 손실,
  8개 writer 형태 모두에서 발생). fallback은 이제 줄의 모든 sigil를 순회하며 뒤가 유효한
  첫 번째 것을 취한다 — 메인 스캔과 같은 "첫 유효 뒤" 규칙이라 인용 키나 anchor 내부의
  sigil는 계속 거부된다(#800). 3건은 도달 가능한 seed로 `fuzz/seeds/yaml_roundtrip/`에 저장되었다.

- **속성 계층은 issue #812 형태의 chomping 드리프트를 더 이상 `BlockRestyled`로 분류하지 않는다** —
  빈 block body가 `Keep`를 선언하고 block 컨텍스트에 있을 때는 기록기가 헤더를 그대로 쓰고 판독기도
  그대로 읽는 유일한 위치이므로, `|+`가 `|`로 돌아오는 것은 정규화가 아니라 헤더 손실이다.
  `diff_trees`는 이 경우를 `effective_chomping`으로 판정해 residual로 보고한다. 인용·인라인·flow
  컨텍스트·매핑 키에는 잃을 헤더가 없고 `Keep`가 아닌 선언에는 선언과 재독 사이에 규칙이 있으므로
  기존의 이름 붙은 정규화로 남는다. block scalar 생성기는 이제 빈 body를 생성할 수 있어 이 형태가
  fuzz뿐 아니라 속성 계층에서도 도달 가능하며, 새로 도달한 빈 plain token이 `~`로 쓰일 때는 값
  변화가 아니라 `NullToken`으로 분류된다. 최소 seed `? 0?,': |+`는 이름 붙은 회귀 테스트로 재생되며,
  이번 변경 전에는 실패했다.

- **멱등성 코퍼스 게이트는 issue #808의 발견 입력 두 개를 도달 가능한 seed로 넣는다** —
  명시 키 seed는 파싱된 AST에서 세고(코퍼스 103, 하한 93), 기록기가 중복하던 note 소유
  술어(pair 행 슬롯, header 위치, marker 형태)는 단일 함수로 합쳐지고, 기록된 1,944개의
  shape별 seed emission은 바이트 단위로 그대로다.

#### 수정

- **명시적 키 뒤의 빈 블록 스칼라가 왕복 전체에서 chomping 지시자를 유지한다** — 리더가 보고한
  이 스칼라의 스팬 시작은 키 본문을 닫는 `:`였고, `|`/`>` 헤더가 있는 줄보다 한 줄 아래였습니다.
  그 결과 지시자가 헤더 스캔 범위 밖에 떨어져 `|+`가 `|`로 읽혔고, 다음 출력에서 `+`가 다시
  사라졌습니다(GitHub issue #812, libFuzzer `yaml_roundtrip` crash-5f393a17). 이제 헤더는
  명시적 키 닫힘 줄의 바로 위 줄에서 복구되며, 따옴표 붙은 키 안의 sigil을 헤더로 오인하지 않게
  하는 동일한 끝자리 문법을 사용합니다.

- **퍼징이 기록기가 자기 리더가 거부하는 문서를 내보내는 것을 발견했다** — 병합 확장의 고아
  앵커 복구는 형제 별명 키와 충돌했던 태그 붙은 키를 되살려, 하나의 매핑에 `! ""` 키가 두 개
  나타날 수 있었다. 다시 쓰인 태그 붙은 키는 이제 병합 필터와 같은 동일성 술어로 접힌다.
  Chomping Keep은 텍스트에 `?` 문자를 담은 명시적 키 뒤에서도 살아남는다. 블록 스칼라 헤더
  스캐너는 토큰의 시작이 아닌 한, 따옴표를 여는 `?`를 지시자로 다루지 않는다.

- **issue #800 퍼징에서 나온 두 형태에 대해 `to_yaml`이 다시 한 번에 수렴한다** — 주석을 가진
  값의 merge key는 두 번째 포맷에서 키의 주석이 pair 줄과 그 위 줄 사이를 오가지 않는다. 명시적
  키 쌍 뒤의 블록 스칼라에서는 인용된 키 안의 지시 문자 `>`가 실제 `|` chomping 지시자를
  가리지 않는다. 두 최소 입력은 이제 이름 붙은 회귀 테스트와 도달 가능한 fuzz seed다.

</details>

### [v0.19.1] — 2026-11-23

<details markdown="1">
<summary>호출 지점에서 이름 지운 방침 · 중복 키 · 주석 위치 · 리더의 주석 상한 · 한 번 출력으로
정산되는 편집 · 강제 이미지로 끄는 하한</summary>

측정의 내력 — 어떤 실행이 무엇을 거부했고, 어떤 귀인이 나중에 철회됐는지 — 는
  [`docs/dev/quality-ledger.md`](https://github.com/Malone-Dev-X/pyrs-yaml/blob/main/docs/dev/quality-ledger.md)에
  있습니다. 이 글은 호출자에게 무엇이 바뀌었는지를 적습니다.

#### 추가

- **`duplicate_keys=`는 읽는 쪽의 중복 키 방침을 이름 지운다** — 깃발 하나에, 오늘 정체성별 대답이
  넷입니다: `a: 1` 곁의 `a: 2`는 `YamlDuplicateKeyError`를 발생시키고, `: 1` 곁의 `: 2`는 마지막
  짝으로 접히고, `0set: 1` 곁의 `!base 0set: 2`는 둘을 남기고 `to_dict()`만 거부하며, `'a': 1` 곁의
  `a: 2`는 발생시킵니다. `as_is`(기본값)는 그 대답들 *그 자체*이고, `error`는 null 키와 merge 키도
  거부하며, `last_wins`는 `allow_duplicate_keys=True`가 언제나 뜻해 온 것이고, `first_wins`는 앞선
  짝을 남기고 접힌 짝의 주석과 앵커를 그것으로 옮깁니다. 두 철자를 함께 넘기면 거부되고, 알 수 없는
  값은 뜻하는 넷을 이름 지으며, 모든 읽기 진입점과 열두 CLI 명령이 `--duplicate-keys`를 받습니다.
  퍼즈 대상은 기본값으로 읽으므로, 이름 지은 세 대안은 아직 그 계층에 들어오지 않았습니다.

- **`note_placement=`과 `on_duplicate=`이 남은 모호함을 호출 지점에 놓는다** — `&a` / `!tag` 헤더
  아래에서 쓰기는 짝의 뒷주석을 읽는 쪽이 그 위로 정리하는 자리가 아니라 헤더의 빈간격에
  두었습니다. `note_first`(기본값)는 읽는 쪽이 놓는 자리에 쓰므로 첫 출력이 고정점이고,
  `header_first`는 예전 배치를 정착하지 않는 것으로 문서화해 남깁니다. 두 키는 태그나 앵커로만
  구별되는 같은 이름을 철자할 수 있어서, 하나를 지우면 나머지가 다시 읽을 때 그 이름으로
  답했습니다. `delete(path, on_duplicate=...)`은 `one`(기본값), `all`,
  `error`(`duplicate-key-target`, 트리는 그대로)에 답고, `delete_path_with_policy`는 앵커 방어막을
  다시 돌려 별칭이 아직 이름 지우는 정의는 매달린 채 출력되는 대신 거부됩니다.

- **`load_json_lines(text)`는 NDJSON을 한 줄씩 읽는다** — `__next__`마다 문서 하나를 풀어내는
  반복자이므로, 10,000 레코드 스트림은 전체 3.861 ms에, 첫 레코드까지 0.343 ms에 읽히고 줄별
  `load_json`은 8.440 ms입니다. 빈 줄과 주석뿐인 줄과 계속되는 줄은 줄을 이름 지어 발생시킵니다.
  선택하는 `parallel` 기능은 샤드마다 자기 수신기와 스레드를 줍니다: 200,000 줄은 수신기 하나로
  112.3 ms, 수신기 24개로 18.9 ms(5.96x)입니다. `parse_file`은 파일 전체 할당 하나를 떨어뜨리는
  선택적 `mmap` 경로를 얻고, 기본은 꺼져 있습니다.

- **스트림은 소비자가 말하면 멈추고 모든 이벤트는 자기 바이트를 이름 지운다** —
  `parse_stream(..., on_event=...)`은 첫 콜백 전에 모든 것을 모았으므로 `False`도 전체 탐색의 값을
  지불했습니다. `EventSink`은 이제 `ControlFlow`를 돌려줍니다. `False`가 멈추는 것은 형식의
  사실입니다: JSON/JSON5는 다음 이벤트의 바이트 앞에서 멈추고, TOML은 출력을 멈추므로 거부된 문서는
  여전히 먼저 발생하며, YAML의 어댑터는 되돌릴 수 없는 분석을 마친 뒤에도 전달을 멈춥니다 —
  `load_stream`은 YAML의 증분 표면으로 남습니다. 모든 `StreamEvent`는 `offset`/`end`를 싣고 이벤트
  dict들도 두 키를 얻습니다. 덤퍼는 로더가 돌려주는 tuple을
  받습니다(`safe_dump(safe_load("? [a, b]\n"))`는 받아들인 입력에서 발생했습니다); 안쪽 키 계열은
  여전히 `unhashable type: 'list'`를 발생시킵니다.

- **테스트 계층은 어두웠던 면들을 얻었습니다** — 형식 간 주석 다리(`json -> jsonc`와 다른 네 편방향
  짝이 한 번도 밟히지 않았습니다), YAML 형 키를 가진 문서에 대한 JSON Schema 표면의 속성 계층, 세
  방언에 걸친 JSON 트리 동등, 옛 생성기가 닿지 못한 계열을 이름 지우는 생성형 Python 잎(`bytes`,
  날짜, `Decimal`, 상한 없는 정수), 그리고 호출 지점이 없는 공개 호출 가능 것을 거부하는 API 호출
  표면 관문 — 그 관문은 `get_plugin`과 `YamlDocument.flush_source`가 한 번도 호출되지 않았음을
  찾아냈습니다. 퍼즈 코퍼스도 정리가 붙었습니다: 시드 없는 산출물은 `former-crash-*.seed`로
  보관되고, 대상마다 발견과 함께 issue 하나가 등록되며, 대상별 시드 개수가 게시되고 관문이
  걸렸습니다.

#### 수정

- **접힘이 유일한 정의를 떨어뜨린 별칭은 그 사용이 닿을 수 있는 자리에서 정의를 얻는다** — 중복 키
  접힘이 `x`를 정의한 짝을 떨어뜨리고 살아남은 `&x`는 별칭 뒤의 키에 얹히므로 `*x`는 모든 `&x` 위에
  출력되고, 읽는 쪽은 자기 출력을 `found unknown anchor`로 거부했습니다. 수리는 이제 그 이름이 이
  사용 *앞에* 정의되는지 묻고, merge 통과는 자기가 지우는 살아남은 것을 inline하며, `delete_path`는
  키 노드의 앵커도 읽습니다. 별칭에서 다시 쓴 키는 떨어지는 자리에서 접히고, 따옴표로 끝나는 앵커
  이름은 다시 읽을 때 따옴표 지은 노드를 여는 대신 그 이름을 지킵니다.

- **다섯 왕복 모양이 첫 출력에서 고정점에 닿는다** — `?` 마커 본문 안의 첫 항목 주석이 더 이상 마커
  위로 올라가지 않고, 블록 순서의 첫 항목이 자기 줄표 아래에 선행 스택을 남기고, 마커 올림이 넘지
  말아야 할 헤더를 넘지 않고, 태그뿐인 닫기가 아래 줄을 늘릴 때 주석이 값을 두 줄로 나누지 않으며,
  컨테이너의 마지막 짝을 지워도 그 주석이 짝 줄로 끌려가지 않습니다. 각각은 `yaml_roundtrip` 또는
  `edit_yaml` crash 입력이었고, 그 입력들은 seed로 보관됐습니다.

- **노드 메타데이터만 구별할 수 있는 키는 거부된다** — 읽는 쪽은 태그 달린 키를 통째 노드로
  견줬는데 쓰기는 스타일과 앵커를 선택하므로, 자기 출력이 `duplicate key`로 돌아왔습니다. 키는 이제
  태그와 값으로 추적되고 — YAML 스칼라의 동등입니다 — merge도 같은 것을 묻습니다; 쓰기가 똑같이
  철자하는 두 컨테이너 키는 컨테이너 키가 무엇으로 철자되는지 쓰기에 물어서, 다시 읽을 때 둘이 같게
  돌아오면 그 소스를 거부합니다. 사상은 텍스트로 키를 잡으므로 `c: 0` 곁의 `!A c: "!"`는 TOML 읽는
  쪽이 거부하고 `json.loads`가 하나로 접은 항목들을 출력했습니다: 두 쓰기는 이제
  `YamlSerializeError`를 발생시키고 `to_dict`/`safe_load`는 텍스트를 이름 지어 `YamlTypeError`를
  발생시킵니다. `to_yaml()`은 그대로입니다.

- **반복된 JSON 키는 자기가 교체하는 값 안의 주석을 지킨다** — 중복 접힘은 첫 위치와 마지막 값을
  남기되 떨어지는 키와 값 노드의 주석만 넘겼으므로, 떨어진 컨테이너 안의 주석은 그것과 함께
  사라졌는데 이벤트 스트림은 여전히 그것을 보고했습니다. `subtree_notes`는 이제 노드와 그 아래
  전체를 소스 순으로 모으고, 반복 사이에 주석 달린 키는 뒤에서 두 번째가 아니라 마지막 값을
  남깁니다. 요소의 두 주석 짝은 서로 덮어쓰지 않고 한 칸에 앉고, 루트의 줄 끝 주석은 모든 진입점이
  출력합니다: `{"a": 1} // after`는 더 이상 `{"a": 1}`으로 왕복하지 않습니다.

- **JSON5는 숫자처럼 보이기만 한 문자열을 인용하고, 그 거부는 자기 문법을 이름 지운다** —
  bare-token 시험은 수치 검사 앞서 선행 부호 하나를 벗겼으므로 `+-33337333333373333333733333`가 이
  엔진의 읽는 쪽이 거부하는 bare 토큰으로 출력됐습니다. 부호 없는 본문 위의 선행 `+`만이 JSON5
  철자이므로 `+7`과 `+1.5`는 bare 토큰을 남기고 그런 문자열은 인용됩니다. 키 자리에서는 메시지가
  인용된 키를 요구했는데 JSON5는 bare 식별자도 받습니다; 이제 문구는 방언 자신의 깃발에서 오고,
  엄격한 JSON과 JSONC는 기존 문구를 그대로 남깁니다.

- **살 자리가 없던 TOML 주석이 읽힌다** — `to_toml("sec: # note\n  x: 1\n")`은 `[sec]\nx = 1\n`을
  돌려주었습니다: 절 통과는 매핑 자신의 행 내 칸만 읽는데 허브는 키 노드의 키 줄 주석을 넘깁니다.
  멤버의 주석 칸 다섯도 읽히지 않았고, 요소 주석 하나는 두 번 쓰였습니다. 모든 짝이 지불합니다:
  강제 이미지에서 `to_toml_medium` +1.58 %, `to_toml_long_strings` +1.25 %.

- **점 경로도 다른 모든 하강과 같은 상한에 묶인다** — `parse_inline_table`은 멤버 키 경로를
  `parse_value` 밖에 펼쳤는데 `DEFAULT_MAX_DEPTH`가 일하는 자리가 바로 거기이므로, 1,059 구분은
  `from_toml`이 받고 1.1 읽는 쪽은 거부했으며, 긴 경로는 native 스택을 넘칠 수 있었습니다(2 MiB
  스레드에서 `0xC00000FD`). 두 하강은 이제 하나의 예산을 씁니다: 1,000 구분은 왕복하고 정착하고,
  1,001은 형식 있는 `max depth exceeded`입니다.

- **등록된 handler는 자기가 주장하는 스칼라의 주인이다** — 두 쓰기는 등록부에 물기 전에 배열 경로와
  숫자 프로토콜에 물었으므로, `numpy.ndarray`의 handler는 졌고 `__bool__`만 가진 클래스는 AST
  경로가 내는 줄과 다른 줄에 써졌습니다; 검사는 float 모양만을 위해 쓰였으므로 `__index__`를 가진
  `python_type`은 건너뛴 채 `Money(500)`이 맨 정수로 덤프됐습니다. handler 조회는 이제 모든
  자리에서 먼저 옵니다; `int`나 `int` 하위 클래스는 정수 철자를 남기고, `str` handler는 텍스트를
  그대로 둡니다.

- **NumPy 배열을 덤프하는 일은 Python 3.15에서 더 이상 프로세스를 끝내지 않는다** — 배열 경로는
  `rust-numpy`로 객체를 캐스트해 그 메모리를 읽었고, `cp315-abi3t` wheel은 그것을 건전하게 할 수
  없습니다; `safe_dump(numpy.arange(8))`는 segmentation fault로 종료 139를 남겼습니다. 경로는 이제
  배열에게 자기 `dtype`과 `shape`과 `tobytes()`를 물어 그 버퍼를 Rust에서 해독하므로, 어떤 산출물도
  numpy C API에 닿지 않습니다. 두 결함이 함께 쓰러졌습니다: 전치된 view가 전치되지 않은 격자를
  썼고, 숫자 프로토콜이 한 요소 배열에 차원을 떨어뜨려 답으므로 출력되는 모양이 설치된 numpy에
  좌우됐습니다.

- **주석은 더 이상 자기 줄을 끊을 수 없고, 블록 스칼라는 자기가 담은 줄바꿈을 철자할 수 있다** —
  생성기는 주석 텍스트를 인쇄 가능한 ASCII로만 그렸으므로, 한 줄 주석 carrier가 빚는 평탄화에 닿는
  속성 시험이 없었습니다; 줄바꿈도 그리자 두 쓰기가 줄바꿈 뒤의 텍스트를 문서에 넣어서 속성 넷이
  빨개졌습니다. 두 쓰기는 이제 줄바꿈을 한 칸으로 평탄화하고, 줄바꿈을 담은 블록 스칼라는 `~`로
  잃는 대신 그것을 인용합니다.

- **한 줄 문서의 스트리밍은 다시 선형 시간이다** — `LineTable::line_col`은 이벤트마다 줄의 시작부터
  문자를 다시 세었으므로, 줄바꿈이 없는 소스는 이벤트마다 O(n)을 지불했습니다: 1.5 MB minified JSON
  배열은 224,006 이벤트를 보고하는 데 4.9 s를 썼습니다. 이제 19 ms에 스트림됩니다. JSON과 TOML이 그
  표를 공유하고, YAML은 자기 위치를 계산해 이 비용을 낸 적이 없습니다.

- **아무것도 매기지 않은 측정 위에 초록을 보고할 수 있던 관문과 방어막** — 여섯 checker 스크립트가
  빈 glob이나 읽히지 않는 경로 목록이나 아무것도 매칭하지 않는 `--only` 이름에 OK를 출력했고, 여섯
  모두 이제 종료 2입니다; 빈 iterable에서 통과하던 스위트 assertion 열 개는 실측 개수를 적는 하한을
  얻었습니다. 어떤 requirement 파일도 적지 않은 `importorskip`으로 `psutil`을 물었던 메모리 상한 —
  모든 레그가 커버리지처럼 읽히는 건너뜀을 보고했습니다 — 은 이제 stdlib `tracemalloc`의 스케일
  불변량입니다(2,000줄과 200,000줄 모두에서 3,168바이트가 추적되고, 버퍼링하는 통과는
  199,854,440바이트입니다). `yaml_edit` 순위표 행은 "더 새로운 릴리스"를 탓했지만 못박은 build는 세
  픽스처 전부에서 발생했습니다: 0.2.0이 설치돼 있고 그 행은 자기가 매기는 것에 관문됩니다.

- **보고된 퍼즈 발견이 더 이상 사라지지 않는다** — 다운로드는 archive 루트를 crash 디렉터리에
  그대로 풀었으므로 `artifacts`와 `collected`라는 유령 대상 둘이 만들어졌고, 한 archive의 입력 셋은
  issue 두 건으로 등록됐습니다; 계수는 `-eo pipefail` 아래 `grep -c .`를 썼으므로 빈 archive가 등록
  전에 단계를 끝냈고; panic 서명은 첫 콜론에서 멈췄습니다 — 그것이 다섯 번 연속 scheduled 실행이
  분류할 것 없이 빨갛게 돌아온 이유입니다. 이제 대상은 어느 루트 뒤의 구분이고, 0도 보고할
  개수이며, 서명은 위치와 메시지의 첫 줄을 남깁니다.

- **게시된 문서 바로잡기** — `Node.is_valid()`는 수정된 문서도 거부한다고 적혔지만 그것은 문서
  참조만 시험합니다; 같은 `repr`은 낡은 노드, 존재하지 않는 경로, dict 사상이 거부하는 경로를
  하나로 섞습니다 — 읽기는 전부 `to_dict()`를 통하기 때문입니다. `rumdl fmt`의 MD038 "고침"은 code
  span *안의* 공백을 지워, 훅이 `Passed`를 출력하는 동안 다섯 미러와 대장을 조용히 다시 썼습니다;
  MD038은 이제 비활성화됐습니다. 번역된 changelog 페이지는 섹션을 버전 제목과 같은 단계에 두어
  사이트가 각각을 자기 버전의 형제로 렌더링했고, 미러 검사도 그것을 확인합니다.

- **주석 스택은 더 이상 리더의 주석 버퍼에 맞을 필요가 없고, 마커 올림은 스택이 실제로 쓰일 자리를
  묻습니다** — #795 직후 main에서 나타난 세 개의 퍼즈 크래시 뒤에는 두 개의 체계적 원인이 있습니다.
  collection 항목의 값이 아직 풀리지 않은 동안 읽는 쪽은 연속 주석을 버퍼링하다 granit의
  `max_buffered_comment_events`(96)를 넘으면 거부했는데, 블록 본문의 스택은 읽는 쪽이 보고하는
  소유자를 바꾸지 않고는 항목 위로 옮겨질 수 없으므로, 더 긴 주석 벽에는 안정한 표기가 존재하지
  않았고 유한한 상한은 모두 퍼저의 시한폭탄이었습니다(버퍼된 주석 104개의
  `former-crash-b1e3bb70` / `former-crash-dc3ade22`; 그들의 주석 100개 선례
  `former-crash-c5f32014`가 넘은 것도 같은 상한입니다). AST와 스트림 두 수신 경로에서 이 상한은
  이제 무한으로 읽힙니다. 별개로, explicit key 올림은 flow 표기 항목의 스택을 대시 아래에
  남겨두었는데 쓰기는 그 항목을 대시 줄에 철자했으므로, 읽는 쪽은 그 줄을 시퀀스 소유로 기록했고
  다음 출력이 스택을 `?` 위로 끌어올렸습니다(`former-crash-7c96b92b`); 올림의 술어는 이제 쓰기의
  배치 규칙을 그대로 반영합니다(`docs/dev/quality-ledger.md` (mw)).

- **`<<`를 자기 키들 아래에 중첩한 매핑 merge 소스는 orphan 수리가 그것을 inline하기 전에
  풀립니다** — merge 값이 풀림을 필요로 하는지 결정하는 검사는 소스 자신의 키만 읽었으므로, 한 단계
  더 깊은 `<<`(` : <<: *b` 위의 `<<: &b`)는 merge가 자기 항목을 소비한 뒤 orphan 수리가 inline하는
  복제본 안에서 풀리지 않은 채 남았습니다: 첫 출력은 merge 줄을 남기고, 두 번째 읽기가 그것을
  풀었고, 항목은 `~: {}`로 접었습니다(퍼즈 시드 `former-crash-ec31f2ea`; 시퀀스 소스 쌍둥이
  `former-crash-b3c57280`은 이미 정산돼 있습니다 — 시퀀스 소스는 자기 항목들을 검사하므로). 검사는
  이제 하위 트리 전체를 걷으므로, 매핑 소스는 시퀀스 소스가 이미 그랬던 것과 같은 조건에서
  풀립니다(`docs/dev/quality-ledger.md` (mv)).

- **시퀀스 항목의 주석은 그것이 속한 헤더 위로 올라갑니다** — 블록 컨테이너는 자기 주석 스택을
  대시 아래에 두고, 항목의 값이 `&a` / `!tag` 헤더 줄로 열릴 때 그 꼬리는 헤더 아래의 빈간격이며,
  거기서 granit은 주석을 *헤더의* 노드에 기록합니다: 첫 출력은 `- ` / `  !fuzz6 ` / `  # fuzz 47` /
  `  - &a0 [{}]`을 썼고 두 번째는 주석을 `!fuzz6` 위로 올렸습니다(퍼즈 시드
  `former-crash-fb62e776`, record 7, `edit_yaml` 코퍼스의 새 결정적 재생이 찾았습니다). 스택은
  이제 항목 자신의 열에서 헤더를 건너는 줄 쓰기를 통과하고, 헤더가 위에 없을 때와 정확히 같은
  자리에 덧붙습니다(`docs/dev/quality-ledger.md` (mr)).

- **정렬 출력은 첫 라운드에서 정산됩니다** — 머리말 올림은 소스의 첫 짝을 읽는데 정렬 출력은 다른
  짝을 썼으므로, 그 짝의 스택이 헤더와 본문 사이에 남았고 출력은 두 번째 라운드에서만 정산됐습니다
  (퍼즈 시드 `former-crash-8d630b22`). 올림은 이제 출력이 첫째로 쓰는 색인을 받습니다 —
  `sort_keys`가 켜져 있으면 정렬 순서가 공급합니다. 그리고 정렬은 사용을 정의 위에 놓을 수
  있었습니다: `~: {abase: &x 1}` 위에 `use: *x`를 출력하면 이 엔진 자신의 읽는 쪽이 "found unknown
  anchor"로 거부하는 텍스트가 나왔는데, parse 시점의 orphan 수리는 그것을 만들어낸 쓰기를 도울 수
  없으므로, 앵커 이름을 국소적으로 정의와 사용 양쪽으로 하는 매핑은 소스 순서를 유지합니다 — 매핑
  주변에서 정의된 이름은 이미 범위 안에 있으므로, 재정렬로 깨질 수 있는 것은 국소 짝들뿐입니다
  (`docs/dev/quality-ledger.md` (mp)).

- **쓰기의 기하 산술은 호출자가 아는 열을 받습니다** — `indent_offset: 2`에서 짝의 줄에 탈 수 없는
  주석이 `&a` / `!tag` 헤더 아래에 쓰였고 다음 라운드가 그것을 올렸습니다: 빈간격 걷기는 아직 꼬리가
  쓰지 않은 텍스트에서 본문의 들여쓰기를 재어 0을 읽고 들여쓰기 2 헤더에서 멈췄습니다; 걷기는 이제
  호출자가 아는 열을 받아 헤더를 건너므로, 주석은 첫 출력에서 그것 위에 남습니다. 그리고 `- ` 뒤에서
  첫 짝이 열리는 `indent_sequence: 4`의 컴팩트 항목은 두 번째 짝을 `indent_width + 4`에 썼는데 첫
  키는 `indent_width + 2`에 앉아 있었고, 읽는 쪽은 더 얕은 줄을 거부합니다("mapping values are not
  allowed in this context", 퍼즈 시드 `former-crash-094d4d6a`); 짝의 열은 첫 키가 닿은 자리이지
  블록 본문 걸음이 아니므로, 쓰기는 이제 전자를 씁니다(`docs/dev/quality-ledger.md` (mp)).

- **merge가 소비하는 노드의 앵커는 orphan 수리에 도달합니다** — 네 `yaml_roundtrip` 모양이
  잘못됐습니다. 셋은 출력 안에 별칭이 남고 정의는 어디에도 없는 것으로 끝났습니다: 중첩 `<<`가
  복제본 위에서 풀리는 동안 수리는 맨 본문을 inline했습니다(`<<: &b` / ` <<:` / `  : *b`,
  crash-91652883); 앵커는 확장이 찢어 놓은 항목 매핑 위에 앉아 있었습니다(`<<:` / `- &b` / ` : *b`,
  crash-0fae03be); 그리고 매핑이 아닌 항목 하나가 시퀀스 소스 전체를 무효화해, 트리는 앵커를 간직한
  채 문서는 그중 하나를 별칭으로 남겼습니다(`<<:` / `-` / `- &b : *b` / `: *b`, crash-8baf41a3).
  넷째는 소비된 항목이 정의한 앵커를 merge하는 시퀀스 항목을 통해 맨 본문의 `<<`를 남겼고
  (`<<: &b` / `- <<: *b` / `: *b`, crash-b3c57280), 다음 읽기는 그 항목을 `{}`로 만들었습니다.
  수리는 이제 확장이 푼 본문을 받고, 찢어 넣은 항목 자신의 앵커를 등록하며, 무효화된 소스의 앵커를
  항목과 함께 버리는 대신 수리에 넘깁니다(`docs/dev/quality-ledger.md` (mc)).

- **중복 키 접힘은 키 텍스트가 아니라 merge 통과 자신의 정체성을 묻습니다** — 키를 텍스트로 겨루던
  접힘을 두 모양이 빠져나갔습니다: `! <<: ~` 위의 `!G <<: ~`가 한 짝으로 돌아와 쓰기가 이미 출력한
  짝이 다음 읽기에서 사라졌고(libFuzzer `yaml_roundtrip` crash-85764e37), 같은 키 줄을 쓰는 두
  매핑(`? ! "": ~` — 하나는 빈 맨으로, 하나는 빈 literal로 철자)은 접힘을 둘 다 살아남아 출력이 그
  짝을 두 번 실었습니다 — 그 텍스트는 이 엔진 자신의 읽는 쪽이 거부합니다(libFuzzer
  `yaml_roundtrip` crash-0810c8b4). 값-키 검사는 이제 맨 무태그 `<<`만 merge하는 merge 통과 자신의
  정체성을 묻고, 접힘은 읽는 쪽 자신의 키 탐지, 받는 매핑의 flow 표기로 돌리는 write-and-read-back
  `duplicate_complex_key` 실행을 묻습니다(`docs/dev/quality-ledger.md` (md), (ly)).

- **시퀀스 항목의 주석 스택은 대시 위에 쓰입니다** — 대시 아래의 주석은 읽는 쪽이 아직 항목의 값을
  풀지 않은 자리에 앉으므로, 읽는 쪽은 주석을 풀 때까지 버퍼링하다 granit의 96-이벤트 한도를 넘으면
  거부합니다: 선행 주석 100개를 실은 스칼라 항목은 대시 아래의 모든 줄을 출력했고 출력은 다시
  읽히지 않았습니다("too many consecutive comments before resolving collection entry", libFuzzer
  `yaml_roundtrip` crash-c5f32014; 주석 100개가 실패하는 가장 좁은 개수입니다). 스칼라와 flow 항목은
  이제 스택을 대시 위에 실어 어떤 길이로도 다시 읽힙니다; 블록 컨테이너는 자기 스택을 아래에
  유지합니다 — 대시 위에서는 읽는 쪽이 주석을 감싼 시퀀스에 보고하고 매 라운드 스택을 한 단계씩
  올리기 때문입니다(`docs/dev/quality-ledger.md` (me)).

- **`<<`를 이름 지우는 편집은 읽는 쪽이 유지하는 키를 씁니다** — 맨으로 쓰인 목적지는 값이 별칭이나
  컨테이너일 때 merge 연산자로 읽히므로, `<<: *x`로 출력된 옮겨진 짝은 다음 읽기에 소비되고
  호출자가 놓은 항목은 사라졌습니다(libFuzzer `edit_yaml` crash-32aeadbf). 편집이 만드는 키는 이제
  인용돼 출력됩니다(`"<<"`) — YAML 1.1 표기가 이미 따르는 규칙입니다; 문서 자신이 맨 `<<:`로
  철자하는 목적지는 새 값이 소비될 때 거부됩니다(`cannot-edit-merge-key`) — 다시 인용하면 문서가
  쥔 키와 다른 키를 돌려주게 되기 때문입니다(`docs/dev/quality-ledger.md` (mc)).

- **대시 위로 올려진 주석은 그것이 내려앉는 태그뿐 줄의 값을 지불합니다** — 주석이 갈 곳이 없는
  시퀀스 항목은 대시 위에 놓입니다; 앞 항목이 빈 태그 스칼라였다면 `!t:`는 그것을 닫는 `~`를 아직
  기다리고 있었고, 그 사이에 끼어든 주석이 대기 마커를 낡게 만들었습니다: 첫 출력은 맨 `!t:`를
  남겼고 `~`는 다음 라운드에야 쓰였습니다(libFuzzer `edit_yaml` crash-beb3428d). 닫기는 이제 주석이
  삽입되기 전에 돕니다 — 짝 쓰기들이 이미 그러하듯이(`docs/dev/quality-ledger.md` (mu)).

- **정수 상한 해석기가 텍스트로 읽는 토큰은 JSON5 관문들에서 따옴표와 철자를 지킵니다** — 읽는
  쪽은 JSON5 해석기가 문자열이라 부르면 인용 문자열을 맨으로 저장했는데, 그 해석기는 정수
  상한입니다: `i64`를 넘는 16진수 열(`0Xeeee…`)은 `Str`로 답하고 맨으로 저장됐고, 쓰기의 맨-토큰
  탐색은 그 문장이 말한 적 없는 숫자로 출력했습니다 — 한 라운드, 두 철자(libFuzzer `edit_yaml`
  crash-3291d29b). `quoted_or_plain`은 이제 쓰기 자신의 토큰 질문인 `is_json5_number`를 묻는데,
  두 번째 호출자를 위해 `pub(crate)`이 됐습니다(`docs/dev/quality-ledger.md` (mu)). 내보내기는
  반대 답을 지켰습니다: 해석기의 정수 해석보다 긴 16진수 열은 텍스트로 풀리고 허브 쓰기가 그것을
  인용했으므로, `from_json5` → `to_json5` 한 왕복이 JSON5 숫자를 문자열로 만들었습니다.
  `write_plain`은 이제 스포크 자신의 문법에서 숫자 토큰으로 철자될 때 텍스트를 그대로 통과시킵니다
  — JSON의 것에, JSON5 모드 아래에서는 JSON5의 16진수와 맨-점과 선행-`+` 형태를 더하고 — 그리고
  흔한 철자가 한 번의 탐색으로 끝나도록 JSON 문법을 먼저 묻습니다
  (`docs/dev/quality-ledger.md` (lh), (li)).

- **유지되는 merge 항목은 노드 전체 동등이 아니라 출력되는 키로 결정됩니다** — merge가 무엇을
  기여하는지 결정하는 접힘은 소스의 짝들을 매핑 자신의 키와 통째 노드로 겨뤄, 주석이나 철자만 다른
  짝이 수집을 살아남았다가 override 필터의 출력 정체성에 떨어졌습니다: 주석이 매달린 항목은 한
  라운드 뒤에 사라졌습니다(libFuzzer `yaml_roundtrip` crash-a3dded4d / crash-860ec5b7). 수집은 이제
  override 필터가 묻는 것과 같은 출력 정체성을 묻고, 곧 소비할 항목을 자기 키로 세지 않으며, 소스의
  `<<` 마커를 짝으로 실지 않습니다 — 인용된 `"<<"`는 데이터 키로 남습니다. PyYAML과 ruamel이
  `<<: {"<<": {x: 1}}`을 그렇게 읽듯이(`docs/dev/quality-ledger.md` (mb)).

- **키의 인라인 주석은 아래에서 시작하는 컨테이너 본문 위에서 짝 줄에 남습니다** — 쓰기는 짝의 칸이
  비었는지 줄이 아니라 값에게 물었고, 자기 주석을 실은 값은 본문이 다음 줄에서 열리더라도 아니라고
  답했습니다: 키의 주석은 짝 위로 올라갔고 다음 라운드는 그것을 값 위에서 다시 읽어 출력이 자기
  자신의 고정점이 아니었습니다(libFuzzer `yaml_roundtrip` crash-200342d3). 칸 질문은 이제 줄을
  봅니다; merge 키만 여전히 주석을 위에 유지합니다 — `<<: # note`는 literal 키로 다시 읽히기
  때문입니다(`docs/dev/quality-ledger.md` (lz)).

- **아무것도 기여하지 않는 merge는 더 이상 짝이나 앵커를 잃지 않습니다** — `&b` 안의 `<<: *b`는
  매핑이 이미 소유한 짝들만 되돌릴 수 있으므로 빈 merge로 소비됐습니다; orphan 수리가 한 단계 뒤에
  inline하는 정의는 여전히 그 키를 실고 있었으므로, 첫 라운드의 출력은 `<<: *b`를 철자했고 두
  번째는 그것을 떨어뜨렸습니다(libFuzzer `yaml_roundtrip` crash-b8fa5a3a). 자기를 쥔 매핑을 이름
  지우는 merge 소스는 이제 짝을 유지하고, 트리를 비워두는 빈 merge 소스는 짝과 함께 버리는 대신
  자기 앵커를 수리 통과에 넘깁니다(crash-87a2073f) (`docs/dev/quality-ledger.md` (ma)).

- **블록 헤더는 더 이상 키 텍스트 안의 시길에 가려지지 않습니다** — 헤더 걷기는 꼬리가 검증되는
  헤더 줄의 첫 `|`/`>`를 받았는데, 인용 키 안의 `>`(`"h>+#"`)나 앵커 이름 안의 `&>#`도 하나를
  갖습니다: `+#`는 Keep에 주석을 더한 것으로 읽히므로 다음 줄의 진짜 헤더는 한 번도 닿지 않았고
  출력은 소스가 쓴 적 없는 chomping 지시자를 얻었습니다(libFuzzer `yaml_roundtrip` crash-6d0caaa2 /
  crash-3411a423 / crash-418d64b8). 시길은 토큰이 시작될 수 있는 자리에서만 후보입니다 — 자기 줄의
  시작이거나 빈 줄 뒤입니다(`docs/dev/quality-ledger.md` (lx)).

- **Ir 관문의 이미지 밖 실패 진단은 이미지 행들을 읽습니다** — 실행 이미지 밖의 실행은 실패하는 각
  시나리오에 가장 가까운 행의 하한을 입혔는데, 도우미에게는 실행이 판단 기준으로 삼은 평탄화된
  `{scenario: int}` 사상이 넘겨졌으므로 첫 실패는 `'int' object has no attribute 'get'`로 죽고 그
  실행이 이미 잰 읽기를 잃었습니다; CI의 강제 레그는 이미지 위에서 돌아 이 경로에 닿지 않습니다.
  진단은 이제 `image_floors`를 직접 읽고, 낡은 하한(자기 치유법이 있는 것)은 건너뛰며 파일이 행을
  실지 않았으면 아무것도 인쇄하지 않습니다(`docs/dev/quality-ledger.md` (lt)).

- **단순 키 창은 각 쓰기가 키를 철자하는 자리에서 잽니다** — 단순 키는 1024 문자 안에 자기 `:`에
  닿아야 하는데, 노드 쓰기는 `?`-마커 형태를 노드 종류에서 다시 유도했으므로 긴 키 위의 explicit
  마커가 단순 형태로 접어 돌아가 이 엔진 자신의 읽는 쪽이 거부하는 텍스트를 출력했습니다(libFuzzer
  `yaml_roundtrip` crash-b8731e07 / crash-dd90d50e). 창은 이제 쓰기가 고른 표기에서 잰다 —
  겹따옴표 형태에서 탭은 여섯 문자 값을 낸다 — 블록 짝과 컴팩트 항목의 방어막과 flow 짝에서입니다
  (`docs/dev/quality-ledger.md` (lq)). 직접 쓰기도 같은 창을 받습니다: `safe_dump`는 잴 노드를
  짓지 않고 어떤 길이의 키도 철자했으므로, `:`가 첫 문자에서 1024 문자를 넘게 떨어진 키는 자기
  읽는 쪽이 거부하는 텍스트를 만들었습니다("mapping values are not allowed in this context",
  1200문자 키에서 실측); 이제 방금 출력한 문자를 셉니다 — 바이트를 먼저 세므로 창 안에 드는 모든
  키는 탐색을 건너뛰고 — 창을 넘은 짝은 코어 쓰기에 넘깁니다. 매핑 짝에서, 컴팩트 시퀀스 항목
  안에서도입니다(`docs/dev/quality-ledger.md` (lr)).

- **별칭 꼬리 위의 주석은 다시 읽기가 기록하는 자리에 정산됩니다** — 별칭은 메타데이터를 실지
  않으므로 세 모양이 다시 읽기가 기록하지 않는 칸에 주석을 놓았습니다. 마지막 값이 별칭(`*x`)인
  매핑에 붙은 주석은 그 짝의 뒷칸을 탔고 다시 읽기는 그것을 짝의 *키*에 기록했는데, 그 키의 쓰기는
  그것을 감싼 `&a` 헤더 위로 올립니다; 블록이 별칭 값으로 끝날 때 쓰기는 이제 첫 출력에서 그것을
  헤더 위로 올립니다 — 다시 읽기가 정산하는 자리입니다(`docs/dev/quality-ledger.md` (lm)).
  인라인 주석을 실은 별칭으로 끝나는 시퀀스(`- *x  # A`)는 `A`의 칸이 없었으므로 읽는 쪽은 그것을
  진짜 열-0 뒷주석(`# B`) 앞에 좌초시켰고 문서 끝 배출은 `B`를 루트 위로 밀어냈습니다(libFuzzer
  `edit_yaml` crash-e3294ab5); 별칭 꼬리의 주석은 이제 시퀀스 자신의 인라인 칸을 타고, 남는
  뒷주석은 버려지는 대신 선행 주석으로 보존됩니다(`docs/dev/quality-ledger.md` (ln)). 그리고
  마지막 항목이 헤더 달린 매핑이고 그 마지막 짝 값이 별칭인 블록 시퀀스는 자기 주석을 그 별칭의
  뒷칸에 썼는데, 읽는 쪽은 그것을 자식에 기록하고 그 자식의 쓰기는 그것을 `&a` 헤더 위로 올립니다
  (libFuzzer `edit_yaml` crash-09e50854); 컨테이너는 이제 방금 마친 줄이 헤더 아래에 앉는지 묻고
  주석을 자기 블록의 첫 줄 위에 놓습니다(`docs/dev/quality-ledger.md` (ls)).

- **inline된 앵커 정의는 자신이 아직 품은 별칭들을 수리합니다** — 중복 키 접힘은 앵커를 정의한 짝을
  떨어뜨리고 살아남은 사용들을 떨어진 하위 트리에서 inline하는데, 걷기는 다시 쓴 사용에서 멈췄으므로
  inline된 복사본 *안의* 별칭이 같은 접힘이 떨어뜨린 앵커를 이름 지운 채 남을 수 있었고 출력은
  정의 없는 앵커를 실었습니다(libFuzzer `yaml_roundtrip` crash-e1e921af). 복사본은 이제 그 자리에서
  걷히며 자기 앵커를 등록하고 아직 이름 지우는 것을 inline합니다.

- **TOML 부동소수점은 쓰였던 부호를 지킵니다** — 읽는 쪽은 지수 부동소수점의 숫자들을 기록하고
  `-`만 다시 붙였으므로 선행 `+`는 떨어졌습니다: `+0e8`은 `0e8`로 다시 읽히고 두 번째 출력이
  움직였습니다(libFuzzer `edit_yaml` crash-8a14f730, crash-d161db83의 철자 절반). 토큰 전체가 부호를
  포함해 기록되므로 소스 철자는 고정점입니다.

- **컴팩트 시퀀스 항목의 별칭 키는 더 이상 `null`로 철자되지 않습니다** — 시퀀스 항목인 블록 매핑은
  컴팩트 `- key: value` 형태를 취하는데 그 키 쓰기는 스칼라가 아닌 것을 모두 `null`로 철자하므로,
  별칭 키 `*x`는 항목 자신의 null 키 옆에 literal `null:`로 나왔습니다. 다시 읽기는 두 null 키를
  하나로 접어 짝 하나를 떨어뜨렸으므로 출력은 한 라운드에 정산되지 않았습니다(libFuzzer
  `yaml_roundtrip` crash-cd7fab01). 컴팩트 형태 방어막은 이제 매핑 키와 시퀀스 키를 이미 배제하듯
  별칭 키도 배제하므로, 항목은 블록 본문 형태를 취하고 짝 쓰기는 `? *x`를 출력하며 별칭은 자기
  정체성을 지킵니다(`docs/dev/quality-ledger.md` (lp)).

- **중첩 블록 시퀀스의 주석은 라운드를 건너도 자기 줄을 유지합니다** — 두 칸이 주석을 옮겨 편집기의
  출력이 한 라운드에 정산되지 않았습니다. 쓰기는 블록 컨테이너 항목의 선행 주석을 시퀀스 마커로 한
  단계 높이 올렸고 다음 읽기가 다시 올렸습니다(libFuzzer `edit_yaml` crash-92e7b87c); 이제 주석은
  항목 자신의 본문에 남습니다. 그리고 granit은 빈 스칼라의 이벤트를 그 아래 주석 줄 뒤로 미루므로,
  읽는 쪽은 스칼라 *아래* 앉은 주석을 자기 선행 주석으로 삼켰고 쓰기는 그것을 스칼라의 헤더 위로
  올렸습니다(crash-12c96086); 아래-주석은 이제 스칼라의 줄이 완결돼 있고 문서가 끝나기 전에 진짜
  노드가 뒤따를 때만 다음 형제를 타고, 아니면 값 자신의 선행 주석으로 남습니다
  (`docs/dev/quality-ledger.md` (lo)).

- **별칭을 그 앵커 위로 끌어올리는 이동은 거부됩니다** — `*x`를 실은 하위 트리를 그것이 이름 지우는
  `&x` 위의 목적지로 옮기면 읽는 쪽이 `found unknown anchor`로 거부하는 텍스트가 출력됐습니다
  (libFuzzer `edit_yaml` crash-aaf32b09). set 관문은 이제 페이로드가 별칭을 실었을 때 정의가
  목적지에 앞서는지 묻습니다: 페이로드 안의 정의는 함께 가고, 밖의 정의는 이미 위에 앉아 있어야
  합니다. 아니면 `anchor-is-referenced`로 답하고 문서를 그대로 둡니다
  (`docs/dev/quality-ledger.md` (ll)).

- **chomping 지시자는 빈 블록 스칼라 곁의 주석 줄을 살아남습니다** — 헤더 탐색은 빈 본문 앞의 줄을
  헤더 대신 읽을 수 있었습니다: 텍스트가 `>`나 `|`로 시작하는 홀로 선 주석(예: `# >`)이 빈 블록
  스칼라 위에 앉았고 헤더 탐지기는 주석의 시길을 헤더로 읽어 `>+\n`이 `>\n`으로 다시 읽히고 `Keep`
  지시자가 두 번째 라운드에서 `Clip`으로 시들었습니다; 탐지기는 이제 주석 여는 기호에서 멈추고
  진짜 헤더를 읽어 저자의 chomping을 고정점으로 지킵니다(`docs/dev/quality-ledger.md` (lk)). 주석
  줄은 반대 방향으로도 같은 답을 빚었습니다: 헤더 탐색은 내용에서 마지막 빈줄이 아닌 줄로 거슬러
  올라가 헤더 대신 주석을 찾아 Clip으로 답하고 저자의 `+`를 떨어뜨렸습니다 — `>+4` 위의 `# Irrr`는
  `>+`를 출력하고 이어 `>`를 출력했습니다. 헤더 탐색은 이제 시길 자신의 줄로 물러나고, 그것도 위의
  물러남이 헤더를 찾지 못한 뒤에만입니다 — 이는 단지 `>`로 시작하는 내용 줄을 평소 경로에 남깁니다.
  실측: 이 답을 빚은 두 퍼즈 입력(`crash-aa8a0447`, `crash-95b66309`)은 실패 집합을 떠나
  `yaml_roundtrip` 9에서 7로 줄고 `edit_yaml`은 14 그대로이며, 둘 다 시드로 보관됐습니다 — 코퍼스는
  284에서 286으로, `seed_reach`는 그 네 왕복 대상이 쥔 242 시드 가운데 닿지 않는 11 그대로입니다
  (관문은 이제 여섯 대상을 걷고 259 가운데 10을 보고합니다).

- **스키마 텍스트 관문은 dict 관문이 답하는 것으로 답합니다** — `register_schema`와 `load_schema`는
  inline-dict 관문이 거부하는 모양을 받았습니다. 알 수 없는 `extends` 이름은 아무 기반도 없는 것으로
  시들었습니다: `extends: cored`는 모든 스칼라를 텍스트로 남기고 `type: int`는 `port: 80`을
  거부했으며 오타를 이름 지우는 것은 아무것도 없었습니다 — 관문은 이제 알려진 집합을 나열하며
  `unknown schema 'cored' in extends`로 답하고, dict 관문이 `extends`를 같은 텍스트에 쓰므로 하나의
  거부가 두 관문을 모두 덮습니다(`docs/dev/quality-ledger.md` (kh)). 빈 `rules` 목록은 아무 강제도
  하지 않고 아무 말도 하지 않는 스키마를 등록했습니다: `rules: []`와 `rules` 키가 없는 것과 오타
  `rule:`는 모두 이제 `schema must contain a non-empty 'rules' list`로 답합니다. 스키마 언어는
  검증이 아니라 강제를 하므로, 이 거부는 진단을 되돌릴 뿐 검증 관문이 아닙니다
  (`docs/dev/quality-ledger.md` (kg)).

- **거부는 자기를 거부한 형식을 이름 지웁니다** — `ParseError::Syntax`는 YAML, JSON, TOML, 스키마
  읽는 쪽 모두가 짓는데 그 `Display`는 모든 메시지에 `YAML parse error:`를 앞붙였습니다. 그래서
  TOML 거부는 `YAML parse error: TOML parse error: unterminated array …`로 읽히고 네 JSON 관문은
  JSON 거부를 YAML 거부라 불렀으며, 스키마 문법 거부는 YAML이 풀렸는데도 YAML parse error로 이름
  붙었고 `register_schema`는 YAML 통과에서 그 접두를 두 번 실었습니다. 이름표는 이제 메시지를 쓰는
  쪽의 것입니다. 앞뒤 53개 관문 답을 실측하면: 36개 YAML 답은 바이트 단위로 같고 16개가 바뀌며,
  각각은 결코 자기 것이 아니던 이름표를 잃은 JSON, TOML, 스키마 관문입니다
  (`docs/dev/quality-ledger.md` (kc)).

- **편집 페이지들은 일어나지 않는 세 거부를 이름 지웠습니다** — 별칭을 통한 쓰기는
  `cannot-edit-alias`를 발생시킨다고, `set()`은 `anchor-is-referenced`로 답한다고 문서화돼
  있었는데, 배포 빌드에서 실측하면 `set`, `delete`, `rename` 모두 `use: *x`를 다시 쓰고 어떤 `set`
  경로도 `cannot-edit-alias`에 닿지 않습니다 — 그 토큰은 delete, rename, move, metadata 경로에
  삽니다. 별칭 *부모*는 여전히 거부되고, 별칭 노드 위의 열두 metadata 동사도 그렇습니다.
  `api/exceptions.md`는 이제 닿을 수 있는 열다섯 reason 토큰을 각각에 답하는 호출과 함께 나열하고,
  `validate()`의 두 의존성은 사용자가 만나는 자리에 적혀 있습니다: 이 프로젝트가 배포하는 것 중
  `jsonschema`를 설치하는 것은 없고, 텍스트로 넘겨진 스키마는 먼저 `json.loads`로 읽히므로 YAML
  철자 스키마는 인수가 받는 형태를 이름 지우는 `YamlValidateError`로 거부됩니다.

- **문서를 여는 태그 헤더 아래의 주석은 첫 출력에서 정산됩니다** — 자기 줄에 탈 수 없는 주석은 읽는
  쪽이 보고하는 헤더 위에 쓰이는데, 그 헤더를 찾는 걷기는 헤더 줄 *앞의* 줄바꿈을 물었으므로 문서를
  시작하는 헤더는 한 번도 건너지 못했습니다: 주석은 빈간격에 남았고, 다시 읽기는 그것을 루트에
  기록하며 다음 출력은 그것을 헤더 위로 옮겼습니다. 들여쓰지 않은 시퀀스 위의 `!base:`는 주석 줄을
  앞세운 두 번째 라운드에 겨뤄 `!base: ` / `# fuzz 47` / `- etss: &a0 !s: ~  # fuzz 47`을
  잤습니다; crash-92f3fc65와 crash-e392c402(81과 82바이트)와 그 29바이트 축소는 이제 한 라운드에서
  똑같이 돌아오고 `fuzz/seeds/edit_yaml`은 47 가운데 47을 깨끗이 재생하며
  `cargo nextest run --all`은 895 통과입니다. 배치의 셋째 입력은 다른 배치 — 읽는 쪽이 한 노드 위로
  집에 들여보내는 인라인 주석 — 이고 issue #732로 열려 있습니다.

- **중첩 `?` 마커에서 들어 올려진 주석은 더 이상 헤더의 빈간격에 내려앉지 않습니다** —
  `hoist_marker_note`는 안쪽 마커를 타는 주석을 마커의 단계로 올리는데, 그것이 읽는 쪽이 보고하는
  자리이고, 올려진 줄은 그 뒤에 쓰기의 꼬리에 덧붙었습니다. 그 마커가 `&a !tag:` 헤더 짝의 값 안에
  앉아 있으면 꼬리는 헤더 아래의 빈간격입니다; granit은 노드를 그 줄을 마치는 줄바꿈까지
  잡아당기므로 다시 읽기는 주석을 소유자 한 단계 위에 기록했고 두 번째 출력은 그것을 헤더 위로
  올렸습니다. `note_line_above` 빈간격 규칙이 이미 적용하는 것이 이제 대기 중인 태그뿐 줄을 닫은
  뒤에 그 쓰기의 규칙이기도 합니다. issue #732와 #733이 이름 지우는 모든 입력을 재생하면 17개
  `yaml_roundtrip` 입력이 `serialization not idempotent`에서 고정점으로 움직이고(44바이트가 가장
  작음) 감사 집합은 실패 36에서 19로 줄었습니다; `yaml_roundtrip`은 시드 128 가운데 128,
  `edit_yaml`은 47 가운데 47을 재생하고 `cargo nextest run --all`은 896 통과입니다. 나머지 19는 그
  issues에 열려 있습니다.

- **깊이 1000인 TOML 문서는 Rust 패닉이 아니라 형식 있는 오류로 변환됩니다** — `from_toml`은 정확히
  1000 단계 깊이의 점-키 사슬을 읽습니다 — 그것이 읽는 쪽의 예산입니다 — 그리고 텍스트 형태를 YAML
  쓰기에 청하는데 그것이 같은 수에서 거부합니다. 거부는 예전에 `serializer::to_yaml`의 `expect`에
  떨어졌으므로 Python은 `PanicException: serialization failed: MaxDepthExceeded(DepthError(1000))`을
  봤습니다 — `Exception`이 아니므로 언어의 모든 `except Exception`을 그대로 통과했습니다. 네 변환
  (`from_json`, `from_jsonc`, `from_json5`, `from_toml`)은 이제 기존 `max-depth-exceeded` 키 아래
  `YamlMaxDepthError`로 답하는 하나의 실패 가능 경로를 공유합니다; JSON 방언들은 읽는 쪽이 한 단계
  먼저 멈추므로 증상을 보인 적이 없습니다. 실측: 깊이 999는 여전히 네 관문 모두에서
  1,000,001바이트를 출력하고, 새 `tests/test_max_depth.py` 사례 셋이 경계를 못박습니다 —
  도우미를 `to_yaml`으로 되돌리면 그 패닉으로 정확히 하나가 빨개집니다. 이것이 고치지 않는 것:
  YAML 읽는 쪽은 granit의 두 기본 중첩 한도 255(`block_nesting_limit`와 `flow_nesting_limit`,
  둘 다 컨테이너별 계수)로 돌지만 라이브러리가 광고하는 다른 모든 깊이 예산은 1000이므로,
  255번째 컨테이너를 넘는 변환은 여전히 자기 읽는 쪽이 거부하는 텍스트를 돌려줍니다
  (`docs/dev/quality-ledger.md` (jq)).

- **스키마 `type` 거부는 다섯 철자를 이름 지우고 아홉을 받았습니다** — `YamlTypeKind::from_name`은
  다섯 정규 이름에 더해 `boolean`, `integer`, `double`, `string`에도 답하므로 `type: integer`라고
  쓴 저자는 받아들여졌는데 `type: number`라고 쓴 저자는 유효 집합이
  `null, bool, int, float, str`이라는
  말을 듣고 한 번도 없었던 동의어를 찾아 나서게 됐습니다. 거부는 이제
  `(aliases accepted: boolean, integer, double, string)`을 덧붙입니다; 받아들이는 집합은 그대로이고,
  가이드의 다섯 행 표는 별칭이 표면인지 우연인지에 대한 결정이 날 때까지 그대로입니다
  (`docs/dev/quality-ledger.md` (jz)). 실측: `register_schema`는 네 별칭 모두를 받아들이고
  `number`와 `Int`를 거부합니다; 새 이름 붙은 시험은 메시지 안의 별칭 목록과 받아들여지는 네
  철자를 모두 단언하므로, 어느 쪽을 빼도 실행이 빨개집니다.

- **빈 merge 소스는 병합 항목이 아니라 평범한 키입니다** — `<<: <nothing>`만 쥔 매핑에 대해 배포된
  두 규칙이 어느 단계가 살아남는지 의견이 갈렸습니다: 하나는 아무것도 내지 않는 merge 키를 병합
  내용으로 기여하는 규칙(바깥 `<<`를 소비)이고, 다른 하나는 그런 소스를 평범한 키로 읽습니다. 같은
  파일의 다른 진술들(특히 주석이나 앵커를 정체성이 아니라 메타데이터로 다루는 `is_merge_key`)은
  note의 줄 칸이 철자를 결정하는 유일한 것임을 만듭니다 — `860ec5b7`, `a3dded4d`, `d360e9fd`,
  `f3a2f8cf`는 한 철자 아래에서 두 단계, 다른 철자 아래에서 한 단계를 잤습니다.
  `collect_inline_pairs`는 이제 소스가 null, 스칼라, 별칭인 merge 키 짝을 건너뛰므로, 빈 merge
  소스는 풀 정체성을 실지 않고 아무것도 기여하지 않습니다: 사슬 모양의 두 철자는 두 merge 단계를
  모두 유지하고 두 답을 못박던 (jg) 단언은 하나로 접혀 다른 철자가 그것에 닿는다고 단언합니다
  (`docs/dev/quality-ledger.md` (jg), (lj)). 실측: merge 시험 30, `pyrs-yaml-core` 시험 500,
  `cargo nextest run --all`에서 919, clippy 두 범위 깨끗, `prek run --all-files` 깨끗.

- **Document.validate는 문서화된 계열 안에서 거부합니다** — 텍스트 관문은 `json.loads`를 맨으로
  돌렸으므로 `doc.validate("type: object\nrequired: [port]\n")`는 `json.JSONDecodeError`를
  발생시켰습니다 — 열 `Yaml*` 계열 밖의 stdlib 클래스이고 CLI의 `except YamlValidateError` 팔은
  그것을 잡지 않으므로, `pyrs-yaml validate doc.yaml --schema-file schema.yaml`은 traceback을
  인쇄했습니다. 관문은 이제 해석을 감쌉니다 — `schema text must be JSON
  (Expecting value: line 1 column 1 (char 0)); pass the schema as a dict if it is not JSON` —
  docstring은 인수가 받는 형태를 이름 지우고, 잔여를 닫는 시험은 그 절을 단언하므로 그것을
  떨어뜨리는 docstring 편집은 실행을 빨객게 만듭니다; 콘솔 스크립트로 실측: 종료 1, stderr에
  `error:` 줄 하나, 빈 stdout, 그리고 `api:validate-schema-text-is-json-only` 잔여는
  `.ci/known-residuals.json`과 `QUALITY_MATRIX.md`에서 사라지고 옛 거부를 이름 지우던 아홉 페이지는
  새 거부를 말합니다(`docs/dev/quality-ledger.md` (lv)). 기본 설치는 `jsonschema`를 싣지 않고,
  `Document.validate` 뒤의 셋 import 지점은 import 오류를 맨 `ModuleNotFoundError`로 내보냈으므로,
  `docs/en/quick-start.md`의 단 하나의 `pip install pyrs-yaml` 줄을 따라온 호출자는 계열이 한 번도
  이름 지우지 않는 거부로 끝났습니다. import는 이제 설치 경로를 이름 지우는 `YamlValidateError`를
  발생시키는 하나의 도우미를 통과합니다 — `JSON Schema evaluation needs the jsonschema
  package, which this distribution does not install; install it with pip install jsonschema (…)` —
  import 오류는 깨진 설치가 여전히 진단될 수 있도록 텍스트에 남고, docstring도 같은 경로를 실으며;
  잔여를 닫는 시험은 `sys.modules["jsonschema"] = None`으로 실패를 강제하고 클래스와 경로와
  docstring 절을 단언하므로, 평가기가 여기 설치돼 있든 없든 모든 레그가 그것을 재며,
  `api:validate-evaluator-is-not-installed-by-anything-we-ship` 잔여는 `.ci/known-residuals.json`과
  `QUALITY_MATRIX.md`에서 사라지고 맨 클래스를 기록하던 로캘별 일곱 페이지는 이제 거부를 기록합니다
  (`docs/dev/quality-ledger.md` (lw)).

- **wheel 레그의 parity 참조 라이브러리는 스위트가 실측한 PyYAML에 고정됩니다** — v0.19.0의
  publish run 45136780406는 갓 나온 PyYAML 6.0.4를 `.ci/requirements-test.txt`의 `PyYAML>=6.0`에
  해결했고, 그 merge 연쇄 해석은 parity 시험 눈앞에서 바뀌었습니다: `<<: {<<: {x: 1}, x: 9}`는
  6.0.3에서 `{'x': 9}`로, 6.0.4에서는 `{'x': 1}`로 읽히고, `<<: {<<: {x: 1, y: 1}, y: 2}`는
  6.0.3에서 `{'x': 1, 'y': 2}`로, 6.0.4에서는 `{'x': 1, 'y': 1}`로 읽힙니다 — 소스 자신의
  명시 키가 물려받은 merge에 지는, 데이터를 잃는 모양이고, 이 엔진은 6.0.3을 따르므로 wheel
  레그의 시험 층이 빨객게 되고 0.19.0의 wheel은 하나도 업로드되지 않았습니다. 요구 사항은 이제
  `PyYAML>=6.0,!=6.0.4`로 쓰여, 관문은 스위트가 실측된 살아 있는 참조에 대해 다시 잽니다. 이
  배제는 상위가 이 행동에 판결을 내릴 때, 또는 이 엔진이 deliberate divergence를 채택할 때
  재평가됩니다.

- **ir-baseline workflow의 시험은 bash가 있는 곳에서만 그 질문을 던집니다** — publish run
  45136780406의 네 실패 가운데 둘은 parity 시험이었고 나머지 둘은
  `tests/test_ir_baseline_workflow.py`의 newline-profile과 drift-guard 시험이었으므로, parity 절반을
  고친 고정에도 불구하고 v0.20.0 tag의 publish run 45146831755는 한 레그만 빨객게 남았고 딱 이 둘이
  남았습니다. 그들의 helper `_run_step`은 `bash = shutil.which("bash")`를 한 뒤 `assert bash`를
  했는데, musllinux aarch64 컨테이너는 Alpine/busybox의 `sh`로 이미지에 bash가 전혀 없습니다 — 반면
  x86_64와 x86 musllinux 이미지는 bash를 실어 같은 스위트가 그 옆에서 녹색이었으므로, 실패는
  아키텍처 버그처럼 읽혔지만 실제로는 이미지 변종의 갈래였습니다. 같은 계열의 스위트는 이미 이
  관행을 알고 있었습니다: `tests/test_fuzz_rounds.py`는 bash가 없으면 모듈째 skip하고,
  `tests/test_fuzz_file_issues.py`는 이 helper가 이제 쓰는 것과 같은 이유 행으로 그 케이스를
  skip합니다. 이 두 시험은 `.github/workflows/ir-baseline.yml`을 읽고 그 step 본체를 bash로 넘겨
  돌립니다. 테스트 대상 wheel에게 아무것도 묻지 않으므로 질문의 소유자는 bash를 가진 CI ubuntu
  레그이며, helper는 이제 assert 대신 이유를 달고 skip합니다 (`docs/dev/quality-ledger.md` (my)).

#### 변경

- **단일 문서 경로에 스트림을 요구하면 거부된다** — `parse`, `parse_file`, `safe_load`, `to_toml`과
  `YAML()`의 동격들은 문서 하나를 읽는데, 두 문서 입력은 통과의 끝이 닿은 쪽으로 답했습니다:
  `a: 1\n---\nb: 2\n`은 `b: 2`로 돌아왔습니다. 이제 두 번째 문서의 위치에서
  `multi-document-input`을 여는 `YamlParseError`를 발생시키고 `parse_all_docs`, `safe_loads`,
  `parse_stream`을 가리킵니다. PyYAML과 ruamel.yaml은 같은 열 가지 모양에서 발생하면서 선행 `---`와
  후행 `...`와 맨 `---`와 빈 입력은 계속 받아들이니, 방어막이 과발화하면 안 되는 대조입니다. CLI의
  `-A/--all-docs`도 같은 말을 합니다.

- **명령어 수 관문은 계수된 영역이 CPython에 닿는 자리마다 실행 이미지별 하한 하나를 갖는다** —
  같은 트리에서 같은 harness 다이제스트로 `load_toml_medium`이 142,467,241과 144,904,012를
  읽었습니다 — 하한 하나로 담을 수 없는 1.71 % 차이 — 그래서 `.ci/ir-baseline.json`은
  `image_floors`를 얻고 `scripts/ir_gate.py`는 실행을 자기 이미지의 행으로 판단합니다; 행이 없는
  이미지는 짐작하지 않고 종료 2로 거부됩니다. harness를 키면 그 변경이 한 번도 들어가지 않는 하한이
  움직이므로, 여유를 넘은 시나리오들은 갱신 실행의 거부에서 이름이 오지 예측에서 오지 않고,
  `tolerance_hint`은 0.5 % 그대로입니다.

- **모든 Rust 벤치마크는 자기 프로세스에서 돌고, 두 lockfile도 자기 범위가 허용하는 최신으로
  움직였다** — `codspeed-divan-compat` 5.0 → 6.0은 모든 Divan 벤치마크를 fork하므로 하나가 남긴
  할당기 상태가 다음을 물들이지 않습니다. 병합을 결정하는 것은 아무것도 움직이지 않았지만, 이
  bump를 넘나드는 CodSpeed 추세는 하나의 측정이 아닙니다. `similar` 3.2.0 → 3.2.1은 여덟 crate의
  MSRV 1.96 하한 아래 남은 유일한 Rust 걸음이고, 아홉 Python 패키지가 움직였습니다; 최신 `pytest`,
  `hypothesis`, `pydantic`, `numpy`가 3.8 하한 위의 인터프리터를 요구하므로 `maturin`은 1.15.0에,
  `pyo3`은 0.29계에 그대로입니다.

- **`no_std` 호스트 시험은 Ubuntu뿐 아니라 Windows에서도 돌고, 단위 시험 레그는 이름이 적힌
  설정으로 돈다** — wheel은 셋으로 배포되는데 job은 러너 하나로 묶여 있었습니다. 여섯 crate 호출이
  닿는 패키지 전체에서 `std`를 통일했으므로, std 없이 도는 112개 시험이라는 주장은 std 빌드에서
  측정된 것이었습니다; manifest 변이 셋이 그것을 닫고 `tests/test_no_std_gate.py`는 `-p` 목록을
  믿는 대신 manifest를 읽습니다. std 없는 명령은 Windows에서 23 타깃의 724 시험을 돌리고 실패
  0입니다.

- **bump 봇은 하한의 컴파일러를 내놓지 않고 자기 설정의 철자도 틀리지 않는다** — 매주 도는
  `github-actions` 그룹은 `dtolnay/rust-toolchain@1.96`을 `@1.120`으로 다시 썼는데, 그 ref를
  `msrv-check`이 컴파일러로 설치합니다; 이제 그 이름은 제외되고, 짧은 형태만 받는 `update-types`에
  `ignore`/`allow` 어휘를 쓰던 `groups` 항목 셋이 바로잡혀 시험으로 못박혔습니다.

- **문서 도구 사슬은 범위가 허용하는 최신 `zensical`로 움직였다** — `zensical` 0.0.72 →
  0.0.74, 곁에 `zensical-ui` 0.0.41이 함께 오고, `zensical>=0.0.69` 제약은 그대로입니다. 초록
  `Docs` 실행은 페이지에 대한 증거가 아닙니다: 잠긴 0.0.56은 front matter가 매핑이 아닌 페이지를
  출력했는데 0.0.69는 빌드 자체를 실패시키므로, 이 bump는 `scripts/check_doc_metadata.py`(165개
  페이지가 생성기가 읽을 메타데이터를 실고 있습니다)와 엄격한 네 로캘 빌드로 판단됩니다.

#### 성능

- **쓰기 출력은 중간 할당의 값을 더 이상 지불하지 않는다** — 모든 쓰기는 `String::new()`로
  시작했고, 512바이트로 가는 그 일곱 번의 재할당이 설정 파일 크기의 쓰기 대부분이었습니다. 관문이
  못박은 `rustc 1.97.1`에서: `to_json_medium` 22,884,635 → 17,718,056 (-22.6 %), `to_toml_notes`
  16,468,905 → 12,071,715 (-26.7 %), `serialize_block` 14,518,712 → 10,899,301 (-24.9 %),
  `serialize_note_flow` 64,411,669 → 59,227,943 (-8.1 %) — 열여섯 쓰기 시나리오가 모두 내려갔고
  최소는 `to_toml_long_strings`의 -5.2 %입니다. 반면 바뀌지 않은 트리는 `to_json_medium`의 하한을
  +0.002 %로 읽습니다. 한 통과 주석 평탄화는 `to_jsonc_notes`과 `to_json5_notes`을 자기 PR이 커밋한
  하한보다 38.27 %와 38.11 % 아래에 남깁니다. 출력 바이트는 하나도 변하지 않습니다.

- **문자열 본문과 TOML 줄과 이스케이프 탐색은 SSE2로 열여섯 바이트씩 돈다** — SSE2는 x86_64
  baseline에 있으니: 새 의존성도 `std`도 없습니다. 호스트에서 5000바이트 문자열의 2 MB JSON이 2.47
  → 1.97 ms, 2 MB TOML basic 문자열이 2.36 → 0.99 ms, literal이 2.41 → 0.96, multiline이 3.37 →
  1.01; 강제 이미지에서는 `from_toml_medium` -4.02 %, `from_jsonc_medium` -3.69 %,
  `from_json_medium` -3.55 %입니다. 이스케이프 질문은 `to_json_long_strings`의 75.12 %를 실측했고,
  네 긴 값 쓰기 하한은 -62.36 %에서 -60.37 %를 읽습니다; 짧은 값은 다른 모양이고(약 26 %) 하나는
  지불했습니다 — `to_json_medium` +0.52 %.

- **JSON 한 줄은 여덟 바이트씩 인덱스된다** — `pyrs_event::LineTable`은 걸음마다 UTF-8 문자를
  하나씩 셀었고, 강제 이미지에서 그 걸음이 `documents_long_strings`의 51.79 %를 읽었습니다. `u64`는
  한 번에 여덟 바이트에 답고, 각 후보 레인이 자기가 주장하는 바이트에 견주어 검사됩니다.
  `documents_long_strings` 328,990,934 → 147,188,912 (-55.26 %)와 `documents_short_strings`
  95,854,968 → 85,300,932 (-11.01 %)이고, 같은 인덱스가 JSON 스트림 경로 전체에 쓰이므로
  `stream_json_medium` -14.90 %와 `stream_json_stop` -27.17 %도 함께 움직였습니다. 위치는 바뀌지
  않았습니다.

- **`load_toml`은 지킬 수 없는 트리를 짓는 것을 멈추고, `load_json5`는 형제들이 이미 갖고 있던 AST
  없는 경로를 따랐다** — TOML 텍스트는 탐색 → 테이블 트리 → `CustomNode` → Python을 통과했으므로,
  소박한 dict가 형식 보존 노드 모델의 값을 지불했습니다. `read_toml`은 이제 IR을 호출자의
  `TomlSink`으로 걷고, handler가 설치된 동안의 읽기는 AST 경로를 갑니다. `rtoml`에 견준 게시 행은
  1.92x와 1.91x 뒤처짐에서 1.47x와 1.46x가 됐습니다. `load_json5`는 `CustomNode` 왕복 전체를 지불해
  왔습니다(같은 123 B에서 2.063 µs 대 `load_json`의 0.473 µs); 자기 방언 경로에 견주어 300항목에서
  6.25x, 1,200에서 9.34x를 이기고 값은 그대로입니다.

- **로더 경로와 세 편집 동사와 스트림 중단에 명령어 수 하한이 생겼다** — 어떤 harness도 전에 거기
  들어가지 않았습니다: `load_toml`은 `from_toml_medium`과 `from_toml_long_strings`의 1.20x와
  1.29x로 읽고(계수된 숫자가 한 번도 설명하지 않은 Python 절반입니다), `load_json_*`는 빠른 JSON
  경로를 노드 모델 쌍둥이의 0.74x와 0.86x로 하한 삼고, `stream_json_medium` 대 `stream_json_stop`은
  중단을 걸음의 25.09 %에 놓습니다. 주석 경로와 메타데이터 운반도 하한을 얻었습니다: 26문자 작은
  문서에서 `edit_set_metadata` 42,838,349가 `edit_set_nested` 36,483,730을 넘는 것은 더 큰 트리가
  아니라 운반입니다.

- **관문이 가장 넓게 읽은 항은 인터프리터였고, 이제 그것이 못박혔다** — 세 갱신 실행이 하나의
  바이너리 다이제스트로 binding harness를 기록하고 아홉 표본에서 `load_json_long_strings`를 1.121 %
  벌였는데, 같은 바이트 위의 엔진 시나리오들은 0.00001 % 안에서 일치했습니다. 그 항은 CPython의
  프로세스별 hash seed입니다: `PYTHONHASHSEED=0` 아래 일곱 binding 시나리오 전부가 0.0000-0.0004
  %로 줄고, 그 head의 갱신은 42개 시나리오가 자기 자신에 대해 0.0010 % 안쪽이라 보고합니다.

- **빈 블록 본문은 선언된 chomping을 그대로 쓴다** — map의 동등은 `chomping`을 읽으므로, 읽는 쪽은
  `? hF&a?k !tag o: |+1`을 `? hF&a?k !tag o: |` 옆에 남겼습니다. 쓰기는 빈 본문 모두에 `Clip`을
  강제해 둘 다 `|`로 철자했고, 자기 읽는 쪽이 그 출력을 `DuplicateKey`로 거부했습니다.
  `effective_chomping`은 이제 빈 값에 선언된 chomping을 돌려주므로, 그 자리만 다른 두 컨테이너 키는
  두 키로 남습니다.

#### 내부

- **보관된 열 시드가 이제 자기 퍼즈 대상이 세우는 단언에 닿습니다** — 형식 있는 거부를 통과로
  다루는 여섯 대상은 거부된 입력에서 자기 몸통 전체를 건너뛰므로, 열 `former-crash-*` 시드는 쓰기
  약속을 하나도 묻지 않은 채 초록으로 재생됐습니다: 다섯은 TOML 깊이 방어막이 거부하는 1,000을
  넘는 세그먼트 점 키이고 다섯은 나중의 판정이 거부로 만든 중복 키 YAML 문서입니다. 아홉은
  옮겨지는 대신 다시 채굴됐습니다 — TOML 입력들은 가장 긴 점 사슬을 300 세그먼트로 줄여 모양을
  유지하고(방어막과 쓰기의 고정점 시험 안쪽), YAML 입력들의 나중 explicit key마다 서로 다른 태그를
  줘 explicit-key, 블록 스칼라, CR 계열은 살리고 키들은 서로 다르게 합니다. 열 번째는 엔진의
  중복 키 거부 시험의 `include_bytes!` 픽스처이기도 하므로, 바이트 단위로 동일하게 `parse_yaml`
  코퍼스로 옮겨갔습니다 — 그 대상의 주장은 두 진입점이 똑같이 거부한다는 것입니다.
  `.ci/seed-reach.txt`는 헤더만 남고 그 비어 있음이 재며: 관문은 시드 디렉터가 사라진 대상을
  거부하고, `reaches`는 깊이가 거부된 TOML 문서와 중복 키 YAML 문서를 거부하는 채 유지됩니다
  (`docs/dev/quality-ledger.md` (lu)).

- **두 엔진 모양이 Rust 1.100.0의 넓어진 clippy를 만족합니다** — 안정 1.100.0이 `needless_bool`과
  `needless_range_loop`을 넓혀, 코드 1.99.1이 받아들이던 것 때문에 못박지 않은 `@stable`
  `rust-lint` job이 빨개졌습니다. JSON5 숫자 쓰기 `is_json5_number`는 이제
  `if … { return true } false` 꼬리 대신 최종 boolean 식을 직접 돌려주고, TOML 주석 탐색기
  `take_comment`는 색인형 `for i in start..self.pos` 바이트 루프를
  `self.s[start..self.pos].iter().position(...)`으로 바꿉니다 — 절대 오프셋과 끈적한 첫 위반
  오류는 유지합니다. 두 재작성은 의미상 동등입니다 — 주석 탐색은 바이트별 경계 검사를 내려놓습니다
  — 행동은 변하지 않습니다.

- **`edit_yaml`은 이름이 죽었는지 묻는 대신 이름이 답하는 개수를 셉니다** — rename이나 move는
  조회의 정체성 통과가 푸는 한 짝에 작용하는데, 문서가 그 키 텍스트를 두 번 철자하면 형제는
  조회가 물러나는 통과를 통해 계속 그 이름으로 답합니다: "옛 이름은 사라졌다"는 출력이 세우는
  주장이 아닙니다. 남은 2026-11-02 `edit_yaml` 발견 셋(issue #732)의 열린 계급이 이것이었고,
  `!base k: 1` 곁의 `k: 2`가 19바이트로 재현합니다. 계층은 이제 `duplicate_fold_count` —
  `on_duplicate` 방침이 이미 쓰는 형제 계수기 — 에 각 동사가 남긴 이름 아래 정확히 한 짝 적게
  있다고 묻고, `move`는 `delete`의 `all` 보증을 물려받는 대신 그 주장을 자기 몫으로 세웁니다.
  대신 "움직인 짝이 없다"고 묻으면 코퍼스의 45 `edit_yaml` 시드 가운데 15가 빨개지므로, 개수는
  그것을 위해 쓰인 두 축소를 훌쩍 넘어 통합니다; 엔진 답은
  `rename_moves_one_pair_of_a_name_the_document_spells_twice`와 그 옆의 move 시험으로
  못박혔습니다. 세 입력과 두 축소가 그 코퍼스에 합류하고 코퍼스는 `-runs=0` 아래 깨끗이 재생되며,
  매트릭스는 302 시드 위의 Rust `#[test]` 931을 읽습니다.

- **자기 대상이 거부하는 시드는 이제 공로가 아니라 개수로 셉니다** — 여섯 퍼즈 대상은 몸통을 형식
  있는 거부를 통과로 여는 것으로 시작합니다(`parse(Schema::Core)` 위의 `yaml_roundtrip`과
  `edit_yaml`, 세 JSON 방언 위의 `json_roundtrip`과 `parse_json`, 두 TOML 관문 위의
  `toml_roundtrip`과 `parse_toml`), 그래서 읽는 쪽이 거부하는 보관 입력은 `-runs=0` 아래 깨끗이
  재생되지만 그것을 위해 등록된 쓰기 약속은 한 번도 묻이지 않고, 코퍼스 합계는 여전히 파일을
  셉니다. `crates/pyrs-yaml-core/tests/seed_reach.rs`는 각 대상에게 자기 엔진 호출을 묻고
  `.ci/seed-reach.txt`와 측정이 어느 방향으로든 어긋나면 빨개집니다; 그 여섯 디렉터의 259 시드에서
  닿지 않는 10을 재며, `scripts/quality_matrix.py`는 목록이 이름 지우는 대상마다
  `seed-unreachable:<target>` 구멍을 유도합니다 — 지금 셋, 모두 그것들을 지우는 상태와 함께
  등록됐습니다. `parse_json`과 `parse_toml`은 이 항목이 처음 쓰인 뒤에 그 모집단에 합류했습니다:
  `parse_json.rs:36`과 `parse_toml.rs:57`은 거부 뒤의 모든 단언을 남겨둔 채 거부를 `continue`로
  건너뛰는데, 네 왕복 대상이 가진 모양이지 배제가 주장한 "거부 자체에 단언한다"가 아닙니다 — 그리고
  그 주장은 치유법도 얕게 팔았습니다. 거부된 시드를 `fuzz/seeds/parse_toml/`로 옮기는 일은 맹점을
  닫는 게 아니라 옮겨 놓으므로. 입력들은 코퍼스에 남습니다: 열 가운데 다섯은 `max depth exceeded
  (max=1000)`로 답하는데 그것은 PR #694 자신의 사후 조건이므로, 그 거부를 지키고 그 이상의 공로는
  얻지 않습니다. 등록 줄 하나는 그 뒤 다시 채굴돼 빠졌습니다: `shape-literal-and-folded`는
  `l = |`였고 두 프로필 모두에서 불법이라, 해석하는 basic 문자열 곁의 여러 줄 literal 문자열로
  다시 쓰여 `-runs=0` 아래 깨끗이 재생되고 쓰기에 닿습니다 — 이제
  `seed-unreachable:toml_roundtrip`은 세 시드 가운데 둘을 이름 지웁니다(ledger (jo)).
  `edit_yaml`은 자기 harness에 한 전제가 모자란 채로 재는데 — 대상은 NUL 구분자와 완전한 두 바이트
  레코드와 비지 않은 경로 목록과 ok로 답하는 동사 하나도 원합니다 — 그 간극은 가정이 아니라 크기로
  잽니다: 각 전제에서 패닉하도록 기기를 단 대상에 재생하면 62 시드 가운데 62가 단언에 닿았으므로,
  더 약한 술어와 진짜 술어는 오늘의 코퍼스 위에서 일치합니다(`docs/dev/quality-ledger.md` (jm)).
  등록 줄 둘도 같은 길을 갔습니다: `cr-only-break-note-ownership`은 CR 줄바꿈이 아니라 `- :` 빈 키로
  거부됐고, `special-keys`는 맨 `@literal` 때문이었습니다; 다시 채굴해서 — 하나는 홀로 선 CR을
  건너 항목 둘 사이에 주석 줄이 놓이는 시퀀스로, 하나는 예약된 것을 인용한 같은 네 스칼라 철자로 —
  각각은 이제 단언에 닿고 `-runs=0` 아래 깨끗이 재생합니다. 두 번째 파일이 물던 맨 `@`-선행 철자는
  합법적 YAML에서 애초에 닿을 수 없고 노드를 직접 짓는 Rust 시험이 못박은 채입니다. 오늘의 읽기는
  다음과 같습니다. 등록 줄 둘은 그 뒤 완전히 닫혔습니다: `shape-comment-only-document`는 값
  *앞의* 주석으로 넓어졌는데, 그것은 짝지음 시험이 literal에게 이미 물던 절반이자 대상이 실제로
  읽을 수 있는 절반입니다; `former-crash-comment-feff`는 거부만 빚던 바이트를 잃고 위해 등록된
  주석-뒤-BOM 인접은 지켰습니다. 각각은 자기 대상에서 `-runs=0` 아래 깨끗이 재생되고 이제 단언에
  닿으므로, 그 id들은 다시 쓰이는 대신 `.ci/quality-holes.json`에서 사라졌습니다. 오늘의 읽기는
  259 가운데 10입니다(`docs/dev/quality-ledger.md` (jp), (jt)).

- **퍼즈가 찾고 아무도 쥐지 않았던 스물셋 입력이 이제 코퍼스에 있습니다** — 오늘 깨끗이 재생되는
  2026-11-02와 2026-11-03 발견들(15 `edit_yaml`, 8 `yaml_roundtrip`, 45에서 234바이트)은 한 번도
  보관되지 않았었고, 없는 시드는 아무것도 지키지 않습니다: 매트릭스는 파일을 세므로 그 간극은 잰
  것이 아니라 보이지 않았습니다. 각각은
  `fuzz/seeds/<target>/former-crash-<short>.seed` 아래 그대로 등록되고 자기 대상의 엔진에 다시
  물어졌습니다 — `seed_reach`는 걷는 259 가운데 닿지 않는 10 가운데 스물셋 어느 것도 나열하지
  않으므로, 모두 거부 위를 통과하는 대신 자기들이 보관된 단언에 닿고, 재생 계층은 198 가운데
  198을 산출물 0으로 돌립니다. 여전히 실패하는 23 발견은 자기 issues에 열려 있습니다 — 배치
  판정이 필요한 `edit_yaml` 컨테이너-주석 모양을 포함해.

- **숫자의 소스 철자는 이제 내보내기 스포크에 이름 지은 한계를 갖습니다** — `to_json5`나
  `to_toml`에 닿는 트리는 첫 라운드에서 텍스트를 지키고 두 번째에서 정규화했습니다:
  `k: 0Xeeeeeeeeeeeeeeeeeeeeeeee4e6`(26개 16진 숫자, 코어 스키마는 그것을 *문자열*로 풉니다)은 맨
  토큰 `{"k":0Xeeeeeeeeeeeeeeeeeeeeeeee4e6}`으로 내보내져 형식이 바뀌었고, `k: +83e6`은
  `k = +83e6`을 쓰고 이어 `k = 83e6`을 썼습니다.
  `crates/pyrs-yaml-core/tests/exports_settle.rs`는 두 모양을 그것들이 있는 상태로 못박습니다 —
  어느 쓰기도 그 질문에 스스로 답할 수 없기 때문입니다: 이 트리에서 실측하면 `from_json5`와
  `parse`는 JSON5 숫자와 겨우 숫자처럼 보이는 YAML 문자열에 똑같은
  `Scalar { style: Plain, tag: None, fidelity: None }`을 돌려줍니다. 소스 텍스트를 노드의
  `fidelity` 칸에 실는 것, 언제나 정규화하는 것, 호출별로 만드는 것은 열린 결정이고, 측정과 함께
  `docs/dev/quality-ledger.md` (je)에 기록돼 있습니다.

- **merge 사슬 주석 충돌은 이름 붙은 시험으로 못박혔습니다** — merge 소스가 또 다른 `<<`만 쥔
  `<<`는 바깥 주석이 자기 줄을 타는지에 따라 두 가지로 읽힙니다: `<<: #a` 아래 `  <<: ":!"`는 한
  단계, `<<:` 위의 `# a`는 두 단계 — 같은 트리에서. 두 철자 모두 한 라운드에 정산되므로 정산
  오라클도 속성 계층도 그것을 볼 수 없었습니다.
  `test_note_slot_currently_changes_merge_consumption`은 두 현재 답을 기록하고 규칙이 고해지면
  접을 단언을 이름 지웁니다; 여기서 바뀐 행동은 없습니다. 배포된 두 규칙이 그 안에서 충돌합니다 —
  `collect_inline_pairs`는 소스의 merge 키들을 기여하는데 v0.16.0의 "아무것도 내지 않으니 평범한
  키" 규칙은 그것들을 유지하고, `is_merge_key`는 주석이 정체성이 아니라 메타데이터라고 진술합니다 —
  어느 읽기가 옳은지는 열린 결정이고, 측정과 함께 `docs/dev/quality-ledger.md` (jg)에 적혀
  있습니다.

- **쓰기의 예약 지시자 규칙은 이제 끝에서 끝까지 물어집니다 — 결정만 된 것이 아니라** —
  `serializer.rs::leading_indicator`는 텍스트가 맨 토큰을 열 수 있는지 답하고,
  `needs_double_quoted_agrees_with_the_scan_for_every_code_point`는 17 문자 전체의 독립적 재진술로
  그 결정을 못박습니다. 아무것도 그 결과를 묻지 않았습니다: 그들 가운데 하나로 시작하는 텍스트의
  스칼라가 같은 텍스트로 다시 읽히도록 출력되는가 — 키 쪽에서, 값 쪽에서, 한 라운드에 — 그것은
  `fuzz/seeds/yaml_roundtrip/special-keys.seed`가 대변해 오다 이제 실지 않는 주장입니다. 맨
  `@literal`이 문서 전체를 거부로 만들기 때문입니다(`.ci/seed-reach.txt`가 그것을 이름 지웁니다).
  `a_plain_scalar_leading_with_a_reserved_indicator_survives_the_round_trip`은 17 × 2 쪽을
  걷습니다: 34 가운데 34가 오늘 성립하고, 시험은 변이로 가격이 매겨져 있습니다 — 규칙에서
  `b'@'`, `b'*'`, `b'|'`, `b'>'`나 백틱 대안을 지우면 빨개지고, 출력되는 텍스트와 읽는 쪽의
  메시지를 이름 지웁니다. `b'?'`를 지우면 그렇지 않은데, 그것은 간극이 아니라 경계입니다: `?x`는
  우리 읽는 쪽에게 합법적 맨 스칼라이므로, 그 항목은 상호운용 준수이지 우리의 왕복 계약이 아닙니다.

- **주석뿐인 JSON 문서는 이제 세 방언 모두에서 이름을 걸고 거부됩니다** — 그것을 못박던 코퍼스
  입력(`fuzz/seeds/json_roundtrip/shape-comment-only-document.seed`)은 자기 대상(어떤 방언도
  텍스트를 받아들이지 않으면 `json_roundtrip`은 `continue`합니다)과 모든 시드를 다시 묻는 JSON
  코퍼스 관문이 건너뛰므로, 코퍼스가 파일을 세는 동안 규칙을 단언하는 것은 아무것도 없었습니다.
  당시 닿지 않던 15 등록 줄을 계급 방어를 위해 감사하면 이것이 유일한 알몸이었습니다: 깊이 방어막
  입력 다섯은 PR #694가 배포한 형식 있는 `MaxDepthExceeded` 거부가 단언하고, CR 줄바꿈과 예약
  지시자 계급은 `settles_in_one_round.rs`의 이름 붙은 시험들이, TOML 여러 줄 모양들은 읽는 쪽과
  쓰기 시험 넷이, BOM 경계는 양방향이 단언합니다.
  `comment_only_documents_are_refused_by_every_dialect`는 주장을 짝짓습니다 — `// nothing here`,
  `// c`, `/* x */`와 이어 `// c`인 `# hash`는 JSON, JSONC, JSON5에서 거부되고, 같은 주석이 값
  앞에 있으면 두 주석 방언에서 읽히며 엄격한 JSON은 거부를 유지합니다(실측: 거부 12, 수용 6).
  나머지 10 줄은 등록 항목을 유지합니다: 그것들은 잃은 방어가 아니라 잃은 코퍼스 공로를
  기록합니다.

- **문서 관문들은 배포되는 페이지들을 재지 — 예전에 면제해 오던 줄들만이 아니라** — `--fix`는
  산문을 표시 폭 100칸으로 재배열하고 그 조판 규칙들은 `tests/test_doc_wrapping_gate.py`의 합성
  주입으로 발화돼 왔는데, 배포되는 11,000줄에게 같은 질문을 한 것은 아무것도 없었습니다. 앞 세션에서
  온 주장 — `--fix`는 한글을 붙이고 가타카나를 자르므로 지역화 페이지는 손으로 감싸야 한다 — 는
  도구가 아니라 스크래치 파일의 주석으로 거슬러 올라갔습니다: `join_lines`는 각 경계에게 거기서
  공백이 잔여물인지 묻고 잔여물이 아닌 곳만 붙이며, `_is_hangul`은 한글 줄바꿈이 낱말 공백에
  내려앉도록 존재합니다.
  `test_reflowing_the_shipped_localized_pages_changes_only_line_breaks`는 세 지역화 changelog의
  진짜 문단들을 너무 긴 줄로 이어붙이고, `fix()`가 쓰는 함수를 돌려 다섯 불변량을 지킵니다: 공백
  차이를 빼면 텍스트 보존, 백틱 보존, 잘린 한국어 낱말 없음, 통과 뒤 검사기 자신의 합산 개수로
  잔여물 0, 그리고 아무것도 움직이지 않는 두 번째 통과. 3 페이지 중 3 통과; `strip_residue`를
  무력화하면 둘이 빨개지고, 한글 잘림을 허락하면 셋째가 빨개지며, 도구는 뒤에 바이트 단위로
  복구됐습니다. 측정을 올바르게 하는 데 함정 두 개가 빠졌습니다: 검사기는 *줄당* 발견 하나를 그
  안의 간극 개수와 함께 보고하므로 `len()`을 겨루면 조판이 아니라 줄을 재는 셈입니다. 같은
  관문에서, 산문 폭 면제는 어떤 합법적 자름이 줄의 *첫* 조각을 표시 폭 100칸 안에 남기는지
  물었으므로, 더 넓은 code span이나 링크로 열리는 줄은 뒤에 산문이 얼마나 따르든 아니라고 답했고
  `_wrap_line`은 남은 전부를 같은 줄에 놓고 끝냈다고 했습니다 — 여기서 실측: 관문 아래 열한
  페이지 중 일곱에서 한도를 넘은 미보고 줄 18, 가장 넓은 것은 `--fix`가 그대로 돌려준 합법적
  자름 169개의 1,410-열 ledger 문단입니다. 고침 도구는 이제 피할 수 없는 토큰을 출력하고 뒤를
  감싸며, 검사는 *하나의 원자 토큰인* 줄만 면제합니다 — 두 절반은 여전히 일치하고, 보고되는 것은
  언제나 고침이 줄일 수 있는 것입니다. 재배열은 ledger 줄 13,024를 13,083으로, changelog 줄 하나를
  움직였고, 공백 차이와 백틱·헤더·표 행 개수로 줄바꿈뿐임이 증명됐습니다; 19 줄은 101에서 153열로
  면제가 유지되고 각각 하나의 span입니다.

- **256-1000 깊이 띠는 이름 붙은 방어막을 얻었습니다 — 어떤 계층도 그것을 볼 수 없었으므로** —
  변환 고침 뒤에서 같은 훑음이 나머지를 잤습니다: 1000 깊이 문서를 받는 27개 변환 모양 호출 가능은
  형식 있는 오류로 답하고 `PanicException`은 전혀 없는데, `set`으로 기른 트리는 깊이 999 통과를
  거부하고 이어서 이 라이브러리 자신의 읽는 쪽이 257줄에서 거부하는 1,000,100바이트 YAML을
  내보냈습니다(`recursion limit exceeded`). 스위트의 그 어떤 것도 그것을 찾을 수 없었을
  것입니다: 속성 생성기는 `prop_recursive(6, 128, 8)`이고 왕복 퍼즈 대상들은 각 형식 자신의
  1000-단계 예산으로 다시 읽으며, YAML 퍼즈 입력들은 이미 granit의 255를 통과했습니다 — 그것은
  어느 스타일에서든 컨테이너를 셉니다. 두 방어막이 이제 그 띠를 못박습니다 —
  `crates/pyrs-yaml-core/tests/depth_budgets.rs`(254 단계는 한 통과로 왕복하고, 300은 출력한 뒤
  읽기에서 거부되며, 쓰기는 자기 상한에서 형식으로 답하고, 읽는 쪽은 어느 스타일로 철자되든 255
  컨테이너에서 멈춥니다)와 `tests/test_binding_serializer_gate.py`(생산 binding 경로는 무너지지
  않는 `serializer::to_yaml`을 호출할 수 없고, 빈 훑음이 통과로 읽히지 않도록 사용 개수 검사가
  있습니다); 각각은 변이로 가격이 매겨졌고 하나씩 빨간 시험이 있습니다. 예산들이 일치해야 하는지는
  여전히 열린 결정입니다(`docs/dev/quality-ledger.md` (jr)).

- **퍼즈 발견은 이제 거부가 아니라 닿은 단언 위에서 닫힙니다** — 보고 단계는 "시드들이 깨끗이
  재생하면 이 issue를 닫으십시오"라고 썼는데, 그 여섯 닿는 대상이 걷는 259 시드 가운데 열은 자기
  대상이 입력을 거부하기 *때문에* 깨끗이 재생하므로, 약속을 한 번도 묻지 않은 채 issue가 닫힐 수
  있었습니다. 문장은 이제 두 절반을 모두 요구하고
  `tests/test_fuzz_file_issues.py::test_the_closure_criterion_demands_that_the_seed_reaches`가
  그것을 그 자리에 못박습니다: 닿음 절을 빼면 그 하나의 시험만 빨개지고 나머지 열여섯은 초록입니다
  (복구 뒤 17 통과). 강화된 기준에 겨루면 오늘 여는 두 발견은 모두 만족합니다 — #732의
  `edit_yaml` 입력 셋과 #733의 `yaml_roundtrip` 입력 둘은 모두 시드로 보관되고, 닿지 않는 열 줄
  어디에도 나타나지 않으며, 각각은 `-runs=0` 아래 자기 대상에 `rc=0`으로 재생됐습니다.
  `QUALITY_MATRIX.md`의 퍼즈 행은 더 약한 주장을 세우고 있었는데 이제 한정된 주장을 세웁니다
  (`docs/dev/quality-ledger.md` (ju)).

- **`parse_yaml`은 이제 두 YAML 진입점에게 똑같이 거부하기를 청합니다** — 대상은 `parse`와
  `parse_all`을 두 `let _ =` 문으로 불렀으므로 그 유일한 주장은 "어떤 입력도 해석기를 panic시키지
  않는다"였는데, `load_ast` 자신의 주석은 단일 문서 관문과 스트림 관문이 어긋나지 못하도록 공유
  도우미가 존재한다고 말합니다. 이제 단언되는 것: 스트림 거부는 두 관문에서 동일한 메시지를 실고,
  받아들인 문서가 하나뿐이면 단일 관문이 수용하며, 둘 이상이면
  `ParseError::SingleDocumentExpected`로 답해야 합니다.
  `crates/pyrs-yaml-core/tests/reader_door_agreement.rs`의 이름 붙은 다섯 사례가 각 분기를
  지키고, 첫 버전의 실수를 첫 실행에서 잡았습니다 — 산문 토큰 `multi-document-input`은 binding의
  사상(`py/mod.rs:51`)이지 엔진의 표현(`pyrs-ast/src/error.rs:55`)이 아닙니다. 배포된 파일 위에서
  실측(sha `3165fb959464`): 보관된 YAML 입력 144개는 패닉 없는 145 실행으로 재생되고, 변이된 기대는
  18바이트 `---\na: 1\n---\nb: 2\n`에서 부딪힙니다 — 이 변경 전까지 보관함이 쥐지 않았던 입력이고,
  그래서 오라클의 첫 가격 매김 재생은 배포 빌드와 변이 빌드 모두에서 깨끗했습니다. 발견은 8 job에
  걸쳐 88,704 실행, 산출물 트리는 비었고, 가장 얇은 두 대상은 14,786과 13,165 실행에 같습니다.
  pull-request 계층은 시드를 `-runs=0`으로 재생하므로, 이것은 병합 관문입니다
  (`docs/dev/quality-ledger.md` (jv)).

- **JSON5 비유한 문서는 이제 이벤트 대상의 거부 팔을 걷습니다** — `json_events_replay`는 두
  걷기가 일치함을 단언하고, `fuzz/fuzz_targets/json_events_replay.rs:105`는 두 걷기가 문서를
  받아들이고 엄격한 쓰기가 그것을 거부하는 사례에 `(Err(_), Err(_)) => {}`를 실며, 주석이 JSON5
  infinity를 그 사례로 이름 지웁니다. 보관 입력은 그것에 닿은 적이 없었습니다: 21 시드 전체의
  기기 단 `-runs=0` 재생은 두 걷기가 받아들이는 모든 문서에 쓸 수 있는 판정을 인쇄했습니다.
  `{"a": Infinity}`의 16바이트는
  `fuzz/seeds/json_events_replay/shape-json5-non-finite.seed`로 등록되어 pull-request 계층은
  거부를 묘사하기만 하는 대신 걷습니다 — 22 시드, 23 실행 깨끗. 같은 탐지가 이미 건전한 주장들도
  가격 매겼습니다 — 주석 칸 동등은 12 시드가 비공허하게 닿고 선행 소유와 인라인 소유 주석이 모두
  나타나며 — 그리고 비대칭 쓰기 가능 팔은 두 트리가 하나의 문서에서 오므로 구조상 걷을 수 없는
  것으로 `:106`에서 이름이 남습니다(`docs/dev/quality-ledger.md` (jw)).

- **`parse_schema`의 코퍼스는 이제 문법을 훑습니다** — 대상은 주장 하나(어떤 입력도 panic시키지
  않는다)를 쥐고 시드도 하나였으므로, 새 입력은 단언 공로를 사지 않습니다; 사는 것은 발견 계층의
  시작 모양과 어떤 거부들이 존재하는지의 기록입니다. 열넷 입력이 `fuzz/seeds/parse_schema/`에
  합류했습니다 — 거부 지점마다 하나씩, 문 자신의 코드에서 유도한 열셋 — 그리고 받아들여지는 별칭
  타입 하나, 각각은 먼저 배포된 확장을 통해 잽니다: 매핑이 아닌 루트, YAML 통과, 다섯 비스칼라
  자리, 시퀀스가 아닌 `rules:`, 매핑이 아닌 규칙, 알 수 없는 `type:` 이름, `pattern` 없는 규칙,
  `type` 없는 규칙, 컴파일되지 않을 패턴. 디렉터는 15를 쥐고 그 파일들만의 직접 `-runs=0` 재생은
  빈 산출물 트리로 rc=0의 `Done 17 runs`를 읽습니다; 매트릭스는 시드 302를 읽고 가장 얇은 대상은
  이제 6의 `parse_yaml`입니다(`docs/dev/quality-ledger.md` (kb)).

</details>

### [v0.18.3] — 2026-10-22

<details markdown="1">
<summary>1.1 숫자 계열 · `%YAML` 협상 · 타임스탬프 태그 · std 없는 엔진 ·
쓰는 쪽을 판정하는 바깥 읽는 도구 · `pyq`가 jq와 yq를 이어받음</summary>

#### 추가

- **`pyrs-yaml-core`가 표준 라이브러리 없이 빌드됩니다** — 파서, 왕복 직렬화기, 주석을 보존하는
  편집 계층, 스플라이스가 `core` + `alloc` 만으로 동작하며, 그 아래의 `granit-parser`는 원래 std
  없이 빌드된 crate입니다. `std` 기능은 기본으로 켜져 있으므로 바인딩, CLI, 각 벤치마크는 기존의
  API를 그대로 유지하고, `ci.yml`은 이 crate를 `thumbv7em-none-eabi`용으로 빌드하면서 그 단위
  테스트를 호스트에서 실행합니다. `std`가 더하는 것은 운영체제를 요구하는 세 가지 표면뿐입니다.
  번역된 오류 메시지 카탈로그, 런타임 스키마 레지스트리, 그리고 regex 기반 규칙 언어입니다.
  `no_std` 호출자는 `pyrs_schema::types::Schema`의 변형 값을 직접 만들어 스키마를 고릅니다. 엔진은
  본 스칼라 키를 자기 순서 있는 노드 맵에 기록합니다. `alloc`에는 해시 함수가 없기 때문인데, 그래서
  `parse_medium`은 74회 할당으로 std 빌드의 67회보다 매핑마다 한 번씩 많고, `tests/alloc_gate.rs`는
  기능 집합별로 상한을 못 박습니다.

- **`pyq`가 `jq`와 `yq` 명령줄을 이어받는다** — 첫 인수가 pyq 자신의 하위 명령이 아닌 argv는 `jq`
  1.8 또는 mikefarah `yq` v4로 읽혀(실행 이름이 정하고 `--as jq|yq`로 강제할 수도 있음) 같은 의미의
  하위 명령으로 번역됩니다. 받아들인 형식은 실제 도구가 `PATH`에 있을 때 그 도구로 바이트 단위로
  판정합니다. `.a.b`, `.list[] | select(.x > 1)`, `del(.a.n)`, `.a.n = 9`, `-o json`, `-r`, `-N`을
  포함한 24가지 호출이 그렇고, 이 워크스페이스 안의 파일을 참조로 쓰는 것은 거부하는 탐색도 함께
  붙었습니다. 같은 문서로 답해 줄 수 없는 것은 이름을 짚어 거부하고 종료 코드 2로 끝납니다. jq의
  함수(`keys`, `length`, `map`, `to_entries`), jq의 편집 식, `--arg`/`-s`/`-c`/`-S`/`--stream`,
  그리고 yq의 `-n`/`-e`/`-P`/`--split-exp`/`--front-matter`/`--xml-*`/`--lua-*`입니다. 탐색이
  찾아낸 유일한 동작 차이가 `pyq get --no-doc`이고, yq v4는 여러 항목의 스트림을 `---` 구분자 없이
  찍으므로 그것이 이제 방언의 기본값이 됐습니다.

- **모든 형식의 쓰는 쪽이 이 저장소가 소유하지 않은 읽는 도구로 판정됩니다** —
  `tests/test_json_writer_suite.py`는 만든 트리 1500그루를 `to_json`, `to_jsonc`, `to_json5`로
  내보낸 뒤 그 문서를 Python의 `json`과 `pyjson5`에게 넘기고, 넣은 트리가 그대로 돌아오기를
  요구합니다. `tests/test_yaml_writer_suite.py`는 `safe_dump`, `from_json`, 편집 계층으로 같은 일을
  PyYAML과 ruamel.yaml에게 묻고(경로마다 트리 400그루), `tests/test_toml_writer_suite.py`는
  `to_toml`의 출력을 `tomlkit`과 `tomllib`에게 넘깁니다. 1200그루 가운데 1074그루가 나가서 거부 0,
  값 바뀜 0이었고, 남의 읽는 도구에 닿지 못한 126그루는 하나의 유형화된 거부
  `toml-cannot-represent-null`에서 멈췄습니다. 우리 자기 읽기만 만족시키는 고정점은 고정점이
  아닙니다. 그 앞의 세 고침 가운데 둘이 바로 그 부류였습니다.

- **`Document.validate()`가 공식 코퍼스로 판정됩니다** — `tests/test_document_validate_suite.py`는
  커밋 `0b4a7fa`의 JSON-Schema-Test-Suite(46개 파일, 1302개 케이스)를 재생하여, `jsonschema`
  4.26.0에서 그중 1261개 케이스로 코퍼스의 결론에 도달합니다. `refRemote.json`은 계약 경계로 파일
  전체가 제외됩니다. 리졸버를 노출하지 않기 때문이고, 10개의 `dynamicRef`/`vocabulary`/`\p{...}`
  케이스가 위임한 엔진의 경계로 명명됩니다. 같은 코퍼스를 `jsonschema.validate()`로 직접 재생하면
  1302개 케이스 전부 같은 결론이므로, 변환에 귀속할 제외는 없습니다. 제외 집합은 설치된 버전으로
  결정되며 양방향을 검증합니다. 명명된 케이스가 일치하기 시작해도, 명명되지 않은 케이스가 어긋나기
  시작해도 실행은 빨개집니다.

- **편집 계층에 전용 퍼즈 대상이 생겼습니다** — `fuzz_targets/edit_yaml.rs`는 워크스페이스의 아홉
  번째 대상이자, 문서가 아니라 *변경*을 몰아치는 첫 대상입니다. `document NUL script`를 읽고
  판독기가 실제로 도달한 경로를 고른 뒤, 허용된 각 편집에 재파싱과 값을 지정한 자리에 남음을
  요구합니다. 위의 앵커 결함은 이 대상의 첫 종자 재생에서 찾아졌습니다.

- **매트릭스가 측정할 수 없는 잔여 항목을 담는 두 번째 등록부** — `.ci/known-residuals.json`은
  의도적으로 열어 둔 각 동작을 재현 테스트의 노드 id, 담당 계층, 검사 가능한 종료 조건과 함께
  등록합니다. 재현은 `@pytest.mark.known_residual`을 가지고 `tests/test_known_residuals.py`는
  양방향으로 실패합니다. 그래서 하나를 고치면 그 특징화 테스트가 빨개져 같은 변경에서 등록 항목을
  지우도록 강제합니다.

#### 변경

- **선언된 `%YAML` 버전은 요청 시 존중됩니다** — `parse`, `parse_file`, `parse_all_docs`,
  `safe_load`, `safe_loads`, `YAML(...)`에 `honor_version_directive=True`를 넘기면 `%YAML 1.1`
  선언이 1.1 프로필을 고릅니다(`flag: yes`는 `True`, `012`는 `10`). `1.2`, `1.3`과 선언이 없는
  문서는 여전히 Core로 해석되고 명시적 `schema`가 선언보다 우선합니다. 플래그가 켜지면 채택된
  선언이 `---` 앞에 `%YAML <version>`으로 다시 출력되고(편집 후와 `reparse()` 후에도), Core 읽는
  도구가 텍스트를 조용히 다른 타입으로 읽지 못하게 합니다. 기본 동작은 그대로이며, `schema`의
  기본값은 `None`이 되어 "지정하지 않음"과 "명시적 Core"를 구분합니다.

- **`schema="1.1"` 프로필이 1.1이 정의한 숫자 계열을 해석하고, 기록기가 자기가 형을 정한 것을
  인용합니다** — `1_000`은 정수 1000, `0b101`은 5, `+0x1f`는 31, `+.inf`는 무한, `017`은 15입니다.
  모두 PyYAML의 로더가 같은 텍스트에 주는 답과 같습니다. 따옴표를 칠지 가리는 가드는 이 엔진 자신의
  Core 읽는 도구만 물었기 때문에, `safe_dump({"v": "1_000"})`은 `v: 1_000`을 뱉었고 PyYAML과
  ruamel이 둘 다 정수 1000을 돌려주었습니다. `8_0`, `0b101`, `+0x1f`, 옛 불리언 낱말
  `yes`/`on`/`off`/`y`, 날짜만 있는 시각 `1990-06-23`, `0x_1f` 같은 밑줄 들어간 진수 형식이
  경로마다 26개 모양으로 같은 결함이었습니다. 출력은 이 모양들만 바뀝니다. `1_000`은 이제
  `"1_000"`으로 씁니다. 타임스탬프와 육십진법은 텍스트로 남고, `0o17`은 PyYAML에서는 텍스트인데
  여기서 형이 붙습니다. 이 프로필이 Core *plus*이기 때문입니다.

- **TOML 정수는 작성된 철자를 유지합니다** — 파서가 기록하기 전에 토큰을 정리했기 때문에
  `to_toml(from_toml("a = 1_000"))`은 `a = 1000`으로 돌아왔습니다. 밑줄과 명시적 부호는 모두
  합법적인 TOML인데 말입니다. 이제 토큰 텍스트가 그대로 보존되고, 프로젝션은 YAML Core가 다른
  값으로 해석할 때만 태그를 붙입니다. `0x1f`와 `+5`는 태그 없이 남고 `1_000`, `0b1101_0110`,
  `-1_000`은 `!!int`를 달습니다. 값은 변하지 않고 `tomllib`과 일치하며, 태그 없는 인용표 `"42"`는
  문자열로 남습니다.

- **이벤트 스트림의 주석은 어느 노드의 것인지 말해 준다** — `StreamEventType::Comment`는 플래그
  하나로 두 질문을 한 번에 답하고 있었습니다. 그 주석이 혼자 한 줄을 차지했는가(소스의 사실),
  그리고 그 주석이 어느 노드에 매달려 있는가(트리의 사실). `owns_line`은 첫 질문에 그대로 답하고,
  새 `NoteOwner`가 둘째를 옮깁니다(`FollowingLeading`, `FollowingInline`, `PrecedingLeading`,
  `PrecedingInline`). `parse_stream`을 쓰는 Python 호출자는 기존의 `style` 키가 그대로 두고 `owner`
  키를 얻습니다. 생산자들이 주석을 매달아 둔 노드에서 그 질문에 답하므로 따라오는 눈에 띄는 세부
  사항이 둘입니다. 쉼표 뒤에 적힌 TOML 주석은 예전에는 `standalone`이었는데 이제
  `style: "inline"`으로 보고되고, TOML 표의 주석은 그 키 이벤트 앞에 아니라 뒤에 도착합니다.

- **시각 값이 모든 읽는 도구가 아는 태그로 쓰여 나갑니다** — `safe_dump()`은 `!date`와
  `!timestamp`을 썼는데, 둘은 이 라이브러리 밖에서는 생성자가 없는 지역 태그입니다. trunk에서
  실측하면 `yaml.safe_load`와 `ruamel.yaml`은 그런 문서에 `ConstructorError`로 답했습니다. 값이
  잘못 읽힌 것이 아니라 회복 자체가 불가능했던 것입니다. 이제 `date`와 `datetime`은
  `!!timestamp`으로 나가며, 그 읽는 도구들은 이 읽는 도구와 같은 갈래에서 `date` 또는
  `datetime`으로 해석합니다. TOML 프로젝션도 함께 움직입니다(`parse_stream`에서
  `tag: "!!timestamp"`로 보입니다). 옛 태그는 등록에 남아 해석을 유지하므로, 이전 버전이 쓴 문서도
  그대로 다시 읽히고, 그 태그로 도착한 문서는 바꾸지 않고 다시 출력됩니다. `!time`은 지역 확장으로
  남습니다. YAML은 맨 시각에 대한 태그를 정의하지 않기 때문입니다.

- **스칼라 경로에 대한 `sort_keys`는 조용한 no-op이 아니라 문서화된 no-op입니다** —
  `sort_keys("$.a")`는 `None`을 반환하고 아무것도 바꾸지 않았지만 `sort_keys("$.missing")`은
  `YamlEditError`를 발생시켰고, 패키지가 배포하는 무엇도 이 사실을 적지 않았습니다. 이제 스텁이
  이를 명시하고, 양방향이 검증된 잔여 항목은 `.ci/known-residuals.json`을 떠납니다.

- **사이트의 모든 성능 수치는 하나의 커밋된 실측에서 나옵니다** — 네 로케일 페이지의 월클록 표는
  손으로 옮겨 적혀 있었습니다. 그 뒤의 2026-08-17 수치보다 같은 호출을 다시 측정하니 22~108배
  빨라졌습니다. `scripts/bench_snapshot.py --update`는 0.1초 이상의 아홉 개 배치를 계측해
  인터프리터·라이브러리 버전·픽스처 크기와 함께 `.ci/perf-snapshot.json`에 기록하고, `--docs`가
  그로부터 12개 표를 모두 다시 쓰며 `tests/test_perf_docs.py`가 모든 셀을 스냅샷과 대조합니다.
  산문은 따로 어긋났으므로, 범위를 산문으로 인용하는 24개 페이지 모두의 속도 배수를 같은 게이트가
  도출합니다. 이제 페이지는 PyYAML 대비 파싱 29–34×, 직렬화 223–368×, ruamel.yaml 대비 68–81×와
  541–876×, 왕복 가이드에서는 45–59× / 102–125×를 적습니다.

- **명령 수 게이트가 병합 판정이 되었고, 두 가장자리를 모두 읽습니다** —
  `Instruction-count baseline` 작업은 `codspeed.yml`에 있었는데 `Test matrix (all legs)`는
  `ci.yml`의 작업만 모으므로, 실측된 회귀는 거부가 아니라 보고에 불과했습니다. 작업이 옮겨졌고
  판정이 이제 그 작업을 기다립니다. 게이트는 위쪽 가장자리만 읽었기 때문에 엔진이 빨라질 때마다
  허용되는 여유가 넓어졌습니다. 2026-10-14 리프레시는 여섯 라이터 시나리오의 바닥값이 자기 트리보다
  22–46 % 낮았음을 측정했습니다. 이제 바닥값보다 2 % 넘게 낮은 시나리오는 `FLOOR_STALE`로 경고하고
  5 %를 넘으면 실패합니다. 실패 메시지는 바닥값을 로컬 호스트로 옮기는 `--update`가 아니라 리프레시
  dispatch를 가리킵니다.

- **방어 매트릭스가 도출되고, 그 권위 열이 호출 지점을 측정합니다** — `scripts/quality_matrix.py`는
  방어를 선언하는 파일에서 `QUALITY_MATRIX.md`의 형식 표를 계산하고 `external authority` 열을
  더하며, `--write-rows`는 이제 그것을 검증하는 바로 그 실측에서 티어 개수를 씁니다(PR #549는 그 틈
  때문에 14개 테스트 레그를 모두 잃었습니다). 도출과 견주면 `schema validation`은 과소 보고였고
  property 계층은 25가 아니라 27입니다. 그 열은 import에 점수를 주지 않습니다. `test_*_suite.py`는
  그 읽는 도구로 손을 뻗을 때만 리더 점수를 받고, 코퍼스 스위트는 자기 코퍼스를 지목할 때만 받으며,
  `partial` 대조 칸은 이제 각주가 아니라 등록된 구멍입니다. 모듈이 아무것도 import하지 않고
  건너뛰는 레그에 관해서도 "JSON 계열에는 크로스 라이브러리 계층이 있다"는 문장이 인용될 수 있었기
  때문입니다.

- **크로스 라이브러리 참조 읽는 도구가 패키지가 약속하는 모든 레그에 닿습니다** — 3.8 하한과
  3.14+에서는 JSON5와 JSONC를 아무것도 없는 대상과 비교하면서도 레그는 초록으로 남았고, TOML의 삼자
  일치는 `tomllib`이 3.11에 들어오기 때문에 3.8부터 3.10까지 건너뛰었습니다. 순수 Python
  `json5`(`>= 0.17.3`, `py3-none-any`)와 백포트 `tomli>=2.0`을 test 그룹에 선언했으므로 24개 TOML
  대조와 그 방언의 명세 표가 모든 레그에서 돕니다. 리더를 설치할 수 없는 레그에서는 표준 라이브러리
  `json`이 RFC 8259 오라클입니다(실측: 전에 0개가 돌던 자리에 29개 대조가 돕니다). 두 JSON5 참조가
  의견이 갈리는 곳에서는 차이를 숨기지 않고 이 엔진의 해석을 못 박습니다. 서로게이트 페어는 여기서
  한 문자로 결합되고, 고립된 서로게이트는 여기서 거부됩니다.

- **MSRV 하한과 휠 매트릭스가 자기네가 실제로 내보내는 것을 적습니다** — `msrv-check`는 `@stable`을
  설치해 놓고 그것을 최소 버전이라 불렀으므로, 1.97이 필요한 의존성은 이 작업을 통과하고 사용자의
  설치에서 실패합니다. 이제 8개 crate가 선언한 1.96을 못박고, 고정을 바꾸기 전에 하한 자체를
  `cargo +1.96.0 check --workspace --locked`와 `... test --workspace --locked`로 실측했습니다.
  aarch64의 glibc과 musllinux 휠 레그는 네이티브 arm64 러너에서 빌드되고, 스위트를 에뮬레이션으로
  실행하는 대상은 s390x만 남았습니다. Publish가 설치하는 유일한 요구 파일인
  `.ci/requirements-test.txt`에는 `tomlkit`과 `json5`가 모두 적혀 있지 않았고, 이 릴리스의 첫
  Publish 실행은 휠이 하나도 올라가기 전에 다섯 휠 레그를 수집 단계에서 붉게 만들었습니다.

#### 제거

- **발명한 규칙 검증기를 은퇴시키고 `Document.validate()`를 유일한 스키마 표면으로 삼습니다** —
  `validate_against_schema()`와 `validate_against_registered_schema()`가 제거되었고, 스키마 정의의
  `validate:` 섹션은 더 이상 읽히지 않습니다. 두 함수는 이 저장소가 만든 규칙 언어를 평가했지만
  `Document.validate()`는 이미 Python의 `jsonschema`에 위임하고 있었으니, 검증기가 둘이라는 것은
  오류 계약이 둘, "이 문서는 유효한가"에 대한 답이 둘이라는 뜻입니다. 호출자는
  `Document.validate(schema)`로 옮기는데, 그 `YamlValidateError`가 참조 엔진의 메시지를 담습니다.
  아니면 `jsonschema.validate()`를 직접 씁니다. 스칼라 타입 해석은 그대로입니다.
  `register_schema()`, `load_schema()`, `list_schemas()`, `YAML(schema=...)`, `rules:` 목록은
  여전히 적용됩니다. CLI의 `validate`는 `--schema`/`--schema-file`을 JSON Schema 매개변수 하나로
  묶고, 둘 다 주지 않으면 구문 검사만 수행합니다. `TypeSpec`, `ValidateKind`, `ValidateRule`,
  `SchemaValidationError`가 삭제되고 매트릭스의 `schema validation` 행도 함께 사라지며, 그 fuzz
  대상은 살아남은 문법을 퍼징하므로 `parse_schema`가 됩니다.

#### 수정

- **여덟 주석 배치가 첫 출력에서 정착합니다** — 블록 컨테이너가 자기 `&a` / `!tag` 줄 위에 쓸 수
  없는 주석은 라운드마다 머리표를 하나씩 올라갔습니다. 컨테이너의 머리표와 본문 사이에 적힌 주석은
  머리표 위로 옮겼고, 컴팩트 항목의 주석은 그 시퀀스의 머리표 위에 자리잡았으며, 중첩 시퀀스 위의
  매핑 주석은 항목의 대시 줄에 떨어졌고, 블록 순서 요소에 쓴 주석은 매핑 전체를 별도의 줄로
  밀어냈으며, 태그만 있는 줄(`- !fuzz2`, `{a: !t }`)은 주석이 얹을 본문을 남기지 않았고, 시퀀스
  자신의 주석은 그 항목으로 들어갔습니다. 여덟 가운데 일곱은 `edit_yaml` crash 입력이었고, 고친
  것이 입력을 그대로 물려받도록 종자로 보관했습니다. 매핑 주석 사례는 그 테스트 이름으로
  고정합니다. 어떤 라운드에서도 잃은 것은 없었기에, 다른 어느 계층도 이것을 보지 못했습니다.

- **빈 값은 실제로 해석되는 null 표기로 씁니다** — `k:`와 `-`는 그 표기가 `~`인 null로 다시
  읽히므로 첫 출력은 두 번째 라운드에 가서야 안정됐습니다. 기록기는 이제 본문이 빈 모든 자리 — 중첩
  값, 루트 값, 순서 요소, flow 쌍, flow 요소 — 에 null 표기를 씁니다. 태그가 달린 빈 값은 그대로
  둡니다. 태그가 해석을 억제하므로 그 본문은 안정되는 `''` 표기를 유지하기 때문입니다. 앵커는 같은
  경우가 아닙니다. 그래서 `- &a3`은 `- &a3 ~`로 씁니다.

- **앵커를 고아로 만드는 편집은 쓰이지 않고 거부됩니다** — 앵커 이름을 바꾸거나, 메타데이터 없이 그
  마디를 대체하거나, 정의를 다른 곳으로 옮기거나, 구성원이 `&x`를 담은 컨테이너 위에 `set` 하는
  일은 모두 성공을 반환한 뒤, 이 라이브러리 자기 읽는 도구가 거부하는(`found unknown anchor`)
  텍스트를 내보냈습니다. 각 거부는 `anchor-is-referenced`로 답합니다. 가드는 이미 엔진에 있었고 이
  네 문이 그것을 우회했으니, 이제 검사가 이름이 실제로 떨어지는 자리에서 물어보게 됐습니다. 검사는
  실제로 끊기게 될 별칭들의 집합보다 의도적으로 넓게 걸립니다. 별칭은 같은 이름의 앵커 중 *가장
  앞의* 것과 묶이므로, 뒤의 `&x`가 살려두었을 이름 바꾸기도 함께 거부됩니다. 과도한 거부는 한 번 더
  편집하는 값으로 끝나지만, 부족한 거부는 아무도 읽지 못하는 파일을 씁니다.

- **중복 키 접기가 떼 내는 앵커 정의는 버려지지 않고 펴 넣습니다** — 접기는 `&x`를 *값 아래*에 둔
  항목을 떨어 내지만, 복원 단계는 떨어진 항목 자신의 앵커만 받았기 때문에 출력은 아무도 정의하지
  않는 이름을 가리켰습니다. 이제 접기는 트리를 떠나는 정의를 모두 등록하므로, 남은 사용이 앵커와
  함께 펴 들어가고 출력은 한 라운드에 다시 읽힙니다.

- **병합은 같은 매핑에 두 번째 null 키를 주지 않는다** — `~`, `null`, 빈 키, 맨 `Null` 노드는 모두
  null로 해석되고 읽는 쪽은 의도적으로 null 키를 하나의 항목으로 접습니다. 그런데 병합 쪽 판정이
  다른 질문을 했습니다. 태그 없는 스칼라는 텍스트로, 나머지는 노드 전체의 동일성으로 비교했기
  때문에, `<<` 원본이 매핑이 이미 가진 null 키 곁에 자기 null 키를 집어넣었고 출력은 `~:`를 두 번
  썼습니다. 20,000 사례 property 계층이 이를 찾아냈습니다.

- **JSON5와 JSONC가 자기 문법이 허용하는 것을 받아들입니다** — `\xHH` escape는 어디서도 해석되지
  않았는데 배포된 stub은 이미 `load_json5`에 "Accepts the full JSON5 grammar"라고 적어 두었습니다.
  두 자리는 1바이트씩 누적하는 방식으로 바꿨습니다. `from_str_radix`는 부호를 받아들여 `\x+1`이
  유효한 escape가 되어버리기 때문이고, 엄격한 JSON과 JSONC는 이 형식을 계속 거부합니다. 따옴표 없는
  키 안의 역슬래시-u escape와, 문자열 안에서 역슬래시 뒤에 오는 CRLF·LS·PS가 이제 해석됩니다.
  큰따옴표 JSON5 문자열은 CR과 LF를 제외한 모든 C0 바이트를 내용으로 담습니다. RFC 8259의 규칙은
  엄격한 JSON을 위한 것인데 이 방언에 적용돼 있었습니다. 그리고 `U+2028` 같은 Unicode 공백으로만 된
  키는 더 이상 `null`로 잃지 않습니다. JSON 해석기는 평문 스칼라를 Unicode 규칙으로 잘라 내는데
  따옴표 규칙은 ASCII 공백과 NBSP만 알고 있었기 때문입니다. Unicode `White_Space` 25개 코드 포인트
  전부를 세 방언의 키 자리와 값 자리에서 훑고, 두 엄격 로더는 같은 바이트로 RFC에 묶습니다.

- **긴 정수 모양의 JSON 문자열은 허브를 지나도 따옴표를 지킵니다** — `i64`에 들어가지 않는 숫자
  연속에 대해 Core 해석기는 `Str`이라 답하지만, JSON은 정수 리터럴에 상한을 두지 않습니다. 그래서
  `"9999999999999999999"`는 plain 스칼라로 투사되었고 `to_json`은 그것을 수자로 되돌려 썼습니다.
  이제 투사는 문자열을 plain으로 적기 전에 JSON 자신의 수자 문법에 먼저 묻습니다.

- **대상 형식이 적을 수 없는 값은 거부되거나 다시 적히고, 결코 지어내지 않습니다** — TOML에 문법이
  없는 YAML 부동소수점 표기(`083e6` — Core의 지수 형식은 정수부의 선행 0을 허용하지만 TOML의
  `float-int-part`는 그렇지 않습니다)은 텍스트를 그대로 통과시키는 대신 값에서 렌더링합니다. 부호
  있는 영점은 `0`으로 씁니다. TOML에는 음의 영점이 없어서 `ist = -0`은 `0`으로 다시 읽혔기
  때문입니다. 쌍 뒤에 놓을 수 없는 최상위 표는 매핑의 순서를 바꾸는 대신 제자리를 지키려고 인라인이
  되고, 비워진 블록 순서는 대시 줄을 지킵니다.

- **`extends`를 생략한 스키마가 문서에 적힌 기본값대로 해석됩니다** — 기본값은 `core`인데, 파서는
  키가 빈 값으로 존재할 때만 Core를 골랐습니다. 그래서 키를 빠뜨린 스키마는 모든 스칼라를 자기
  텍스트로 처리했고, 판정이 소리 없이 두 방향으로 뒤집혔습니다. `type: int`는 `port: 80`을 거부하고
  `type: str`은 이를 받아들였습니다. 이 엔진이 찾지 못하는 기반 이름은 여전히 대체 해석기 없이
  떨어지며, 그 이름을 거부할지는 공개된 오류 범위의 다른 판단입니다.

- **완전 형식 `!<tag:yaml.org,2002:X>`도 `!!X`로 등록된 플러그인에 닿습니다** — YAML 1.2 §6.8은 두
  표기를 같은 태그로 보는데, 로더는 직접 이름 붙인 다섯 태그에서만 둘을 받아들였습니다. 나머지
  이름은 등록부가 렌더링된 문자열로 찾기 때문에, `!<tag:yaml.org,2002:widget> 7`은 `!!widget`
  등록을 무시하고 정수 `7`을 읽었습니다. 이제 문서가 쓴 표기를 먼저 찾고, 어긋났을 때만 두 번째
  조회를 치르므로, YAML 이름공간 밖의 URI는 지금까지대로 읽힙니다.

- **`pyq`가 범위를 범위로 답하고 `--json`에 두 번 같은 형식을 씁니다** — `[0:2]`는 키 분기로 빠져서
  `.list[0:2]`는 `0:2`라는 키를 찾고 `null`로 답했습니다. 이제 문법도 주소로 쓸 수 없는 `:`를
  거부하고 셸은 그 구성 요소를 이름으로 거부하며, 따옴표가 있는 대괄호는 여전히 키입니다.
  `pyq get --json`은 일치 한 건에 들여쓰기를 쓰고 여러 건은 값마다 한 줄로 적었으므로, `.servers`와
  `.servers[*]`가 그 플래그의 뜻에서 맞지 않았습니다. 이제 모든 일치가 같은 형식을 얻습니다.
  `--as jq|yq`에서는 문서에 없는 경로가 `null`을 출력하고 0으로 끝나, 실제 두 도구와 같은 답을
  냅니다. 네이티브 `pyq get`은 계속 미스를 보고하고 1로 끝납니다.

- **조용히 어긋나 있던 문서가 바로잡혔습니다** — 로케일 API 페이지는 `parse_file`,
  `parse_all_docs`, `safe_load`, `safe_loads`를, 배포된 스텁이 다섯 개와 여섯 개를 선언하는 자리에
  한두 개의 매개변수로 적어 두었고, `honor_version_directive`는 사용자 대상 페이지 어디에도
  나타나지 않았으며, `reparse()`는 확장 기능이 쓰지 않는 `schema` 기본값을 적고 있었습니다. 이제
  서명 게이트가 네 로케일에서 양쪽을 `ast`로 비교합니다. `safe_dumps_async`는 import할 수 있는데
  `pyrs_yaml.__all__`에 빠져 있었습니다. 벤치마크 페이지는 CodSpeed가 추가된 때부터
  `mode: simulation`으로 실행되는데도 `WallTime`을 쓴다고 적어 두었으므로, 밀리초 표는 CodSpeed
  출력이 아니라 한 대의 머신에서 기록한 월클록 판독값으로 표시됩니다. 여기에는 Rust 표의 "small"
  문서가 Python 표의 95 B에 맞서 19 B라는 사실도 포함됩니다. 그래서 같은 이름의 행은 비교할 수
  없습니다.

</details>

### [v0.18.1] — 2026-10-17

<details markdown="1">
<summary>프리 스레드 3.15t wheel · Linux arm64 · merge 키 주석 보존</summary>

#### 추가

- **Python 3.15t 및 Linux arm64용 프리-스레디드 휠** — 릴리스 매트릭스가 Windows, macOS, glibc
  Linux(x86_64 및 arm64)에서 `cp315-abi3.abi3t` 휠을 빌드하므로 3.15t 이상은 소스에서 컴파일하지
  않고 미리 빌드된 산출물을 설치합니다. Linux arm64의 `cp314t`와 `abi3t` 휠은 네이티브 arm64
  러너에서 빌드되어, qemu에서 실패하던 대상 인터프리터 exec가 네이티브 호출이 됩니다. 각 휠은 대상
  인터프리터에서 설치되고 전체 스위트를 실행합니다.

#### 수정

- **별칭을 값으로 갖는 병합 키가 인라인 노트를 유지** — `<<: *d  # note`는 읽기 단계에서
  노트를 잃었습니다. 별칭에는 메타데이터 슬롯이 없는데도 리더는 첨부에 성공했다고 보고했습니다.
  이제 노트는 페어의 키가 보유하며(블록 라이터가 출력하는 슬롯), 문서는 그대로 왕복합니다.
  병합을 해석하면 노트는 살아남은 항목의 매핑으로 옮겨집니다.

- **태그만 있는 줄 바로 아래의 키 인라인 주석이 소유자를 유지한다** — 쌍의 값이 자체 주석을 가지면
  키의 주석은 쌍 줄 위에 쓰인다. 바로 위가 태그만 있는 값(`k: !:`)이면 판독기는 주석을 그 값에
  넘겨 버려 문서가 두 번째 출력에서야 안정되었다. 작성기는 쌍이 시작될 때 캡처한 오프셋으로 그
  줄을 값 자체의 `~`로 먼저 닫는다(libFuzzer `yaml_roundtrip` crash-08cf4fe4).

</details>

### [v0.18.0] — 2026-10-17

<details markdown="1">
<summary>5개 형식 이벤트 스트림 · 태그 의미론 · 왕복 충실도 · 더 빠른 읽기/쓰기</summary>

#### 추가

- **5개 형식 이벤트 스트림** — `parse_stream`에 키워드 전용
  `format="yaml"|"json"|"jsonc"|"json5"|"toml"`이 추가되었다. 이벤트 딕셔너리는 동일한 7개 키를
  유지하고, 형식이 답할 수 없는 필드는 `None`이며, `anchor`/`alias`는 YAML 전용으로 남는다.
  기본 동작은 이벤트 단위로 변하지 않는다. `pyrs_json::parse_stream`과 검증하는
  `pyrs_json::from_events`가 공개되었고 TOML에도 트리 없는 프로듀서가 생겼다.
- **스키마 언어가 컨테이너를 지정할 수 있다** — `type: map` / `type: seq`는 내용을 제약하지 않고
  노드의 모양만 검사하며, `mapping_of: seq`는 매핑의 모든 값이 시퀀스임을 뜻한다. `mapping`,
  `object`, `sequence`, `array`, `list` 표기도 허용된다.
- **`no_std` 기반 크레이트** — `pyrs-ast`, `pyrs-schema`, `pyrs-json`, `pyrs-toml`이 `alloc`만으로
  빌드된다. 새 옵트인 `std` 피처가 `std::error::Error`와 `RandomState` 해셔를 복원하며 기본값은
  켜짐이다.
- **미리 빌드된 `pyq`와 Linux free-threaded wheel** — 릴리스가 6개 플랫폼용 `pyq`를 빌드해
  (Linux는 manylinux2014, glibc 2.17) GitHub Release에 첨부한다. wheel 매트릭스는 Linux
  free-threaded wheel도 출시한다.
- **CI에 Python 3.15 추가** — 매트릭스는 3.8부터 3.15까지, free-threaded 인터프리터를 포함한다.

#### 변경

- **표준 `!!` 태그가 로드 타입을 결정한다** — `!!str 1.20`은 문자열 `"1.20"`(이전에는 부동소수
  `1.2`가 되어 끝의 0이 사라졌다), `!!float 1`은 `1.0`, `!!bool yes`는 `True`,
  `!!binary aGk=`는 `b'hi'`, i64를 넘는 `!!int`는 정수로 남는다. 태그를 만족할 수 없는 텍스트는
  `YamlTypeError`를 발생시키고, 알 수 없는 애플리케이션 태그는 계속 관대하게 처리한다.
- **맨 `!`는 스칼라에 스키마 해석을 주지 않는다** — `! 12`는 YAML 1.2 §6.8에 따라 문자열
  `"12"`로 로드된다. PyYAML과 ruamel은 암묵적으로 해석해 `12`를 반환하지만 이번 릴리스는
  명세를 따른다. `!`에 등록된 플러그인이 태그를 덮어쓰지도 않는다. 0.18.0의 명시적 동작
  변경이다.
- **`version()`이 문서의 `%YAML` 지시자를 보고한다** — `%YAML 1.1`은 `1.1`, `%YAML 1.3`은
  `1.3`, 선언이 없는 문서는 여전히 `1.2`다. 라이터는 지시자를 다시 출력하지 않는다.
- **`bytes` 값은 `!!binary`로 쓰인다** — 내장 플러그인은 로컬 태그 `!binary`를 출력해 PyYAML이
  읽지 못했고 빈 페이로드에서 깨졌다. 로컬 표기는 로드 시 계속 허용된다.
- **TOML 이진 정수가 표기를 유지한다** — `b = 0b1010`은 `0b1010`으로 왕복한다(이전에는 `10`으로
  바뀌었다). `!!int 0b1010`으로 전달되어 모든 형식이 같은 타입을 읽는다. `0b1101_0110`은 여전히
  구분자를 잃고, 직접 만든 태그 없는 `0b1010`은 문자열로 읽힌다.
- **엄격한 JSON은 RFC 8259가 표기할 수 없는 값을 거부한다** — JSON 라이터는 비유한 부동소수를
  다시 쓰지 않고 오류를 내며, JSON5 리더는 문법이 금지하는 선행 0을 거부하고, JSON5 라이터는
  자체 리더가 거부하는 숫자를 더 이상 출력하지 않는다.
- **`granit-parser` 1.3 → 2.0** — 메이저 업그레이드에 소스 변경이 필요 없었다. 주석, 앵커,
  준수 계층이 모두 통과하고 `cargo tree`가 의존 그래프에 2.0이 있음을 확인한다.
- **`CustomNode`는 208바이트에서 144바이트로** (`no_std`에서는 128) — 메타데이터가 접근자 뒤로
  옮겨지고 드물게 쓰는 anchor/tag 슬롯이 하나의 포인터를 공유한다. `from_json_medium` −4.8%,
  `serialize_anchors` −4.0%이며 두 크기는 핫 패스 계약에 고정되었다.

#### 수정

- **주석, 앵커, 태그 소유권** — 주석은 마커, 태그, 중첩 컨테이너, 압축 `- key: value` 형식을
  지나며 자기 노드의 줄에 머문다. 첫 항목의 주석은 머리말 위로 올라가고, 플로우 안의 앵커된
  멤버는 이름을 유지한다. 앵커는 주석처럼 보이는 `#`, 짝이 맞지 않는 따옴표, 대괄호를 넘어
  살아남는다. 별칭은 바로 앞의 앵커에 묶이며(키 위치에서도), 중첩되거나 별칭을 거친 병합 키는
  버려지지 않고 적용된다.
- **블록 스칼라는 한 번의 출력으로 안정된다** — 빈 블록 스칼라는 머리말이 쓴 지시자를 유지하고,
  끝 개행을 만들거나 잃지 않으며, 지시자를 올바르게 감지한다.
- **TOML 왕복** — 인라인 테이블 안의 점 키가 중첩되고, 루트 수준 인라인 테이블이 섹션 머리말로
  다시 쓰이지 않으며, 테이블 머리말은 점으로 이은 텍스트가 아니라 세그먼트로 식별되고, 여러 줄
  배열 안의 주석은 해당 요소에 속하며, 인라인 테이블 멤버의 주석이 쓰이고, 여러 줄 문자열은
  따옴표, 이스케이프된 개행, 끝 구분자를 유지한다.
- **라이터 출력은 자체 리더에게 거부되지 않는다** — `to_toml`은 여러 형태에서 잘못된 TOML을
  출력했다(이제 게이트됨). JSON5 출력은 JSON5 리더로 다시 읽히고, JSONC/JSON5 라이터가 버리던
  주석이 살아남는다. 실측 비용은 `to_jsonc_medium` +4.77%, `to_json5_medium` +3.78%,
  `to_json_medium` +0.94%다.
- **중복 키와 null 키** — 중복 JSON 키가 주석을 함께 잃지 않고, 키에 주석이 붙어 있어도 중복
  이름은 이름으로 접히며, 중복 키는 해석된 값으로 거부되고, `null:`과 `'null':`은 서로 다른
  키다. null 키가 많은 문서는 선형 시간에 파싱된다(서로 다른 키 2k개 + null 키 2k개는 4배
  입력에서 12.4배로 늘었다).
- **매핑 키는 같은 텍스트의 값과 같은 뜻이다** — 키 정체성은 AST 노드 종류가 아니라 리더의
  해석을 따른다. 숫자로 해석되는 맨 표기도 예외가 아니다. 고정 모델은 15개 키 클래스에서
  18개로 늘었다.
- **스키마 검증은 태그를 먼저 읽는다** — `!!int 0b1010`은 정수 10으로 검증되고, `!!int hello`는
  타입을 바꾸지 않고 거부되며, 경로를 지정한 규칙은 잘못된 종류를 지나치지 않고 그 경로가 선택한
  노드를 검증한다. `$`가 규칙 대상이 되었고, 비 ASCII 규칙 경로가 더 이상 프로세스를 중단시키지
  않는다.
- **Python 계약이 온전히 출시된다** — 커밋된 stub은 파싱되고 mypy와 ty 검사를 통과하며, 10개
  확장 예외 클래스를 선언하고, 40개 모듈 함수의 매개변수 이름이 실행 객체와 일치한다. 28개 API
  페이지의 게시된 시그니처가 패키지에 대해 검사된다. 인라인 dict 스키마가 허용되고 모든 키가
  남는다. 생성된 레퍼런스는 이전에 빠졌던 4개 공개 함수(`to_toml`,
  `validate_against_registered_schema`, `validate_against_schema`, `validate_custom_types`)를
  렌더링한다.
- **경계 입력** — CR만 있는 개행에서 두 번째 라운드에 주석이 움직이지 않고, Unicode 공백, BOM,
  태그 접미사가 문서를 손상시키지 않으며, CJK와 이모지 키의 스트림 위치는 바이트가 아닌 문자로
  세고, 64비트를 넘는 Python 정수가 부동소수로 dumper를 떠나지 않는다.
- **`pyq`** — `validate`가 `--input`을 받아 실제로 읽은 형식을 따르고, 거부가 stdin을 닫아도
  테스트 하네스가 panic하지 않는다.
- **방어 계층은 끝에서 끝까지 측정된다** — 품질 매트릭스의 수치는 트리에서 세고, JSON/TOML fuzz
  타깃은 자체 라이터 출력이 다시 로드됨을 단정하며, PR 단계 fuzz는 차단형이고, 할당 상한과 명령
  수 플로어가 핫 패스를 덮는다.
- **릴리스의 `pyq` 자산은 매트릭스 타깃을 rustup에 전달한다** — `publish.yml`은
  `targets: ${ matrix.platform.std }`라고 썼다. 단일 중괄호는 GitHub 표현식이 아니므로
  rustup은 `${`, `matrix.platform.std`, `}`를 리터럴 타깃 이름 세 개로 받았고 모든 `pyq`
  레그가 툴체인 설정에서 멈췄다. 이제 단계는 `${{ matrix.platform.std }}`를 전달하며,
  형식이 되돌아가면 `tests/test_publish_toolchain.py`가 실패한다.
- **릴리스의 wheel 테스트는 스위트가 쓰는 도구를 갖춘다** — wheel 작업은 빌드 후 전체
  스위트를 실행하지만, 환경에는 `git`(Alpine 컨테이너)도 `tomli-w`(모든 레그)도 없어
  9개의 저장소 게이트와 스크립트 가져오기 테스트가 wheel 빌드 후 실패했다.
  `.ci/requirements-test.txt`는 `tomli-w`를 제공하고, 컨테이너 단계는 `git`을 설치한다.
  스위트 본문은 이제 `.ci/pytest-wheel.sh`에 있으며 모든 컨테이너 레그가 이를 호출한다.
  이전에는 `docker run ... sh -c '...'`에 포함되어 있었고, 주석의 아포스트로피(`container's`)가
  인용을 끝내 Alpine은 `apk add`만 실행했으며 나머지는 러너의 toolcache Python이 실행했다.
  스크립트는 venv 바이너리를 경로로 직접 호출한다. Alpine의 `/bin/sh`에는 `source`가 없다.
  이 입력 중 하나라도 사라지면 `tests/test_publish_toolchain.py`가 실패한다.

#### 성능

- **리더는 바이트당 일을 줄였다** — TOML 리더는 스칼라마다 한 번만 할당하고(`from_toml_medium`
  148 → 97회, 16,362 → 15,612바이트), JSON 리더의 이스케이프 없는 문자열은 소스를 빌린다
  (74 → 48회, 9,675 → 9,444바이트). JSON과 TOML 스캐너는 문자 단위로 디코딩하지 않고 런을
  복사하며, 스칼라 리졸버는 자를 것이 없는 텍스트를 자르지 않는다.
- **라이터 할당이 줄었다** — TOML 라이터는 임시 객체를 포맷하지 않고 버퍼에 직접 쓰며(같은
  문서에서 53.2M 명령, `to_json_medium`은 21.3M), YAML 라이터는 한 번의 바이트 스캔으로 인용
  여부를 정하고, 태그 출력은 테이블 기반이 되었으며 이스케이프는 할당하지 않는다.
- **이벤트 스트림이 스칼라 텍스트를 빌린다** — `StreamEventType::Scalar`가 granit의 `Cow`에서
  값을 복사하지 않는다. 이벤트 시나리오에서 −9.192%를 측정했다.
- **명령 수 플로어, 고정된 `rustc 1.97.1`에서 측정** — 커밋된 베이스라인 대비
  `from_toml_medium` −9.80%, `from_json_medium` −13.37%, `from_jsonc_medium` −11.28%,
  `from_json5_medium` −9.61%. 릴리스 wheel은 플로어를 측정한 것과 같은 컴파일러로 빌드된다.

</details>

### [v0.17.0] — 2026-10-01

<details markdown="1">
<summary>pyq 동등 플래그 · JSONC/JSON5 입력 · diff/merge · Release 자동화</summary>

#### 추가

- **pyq CLI 패리티 플래그** — `pyq fmt`에 `--indent N`(블록 들여쓰기, 기본 2), `--width N`(스칼라
  소프트 줄바꿈 열폭, 0이면 비활성), `--sort-keys`(직렬화 단계 문서 전체 키 정렬),
  `-i/--inplace`(파일 그 자리 다시 쓰기) 추가, `pyrs-yaml-core::SerializeOptions`의 모든 옵션을
  노출하고 Python CLI의 `fmt --indent`와 맞춤. `pyq to-json`에 상호 배타적인 `--jsonc` / `--json5`
  방언 출력을 추가하여 `pyrs-json`의 주석 보존·JSON5 표기 직렬화기 (`to_jsonc_text*`,
  `to_json5_text*`)를 연결.
- **pyq JSONC/JSON5 입력 방언** — `Format` 열거형에 `--input jsonc|json5` 추가(자동 감지는 `.jsonc`
  / `.json5` 확장자도 인식). `pyrs-json` 네이티브 방언 파서를 거쳐 주석과 JSON5 표기가 AST에 실리며,
  `to-json --jsonc`과 결합하면 한 명령으로 주석 보존 JSONC→JSONC 왕복이 됩니다. `--all-docs`는 단일
  문서 방언에서 안정적 오류 메시지로 거부.
- **`pyq diff` / `pyq merge`** — 네이티브 CLI에 시맨틱 문서 비교와 오른쪽 우선
  딥 병합(yq `*+` 형태) 추가. `diff`는 두 AST를 순회하며 해석된 값·구조·태그만
  비교(주석/인용/레이아웃은 나타나지 않음)하고 `-`/`+`/`~` 경로 행을 출력하며,
  동일 0·차이 1로 종료. `merge`는 mapping을 재귀 겹쳐 병합하고 sequence는
  뒤로 추가(`--replace-arrays`로 통째 교체), 왕복 YAML로 출력. 두 명령 모두
  `--input`/확장자 판정으로 지원 방언을 읽을 수 있습니다.

#### 변경

- **GitHub Release를 `publish.yml`이 자동 생성** — 지금까지는 publish 마다
  수동으로 `gh release create`를 실행해 왔는데, 잊기 쉬운 단계가 하나 늘고
  공개된 버전과 tag가 어긋날 여지도 생겼습니다. 이제 `release` job이 같은
  `refs/tags/` 조건으로 `uv publish` 성공 후 `gh release create`를 실행하고,
  릴리스 노트를 자동 생성해 빌드된 wheel을 첨부합니다. 노트와 산출물 모두
  PyPI에 공개된 것과 동일한 tag에서 나옵니다. `workflow_dispatch` 실행의
  동작은 그대로입니다(PyPI 공개도 Release 생성도 하지 않음).
- **`README.md` / `README.zh-CN.md`에 네이티브 `pyq` CLI 문서화** — 두 README의 Python CLI 절 옆에
  `pyq` 절을 추가했습니다. 체크아웃에서의 설치 방법, 실제 실행 가능한 예시 3개, 전체 명령 목록을
  담고 자세한 내용은 pyq 가이드로 연결합니다.

#### 수정

- **`pyrs-json` 모듈 문서** — 옛 설명은 "주석은 읽을 때 버려지고 다시 출력되지 않는다"였으나, #122
  이후 주석은 AST 주석 슬롯에 실려 JSONC/JSON5 직렬화기가 복원합니다.

</details>

### [v0.16.0] — 2026-10-01

<details markdown="1">
<summary>엄격한 `load_json`과 바깥의 값 오라클 · 코어와 패키지와 CLI에 닿는 JSONC/JSON5 ·
TOML 1.1과 toml-test가 요구한 거부 · 왕복에서 살아남는 주석과 표기 · TOML/INI 허브 · `pyrs-yaml`과
  `pyq` · 네이티브 코어 · 인터프리터 중단 · 빠른 경로</summary>

#### 추가

- **`load_json` (엄격한 RFC 8259)이 `load_*` 패밀이를 완성한다** — `pyrs_yaml.load_json(s)`는 정준
  문법만 받아들이고 `//`와 `/* … */` 주석, 후행 쉼표, 홑따옴표 문자열, 맨 `Infinity` / `NaN`,
  `0x…`에는 타입이 지정된 `YamlParseError`로 답한다. 빠른 경로는 `load_jsonc`와
  `json_fast::try_load`를 공유하는데, 그쪽은 비정준 바이트에서는 반드시 빠져나간다. 거부한 입력은
  STRICT한 `from_json` AST 파서로 라우팅되고 `from_jsonc`로는 절대 흐르지 않는다.
  `pyrs_yaml.__init__`에서 `__all__`로 재내보내고 `.pyi`를 재생성했으므로, CLI가 닿는 모든 형식
  (`to/from json|jsonc|json5|toml`)에 `load_*` 형제가 있다.
- **엔진이 답하는 값을 엔진이 소유하지 않은 읽는 쪽이 채점한다** — PyYAML 및 ruamel.yaml과의 값
  일치는 정준 YAML Core 1.2 문서 20개 × 패리티 면 5개 − 문서화된 편차 2개 (duplicate-key 엄격성,
  YAML 1.1 전통 booleans의 schema 범위) = 122 비교로 확인했다. pyrs / `tomlkit` / `tomllib` 세 쪽의
  일치는 정준 구조 11개에 대한 24 비교로 확인하고, `>i64`는 사양 준거로 못박았다 (TOML v1.0
  §Integers: 64-bit signed). `-2^63`은 `tomlkit`을 여전히 통과한다.
  `pyrs_yaml.load_json(doc) == orjson.loads(doc)`은 16개 문서에서 일치했다. 이 라이브러리들은
  지금까지 나란히 시간만 쟀지 값으로 비교한 적이 없었다. orjson을 권위로 삼는 이유는 표준
  라이브러리 `json.loads`가 `allow_nan=True` 아래에서 `NaN` / `Infinity`를 받아들이기 때문이다.
- **JSONC와 JSON5가 코어, 패키지, CLI에 닿는다** — `pyrs_yaml_core::json::from_jsonc`와
  `from_json5`는 `from_json_with_options(text, JsonParseOptions)` 위에 얹혀 있다.
  `JsonParseOptions`는 `allow_trailing_commas`, `allow_single_quoted`, `allow_unquoted_keys`,
  `allow_comments`를 축마다 하나씩 켜고 `STRICT`, `JSONC`, `JSON5`를 프리셋으로 싣는다. JSONC는
  공백이 합법적인 곳이라면 어디에서나 `// line`과 `/* block */`를 통과시킨다 (`tsconfig.json` /
  `settings.json` 방언) — 그 외에는 아무것도 받지 않는다. RFC 8259의 엄밀한 상위 집합이며
  `from_json`은 여전히 RFC 8259를 강제하고, `to_json_text` / `to_json_text_pretty`는 AST에 주석이
  실려 있어도 주석을 무시하므로 보존은 옵트인이다. `pyrs_yaml.from_jsonc` / `load_jsonc` /
  `from_json5` / `load_json5`와 `YamlDocument.to_jsonc()` / `to_json5()`는 `json.dumps`가 아니라
  네이티브 엔진을 경유한다 — `pyrs_yaml.from_jsonc(...)`는 `AttributeError`를 던지고 있었다.
  `emit_root_leading`은 루트의 `leading_comment`를 가장 바깥 `{`/`[` 앞에 쓰고, `pyq from-json`은
  `--jsonc` / `--json5`를 얻었다.
- **JSON5는 JSON이 거부하는 어구 분석과 숫자를 받아들이고 둘 다 되돌려 준다** — 따옴표 없는 키는
  유니코드 `ID_Start`/`ID_Continue` 집합 전체를 쓴다 (`unicode-ident`, 새 의존성). 구분자는 RFC
  8259의 네 개에 수직 탭, 폼 피드, NBSP U+00A0, 모든 유니코드 `Zs` 공백, U+2028/U+2029과 ZWNBSP
  U+FEFF를 더한다. 문자열은 줄 종결자 바로 앞의 역슬래시, 쌍따옴표 안의 `\'`, `\v`, `\0`을 더한다.
  숫자는 `0xDECAF`, `0XFF`, `-0x1F`, `.5`, `5.`, `+7`, `+.25`, `07`, `Infinity`, `NaN`,
  `-Infinity`를 더하며, 각각 원문 표기를 플레인 스칼라에 그대로 남긴다. 이 모든 것은 JSON5에만 문이
  열려 있다: 엄격한 `from_json`과 `from_jsonc`는 여전히 그 키들에 따옴표를 요구하고 그 바이트를
  하나도 받아들이지 않으며 거부 동작은 바이트 단위로 조금도 변하지 않는다. `\uXXXX` 안의 외톨이
  UTF-16 서러게이트도 계속 거부하는데, Rust `String`은 그것을 담을 수 없기 때문이다.
  `Schema::Json5`는 읽을 때 `0x1F`를 `31`로, `Infinity`를 `float('inf')`로 답하고, `to_json5_text`
  / `to_json5_text_pretty`는 쓰기 쪽 `Mode` 하나로 (Json / Jsonc / Json5) 표기를 되살린다:
  `ScalarStyle::SingleQuoted`로 태그된 스칼라에는 홑따옴표, 맨 숫자 토큰, `//`로 정규화된 주석,
  키는 언제나 따옴표.
- **TOML은 toml-test가 부정으로 지정한 문서를 거부한다** — 공식 코퍼스를 타입 태그 어댑터로
  toml-test의 `{"type": ..., "value": ...}` 형에 실어 재생하고 바이트열로 읽는다 — `read_text()`가
  파서에게 보이기 전에 맨 CR을 LF로 고쳐 쓰고 있었기 때문이다. 숫자 UTC 오프셋은 범위 검사를
  받으므로 (시 00..=23, 분 00..=59) `+12:60` / `+24:00`은 실패한다. C0 제어 코드와 DEL U+007F는
  basic·literal·다중줄 문자열 안에서 거부되고 — 탭만, 그리고 다중줄 형에서는 줄바꿈까지 합법이다 —
  주석 본문에서도 같으며, CRLF 쌍 밖의 맨 `0x0D`는 파싱 진입점의 중앙 스캔으로 거부된다. 점선 키가
  암묵적으로 만든 테이블은 뒤따르는 `[header]`에 닫혀서 `[tbl]` 다음 `[[tbl]]`은 실패한다 — 1.0과
  1.1 양쪽 모두에서 부정이다 — 합법적인 암묵 슈퍼테이블은 계속 해석된다 (30 → 21). 선행 0 (`01`,
  `007`, `-01`, `01.5`), 진수 접두가 붙은 정수의 부호 (`+0x1F`, `-0b101`, `+0o644` — `signed-int`는
  10진 정수만 감싼다), 가장자리나 이중 언더스코어 (`1_`, `1__0`, `0x1_`)가 이제 거부 대상이다 (71 →
  48). 그리고 인라인 테이블은 정의된 경로와 같거나, 그것을 확장하거나, 그것에 가려지는 점선 키
  (`{ a = 1, a.b = 2 }`, `{ a.b = 1, a = 2 }`)를 거부하고 `{ a.b = 1, a.c = 2 }`는 계속 합법이다
  (48 → 39).
- **TOML 1.1.0 문법, 그리고 그 날짜시간이 마침내 디코딩된다** — `from_toml`은 2025-12-18에 공개된
  v1.1.0 사양을 해석한다: 인라인 테이블은 여러 줄에 걸칠 수 있고 후행 쉼표로 끝날 수 있으며
  (`{\n a = 1,\n b = 2, \n}`), `\xHH`는 코드포인트 0x00..=0xFF를 덮고, `\e`는 U+001B (ESC)를
  표기하고, 초는 선택이므로, `t = 14:15`와 `dt = 2010-02-03 14:15`가 바이트 안정적으로 왕복한다.
  `TomlDialect::V1_0`과 `from_toml_v1_0`은 1.0.0에 못박는 소비자를 위해 남고, 모든 1.0.0 문서는 두
  방언에서 동일하게 해석되며, 1.0 모드에서 `T` 없는 날짜시간을 알아보지 못하던 `space_time_sep`의
  off-by-one도 고쳐졌다. 날짜만 (`1979-05-27`)과 시간만 (`07:32:00`)은 이제 서로 다른 `!date` /
  `!time` 태그를 실고 (지역 및 오프셋 날짜시간은 `!timestamp`를 유지) *합법적인* TOML에서 맨
  `ValueError`를 던지는 대신 `date.fromisoformat` / `time.fromisoformat`으로 흐른다. `!time`은
  하한인 3.8에 맞춰 생략된 초를 채우고, `!timestamp`는 소문자 `t`/`z`를 정규화하며, 둘 모두 임의
  정밀도의 소수부를 마이크로초로 정규화한다 (TOML은 `.6`을 허용하고 3.11 이전의 `fromisoformat`은
  3자리 또는 6자리만 받는다). `...Z`는 `+00:00`이 되는데, `datetime.fromisoformat`이 `Z`를
  3.11부터만 알아보기 때문이다.
- **TOML 왕복은 주석과 모양과 표기를 지킨다** — 파서가 쌍이나 헤더 위의 독립 `# ...`와 같은 줄의
  `key = value # ...` / `[name] # ...` 주석을 `NodeMeta::comment`에 담고
  `to_toml(from_toml(src))`가 같은 자리로 다시 출력하므로, `pyq edit`과 `YamlDocument.set()`은 더
  이상 주석 메모를 벗기지 않는다. 문서 맨 앞의 `# note`도 살아남고, 주석이 없는 문서는 엉뚱한 줄을
  내놓지 않는다. 인라인 테이블 안의 주석은 구성원 자신의 슬롯에 실리고, 장식 없는 테이블은 간결한
  `{ a = 1, b = 2 }` 한 줄을 유지하며, 배열에 겹쳐진 장식 있는 테이블은 다중줄 인라인 형으로,
  최상위의 장식 있는 테이블은 `[section]`으로 승격된다. 고치다가 `skip_all_blank`가 드러났는데 —
  독립 주석 자신의 종결 개행을 빈 줄로 세고 있었다. 다중줄 문자열 (`"""…"""` 또는 `'''…'''`)은
  `ScalarStyle::Literal` YAML 블록 스칼라로 투영되고, 이스케이프한 한 줄이 아니라 `"""` 블록으로
  다시 출력되며, 한 줄 `"a\nb"`는 한 줄로 남는다. `to_toml`은 원문의 빈 줄 묶음을 재현한다
  (`a = 1\n\nb = 2`는 바이트 안정) 다만 문서의 첫 쌍 바로 앞은 제외다. 16진 (`0xDEADBEEF`), 8진
  (`0o755`), 지수 부동소수 (`1e10`, `-3.14e-2`, `6.02E23`)는 진수 접두를 유지하고, 언더스코어
  구분자와 명시적 `+`, 2진 (`0b101`)은 YAML Core에 규칙이 없으므로 10진으로 정규화된다.
- **어떤 엔진이 썼든 독립 주석은 하나다** — `NodeMeta`가 `leading_comment: Option<Comment>`와
  `blank_before: bool`을 늘린다 (둘 다 구조적인 `Hash`/`PartialEq`에서 제외). 그래서 섹션 헤더나
  array-of-tables 요소는 그 위의 주석 *뿐 아니라* `]` 뒤의 인라인 주석도 함께 실을 수 있고, JSONC
  구성원도 둘 다 싣는다 (위의 `// ...`는 `leading_comment`로, `... value // trailing`은
  `comment`로) — 슬롯 하나짜리 모델이 표현할 수 없던 모양이다. granit-parser 수신기가
  `comment(standalone = true)`가 아니라 `NodeMeta::decor.leading_comment`로 옮겨간 마지막 엔진이고,
  `NodeMeta::eq` / `Hash`는 같은 개념이 어디에 놓이든 하나로 다루므로, 해석된 YAML은 여전히 손으로
  만든 픽스처와 같다. `CustomNode::set_leading_comment` / `remove_leading_comment` /
  `remove_comment`는 두 슬롯을 원자적으로 비우고, 쓰는 쪽은 `standalone = true`인 `comment`로
  물러나므로, 손으로 만든 노드는 그대로 그려지고 엄격한 JSON은 여전히 `//`를 내지 않는다.
  `to_yaml(toml_ast)` / `to_yaml(json_ast)`는 앞주석을 지키고, Python은 `Node.remove_comment()`
  옆에 `Node.leading_comment`를 얻는다.
- **TOML과 INI가 허브에 합류하고, 문서가 스스로 TOML을 쓴다** — `from_toml(toml: str) -> str`과
  `to_toml(yaml: str, schema=...) -> str`은 TOML ⇄ YAML 텍스트를 변환하고,
  `load_toml(toml: str) -> dict`은 datetime을 포함해 Python 값을 만들어 내는데, 내장 `!timestamp`
  플러그인을 경유하고 TOML 문자열은 다시 해석하지 않는다 (`"true"` 값은 문자열로 남는다).
  `load_ini(text: str) -> dict`은 표준 라이브러리 configparser로 INI를 읽는다 — 엄격하고,
  대소문자를 보존하며, INI에 공식 문법이 없으므로 설계상 읽기 전용이다. TOML 출력은 표현할 수 없는
  모양 (null 값, 테이블 아닌 루트, 별칭, 스칼라 아닌 키)을 안정적인 메시지로 거부하고,
  주석·앵커·스플라이스의 왕복 편집은 설계상 YAML 전용으로 남는다. `YamlDocument.to_toml()`은
  `to_toml(doc.to_yaml())` 대신 AST에서 한 번의 네이티브 호출로 출력하고, 바이트 동일하며
  `tomli_w`보다 약 4.3배 빠르다.
- **선택 타입, 선택 설정 소스, 그리고 빠져 있던 내보내기** — `!duration` (`pendulum.Duration`),
  `!arrow` (`arrow.Arrow`), `!ulid` (`ulid.ULID`)은 각 라이브러리가 설치되어 있으면 자동으로
  등록되고, 서로 다른 태그를 쓰므로 `!timestamp` / `!date` / `!uuid`는 영향받지 않고 표준
  라이브러리 `timedelta`가 `!duration`에 매칭되는 일도 없다. `PyrsYamlConfigSettingsSource`는
  `pydantic_settings.YamlConfigSettingsSource` 자리에 그대로 들어가는 대체품으로, PyYAML 대신
  pyrs-yaml의 YAML 1.2 코어 스키마로 해석하고 지연 내보내기되므로 `import pyrs_yaml`에
  pydantic-settings가 필요 없다 (`pip install "pyrs-yaml[settings]"`, Python 3.10+).
  `dump_pydantic`과 `parse_as`도 같은 모듈 수준 `__getattr__` 패턴을 쓴다.
  `YAML().load_stream*()`가 언제나 돌려주던 클래스 `YamlStream`은 이제 import할 수 있다.
- **`pyrs-yaml`, 명령줄** — `pip install "pyrs-yaml[cli]"` (Python 3.10+)는 Cyclopts 위 순수
  Python으로 18개 명령을 더하므로, 기본 설치는 추가 의존성 제로와 Python 3.8 지원을 유지한다: `fmt`
  (주석·앵커·순서를 보존하는 왕복 재서식화), `get` (JSONPath에 `--format yaml|json|text`), `set` /
  `delete` / `rename` (`--inplace`, `--string`, `--create-missing`), `sort-keys`, `move` (이미 있는
  대상지로), `frontmatter` (Markdown front matter, 본문 분리는 선택), `validate` (CI에 친화적인
  종료 코드, 상호 배타적인 `validate --schema <name>`와 `--schema-file <path>`), `compliance` (YAML
  Test Suite 보고서, `--json`), `to-json` / `from-json` — 모두 `-`로 stdin을 읽고 기본은
  stdout이다. `to-toml` / `from-toml`, `to-jsonc` / `from-jsonc`, `to-json5` / `from-json5`는
  `to-json` / `from-json`을 본뜨고, `-A/--all-docs`는 모든 편집·변환 동사를 커버한다. 여기서 이동은
  두 경로가 모두 해석되는 각 문서에 적용된다.
- **`pyq`, 실행 시간에 Python이 없는 네이티브 Rust CLI** — `crates/pyrs-yaml-cli` (clap 기반,
  `cargo install --path crates/pyrs-yaml-cli`)는 `pyrs-yaml-core`를 jq/yq 스타일 명령줄 뒤에 둔다:
  `fmt`, `get <path>` (JSONPath-lite — 점선 키, `[n]`/`[-n]`, 대괄호 키, `*`; `--json`/`--raw`),
  `set` / `delete` (`--create-missing`, `-i/--inplace`)는 주석과 값의 스타일이 남도록 재직렬화한다,
  `rename` / `move` / `append` / `insert`, 임의 경로의 `sort-keys` (루트는 `$`), `validate`는 구문
  검사로, 또는 `--schema rules.yaml`로 스키마 언어 규칙에 대한 검증, `frontmatter --body-out`,
  `to-json` / `to-toml`, 도입 명령 `from-json` / `from-toml` / `from-ini`, 형식은 확장자로 정하고
  (`--input`이 덮어씀), stdin은 `-`, 실패하면 core의 안정적인 오류 텍스트를 실은 0이 아닌 종료.
- **`pyq`의 필터는 플래그이지 표현 언어가 아니다** — `--select 'PATH OP LITERAL'`, `--sort-by PATH`
  / `--desc`, `--unique`, `--first` / `--last`, `--skip N` / `--take N`, `--join SEP`은
  `select -> sort -> unique -> slice`의 고정 순서로 돈 다음 `join`이 잇는다 — 표현 언어가 아니라
  플래그라서, 비교하는 종류가 섞이면 `false`로 답한다 (jq와의 편차로 문서화됨). `pyq completion`은
  `clap_complete` 경유로 bash, zsh, fish, PowerShell 스크립트를 출력한다. `-A/--all-docs`는 모든
  편집 명령과 `to-json -A`에 미치고, 각 문서는 스트림 안에서 자기 구간에 대해 스플라이스된다
  (`MultiDocEditor` + `DirtyUnit::shifted`) — 건드리지 않은 문서와 모든 `---` 구분자는 정확한
  바이트를 유지한다. 배선하는 동안 `move_path`가 대상지 INSERT 단위만 돌려주어 옮긴 서브트리가
  중복되던 것이 드러났다.

#### 변경

- **granit-parser 1.1 → 1.3, 그리고 업그레이드가 조용히 잃게 한 엄격성** — 1.2.0은 특이한 문서
  제한용 선택 `Options` 필드를 더했고, 1.2.1은 몇 가지 해석 결과를 YAML 사양 쪽으로 강화했으며,
  1.3.0은 기본 구현이 있는 `Input` 메서드 두 개 (`fetch_block_scalar_line`,
  `take_quoted_scalar_ascii_chunk`)를 더해서 스캐너가 블록 및 따옴표 스칼라의 바이트를 더 빨리
  건너뛸 수 있게 했다. 이 프로젝트는 파서를 `Parser::new_from_str`으로 소비하고 `EventReceiver` /
  `SpannedEventReceiver`만 구현하며 `Input`은 구현하지 않으므로 소스 변경은 필요 없었다. 판정
  하나가 움직였다: 1.3은 계속 줄의 들여쓰기가 그것을 감싸는 블록 키보다 깊지 않은 다중줄 플로우
  컬렉션을 *받아들이기* 시작했다 (yaml-test-suite `9C9N`: `flow: [a,` 그다음 열 0에 `b,`) — 그래서
  엄격성 `405/406 → 404/406`으로 후퇴했는데, 스위트의 ≥95% 임계값 안이므로 CI는 초록을 보고했다.
  트리 안의 파싱 후 가드가 이제 과소 들여쓰기된 계속 줄을 거부하여 `405/406`을 되돌렸고, 가드는
  파서가 이미 계산한 span만 읽는다.
- **네이티브 JSON과 TOML 코어; `serde_json`과 `toml_edit`은 사라졌다** — `pyrs-yaml-core`는 RFC
  8259 엔진 (바이트 수준 스캐너, 숫자는 원문 표기를 그대로 보존해 `from_json → to_json`이 바이트
  안정적이고 큰 정수와 배정밀도 부동소수의 정밀도를 잃지 않는다. 타입이 지정된 행/열 오류. 후행
  쉼표·선행 0·외톨이 서러게이트·이스케이프되지 않은 제어 문자·다중 루트 문서 거부) 과 전체 문법에
  미치는 TOML 1.0 엔진을 싣는다 — bare/quoted/dotted 키, 모든 이스케이프 형을 갖춘
  basic/literal/다중줄 문자열, 언더스코어 구분자를 허용하는 10/16/8/2진 정수, `inf` / `nan` 과 지수
  형을 포함한 부동소수, 오프셋 및 지역 날짜·시간·날짜시간. 모든 거부는 granit-parser와 같은 식으로
  0부터 세는 `line`/`col`을 실은 `ParseError::Syntax`로 표면화된다. CLI와 바인딩과 패키징의
  공개면은 그대로다.
- **`YamlDocument.validate()`는 컴파일된 검증기를 캐시한다** — 스키마에 대한 첫 검증이 성공하면 —
  JSON 텍스트 *든* dict *든* — 컴파일된 `jsonschema` 검증기를 유지하므로, 이후의 호출은 스키마
  해석과 메타스키마 검사와 검증기 구축을 건너뛴다. dict 스키마는 객체 동일성을 키로 쓰고 깊은 복사
  스냅샷 가드 뒤에 둔데, 그 자리에서 일어난 변경은 `==`로 알아채고 투명하게 다시 컴파일한다. 캐시된
  경로는 `exceptions.best_match(validator.iter_errors(instance))`를 올리며,
  `jsonschema.validate()`와 동일한 의미론이다. WSL 실측 시간: `document_validate` −98% (660µs →
  13µs).
- **출시된 빌드와 맞지 않던 문서를 고쳤다** — numpy 가이드의 0 차원 절은 0-D 배열이 단일 요소
  리스트로 reshape 된다고 (`assert data == [42]`) 적혀 있었지만 출시된 동작은 맨 스칼라로
  직렬화하므로 (`assert data == 42`), `docs/{en,zh,ja,ko}/guides/numpy.md`에서 고치고 0-D `bool` →
  `1.0`이라는 rust-numpy 습관에 대한 경고를 넣었다. 각 로케일 페이지에서 `saphyr-parser`는
  `granit-parser`가 되고, YAML 준수는 98.1%에서 99.75% (405/406 사례)가 되고, ABI3 지원은
  3.9–3.13에서 3.8–3.15가 되고, 벤치 표는 현재 CodSpeed 수치를 담았으며 (parse은 PyYAML보다 21–43×,
  serialize는 55–177× 빠름), Rust 벤치 절은 Criterion에서 divan으로 옮겨졌다.

#### 수정

- **적대적인 텍스트가 인터프리터를 중단시키지 않게 됐다** — 고정 폭 이스케이프 읽기들은
  `&self.text[pos..pos+width]`를 글자당 1바이트를 가정해 바이트 오프셋으로 잘랐기 때문에, JSON의
  `\u`나 `\x`, 또는 TOML의 `\xHH` / `\uXXXX` / `\UXXXXXXXX` 이스케이프 뒤에 다중바이트 글자가 오면
  슬라이스가 글자 중간에서 끝나고 프로세스가 패닉했다. 이제 읽기들은 바이트 버퍼를 잘라 UTF-8
  검증을 통과하므로, 잘못된 이스케이프는 깨끗한 파싱 오류를 돌려준다. 바이트 단위로 전진하며
  U+00A0이나 U+0251에서 `&str`을 글자 중간으로 자를 수 있던 TOML의 basic 및 multi-line basic 문자열
  파서도 글자 전체를 소비한다. 다른 하나의 중단은 `0xC00000FD` STACK_OVERFLOW였다: TOML 파서에는
  중첩 예산이 없어서 (JSON의 `DEFAULT_MAX_DEPTH`와 YAML `parse`의 `max_depth`와 달리) `parse_value`
  → `parse_array`와 `parse_inline_table`이 제한 없이 재귀했고,
  `load_toml("a = " + "["*5000 + "]"*5000)`가 Python 예외도 없이 인터프리터를 죽였다. 이제 `depth`
  카운터가 1000을 넘으면 타입이 지정된 `ParseError::MaxDepthExceeded`로 답해 JSON과 대칭이다.
- **`<<`는 병합할 수 있는 소스일 때만 병합되므로 리터럴 `<<` 키가 살아남는다** —
  `safe_dump({"<<": None})` → `<<: null` → `load`는 `{}`를 돌려 키를 잃었다 (`<<: 1`, `<<: "x"`,
  다른 키 옆에 놓인 `<<:`도 같았다). 해석기가 모든 `<<`를 병합으로 다루고 Null이나 스칼라 소스를
  아무것도 병합하지 않은 채 소비했기 때문이다. YAML에 따르면 이 키는 맵핑을 가리키는 별칭, 인라인
  맵핑, 또는 그 둘의 시퀀스일 때만 병합이다. 그래서 Null이나 플레인 스칼라인 `<<`, 그리고 별칭 없이
  아무것도 낳지 않는 `<<` (`<<: []`, `<<: [1, 2]`, `<<: {}`)는 보통 키가 되어 이제 왕복에서
  살아남고, 별칭을 담은 경로는 언제나 소비된다 — `<<: [*a, *a]`는 재전개할 수 없다. 준수는
  `405/406`을 유지한다.
- **앵커 가드는 경로 범위로 묶여, 자기 병합은 끝나고 반복 별칭은 풀린다** — 전개가 자기 자신의 앵커
  (`a: &a` 안에 `b: {<<: *a}`)를 가리키는 `<<`는 `resolve_merge_keys` 안에서 영원히 전개되어
  인터프리터를 떨어뜨렸다 (Windows 종료 `0xC00000FD`). 순환 가드는 병합 쌍을 *모을 때*만 적용되고
  전개를 *걸을 때*는 적용되지 않았기 때문이다. 이제 앵커 이름은 그 전개를 걷는 동안 재귀 경로에
  남고, 그 경로 위 조상으로 돌아가는 병합은 빈 전개로 끝나며 — 비순환 AST는 PyYAML의 순환 dict를
  가질 수 없으므로 — 자기 병합은 `{}`에서 가라앉는다. 같은 한 바퀴에서 다른 두 의미도 정해졌다:
  `<<: {x: 1}`은 이제 병합되고, 병합 시퀀스의 별칭이 아닌 요소 (`<<: [*a, {y: 2}]`)는 인라인 맵을
  지킨다. `to_dict()`에는 거울상 결함이 있었다. 별칭이 지워지지 않는 *전역* visited 앵커 집합
  뒤에서 전개됐기 때문에, 첫 참조만 값을 만들고 이후는 조용히 `None`으로 떨어졌다
  (`{a: &x {p: 1}, b: {q: *x}, c: {q: *x}}`에서 `b`는 값을, `c`는 `None`을 얻는다). 가드는 전개
  하나 동안만 밀고 뒤에 팝하므로, 진짜 순환은 여전히 끝난다.
- **NumPy 직렬화는 GIL 없이 Python 메모리를 읽지 않는다** — ndarray를 쓰는 쪽은 배열의 버퍼를
  `unsafe { as_slice() }`로 빌리고 그 빌림을 *GIL을 풀어버린 뒤*인 `py.detach` 안에서 반복했다.
  `&[T]`는 출처가 무엇이든 `Send`이므로, 참조 검사기는 그 메모리를 Python이 소유하며 다른 스레드가
  아래에서 배열의 크기를 바꾸거나 쓸 수 있다는 것을 볼 수 없었다. 버퍼는 GIL을 여전히 잡고 있는
  동안 Rust가 소유한 메모리에 스냅샷 (`slice.to_vec()`) 하고, 스칼라→노드 변환만 스레드 밖에서
  돈다. 이것은 바인딩 계층에서 유일한 `unsafe` 버퍼 빌림이었고, 다른 모든 `py.detach` 지점도 Rust가
  소유한 상태 (AST, 원문 텍스트, `BufWriter<File>`)만 건드리도록 감사됐다.
- **사라지거나 잘못 놓이거나 중복되거나 트임되지 않은 채 남던 주석들** — JSONC/JSON5 값 앞의 파일
  맨 앞 `// note`은 *인라인* 주석으로 분류되고 (공백 스캐너의 휴리스틱에서는 오프셋 0 앞에 개행이
  없다) `emit_root_leading`이 주석 단 루트 컨테이너가 아니라 첫 object 구성원이 차지했고, 빈 `{}`나
  루트 스칼라에서는 아예 사라졌다. JSON/JSONC/JSON5 **그리고 TOML**를 쓰는 쪽은 주석 본문을 있는
  그대로 출력했는데 모든 파서는 트인 형태로 저장하므로, `text = " "`는 패스를 거듭할 때마다 줄 말미
  공백이 진동했다. 주석뿐인 TOML 문서 (`# note`에 그것을 소비할 키가 없다) 는 빈 루트를 `""`로
  직렬화했다. YAML 파서는 진행 중인 모든 컨테이너에 주석 슬롯 하나를 공유했으므로, 겹친 컨테이너의
  시작이 AST에 닿기 전의 독립 헤더 주석을 지워 버렸다 — 슬롯 처리는 이제 컨테이너별 스택이다.
  그리고 쌍 자신의 독립 주석을 재생성된 텍스트에 실은 스플라이스는 옛 주석 줄을 건너뛰어 둘 다
  남았지만, 주석 줄까지 넓힌 범위에서는 이제 그러지 않는다. 다섯 형식 모두 앞주석의 바이트 안정
  고정점에 닿았다. 손으로 만든 빈 아닌 TOML 루트에 독립 주석과 첫 요소 주석을 모두 실으면, 어떤
  TOML 텍스트로도 재귀속시킬 수 없는 붙어 있는 `#` 두 줄로 그려진다 — 실제 해석에서는 생기지 않는
  모양이다.
- **직렬화기는 어떤 깊이에서든 다시 해석되는 YAML만 출력한다** — 겹친 키 아래 (`a:` 다음 `b: |`
  그다음 본문)의 literal이나 접힌 스칼라는 `b: |` 헤더의 한 단계 아래가 아니라 열 0에서 고정
  들여쓰기 한 단계로 본문을 출력했다. 그래서 모든 겹친 모양이 재해석하면 오류나 잘못된 값이 되는
  텍스트를 냈고, 이제 스칼라를 쓰는 쪽은 `block_base`(부모 줄의 열)를 모든 출력 지점으로 관통시켜
  일곱 겹침 모양 전체에서 텍스트 동일이 됐다. 같은 문에 다섯 표기가 떨어졌다: 자기 줄로 밀려난 맵핑
  값은 자기가 헤더를 쓰는 자식 (스칼라, null, 플로우 컨테이너) 앞에서도 자식의 anchor/tag를 미리
  출력해, `A: !a` 다음에 `!a null`이라고 이중으로 찍었다. 플로우 컬렉션 안의 블록 스칼라 (`[|`,
  `{k: >}`) 와 키 자리는 큰따옴표로 강등되는데 — 플로우 구문에는 들여쓰기된 본문의 자리가 없기
  때문이다. 자기 줄로 시작하는 플로우 컨테이너는 들여쓰기를 잃었고, 복합 키 (`? …`) 는 값 표시
  `:`를 열 0에 출력해 그것을 감싸는 컬렉션을 모조리 닫았다. 독립 주석이나 tag를 본문에 싣는 복합
  키는 모호한 텍스트 (줄 한가운데의 `? # c`)를 직렬화했으므로, 주석은 `?` 표시 위로 옮기고 본문은
  한 단계 더 깊은 자기 줄을 받는다. 가장자리 공백이 있는 플레인 스칼라 (`" %"`, `" "`) 나 플로우
  컬렉션 안에서 `,` `[` `]` `{` `}` 플로우 지시자를 품은 것은 따옴표를 두른다. tag가 붙은 빈 블록
  컨테이너는 헤더를 `{}` / `[]` 줄로 접고, 압축된 `- key: value` 항목은 독립 주석을 싣는 값을
  인라인하지 않는다.
- **TOML이 합법적인 최소 i64를 받아들인다** — `from_toml` / `load_toml`은 `-9223372036854775808`
  (`i64::MIN`, TOML 정의상 범위 안) 에서 실패했다: 부호 있는 경로는 `-`를 벗기고
  `9223372036854775808`을 부호 없는 i64로 읽어서, 부호 반전이 실행되기 전에 넘쳤다. 이제 부호는
  숫자와 함께 해석되고 (`i64::from_str`은 음수 방향으로 누적), 부호 있는 부동소수는 지수 표기를
  그대로 둔 채 반전되며, `pyrs_yaml.load_toml("a = -9223372036854775808")`은 `{"a": -(2**63)}`을
  돌려준다. 이것은 TOML/JSON/JSONC/JSON5를 표준 라이브러리 `json` / `tomllib` / `pyjson5` 오라클에
  대해 타입 엄격 동치로 검사하는 속성 테스트에서 나온 것이며, 알려진 AST 모호 표기 두 종도 함께
  못박는다: 맨 JSON5 `Infinity`/`NaN` 리터럴과, 충실도 계약에 따라 쓰는 쪽이 원문 그대로 출력하는
  i64 초과 숫자열.

#### 성능

- **`safe_load`는 이벤트 스트림을 한 바퀴 돌아 Python 객체를 만든다** — `safe_load`, `safe_loads`,
  `YAML().safe_load*`는 더 이상 완전한 `CustomNode` AST를 만든 뒤 `convert.rs`에서 그것을 다시 걷지
  않는다. 플레인 스칼라는 같은 스키마 사슬로 풀리고, 맵핑 키는 원문 텍스트의 의미론을 지키고, 중복
  키 오류도 똑같이 보고되며, 앵커·tag·병합·다중 문서 모양은 0비용 사전 거부 (`&` 바이트 포함 검사,
  구분자 줄 스캔, 페이로드 수준의 `<<` 검사) 뒤에서 AST 파이프라인에 남는다. WSL 실측 시간:
  `safe_load_scalar_types` −21~25%, `safe_load` 패밀리 −13~18%, 폴백은 변화 없음. 이벤트 span으로
  앵커를 재생하는 변종은 구현하고 앵커를 싣는 문서에서 +48%로 측정된 뒤 되돌렸다.
- **JSON은 양방향으로 자기 빠른 경로에 남는다** — `load_jsonc`는 정준 strict JSON (객체와 배열,
  `i64` 정수, 불리언, `null`, 이스케이프 없는 문자열) 을 중간 `CustomNode` AST를 건너뛰고 곧바로
  Python 객체로 해석한다: AST 경로보다 약 5-6배 빠르고 표준 라이브러리 `json.loads`도 앞선다.
  비정준 입력 (부동소수, 이스케이프, 주석, 범위 밖 정수, 후행 쉼표, 잘못된 토큰) 은 일반 경로로
  물러나므로 값과 오류 보고는 변하지 않는다. 부동소수 (CPython의 `float`와 일치하도록 올바르게
  반올림된 parse) 와 여덟 개의 단순 2바이트 이스케이프도 이제 그 경로에 합류한다 — 로그 형식
  페이로드에서 약 15배 빠르고, `\u`나 잘못된 이스케이프는 여전히 AST 경로에 남는다.
  `YamlDocument.to_json`은 `to_dict()` + `json.dumps` 대신 네이티브 엔진을 쓰고, ASCII는 바이트
  단위 동일하며 약 10배 빠르다 (1200항목 문서는 ~1450µs → ~120µs), 맵핑 키는 `key_text`로 키마다
  `String`을 만들지 않고 출력 버퍼에 바로 들어가고 (약 60µs, 다시 약 2배), 이스케이프가 필요 없는
  문자열은 `push_str` 한 번으로 일괄 복사한다 (약 35%, 41 → 27 ns/항목, 바이트 단위 동일). JSON
  직렬화는 설치된 현장에서 #2로 측정되며 위에 orjson 하나만 있다. 동작 변경이 하나: `to_json`은 비
  ASCII를 `\uXXXX` 이스케이프가 아니라 `to_jsonc` / `to_json5`와 맞추어 원시 UTF-8로 출력한다 —
  여전히 `json.loads`가 똑같이 해석하는 유효한 JSON이다.
- **컨테이너와 수신기와 오류 계약은 단일 소스가 됐다** — 맵핑과 시퀀스의 그리기가 하나의
  `write_container_node` 골격을 공유하고 (출력은 바이트 단위 동일, `serialize_*` 중앙값 −5~11%),
  파싱 진입점들은 하나의 `load_ast` 오류 계약을 공유하고, 스키마 사슬들은
  `bool_word`/`numeric_tail`을 공유하며, `register_anchor`와 독립/인라인 분류
  (`is_standalone_placement`)는 모든 수신기에 걸쳐 하나로 모였고, 경로 편집 메서드들은
  `apply_metadata_edit`에 위임한다. 중복률은 5.25% → 3.45% → 2.60%로 움직였다.
- **읽는 쪽은 필요할 수 없는 일을 건너뛴다** — `extract_anchors`는 `&` 바이트 포함 검사 한 번으로
  빈 값을 돌려, 앵커가 없는 문서들은 글자 단위의 따옴표 상태 기계를 통째로 건너뛴다 (`parse_large`
  31.2µs → 26.3µs, 스캔 자체는 1.5µs → 38ns, Rust의 `parse_*` 중앙값 11–18%); `parse_stream` /
  `load_stream`이 이벤트마다 출력하는 고정 키 (`line`, `column`, `type`, `value`, `style`,
  `anchor`, `tag`) 는 `pyo3::intern!` 경유로 인터닝된 객체를 재사용한다 (WSL: `parse_stream` −34%,
  `parse_stream_multidoc` −39%, `load_stream` −22%); `on_document_end`는 완성된 문서를 깊은
  복사하지 않고 옮긴다 (`parse_all_docs` −9.7%, 다중 문서 `safe_loads` −9.5%, `YAML().safe_loads`
  −6.7%); `direct_dump_into`는 각 문서를 재사용하는 `String`에 쓰고 `dump_iterable`은 텍스트가 개행
  하나로 끝나면 `normalize_doc`의 재복사를 건너뛴다 (`dump_stream_multi_doc` −27.2%, `dump_stream`
  −4.4%); `unescape_double_quoted`는 역슬래시 없는 따옴표 문자열에서는 일찍 돌아오고
  `detect_chomping`은 줄을 지연해서 가져온다 (`to_dict` 패밀리 −4~9%,
  `safe_load_scalar_types[strings/numbers]` −3~4%); 그리고 직렬화기의 들여쓰기 캐시는 이제 블록
  스칼라 헤더 쓰기에 공급된다.

</details>

### [v0.15.0] — 2026-08-19

<details markdown="1">
<summary>Node 메타데이터/스타일 API · 스키마 파일 입출력 · 심층 편집 · cp314t numpy 재개</summary>

#### 추가

- **노드 메타데이터 세터/게터** — `Node.comment` / `Node.anchor` / `Node.tag` 읽기 속성과
  `set_comment` / `set_anchor` / `set_tag`(및 `remove_*` 계열)를 추가. 별칭 또는 존재하지 않는 경로
  편집은 오류가 발생합니다. 인라인 스칼라 값·시퀀스 항목의 독립형 주석은 자체 들여쓰기 행에
  출력됩니다(`child:\n  # c\n  val` 및 `- a\n# c\n- b`의 기존 라운드트립 결함 수정).
- **Verbatim 태그** — `set_tag("!<tag:yaml.org,2002:str>")`는 verbatim 태그(빈 핸들)를 생성하며,
  소스에서 파싱된 verbatim 태그는 라운드트립 시 보존됩니다: `Tag`의 `Display`는 빈 핸들 태그를
  `!<...>`로 감싸 출력하고, `parse_tag`는 `!<...>` 형식을 인식하며, 스트림 이벤트는 `Display`를 통해
  태그를 직렬화합니다.
- **스키마 파일 IO 및 목록** — `load_schema(name, path)`는 파일에서 스키마 정의를 읽어 등록하고,
  `list_schemas()`는 등록된 모든 스키마 이름(내장 `failsafe`/`json`/`core`/`yaml1.1` + 사용자
  정의)을 반환합니다.
- **노드 style/format 세터/게터** — `Node.scalar_style` / `Node.flow_style` / `Node.chomping` 읽기
  속성과 `set_scalar_style` / `set_flow_style` / `set_chomping` 메서드. ScalarStyle/Chomping이 이제
  `Copy`를 derive합니다. 비스칼라 노드는 `None` 반환 / no-op, 별칭 및 존재하지 않는 경로는 오류가
  발생합니다.
- **스키마 구조 검증** — 스키마 정의의 `validate` 섹션으로 구조 검사(경로 한정 스칼라 타입,
  `sequence_of`/`mapping_of` 컨테이너, `required`)를 추가.
  `validate_against_schema(data, schema_yaml)`는 모든 실패를 나열하며 `YamlValidateError`를
  발생시킵니다.
- **`Node.copy()`** — 하위 트리를 문서에서 분리된 독립 Python 값(dict/list/scalar)으로 깊은
  복사합니다. `set_value()`로 붙여넣는 데 유용합니다.
- **고급 편집 API** — `doc.set_many({path: value})`로 여러 경로(와일드카드 `[*]` 및 딥 스캔 `..`
  지원)를 단일 스플라이스 버스트로 설정. `doc.sort_keys()`로 매핑 키를 제자리에서 정렬.
  `Node.move(new_path)`로 하위 트리 이동. `Node.path` / `Node.find_first()` / `Node.value_eq()`로
  경로 접근·첫 와일드카드 검색·값 비교 추가.
- **0.14+ 기능 프로퍼티 테스트** — `validate_node` / 스키마 파싱 / style round-trip Rust proptest,
  `set_many` 와일드카드 / metadata 편집 / `sort_keys` Python hypothesis 테스트 추가. `hypothesis`를
  `test` 그룹으로 이동해 CI에서 프로퍼티 테스트 실행.
- **시리얼라이저 수정** — 빈 흐름 컨테이너(`key: {}` / `key: []`)의 독립형 주석이 무효 YAML을
  생성하던 문제 수정(인라인으로 강등).

#### 변경

- **프리-스레디드 (cp314t) 휠에서 NumPy 재활성화** — cp314t 빌드 인수에서 `--no-default-features`
  제거. rust-numpy 0.29는 프리-스레디드 Python을 지원하며, `numpy.ndarray` 직렬화가 프리-스레디드
  휠에서 사용 가능합니다(NumPy 설치는 런타임에 자동 감지).

#### 문서

- **모든 언어(en/zh/ja/ko) 문서의 오래된 참조 수정** — `saphyr-parser` → `granit-parser`, YAML
  준수율 98.1% → 99.75%(스위트 405/406 케이스), ABI3 지원 3.9–3.13 → 3.8–3.15(py3.9+ → py3.8+),
  벤치마크 표를 현재 CodSpeed CI 수치(파싱 21–43배, 직렬화 55–177배 PyYAML 대비 빠름)로 업데이트.
  Rust 측 벤치마크 섹션을 Criterion에서 divan으로 마이그레이션(`benches/yaml_bench.rs` →
  `crates/pyrs-yaml/benches/yaml_bench.rs`).

</details>

### [v0.14.1] — 2026-08-15

<details markdown="1">
<summary>따옴표와 이스케이프 경계: 홑따옴표 역슬래시, BOM, 비문자, 멀티바이트 줄바꿈</summary>

#### 수정

- **백슬래시+제어 문자/비문자를 포함한 단일 인용 스칼라** — 이러한 값은 이중 인용을 사용합니다. 단일
  인용은 제어 문자/비문자를 이스케이프할 수 없습니다.
- **비문자 및 BOM 인용** — `needs_quotes` / `needs_double_quoted`가 U+FFFE/U+FFFF/평면 끝 비문자와
  U+FEFF(BOM)를 인용 필수로 취급합니다.
- **이중 인용 이스케이프 폭** — U+FFFF 이상의 코드 포인트는 8자리 `\Uxxxxxxxx` 형식으로
  출력합니다(4자리 `\u`는 BMP 전용).
- **접힌 plain 스칼라 연속 들여쓰기** — 연속 들여쓰기를 값의 시작 열에서 도출하여 중첩된 시퀀스/매핑
  항목의 연속 행이 부모 블록 들여쓰기를 초과하도록 했습니다.
- **멀티바이트 접기 경계** — `wrap_plain_scalar`가 접기 슬라이스를 문자 경계로 내림하여 4바이트
  UTF-8이 경계를 가로지를 때 panic을 방지합니다.
- **publish 테스트 요구사항에 `hypothesis`** — `.ci/requirements-test.txt`에 `hypothesis>=6.113.0`을
  고정하여 게시 워크플로가 속성 테스트를 실행할 수 있게 했습니다.

#### 추가됨

- **`scripts/fuzz_panics.py`** — dump/parse/edit/멱등성에 걸친 적대적 전략을 사용한 로컬 대규모
  Hypothesis fuzz 하네스.

</details>

### [v0.14.0] — 2026-08-14

<details markdown="1">
<summary>YAML 스키마 언어와 교체 가능한 해석 · 따옴표 스칼라 · 빈 컬렉션</summary>

#### 추가됨

- **YAML Schema Language** — 정규식 패턴을 YAML 타입에 매핑하는 사용자 정의
  스키마 정의 가능. `register_schema()`로 등록.
- **인라인 dict 스키마** — `schema` 매개변수에 `dict` 직접 전달 가능.
- **Community Plugins** — `CustomType` 기본 클래스로 사용자 정의 노드 타입 등록.
  `register_type()`으로 등록.
- **내장 플러그인** — `!timestamp`(datetime)와 `!set`이 기본 등록됨.

#### 변경됨

- **스키마 해석이 플러그인 가능하도록** — `SchemaResolver` 트레이트 +
  `Schema` 열거형 + 전역 `SchemaRegistry`. 내장 스키마는 제로 비용 디스패치 유지.
- **`node_to_pyobject`와 `direct_dump`가 `CustomType` 확인** —
  태그 스칼라는 `from_yaml()`로 변환, Python 객체는 `to_yaml()`로 직렬화.

#### 수정

- **따옴표 스칼라는 항상 문자열로 로드** — 암시적 타입 해석은 평문 스칼라에만 적용(YAML 1.2).
  `safe_load('"true"')`는 문자열 `"true"`를 반환합니다(`True` 아님). 직렬화기는 문서(`to_yaml`)
  경로에서도 음수가 올바르게 왕복되도록 유지합니다.
- **홑/겹따옴표 단일 문자 키 왕복** — `'` 또는 `"` 단일 문자 맵 키는 인용 스칼라로 출력되어 파싱
  불가 YAML이 되지 않습니다.
- **빈 컬렉션은 `{}`/`[]` 출력** — 빈 매핑/시퀀스 덤프가 재파싱 시 `None`이 되는 빈 문서를 생성하지
  않습니다.

#### 변경

- **`get()`은 리터럴 키 전용** — `YamlDocument.get()`은 `.`/`[` 포함 키를 JSONPath로 추정하지
  않으며, 항상 최상위 맵 키로 취급합니다(`__getitem__`/`__setitem__`과 일관). 경로 접근은
  `find()`/`node()`를 사용하세요.

</details>

### [v0.13.0] — 2026-08-10

<details markdown="1">
<summary>MSRV 1.96과 edition 2024 · 직접 기록기와 해석 빨래길 · granit 이전</summary>

#### 변경 사항

- **Rust MSRV를 1.96으로 업그레이드하고 edition을 2024로 변경** — 두 crate 모두
  `rust-version = "1.96"` 및 `edition = "2024"`를 선언합니다. CI는 `build`/`test-freethreaded`
  작업을 Rust 1.96으로 고정하여 결정론적인 wheel 빌드를 보장합니다. 또한 `msrv-check` 작업을
  추가하여 MSRV에서 `cargo check`/`cargo test`를 실행하고 정적 MSRV 드리프트를 방지합니다
  (`rust-lint` 작업은 `stable` 유지). 버전 바트는 PyO3 0.29 자체의 기반 (rustc 1.83)보다 높게
  설정되며, std API 선제 지원(예: `assert_matches!`, 1.96 안정화)을 목적으로 합니다.
  `TAG_REGISTRY`(태그 핸들러 관리)가 `std::sync::LazyLock`로 리팩터링되어 `Mutex<Option<...>>` 간접
  계층이 제거되었습니다.

#### 성능

- **`safe_dump` / `from_dict` / `dump_file` / `dump_iterable`: direct writer** — Python→YAML
  serialization without intermediate `CustomNode` AST. Single-pass `direct_dump` replaces the old
  two-pass `pyobject_to_node` + `to_yaml`. 7x faster on `safe_dump` (28ns→4ns), 6x faster on
  `from_dict` (35ns→6ns). (#60)
- **`safe_load` / `safe_loads` / `to_dict`: fast-path skip anchor tracking** — when input has no `&`
  characters, skip `collect_anchors` + anchor resolution and use the simpler
  `node_to_pyobject_simple` path. (#59)
- **`resolve_core_type`: first-byte dispatch whitelist** — non-numeric/ non-boolean first bytes
  return `Str` immediately, avoiding schema resolution overhead for the common case. (#59)
- **granit-parser 마이그레이션** — saphyr-parser를 granit-parser 1.0.1로 교체하여 네이티브
  `Event::Comment` 출력으로 전체 텍스트 `scan_yaml()` 프리스캔을 제거. parse_small -18%,
  parse_large -21%, roundtrip_large -18%.

#### 수정

- **`float_to_yaml_string` round-trip 수정** — Rust Display가 소수점을 버릴 때 `.0`을 추가(`42` →
  `42.0`)하여 float가 int로 바뀌지 않고 round-trip되도록 함.
- **`count_nodes` 사전 할당 롤백** — 전체 AST 순회 비용이 피한 realloc보다
  커서(serialize_10mb 약 14% 저하) 버퍼 확장은 Vec에 위임.

#### 추가

- **스트림 & frontmatter API에 `max_depth` 추가** — `parse_stream(yaml, on_event, max_depth)`,
  `read_markdown(path, schema, max_depth)`, `read_markdown_str(content, schema, max_depth)` 가
  `max_depth`를 허용 (기본값 1000). 스트림 파싱은 이제 코어 `parse_stream_with_options`를 통해 중첩
  깊이 제한을 적용 (기존에는 스트림 이벤트에 깊이 제한이 없었음).
- **Pydantic 통합** — `dump_pydantic()`은 Pydantic 모델을 YAML 문자열로 직렬화
  (`model_dump(mode='json')` + `safe_dump`); `parse_as()`는 YAML 문자열을 Pydantic 모델 인스턴스로
  파싱. 둘 다 지연 임포트, pydantic에 대한 하드 의존성 없음. (#61)

#### 내부

- **Split `py/mod.rs`** — monolithic 1786-line module broken into `document.rs` (YamlDocument),
  `yaml_instance.rs` (YAML class), `functions.rs` (module-level functions), `stream_iterator.rs`,
  `walk_helpers.rs`. `mod.rs` reduced to 128 lines. (#61)
- **`needs_quotes()` 가드 + `double_quoted_scalar()` 생성자** — `'true'` /
  `'42'` / `'null'` 같은 문자열은 코어 스키마 재파싱 시 오독되지 않도록
  큰따옴표 스칼라로 출력(`pyobject_to_node` + `json_value_to_node`).
- **CodSpeed 벤치마크를 `codspeed-divan-compat`으로 통일** — `exclude-allocations`로 할당 노이즈
  제거. 크로스 라이브러리 벤치마크를 `tests/test_benchmark_crosslib.py`로 통합하고 공용
  `tests/data/yaml_samples.py` 픽스처와 스트리밍 커버리지 추가.

</details>

### [v0.12.1] — 2026-08-06

<details markdown="1">
<summary>`set(create_missing)` · `walk`/`scalars` · 모노레포 · 해석 핫 경로</summary>

#### 추가

- **`set(create_missing=True)`** - missing intermediate mapping keys along
  the edit path are created as nested mappings (e.g. setting `a.b.c` on
  `a: 1` creates `b` and `c`); index segments that miss are still an error,
  and a scalar intermediate along the path still raises.
- **`doc.walk()` / `doc.scalars()`** - Rust-backed depth-first AST traversal yielding `Node`
  objects, avoiding per-node `to_dict()` resolution. `walk()` returns all nodes; `scalars()` returns
  only scalar/null nodes.
- **Rust core module tests** - 39 new tests covering `editing::navigate` (key_eq, navigate,
  navigate_mut, normalize_index, mapping_key_index), `editing::region` (line helpers, node_is_flow,
  extend_delete_over_comments, nav_err), `editing::dirty` (DirtyKind/DirtyUnit constructors), and
  `editing::metadata` (with_metadata_from, needs_quoting).
- **Python doc.walk() edge case tests** - 9 new tests for empty doc, null
  values, deeply nested, flow collections, mixed types.

#### 변경

- **Monorepo workspace** - source code split into `crates/pyrs-yaml-core/` (pure Rust, no PyO3) and
  `crates/pyrs-yaml/` (PyO3 bindings). Root `Cargo.toml` is now a workspace. Old `src/` directory
  and `build.rs` removed.
- **pyproject.toml** - added `tool.maturin.manifest-path` pointing to
  `crates/pyrs-yaml/Cargo.toml`.
- **Parse hot paths** - single-pass comment/anchor extraction, lazy duplicate-key detection,
  `shift_insert` merge prepending, and skipped `DocumentEnd` deep-clone for single-document parses
  cut large-document parse cost ~19% (CodSpeed: parse[large] +13.9%, parse[medium] +16.6%,
  roundtrip[large] +12.2%).
- **`Arc<str>` scalar storage** - `CustomNode::Scalar` and comment/event text share allocations via
  `Arc<str>`; AST nodes shrink 8 bytes and clones become refcount bumps instead of deep copies.

#### 수정

- **`set(create_missing=True)` nested chain build** - the created mapping
  chain no longer duplicates the first segment as a nested key level.
- **`set(create_missing=True)` eligibility** - freshly created keys are now
  eligible for the value write (the eligibility check no longer runs after
  the synthetic pair is inserted).
- **Standalone comments before simple mapping keys** - round-trip previously dropped standalone
  comments attached to simple-key nodes; now preserved (two regression tests).

</details>

### [0.11.7] - 2026-08-04

<details markdown="1">
<summary>항상 실패하던 검사 대신 release-guard 정적 단언 · numpy 추적</summary>

#### 변경

- **stub-build-check replaced with release-guard** - the always-red container
  build (`validate.yml`) that deliberately failed to reproduce the v0.10.0
  `--generate-stubs` failure mode is replaced with three static assertions
  that **pass** when the repo is correct: `grep` guards `publish.yml` against
  `--generate-stubs`, `git ls-files` asserts the committed `.pyi` is tracked,
  and `test -f` checks `py.typed` exists. The job now gives green CI on
  correct state, red only on regression.

#### 추가

- **Numpy free-threaded tracking** - ROADMAP.md now tracks `rust-numpy` free-
  threaded support status (PyO3/rust-numpy#476) as a dependency for re-enabling
  ndarray serialization on cp314t wheels when the Rust binding matures.

</details>

### [0.11.6] - 2026-08-04

<details markdown="1">
<summary>cp314t wheel에서 numpy 제거 · 자유 스레드 CI · 설치 문서</summary>

#### 변경

- **Free-threaded (cp314t) wheels are now numpy-free** - built with `--no-default-features`, so
  rust-numpy is excluded entirely (smaller binary, no runtime probe). `safe_dump` on a
  `numpy.ndarray` raises `YamlTypeError` on free-threaded builds; GIL builds (Python 3.8-3.15) keep
  full ndarray serialization.

#### 추가

- **Free-threaded CI validation** - `test-freethreaded` job now builds and tests with
  `--no-default-features`, matching the shipped free-threaded wheel configuration.
- **Install docs** - `docs/{en,zh,ja,ko}` note that free-threaded
  wheels are numpy-free (ndarray serialization unavailable on cp314t).

</details>

### [0.11.5] - 2026-08-04

<details markdown="1">
<summary>구문 분석 견고성 3/4/5: 감사 결과 없음으로 종결</summary>

#### 변경

- **Parser robustness items 3/4/5 closed via Phase 0 strictness audit** — the 70-probe corpus
  (indentation, block-mapping keys, flow context) compared against a PyYAML oracle showed **no
  fixable accepted-but-invalid case** (64/70 match; the 6 divergences are deliberate YAML 1.2 /
  yaml-test-suite requirements where PyYAML is the outlier, and one deliberate duplicate-key
  strictness). Compliance stays at **99.75% (405/406)**. Full write-up in `ROADMAP.md` §v0.11.5 and
  `tests/test_strictness_audit.py`.

#### 추가

- `tests/test_strictness_audit.py` — 70-probe strictness regression corpus pinning current
  rejection/acceptance behavior (both directions), so future parser changes cannot silently regress
  strictness or over-reject.

</details>

### [0.11.4] - 2026-08-04

<details markdown="1">
<summary>빈 키 중복 허용(2JQS) · 올바른 거절도 집계 · tab 복원</summary>

#### 수정

- Duplicate null/empty mapping keys no longer error (`: a\n: b`, `~: a\n~: b`) — matches
  yaml-test-suite 2JQS; real duplicate keys still raise `YamlDuplicateKeyError`
- Compliance harness: correctly-rejected invalid YAML now counts as pass (was lowering the rate
  despite compliant behavior)
- Compliance harness: `convert_special_chars` tab decoding via regex — any run of `—`/`‖` + `»` is
  one tab, fixing tab-encoded suite cases

#### 변경

- YAML Test Suite pass rate gate raised from >75% to **≥95%**; current rate **99.75%** (405/406)
- Known deviation documented: `ZYU8` (`%YAML 1.1 1.2`) is rejected by design (invalid per YAML 1.2
  grammar, matches PyYAML/libyaml)

</details>

### [0.11.3] - 2026-08-03

<details markdown="1">
<summary>스트리밍 기록 · 줄 오프셋 캐시 · 게시 사전 검증 · 준수 보고서</summary>

#### 추가

- Streaming write: `YAML.dump_stream(file_obj, iterable)` / `YAML.dump_file(path, iterable)` with
  document-level constant memory, auto `---` separators, and `explicit_start`/`explicit_end` flags
- `YamlDocument` `with` context manager: snapshot/rollback transaction scoping
- `compliance_report()`: public YAML Test Suite pass-rate reporting (version-consistent)

#### 변경

- Edit-burst line-offset cache: internal O(N+edit) carry-through in the splice layer (public API
  unchanged)
- `compute_compliance` moved from tests to `pyrs_yaml.compliance`; version no longer hardcoded

#### 수정

- Changelog mirror drift guard: prek hook + CI job assert root/mirror `[Unreleased]` sync
- Publish stub pre-validation: CI reproduces v0.10.0-class `--generate-stubs` container failures
  before Release

</details>

### [0.11.2] - 2026-08-03

<details markdown="1">
<summary>해석은 결합 자격 계산을 생략 · 선형 커서 레이아웃 검사</summary>

#### 추가

- `YAML.load_stream(file_obj)` / `YAML.load_stream_file(path)`: O(앵커 + 청크) 메모리의 지연 이벤트
  반복자

#### 성능

- **파싱 시 스플라이스 자격 계산 안 함** — O(문서) 레이아웃 검사가 첫 편집 시
  `YamlDocument.splice_checked`를 통해 지연 실행되어 v0.11.0 회귀 복원: parse_comments -59%,
  parse_anchors -42%, parse/roundtrip/edit -10~35% 모두 v0.10.0 수준으로 복귀
- **선형 커서 레이아웃 검사** — 사전 계산된 줄 오프셋에 대한 노드별 이진 탐색 대체 (단조 소스 순서
  순회)

#### 변경

- `parse_with_options`가 `CustomNode`를 반환 (기존 `(CustomNode, bool)`); 스플라이스 자격은 이제
  `YamlDocument` 내부에 있으며 요청 시 계산

</details>

### [0.11.0] - 2026-08-02

<details markdown="1">
<summary>외과식 직렬화: 편집 반영 때 문서 전체를 다시 놓지 않음</summary>

#### 추가

- **Surgical Serialization** — 모든 AST 노드의 바이트 수준 소스 스팬 추적; 세그먼트 기반 스플라이스
  — 편집은 접촉 영역만 재생성, 미접촉 텍스트는 바이트 복사
- 속성 테스트 (proptest, 새 개발 의존성)
- 10MB 편집-플러시 벤치마크 (divan)

#### 변경

- `flush_source`가 세그먼트 스플라이스 사용; 플로우 스타일 영역, 비기본 레이아웃 문서, 병합 키,
  CRLF/BOM 문서, materialize 후 (단일 버스트 모델) 에서 전체 직렬화로 폴백
- 스플라이스 편집이 `---`/`...`/지시자 마커 라인을 미변경 바이트로 보존 (전체 직렬화는 이전에 이를
  제거 — 의도적인 동작 차이)

</details>

### [0.10.0] - 2026-08-01

<details markdown="1">
<summary>제자리 편집 API와 편집 벤치마크</summary>

#### 추가

- **제자리 편집** — 서식 메타데이터를 잃지 않고 파싱된 문서 편집:
    - 경로 API: `doc.set(path, value)`, `doc.insert(path, index, value)`, `doc.append(path, value)`,
      `doc.delete(path)`, `doc.rename(path, new_key)`, JSONPath 스타일 경로(`$.a.b[0]`); 루트 슈가
      `doc["key"] = value`와 `del doc["key"]`
    - 노드 API: `doc.node()` / `doc.find(path)`는 `Node` 객체를 반환하며 `set_value` / `append` /
      `insert` / `delete` / `rename`과 트리 탐색(`parent`, `children`, `walk`, `filter`)을 지원
    - 완전한 메타데이터 보존 — 교체된 스칼라는 주석/앵커/태그/따옴표를 유지; 이름이 변경된 키는
      위치와 주소를 유지; 삭제 시 매핑 순서 보존
    - 원자적 편집 — 실패한 작업은 문서 (리비전 포함) 를 변경하지 않음
    - 지연 소스 재동기화 — `source()` / `to_yaml()` / `reparse()`는 편집 성공 후에만 재직렬화
    - 오래된 노드 감지 — 문서 편집 후 `Node` 접근은 `YamlDocumentError` 발생 (`RuntimeWarning` 포함)
    - 새 예외: `YamlEditError`, `YamlPathError` (en/zh-CN/ja-JP/ko-KR i18n 지원)
    - 별칭 인식 편집 — 별칭 자신의 경로 설정은 그 자리를 교체; 별칭을 통한 편집은 `YamlEditError`
      발생
- **편집 벤치마크** — `benches/yaml_bench.rs`에 divan 벤치마크 6개 추가 (소형~대형 문서의
  set/insert/delete)

#### 변경

- `YamlDocument.source()`가 `str`을 반환하고 제자리 편집 후 지연 재직렬화

</details>

### [0.9.0] - 2026-08-01

<details markdown="1">
<summary>CPython 3.13/3.14/3.15와 GIL 해제 · 태그 처리기 · pydantic · `.pyi`</summary>

#### 추가

- **Python 3.13, 3.14, 3.15 지원** — PyO3 `abi3-py38` 휠이 Python 3.8-3.15 커버 (GIL 빌드);
  `abi3t` + `abi3t-py315`는 free-threaded 안정 ABI 제공
- **Free-threaded CPython (GIL 없음) 지원** — `#[pymodule(gil_used = false)]`가 모듈을 free-threaded
  Python용 스레드 안전으로 선언; `Py_GIL_DISABLED` cfg 플래그로 numpy 게이트 (rust-numpy는
  free-threaded 미지원 — `--no-default-features`로 free-threaded 빌드에서 numpy feature 비활성화)
- **CI free-threaded 작업** — 새 `test-freethreaded` 워크플로 작업이 Python 3.14t에서 컴파일과
  테스트 검증
- **`pyo3-build-config` 빌드 의존성** — `build.rs`를 통해 `#[cfg(Py_GIL_DISABLED)]`,
  `#[cfg(Py_3_15)]` 등 컴파일러 플래그 활성화
- **`numpy` 선택 사항화** — `numpy` feature 뒤에 게이트 (기본 활성화); `Py_GIL_DISABLED` 하에서 자동
  제외
- **`allow_duplicate_keys`** — `YAML(allow_duplicate_keys=True)`,
  `parse(..., allow_duplicate_keys=True)`, `parse_file`, `safe_load`, `safe_loads`, `parse_all_docs`
  모두 이 플래그를 받습니다; 중복 매핑 키는 기본적으로 `YamlDuplicateKeyError`를 발생시키며, 허용 시
  `last value wins`
- **`SerializeOptions` 확장** — `doc.to_yaml_with_options()`에 `width` (줄 바꿈, 0 = 끄기),
  `indent_mapping`, `indent_sequence`, `indent_offset` 추가 (기존
  `indent_size`/`explicit_start`/`explicit_end`/`sort_keys`/`max_depth`와 함께)
- **태그 핸들러 레지스트리** — `register_tag("!custom")` 데코레이터 및 명령형 형태 +
  `clear_tag_handlers()`; 등록된 태그를 가진 스칼라 노드는 핸들러를 통해 변환됨
- **우선순위를 가진 태그 핸들러 체이닝** — 여러 핸들러가 `priority` 오름차순으로 실행;
  `YamlTagSkip`은 핸들러가 다음으로 전달되도록 하고, fallback은 원래 값을 유지
- **Pydantic 통합** — `parse_as(Model, yaml, **yaml_kwargs)`는 YAML을 파싱하여 Pydantic v2 모델로
  검증; pydantic이 없을 때 `ImportError` 발생
- **`.pyi` 타입 스텁** — maturin으로 자동 생성되어 커밋되므로 `register_tag`, `parse_as`,
  `to_yaml_with_options` 및 새 예외가 타입 체커에게 표시됨

#### 변경

- CI Python 매트릭스 확장: ubuntu, windows, macos에서 3.8-3.14
- 안정 ABI: `abi3-py39` → `abi3-py38` (더 넓은 Python 3.8+ 지원), `abi3t` + `abi3t-py315` 추가
  (free-threaded 안정 ABI)
- `pyproject.toml` classifiers에 3.13, 3.14, 3.15 항목 추가
- **CI 최적화: 중복 Rust 컴파일 제거** — 단일 `rust-lint` 작업이 `cargo clippy` + `cargo test`를 한
  번 실행; 빌드 작업은 OS별 abi3 휠을 하나 생성하고 테스트 작업이 `maturin develop` 대신 설치하여
  21개 매트릭스 작업에서 Rust 컴파일을 제거 (~86% 감소); 모든 작업에 `Swatinem/rust-cache` 추가
- **pydantic 테스트 의존성** — `pydantic>=2.10.6`을 `[dependency-groups] test` 및
  `.ci/requirements-test.txt`에 추가 (SSOT via `uv sync` in ci.yml)

#### 수정

- **Windows DLL 로딩** — `src/py/tag_registry.rs`에서 `#[cfg(test)]` 블록 제거로 Windows에서
  `import pyrs_yaml`broken 문제 해결 (`250b8d0`)
- **Python 3.8 호환성** — `pydantic.py`에 `from __future__ import annotations` 추가 (`63d2495`)
- **CI pydantic 스킵** — `pytest.importorskip("pydantic")`로 pydantic 미설치 시 테스트 통과
  (`7be011d`)
- **Windows의 CI glob 확장** — `pip install dist/*.whl`에 `shell: bash` 사용 (PowerShell은 `*` 확장
  안 함) (`2f7778d`)
- **문자열이 아닌 태그 핸들러 반환이 `YamlTagError`를 발생시킴** — 비`str` 값을 반환하는 핸들러는
  이제 `Tag handler '!x' must return a string` 오류 발생 (`src/py/mod.rs:resolve_tags`)
- **`to_yaml_with_options` 인덴트 연결** — `indent_mapping`/`indent_sequence`/`indent_offset`가
  직렬화기에 의해 이제 반영됨 (이전에는 dead 필드; 각각 생략 시 `indent_size`/0으로 기본값)
- **`width`가 작은 값에서 멈추지 않음** — `width < continuation indent`일 때 무한 루프 대신 나머지
  텍스트를 래핑 없이 출력 (`src/serializer.rs:write_plain_scalar`)
- **`remove_tag(name)`** — 태그 핸들러를 등록 해제하는 새 함수; `register_tag`/`clear_tag_handlers`
  보완
- **`duplicate-key` 오류가 i18n 적용** — `YamlDuplicateKeyError` 메시지가 이제 모든 4개 locale을
  통해 `format_i18n_error`를 통해 흐름

</details>

### [0.8.0] - 2026-07-30

<details markdown="1">
<summary>`YAML()` 인스턴스 API · Python Node API · `MergedView` · 생명주기 경고</summary>

#### 추가

- **`YAML()` 인스턴스 API** —
  `YAML(typ="rt"|"safe"|"full", schema="core"|"yaml1.1", max_depth=1000)` 재사용 가능한 구성;
  `.parse()`, `.safe_load()`, `.safe_loads()`, `.parse_file()`, `.parse_all_docs()` 메서드
- **Python `Node` API** — `Node` 클래스: `find()`, `filter()`, `walk()`, `to_yaml()`, `parent`,
  `children`, `root_type`, `value`로 AST 탐색; JSONPath 스타일 쿼리 언어 (`$.key.sub`, `$.arr[0]`,
  `$..deep`)
- **`doc.version` 메타데이터** — `YamlDocument.version()`이 YAML spec 버전 반환 (기본값 "1.2")
- **`MergedView`** — `doc.merged()`가 병합 키가 해석된 읽기 전용 dict-like 뷰 반환
- **라이프사이클 경고** — `Node.release()`로 노드 명시적 무효화; 오래된 접근은 `RuntimeWarning` +
  `YamlDocumentError` 발생

#### 변경

- `parse()` / `safe_load()`가 이제 구문 당용으로 `YAML().parse()` / `.safe_load()`에 위임
- `YamlDocument`가 이제 문서 메타데이터를 위해 `version` 필드 저장

</details>

### [0.7.1] - 2026-07-30

<details markdown="1">
<summary>ryaml 벤치 비교 · 준수 기준 상향 · Divan 이전</summary>

#### 추가

- **ryaml 벤치마크 비교** — `tests/test_benchmark.py`에 `ryaml` (Rust YAML 라이브러리) 에 대한
  벤치마크 추가 (PyYAML 및 ruamel.yaml와 함께); `benchmark_compare.py` 기능 비교 보고서로 재작성
- **CI 준수 임계값 상향** — YAML Test Suite 준수 게이트가 `test_compliance_report()`에서 70%에서
  75%로 증가; 유효 파싱율 게이트는 95% (`tests/test_yaml_suite.py:251`)
- **CI 의존성 통합** — 발행 워크플로와 로컬 개발 전반에 통일된 테스트 의존성 관리를 위해
  `.ci/requirements-test.txt` 및 `.ci/requirements-test-lite.txt` 추가
- **벤치마크 현대화** — 더 빠른 C 확장 기반 통계 벤치마킹을 위해 `pytest-benchmark`에서
  `pytest-codspeed`로 마이그레이션; 모든 CI 작업은 이제 `-r .ci/requirements-test.txt` 사용
- **Rust 벤치마크 Divan으로 마이그레이션** — `codspeed-criterion-compat`를 `codspeed-divan-compat`
  v5.0.1로 교체; 16개 벤치마크가 Criterion 그룹에서 `#[divan::bench]` 속성으로 재작성 (`Cargo.toml`,
  `benches/yaml_bench.rs`)

#### 변경

- CI 벤치마크 작업은 교차 라이브러리 비교를 위해 `ryaml` 설치
- `benchmark_compare.py`는 이제 타이밍을 `pytest-benchmark`에 위임하고 기능 비교/보고 도구로 역할

</details>

### [0.7.0] - 2026-07-29

<details markdown="1">
<summary>직렬화기의 `max_depth` 방어 · 핫 경로 최적화 · pytest-benchmark</summary>

#### 추가

- **직렬화기 `max_depth` 가드** — `serialize_node_internal`이 이제 재귀 깊이 추적하고 제한 초과 시
  `YamlMaxDepthError` 발생 (기본값 1000), 파서 보호 일치 (`src/serializer.rs:135-145`)
- **직렬화기 핫패쓰 최적화** — 블록 스타일 직렬화를 대상으로 한 5개 최적화로 ~4.9% 루트립 속도 향상:
    - `write_anchor_tag` 및 `write_inline_comment` None 체크 인라이닝 (~99% 노드에 대한 메서드 호출
      제거)
    - `write_indent` hot/cold path 분할 (캐시된 레벨 ≤64에 대한 직접 인덱싱)
    - 짧은 ASCII 영숫자 문자열 (≤8자) 에 대한 `write_plain_scalar` 고속 경로
    - Plain 스칼라에 대한 `write_scalar_for_key` 직접 디스패치 (디스패치 체인 방지)
- **pytest-benchmark 마이그레이션** — Python 벤치마크가 통계적 엄밀성, 구조화된 JSON 출력 및 CI
  통합을 위해 원시 `time.perf_counter()`에서 `pytest-benchmark`로 마이그레이션
  (`tests/test_benchmark.py` + 업데이트된 `tests/test_performance.py`)

#### 변경

- Python 벤치마크에서 원시 `timeit` 대신 `pytest-benchmark` 사용
- CI 벤치마크 작업은 이제 개별 스크립트 대신 `pytest --benchmark-json` 실행

#### 제거

- `write_inline_comment` 메서드 — 모든 호출 위치에서 인라이닝됨
- 직렬화기에서 `Comment` import — 이제 불필요

</details>

### [0.6.0] - 2026-07-27

<details markdown="1">
<summary>비동기 직렬화 · JSON Schema 검증 · `to_json()` · 점진적 재해석</summary>

#### 추가

- **비동기 직렬화** — `asyncio.run_in_executor`를 통한 `safe_dumps_async`, `safe_dump_async`,
  `safe_loads_async`, `safe_load_async` (`python/pyrs_yaml/async_dump.py`)
- **JSON Schema 검증** — `YamlValidateError` 예외 + `YamlDocument.validate(schema)` 메서드 (`str`
  또는 `dict` 수락); Python `jsonschema` 모듈에 위임
- **`YamlDocument.to_json()`** — 문서를 JSON 문자열로 직렬화 (Python `json.dumps` 사용)
- **증분 재파싱** — `YamlDocument`가 이제 소스 텍스트 저장 (`doc.source()`);
  `doc.reparse(resolve_merges=True, schema="core")` 로 제자리 재파싱
- **29개 새 테스트** — `test_async.py` (8), `test_validate.py` (14), `test_reparse.py` (7)

#### 변경

- `YamlValidateError` 새 사용자 정의 예외로 등록 (`ValueError` 상속)
- `rust_i18n::i18n!` 매크로 경로가 `"src/i18n/locales"`로 업데이트
- `validate_translations()` 테스트 경로가 새 로케일 디렉토리 일치하도록 업데이트

#### 제거

- 중복 `src/i18n/en.ftl`, `src/i18n/zh-CN.ftl` 삭제 (rust-i18n에서 참조되지 않음)
- `locales/*.yml` → `src/i18n/locales/` 이동 (i18n 모듈과 함께 위치)

#### 의존성 변경

- 런타임 의존성: `jsonschema>=4.25.1`
- 개발 의존성: `pytest-asyncio>=0.23` (런타임에서 이동, 더 이상 고정되지 않음)

</details>

### [0.5.0] - 2026-07-27

<details markdown="1">
<summary>`Serializer::write_node` 고침 · `YAML_SCHEMA` 상수 · 개발 문서</summary>

#### 수정

- **`Serializer::write_node`** — `block_mapping`/`block_sequence`의
  `values.iter().next().unwrap()`에서 `.unwrap()` 제거하고 안전 인덱스 접근으로 교체하여 edge-case
  AST에서 잠재적 패닉 제거
- **`YAML_SCHEMA` 상수** — 오타 `yamorg2002`를 `yamlorg2002`로 수정 (YAML 1.2 spec URL 일치)
- **개발 문서** — Python 명령어에 필수 `uv run` 접두사 및 Rust 명령어에 직접 `cargo` 추가하여
  `AGENTS.md` 업데이트

</details>

### [0.4.0] - 2026-07-27

<details markdown="1">
<summary>132개 빈칸 채움 테스트: 다중 문서 · 바이트 입력 · 케이스별 검사</summary>

#### 추가

- **132개 새 gap-filling 테스트** — 이전에 테스트되지 않은 API에 대한 포괄적 커버리지
- **i18n 함수 테스트** — `set_language`, `get_language`, `list_languages`, `detect_language`,
  `negotiate_language`
- **`parse_all_docs` 전용 테스트 스위트** — 단일 문서, 여러 문서, 빈 문서, 주석
- **`parse_file` 성공 사례 테스트** — 기본 파싱, 주석 보존, 파일 없음 오류
- **`to_yaml_with_options` 테스트** — `explicit_start`, `explicit_end`, `indent_size`, `sort_keys`
  순서 보존
- **`to_dict()` 메서드 테스트** — 스칼라 루트, 중첩, 리스트, bool, null, anchor 해석, 빈 매핑/시퀀스
- **YamlDocument dunder 메서드 테스트** — `__repr__`, `__str__`, `__contains__`, `__len__`,
  `__iter__`, `__getitem__`, `root_type()`
- **바이트 입력 테스트** — `parse(b"key: value")`, UTF-8 바이트, 잘못된 UTF-8 오류
- **유니코드 & 특수 문자 테스트** — CJK, 이모지, 루트립, CRLF 줄 끝, 중복 키
- **`safe_load`/`safe_loads` 기능 커버리지** — anchor, merge key, block scalar, flow collection,
  특수 부동소수, 타입 해석
- **`from_dict` edge cases** — 키의 특수 문자, 중첩 리스트, None 값, 빈 dict/list
- **`from_json` 루트립** — 중첩 구조, 배열, 잘못된 JSON 오류
- **`dump_file` 테스트** — 성공 경로, 잘못된 경로 오류
- **YAML Test Suite 개별 케이스 테스트** — 8진수, 16진수, 과학적 표기법, NaN, 무한대, merge key,
  명시적/암시적 키, bool/null 변형, block scalar strip (`|-`), flow collection
- **`resolve_merges` 파라미터 테스트** — 비활성화 시 `<<` 보존, 기본값으로 해석
- **Flow collection 루트립** — 루트 레벨 및 중첩 flow 매핑/시퀀스
- **비스칼라 노드에 anchor** — 매핑 anchor (`&defaults`) 및 시퀀스 anchor (`&items`)
- **시퀀스 인덱싱 테스트** — 양수 인덱스, 범위 벗어남 오류
- **Merge key 통합** — 해석된 및 해석되지 않은 merge key로 루트립
- **태그 보존** — `!!seq` 및 `!!map` 태그 테스트 커버리지
- **주석 보존** — 복잡한 구조의 inline 및 standalone 주석 테스트

#### 변경

- 버전 동기화 수정: `python/pyrs_yaml/__init__.py` `__version__`을 0.2.0에서 0.4.0으로 업데이트하여
  Cargo.toml/pyproject.toml과 일치
- `dist/`에서 구버전 0.2.0 wheel 아티팩트 제거

</details>

### [0.3.0] - 2026-07-27

<details markdown="1">
<summary>NumPy ndarray 직렬화(N-D) · 따옴표 스칼라 형 · 음수 왕복</summary>

#### 추가

- **NumPy ndarray 직렬화** — `safe_dump()` / `safe_dumps()` / `from_dict()` / `dump_file()`이 모든
  차원 (0-D from N-D) 의 `numpy.ndarray` 지원
    - 지원 dtype: `int8/16/32/64`, `uint8/16/32/64`, `float32/64`, `complex64/128`, `bool`
    - 다차원 배열은 올바른 들여쓰기로 중첩 YAML 리스트로 직렬화
    - 복소수는 `(re+imj)` 문자열 형식으로 직렬화
    - `0-D` 스칼라 배열은 1-D로 재변형되어 단일 항목 리스트로 직렬화
    - `PyUntypedArray` + `PyArrayDyn` via `numpy` Rust crate로 제로 복제 dtype 디스패치
    - 슬라이스 반복 동안 GIL 해제 (최대 성능)
- **`quoted_scalar()`** — 단일 따옴표 YAML 스타일이 필요한 값용 새 `CustomNode::quoted_scalar()`
  생성자
- **따옴표 스칼라의 타입 해석** — `resolve_yaml_type`가 이제 `SingleQuoted`/`DoubleQuoted` 스칼라에
  적용되어 따옴표 있는 음수의 올바른 루트립
- **포괄적 NumPy 테스트 스위트** — 모든 dtype, 차원 (0-D from 4-D), 음수, 무한대, NaN, 빈 배열, edge
  case를 다루는 42개 테스트
- Flow collection (`{}`/`[]`) 루트립 지원 — Mapping/Sequence AST 노드에 `flow_style` 필드
- `parse()`가 `str` 및 `bytes` 입력 모두 수용
- `parse()`가 `resolve_merges` 파라미터로 merge key 확장 옵트아웃 지원
- saphyr 이벤트를 통한 다중 문서 파싱용 `parse_all_docs()`
- `indent_size`, `explicit_start`, `explicit_end`, `sort_keys` 파라미터가 있는
  `to_yaml_with_options()`
- 기본값 파라미터를 지원하는 `get()`
- YAML을 파일에 작성하는 `dump_file()`
- `benches/yaml_bench.rs`의 Criterion 벤치마크 (파싱/직렬화/루트립)
- 매트릭스 테스트가 있는 GitHub Actions CI (3 OS x 4 Python 버전)
- 전체 YAML 1.2 spec으로 확장된 anchor 이름 파싱 (도트, 콜론, 해시, 따옴표 anchor)
- `__version__` 속성, `py.typed` PEP 561 마커

#### 수정

- **음수 루트립** — YAML 1.2 블록 시퀀스는 `-`로 시작하는 plain 스칼라를 포함할 수 없음; 이제 직렬화
  시 따옴표로 감싸서 정수/부동소수로 올바르게 파싱
- **N-D 배열 지원** — `PyArray1<T>`를 `PyArrayDyn<T>`로 교체하여 1-D뿐만 아니라 모든 차원의 배열
  지원
- **올바른 중첩 깊이** — 다차원 배열이 이제 정확히 N 수준의 중첩 생성 (내부 차원은 shape[1..] 처리,
  루트 차원은 `plain_sequence`로 래핑)
- `to_dict()` 및 `safe_load()`의 alias 해석 — alias가 이제 참조값 대신 `None`으로 해석
- `safe_loads()`가 더 이상 단순 `split("---")`를 사용하지 않음 — saphyr의 문서 이벤트 사용
- 파싱 중 Mapping/Sequence 태그가 더 이상 폐기되지 않음
- `format_scalar_for_key()`이 Literal/Folded 블록 스칼라 스타일 처리

#### 변경

- ndarray 타입 디스패치를 위해 `numpy` crate (v0.29) 의존성 추가
- PyO3를 0.21에서 0.29로 업그레이드
- 15+ 보일러플레이트 `CustomNode` constructions를
  `plain_scalar()`/`plain_mapping()`/`plain_sequence()`/`plain_null()` 생성자로 교체
- 직렬화기가 `write_anchor_tag()` 및 `write_inline_comment()` 헬퍼 추출
- 파서가 `detect_flow_style()` 헬퍼 추출
- 데드 코드 제거: `ParseOptions`, `find_inline_comment`, `find_standalone_comment_before`,
  `format_yaml_type` (테스트 전용)
- 6개 중복 테스트 파일 통합, 9개 진단 스크립트를 `scripts/`로 이동
- 키/인덱스/타입 컨텍스트로 오류 메시지 개선

</details>

### [0.1.0] - 2026-07-25

<details markdown="1">
<summary>최초 릴리스: YAML 1.2 완전 메타데이터 AST · 왕복 보존 · PyYAML 호환 API</summary>

#### 추가

- saphyr-parser를 통한 YAML 1.2 준수로 초기 릴리스
- 완전한 메타데이터 (주석, anchor, 태그, chomping, 스칼라 스타일) 와 함께 사용자 정의 AST
- 주석, anchor, 태그 및 서식의 루트립 보존
- PyYAML 호환 API (`safe_load`/`safe_dump`)
- `from_dict`/`from_json` 변환 함수
- YAML frontmatter 추출용 `read_markdown`/`read_markdown_str`
- chomping indicator가 있는 블록 스칼라 (`|-`/`|+`/`>-`/`>+)
- 이스케이프 시퀀스 (`\n`, `\t`, `\uXXXX`, `\xXX`)
- YAML 1.2 타입 해석 (null, bool, int, float, infinity, NaN)
- Merge key 해석 (`<<: *alias`)
- 복잡한 키 (시퀀스/매핑을 키로)

</details>
