---
title: カスタムスキーマ
lang: ja-JP
description: 型解決の制御のためのカスタム YAML スキーマの定義と使用。
tags:
  - docs
status: new
---

## カスタムスキーマ

デフォルトでは、pyrs-yaml は YAML 1.2 Core スキーマで暗黙の型解決を行います。YAML Schema Language を使えば、
プレーンなスカラをどの Python 型に解決するかを制御するカスタムスキーマを定義できます。

### なぜカスタムスキーマが必要か？

Core スキーマは `0xFF` を `int(255)`、`2026-08-11` を `int(2026)`、
`hello` を `"hello"` に解決します。場合によっては異なる挙動が欲しいことがあります：

- 日付を文字列のままに保つ（`2026` ではなく `"2026-08-11"`）
- 16進数/2進数のリテラルを整数として解釈
- YAML 1.1 風のブール語彙（`yes`/`no`）を追加
- JSON 専用のサブセット（`inf`、`nan`、`0x` なし）

### スキーマ定義形式

スキーマは `rules` リストを持つ YAML ファイルとして定義します。各ルールは `pattern`（正規表現）と
`type`（`null`、`bool`、`int`、`float`、`str` のいずれか）を持ちます。

```yaml
# hex_schema.yaml
name: hex
extends: core
rules:
  - pattern: ^0x[0-9a-fA-F]+$
    type: int
  - pattern: ^0b[01]+$
    type: int
```

**`extends`** — オプションの基本スキーマ。ルールを優先して一致させ、一致しない場合は
`extends` で指定したスキーマにフォールバックします。デフォルト：`core`。
名前は組み込み（`failsafe`、`json`、`core`、`yaml1.1`）または登録済みのスキーマでなければならず、
未知の名前は既知のスキーマ一覧を添えて拒否されます。

**`rules`** — 必須かつ非空の順序付きリスト。最初に一致したパターンが型を決定します。
テキスト入口（`register_schema`）とインライン辞書入口のどちらも、
`rules` を欠く、または空のスキーマを拒否します。サポートされる型：

| `type` | Python 結果 | 例 |
|--------|------------|----|
| :material-null: `null` | `None` | `~` |
| :material-toggle-switch: `bool` | `True` / `False` | `true`, `yes`, `on` |
| :material-numeric: `int` | `int` | `42`, `0xFF`, `0o77`, `0b1010` |
| :material-decimal: `float` | `float` | `3.14`, `1e10` |
| :material-format-text: `str` | `str` | `2026-08-11` |

### スキーマの登録と使用

```python title="スキーマを登録して使用"
import pyrs_yaml

# YAML 文字列から登録
pyrs_yaml.register_schema(
    "hex",
    """
name: hex
extends: core
rules:
  - pattern: ^0x[0-9a-fA-F]+$
    type: int
""",
)

# YAML インスタンスで使用
y = pyrs_yaml.YAML(schema="hex")
doc = y.parse("addr: 0xFF")
assert doc.get("addr") == 255

# モジュール関数で使用
d = pyrs_yaml.safe_load("addr: 0x1F", schema="hex")
assert d["addr"] == 31
```

#### ファイルからスキーマを読み込む

`load_schema()` はファイルパスからスキーマ定義を読み込んで登録します：

```python title="ファイルからスキーマを読み込む"
# hex.yaml に上記のスキーマ YAML が含まれている
pyrs_yaml.load_schema("hex", "path/to/hex.yaml")
```

#### 登録済みスキーマの一覧

`list_schemas()` は登録済みのすべてのスキーマ名（組み込み + カスタム）を返します：

```python title="登録済みスキーマの一覧"
print(pyrs_yaml.list_schemas())
# ['failsafe', 'json', 'core', 'yaml1.1', 'hex', ...]
```

#### 構造検証

構造検証はスカラー解決の一部ではありません。`Document.validate()` がこのパッケージ唯一の
検証面で、[JSON Schema](https://json-schema.org/) を受け取り、評価を Python の
`jsonschema` に委譲します。スキーマ定義の `validate:` セクションは読みません。

```python title="JSON Schema で検証"
import pyrs_yaml

doc = pyrs_yaml.parse("port: 8080\ntags: [web, api]\n")
schema = {
    "type": "object",
    "properties": {"port": {"type": "integer"}},
    "required": ["port"],
}
doc.validate(schema)  # None を返し、不合格なら YamlValidateError を送出
```

エラーメッセージは参照エンジンのものです（`'port' is a required property`）。同じスキーマと
インスタンスを `jsonschema.validate()` に渡しても同じ判定になります。ファイルの検証は
[CLI ガイド](cli.md)を参照してください。

その委譲には一つの境界が付いてきますが、本リリースはそれを保ちます — プロジェクトが登記した
既知の境界で欠陥ではなく、自前の評価器を作るのは別個の設計問題です。

**どのインストール経路も評価器は連れてきません。** pyrs-yaml は `typing-extensions` のみに依存し、
extra は `cli`、`pydantic`、`settings` なので、まず `pip install jsonschema` を実行してください。
ライブラリだけの環境では `doc.validate(schema)` は、そのインストール経路を名乗り import エラーを
添えた `YamlValidateError` を投げます — スキーマなら通す文書でも同じです。

**スキーマのテキストは JSON であり YAML ではありません。** このページの `register_schema()` や
`load_schema()` が読む定義と違い、`validate()` に渡した `str` は評価器を参照する前に `json.loads` を
通るので、`doc.validate("type: object\nrequired: [port]\n")` は `YamlValidateError` を投げます：
`schema text must be JSON (Expecting value: line 1 column 1 (char 0)); pass the schema as a dict if it
is not JSON` — `jsonschema` のインストールの有無にかかわらず。この拒否は文書化された `Yaml*` 一族の
内側に留まるので、CLI は `error:` の一行を出すだけです：
`pyrs-yaml validate doc.yaml --schema-file schema.yaml` は 1 で終わり、stderr にその一行、stdout は
空です。

### インラインディクスキーマ

個別に登録せず、ディクショナリを直接渡せます：

```python title="インラインディクスキーマ"
d = pyrs_yaml.safe_load(
    "addr: 0xFF",
    schema={
        "extends": "core",
        "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}],
    },
)
assert d["addr"] == 255
```

### 一般的なパターン

=== "日付を文字列として保持"

    ```python
    schema = {
        "extends": "core",
        "rules": [{"pattern": "^\\d{4}-\\d{2}-\\d{2}$", "type": "str"}],
    }
    ```

=== "YAML 1.1 ブール値の追加"

    ```python
    schema = {
        "extends": "core",
        "rules": [{"pattern": "^(yes|no|Yes|No|YES|NO)$", "type": "bool"}],
    }
    ```

=== "厳格な JSON モード"

    ```python
    schema = {
        "extends": "failsafe",
        "rules": [
            {"pattern": "^null$|^~$", "type": "null"},
            {"pattern": "^(true|false)$", "type": "bool"},
            {"pattern": "^-?\\d+$", "type": "int"},
            {"pattern": "^-?\\d+\\.\\d+$", "type": "float"},
        ],
    }
    ```

### パフォーマンス

カスタムスキーマは正規表現ベースのルールエンジンを使用します。各スカラは順にルールを照合します。
最適なパフォーマンスのため：

- ルール数は 20 以下に保つ
- よく使うパターンを先頭に置く
- `extends: core` を使って完全な Core 解決を再実装しない

組み込みの Core スキーマは影響を受けません。ゼロコストの `match` ディスパッチのままで、
カスタムスキーマの登録の影響を受けません。

---

### 関連項目

- [プラグイン開発](plugin-development.md) — カスタムタグハンドラの構築
- [i18n エラーメッセージ](i18n.md) — スキーマのエラーメッセージをローカライズ
- [スキーマ API リファレンス](../api/reference.md#yaml-schema-language) — `register_schema()` とインラインスキーマのドキュメント
