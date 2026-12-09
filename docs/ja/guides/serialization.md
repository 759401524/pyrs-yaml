---
title: シリアライゼーション
lang: ja-JP
description: Python オブジェクトと YamlDocument インスタンスを YAML 文字列に変換する方法を説明します。
tags:
  - docs
status: new
---

Python オブジェクトと `YamlDocument` インスタンスを YAML 文字列に変換します。

## 基本シリアライゼーション

### `YamlDocument.to_yaml()`

```python title="to_yaml()"
doc = pyrs_yaml.parse("key: value")
yaml_str = doc.to_yaml()  # (1)!
print(yaml_str)  # key: value\n
```

1. `to_yaml()` はすべてのコメント・アンカー・フォーマットを保持してシリアライズします。

#### `YamlDocument.to_yaml_with_options()`

```python title="to_yaml_with_options()"
doc = pyrs_yaml.parse("key: value")

# カスタムインデントとドキュメントマーカー
yaml_str = doc.to_yaml_with_options(
    indent_size=4,  # インデントレベルあたり 4 スペース
    explicit_start=True,  # 先頭に "---" を追加
    explicit_end=True,  # 末尾に "..." を追加
    sort_keys=True,  # キーをアルファベット順にソート
)
```

注釈が自分の行に乗れず、その直上が `&a` / `!tag` ヘッダー行になるときに位置を決めるのが `note_placement` です:

```python title="note_placement"
yaml_str = doc.to_yaml_with_options(note_placement="note_first")  # 既定: ヘッダーの上に
yaml_str = doc.to_yaml_with_options(note_placement="header_first")  # ヘッダーの隙間に
```

`note_first` が既定なのは、読み戻しがもともとそこに注釈をまとめる位置だからです — つまり最初の出力が不動点になります。`header_first` はこのフラグが生まれる前に書き手が選んでいた位置で、その形では不動点になりません — 読み戻すと注釈が持ち上がります。それ以外の値は `YamlSerializeError` で拒否されます — 既定として黙って扱われることはありません。

#### PyYAML 互換シリアライゼーション

```python title="PyYAML 互換シリアライゼーション"
# dict を YAML 文字列に
yaml_str = pyrs_yaml.safe_dump({"database": {"host": "localhost", "port": 5432}})

# safe_dumps (エイリアス) も利用可能
yaml_str = pyrs_yaml.safe_dumps({"key": "value"})
```

#### 共有コンテナ: `share_aliases`

```python title="共有オブジェクトの同一性を保持する"
shared = {"host": "localhost", "port": 5432}
config = {"primary": shared, "fallback": shared}

# 既定: 共有された部分木は二度書かれます（歴史的なバイト列）。
text = pyrs_yaml.safe_dump(config)

# opt-in: 最初の書き出しが &id001 を携え、以降の参照は *id001 ——
# PyYAML や ruamel が同じグラフに対して出力する形と一致します。
text = pyrs_yaml.safe_dump(config, share_aliases=True)
# primary: &id001
#   host: localhost
#   port: 5432
# fallback: *id001
```

`share_aliases` の既定は `False` で、`safe_dump` のこれまでの出力をバイト単位で保ち、
追加の代償もありません: 共有コンテナを含まない文書は同一性スキャンを一切実行しません。
どちらのモードでもスカラーがアンカーを持つことはありません — Python は小さな整数と短い
文字列をインターンするため、その同一性はユーザーの共有ではありません。

両モードとも、環参照（自分自身から到達可能なコンテナ）を `YamlMaxDepthError` で拒否しますが、
発火点が異なります: 既定モードは深度ガードまで辿り、opt-in モードは正確な再入点で拒否します —
出力された再帰エイリアスは `None` のプレースホルダとして読み戻されるためです。どちらのモードでも
load 側は変わりません — 展開のたびに新しいオブジェクトが渡され、等しいが同一ではありません —
したがって dump 側の忠実さが load 側の義務を生むことはありません。オブジェクトグラフが実際に
コンテナを共有していて、その形を読み手に見せたい場合はフラグを立ててください。旧リリースとの
バイト単位の安定性がより重要な場合はOFFのままにしてください。

## Python オブジェクトを YAML に変換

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
# Python オブジェクトを直接 YAML ファイルに書き込み
pyrs_yaml.dump_file({"config": {"debug": True, "log_level": "info"}}, "output.yaml")
```

## 出力形式

pyrs-yaml は複数の出力先にシリアライズできます。

=== "文字列"

    ```python title="YAML 文字列"
    yaml_str = pyrs_yaml.safe_dump({"key": "value"})
    ```

=== "ファイル"

    ```python title="YAML ファイル"
    pyrs_yaml.dump_file({"key": "value"}, "output.yaml")
    ```

=== "ドキュメント"

    ```python title="YamlDocument"
    doc = pyrs_yaml.parse("key: value")
    yaml_str = doc.to_yaml()
    ```

## サポートされる入力型

| Python 型 | YAML 出力 |
|-----------|----------|
| :material-language-python: `dict` | YAML マッピング |
| :material-format-list-numbered: `list` | YAML シーケンス |
| :material-format-text: `str` | Plain または引用符付きスカラー |
| :material-numeric: `int` | Plain 整数 |
| :material-decimal: `float` | Plain 浮動小数点 |
| :material-toggle-switch: `bool` | `true` / `false` |
| :material-null: `None` | `null` |

## 往復保存

```python title="往復保存"
# 最大の利点：フォーマットが保持される
original = """
# サーバー設定
server:
  host: 0.0.0.0
  port: 8080  # メインポート

database: &db
  host: localhost

api:
  <<: *db
"""

# parse() は既定でマージキーを解決する；この例では `<<: *db` をそのまま残す
doc = pyrs_yaml.parse(original, resolve_merges=False)
output = doc.to_yaml()

# コメント、アンカー、マージキーが保持される
assert "# サーバー設定" in output
assert "&db" in output
assert "<<: *db" in output
```

---

### 関連項目

- [YAML のパース](parsing.md) — 文字列、ファイル、複数ドキュメントのパース
- [ラウンドトリップ](round-trip.md) — コメントとアンカーの保持
- [PyYAML 互換](pyyaml-compat.md) — 直接置換可能な API
