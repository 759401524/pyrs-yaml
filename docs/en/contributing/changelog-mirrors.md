---
title: Changelog Mirrors
description: How the translated changelog mirrors stay in sync with the root CHANGELOG.md, including structural parity rules.
tags:
  - docs
status: new
---

## Changelog Mirrors

The changelog has a special structure: root `CHANGELOG.md` is the canonical English source, and `docs/{en,ja,ko,zh}/changelog.md` mirrors it. All five mirrors **fully translate every published entry**, including `docs/en/changelog.md`; the `[Unreleased]` section is a write-first, translate-later workspace.

### Structural Parity

The guard script `scripts/check_changelog_mirrors.py` checks **structural parity** (same version headers, `[Unreleased]` section present) rather than verbatim text equality. This allows translation divergence while catching missing mirrors.

### Workflow

1. Write the entry first in root `CHANGELOG.md` (English, canonical)
2. Translate the same `[Unreleased]` entry into `docs/{en,zh,ja,ko}/changelog.md` (keep version headers like `## [Unreleased]` and `### Added` translated)
3. Verify:

```bash title="Check mirror parity"
uv run python scripts/check_changelog_mirrors.py
```

### Rules

| Rule | Description |
|------|-------------|
| **Root is canonical** | `CHANGELOG.md` is the primary English source |
| **Published entries are translated** | All five mirrors fully translate every published entry, including `docs/en/changelog.md` |
| **Unreleased is a working draft** | Write in root first, then translate into all five mirrors before committing or cutting a release |
| **Never partial** | All 5 mirrors must be updated together before committing |
| **Headers stay** | Version headers (`## [Unreleased]`, `### Added`, etc.) must exist in every locale |
