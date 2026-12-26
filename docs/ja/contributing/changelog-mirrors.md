---
title: チェンジログミラー
lang: ja-JP
description: チェンジログミラーの構造的パリティとワークフローについて説明します。
tags:
  - docs
status: new
---

## チェンジログミラー

チェンジログは特別な構造を持っています: ルートの `CHANGELOG.md` が正規の英語ソースであり、
`docs/{en,ja,ko,zh}/changelog.md` がそれをミラーリングします。5 つのミラーは **公開済みの
すべてのエントリを完全に翻訳** し（`docs/en/changelog.md` を含む）、`[Unreleased]` は
先に書いてから翻訳する作業領域です。

### Structural Parity

ガードスクリプト `scripts/check_changelog_mirrors.py` は、テキストの完全一致ではなく **構造的パリティ**（同じバージョンヘッダー、`[Unreleased]` セクションの存在）をチェックします。これにより、翻訳の差異を許容しながら、欠落したミラーを検出できます。

### Workflow

1. 最初にルートの `CHANGELOG.md`（英語、正規）にエントリを記述します
2. 同じ `[Unreleased]` エントリを `docs/{en,zh,ja,ko}/changelog.md` に翻訳します（`## [Unreleased]` や `### Added` などのバージョンヘッダーは翻訳します）
3. 確認します:

```bash title="ミラーパリティのチェック"
uv run python scripts/check_changelog_mirrors.py
```

### Rules

| Rule | Description |
|------|-------------|
| **Root is canonical** | `CHANGELOG.md` がプライマリの英語ソースです |
| **公開済みエントリは全訳** | `docs/en/changelog.md` を含む 5 つのミラーが公開済みの全エントリを翻訳します |
| **Unreleased は作業領域** | まずルートに記述し、コミットまたはリリース前に 5 つすべてへ翻訳します |
| **Never partial** | コミット前に 5 つすべてのミラーを一緒に更新する必要があります |
| **Headers stay** | バージョンヘッダー（`## [Unreleased]`、`### Added` など）はすべてのロケールに存在する必要があります |
