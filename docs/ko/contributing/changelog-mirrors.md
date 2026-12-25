---
title: 체인지로그 미러
lang: ko-KR
description: 체인지로그 미러 관리 — 구조적 일관성(Structural Parity), 워크플로, 규칙
tags:
  - docs
status: new
---

## 체인지로그 미러

체인지로그는 특별한 구조를 가지고 있습니다: 루트 `CHANGELOG.md`가 정식 영어 소스이며
`docs/{en,ja,ko,zh}/changelog.md`가 이를 미러링합니다. 5개 미러는 **공개된 모든 항목을
완전히 번역**하며(`docs/en/changelog.md` 포함), `[Unreleased]`는 먼저 작성한 뒤 번역하는
작업 공간입니다.

### Structural Parity

가드 스크립트 `scripts/check_changelog_mirrors.py`는 문자 그대로의 텍스트 동등성보다는 **구조적 일관성(Structural Parity)**(동일한 버전 헤더, `[Unreleased]` 섹션 존재)을 확인합니다. 이를 통해 번역 차이는 허용하면서 누락된 미러를 포착할 수 있습니다.

### Workflow

1. 먼저 루트 `CHANGELOG.md`(영어, 정식)에 항목을 작성합니다
2. 동일한 `[Unreleased]` 항목을 `docs/{en,zh,ja,ko}/changelog.md`로 번역합니다(버전 헤더 `## [Unreleased]`와 `### Added` 등은 번역 상태로 유지)
3. 검증:

```bash title="미러 일치 여부 확인"
uv run python scripts/check_changelog_mirrors.py
```

### Rules

| 규칙 | 설명 |
|------|-------------|
| **루트가 정식** | `CHANGELOG.md`가 기본 영어 소스입니다 |
| **공개 항목은 전부 번역** | `docs/en/changelog.md`를 포함한 5개 미러가 공개된 모든 항목을 번역합니다 |
| **Unreleased는 작업 공간** | 루트에 먼저 작성한 뒤 커밋 또는 릴리스 전에 5개 미러 모두로 번역합니다 |
| **부분 업데이트 금지** | 커밋 전에 5개 미러 모두 함께 업데이트해야 합니다 |
| **헤더 유지** | 버전 헤더(`## [Unreleased]`, `### Added` 등)는 모든 로케일에 존재해야 합니다 |
