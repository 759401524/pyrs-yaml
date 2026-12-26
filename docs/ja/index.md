---
title: pyrs-yaml
lang: ja-JP
description: 高性能な Python ライブラリ。YAML、TOML、JSON、JSONC、JSON5、CSV/TSV、双方向 INI、双方向 XML に対応し、完璧な Round-Trip サポートを備え、Rust と PyO3 で構築されています。
tags:
  - docs
status: new
---

<div class="hero" markdown>

## pyrs-yaml

**高性能な Python ライブラリ。YAML、TOML、JSON、JSONC、JSON5、CSV/TSV、双方向 INI、双方向 XML に対応し、完璧な Round-Trip サポートを備え、Rust と PyO3 で構築されています。**

[:material-rocket-launch: クイックスタート :material-arrow-right:](quick-start.md){ .md-button .md-button--primary }
[:material-code-braces: API リファレンス](api/reference.md){ .md-button }
[:fontawesome-brands-github: GitHub で見る](https://github.com/Malone-Dev-X/pyrs-yaml){ .md-button }

<div class="badges" markdown>

- :material-check-decagram: YAML 1.2 準拠
- :material-package-variant-closed: ABI3 ホイール
- :material-numeric: Python 3.8–3.15
- :material-language-python: 型ヒント
- :material-lightning-bolt: フリースレッド対応

</div>

</div>

### なぜ pyrs-yaml を選ぶべきか？

ほとんどの Python YAML ライブラリは、パフォーマンスと忠実性のどちらかを犠牲にします。pyrs-yaml は両方を提供します：

- **PyYAML** (Python) — 遅く、往復解析時に**コメント/アンカー/タグを失う**
- **ruamel.yaml** (Python) — フォーマットを保持するが、pyrs-yaml より **解析は 64–89 倍、シリアライズは 634–888 倍遅い**
- **pyrs-yaml** (Rust) — PyYAML より **解析は 27–40 倍、シリアライズは 276–316 倍高速**、すべてを保持

### 主要機能

<div class="grid cards" markdown>

- :material-lightning-bolt: **超高速** — PyYAML より解析 27–40 倍、シリアライズ 276–316 倍高速、Rust ゼロコピーバックエンド駆動
- :material-sync: **完璧なラウンドトリップ** — コメント、アンカー、タグ、チョンピング、スカラースタイル、フロー/ブロックフォーマットを保持
- :material-pencil: **インプレース編集** — JSONPath スタイルのパス（`doc.set("$.a.b", v)`）または `Node` ツリー API で編集、フォーマットを失わない
- :material-check-decagram: **YAML 1.2 準拠** — granit-parser 駆動（YAML テストスイート 99.75% 合格率、405/406）
- :material-swap-horizontal: **PyYAML 互換** — `safe_load` / `safe_dump` API で直接置換可能
- :material-language-python: **型ヒント** — PEP 561 準拠、完全な `.pyi` スタブファイル
- :material-package-variant-closed: **ABI3 ホイール** — 単一ホイールで Python 3.8–3.15 に対応
- :material-translate: **国際化エラー** — `set_language("ja-JP")` でバイリンガルエラーレポート
- :material-numeric: **NumPy ndarray** — 任意次元の `numpy.ndarray` をゼロコピー Rust ディスパッチでシリアライズ

</div>

### クイックスタート

```bash title="インストール"
pip install pyrs-yaml
```

```python title="クイックスタート"
import pyrs_yaml

# YAML をパース
doc = pyrs_yaml.parse("key: value")
print(doc.to_yaml())  # key: value\n

# PyYAML 互換 API
data = pyrs_yaml.safe_load("key: value")
print(data)  # {'key': 'value'}

# ラウンドトリップでコメントを保持
original = "# Comment\nkey: value  # inline\n"
doc = pyrs_yaml.parse(original)
assert doc.to_yaml() == original
```

### PyYAML との比較

| 操作 | pyrs-yaml | PyYAML | 速度向上 |
|-----------|-----------|--------|---------|
| Parse (small) | 0.18 ms | 3.8 ms | **21×** |
| Parse (medium) | 0.56 ms | 24.2 ms | **43×** |
| Parse (large) | 1.5 ms | 57.7 ms | **38×** |
| Serialize (small) | 0.04 ms | 2.2 ms | **55×** |
| Serialize (medium) | 0.08 ms | 12.6 ms | **159×** |
| Serialize (large) | 0.17 ms | 30.2 ms | **177×** |

**アップグレード:** v0.20.0/v0.20.1 から移行する際は、v0.20.1 の BREAKING `pyq --input json`
変更と v0.20.3 の INI/XML 階層 C0/C1/C2 往復契約を [CHANGELOG.md](changelog.md) で確認してください。
