---
title: Features
lang: ja-JP
description: pyrs-yaml は PyYAML の直接置換として設計され、PyYAML にない強力な機能を追加しています。
tags:
  - docs
status: new
---

pyrs-yaml は PyYAML の**直接置換**として設計されており、PyYAML にない強力な機能を追加しています。

## YAML 1.2 準拠

**granit-parser** により駆動され、YAML テストスイートで **99.75% の合格率（405/406）**を達成。

## 完璧なラウンドトリップ

PyYAML と異なり、pyrs-yaml は**すべてのフォーマットとメタデータを保持**します：

- **コメント** — 独立コメントとインラインコメント
- **アンカー** (`&name`) と **エイリアス** (`*name`)
- **タグ** (`!!str`、`!!int` など)
- **チョンピング インジケーター** (`|-`、`|+`、`>-`、`>+`)
- **スカラースタイル**（プレーン、シングルクォート、ダブルクォート、リテラル、フォールド）
- **フロー/ブロックフォーマット** — `[]`/`{}` とブロックスタイルを保持

!!! note "ベンチマーク環境"
    CodSpeed CI はシミュレーションモード（実時間ではなく命令数）で実行されます。以下の数値は `scripts/bench_snapshot.py` が 2026-11-04 にバッチ計時で記録したものです。相対的な高速化率は目安であり、インタープリタ、ハードウェア、文書によって変動します。

## パフォーマンス

Rust バックエンドは PyYAML より解析で **27–40 倍**、シリアライズで **276–316 倍高速**：

<!-- bench: layout=operations format=yaml operation=parse,serialize,roundtrip size=large -->
| Operation | pyrs-yaml | PyYAML |
|-----------|-----------|--------|
| Parse (large) | 69 µs | 2.3 ms |
| Serialize (large) | 4.8 µs | 1.3 ms |
| Round-trip | 77 µs | 3.9 ms |

## カスタム AST

**CustomNode** AST は YAML 構造を完全に制御できます：

- プログラムでノードを検査・修正
- カスタムメタデータ（コメント、アンカー、タグ）を追加
- フォーマットを完全に制御して YAML をゼロから構築
- 高度なユースケース：テンプレートエンジン、設定ジェネレーター、コードフォーマッター

## PyYAML 互換性

使い慣れた API で直接置き換え可能：

```python title="PyYAML 互換 API"
import pyrs_yaml as yaml  # Use as 'yaml' for easy migration

yaml.safe_load(yaml_text)
yaml.safe_dump(data)
yaml.safe_loads(yaml_text)
yaml.safe_dumps(data)
```

## 行区切りの JSON

`load_json_lines` は NDJSON / `.jsonl` — 1 行に 1 つの完全なドキュメント — を読み、`JsonLines` イテレータを返します。行はイテレータに尋ねたときだけ解決されるので、大きなシャードではストリーム全体ではなく 1 件のレコードだけがメモリに残ります:

```python title="load_json_lines"
import pyrs_yaml

records = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n')
next(records)  # {'a': 1}
list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n'))  # [{'a': 1}, {'b': 2}]
```

各値は `load_json` がその行に対して返すものそのままです。フォーマットが定義していない行 — 空行、注釈だけの行、次の行を必要とする値 — は `YamlParseError` を投げ、入力全体に対するその行の位置を名乗り、カーソルは動きません。つまり拒否されたレコードは再び報告されます。`load_json` 自体はストリームではなく 1 ドキュメントを取ります — 2 行目は末尾の余分な文字です。正確な拒否の内容は [行区切りの JSON](guides/formats.md#json-lines) を参照してください。

## 非同期 I/O

`asyncio` を使用した非ブロッキングシリアライズとパース：

```python title="非同期ダンプとロード"
import asyncio
import pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dump_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

利用可能な関数：`safe_dump_async`、`safe_load_async`、`safe_loads_async`。

## JSON Schema 検証

JSON Schema に基づいてパースされた YAML ドキュメントを検証：

```python title="JSON Schema 検証"
doc = pyrs_yaml.parse("name: Alice\nage: 30")
doc.validate({"type": "object", "properties": {"name": {"type": "string"}}})

# Schema as JSON string
doc.validate('{"type": "object", "required": ["name"]}')
```

検証に失敗した場合、`YamlValidateError` をスローします。

評価器は別のインストールです。`jsonschema` は pyrs-yaml の依存ではありません——基底の
インストールは `typing-extensions` のみに依存し、extra は `cli`、`pydantic`、`settings`
です——だから検証の前に `pip install jsonschema` を実行してください。評価器が import
できないと、`validate()` は `jsonschema` を名乗る裸の `ModuleNotFoundError` ではなく、その
インストール経路を名乗る `YamlValidateError` を投げます。スキーマなら通す文書でも同じです。
評価器が出荷物に無いことはこの面の既知の境界で本リリースの欠陥ではなく、プロジェクト自前の
評価器は別個の設計問題です。上の例のスキーマのテキストは JSON です：YAML の綴りのスキーマは
受け付ける形を名乗る `YamlValidateError` で拒否されます——そのようなスキーマは `dict` として
渡してください。

## 重複キー

デフォルトでは、重複するマッピングキーは `YamlDuplicateKeyError` をスローします：

```python title="重複キーエラー"
pyrs_yaml.parse("key: first\nkey: second")
# pyrs_yaml.YamlDuplicateKeyError: duplicate key: key
```

`allow_duplicate_keys=True` を渡すと、**最後の値**が保持されます：

```python title="重複キーを許可"
doc = pyrs_yaml.parse("key: first\nkey: second", allow_duplicate_keys=True)
doc.get("key")  # "second"
```

このスイッチは `parse`、`safe_load`、`safe_loads`、`parse_file`、`parse_all_docs`、`YAML(allow_duplicate_keys=True)` に適用されます。往復モードでは、重複キーが許可されたドキュメントは最後のキーと値のペアを出力してシリアライズされます。

選び方を名前で示すのが `duplicate_keys` です。`"as_is"`（既定、上のクラス別の答え）、`"error"`（既定が畳む null キーとマージキーも含めてすべて拒否）、`"last_wins"`（`allow_duplicate_keys=True` の意味）、`"first_wins"`（先のペアの値を保ち、畳み込まれる側のコメントとアンカー定義は生き残りのキーへ引き継ぐ）から選びます。二つの書き方は層ではなく並列の代替なので、同時に渡すと拒否されます。YAML を読み込む CLI サブコマンドもすべて同じ選び方を受け取ります（`--duplicate-keys`）。

## シリアライズオプション

`to_yaml_with_options()` はインデントと行折り返しを制御します：

```python title="シリアライズオプション"
yaml_str = doc.to_yaml_with_options(
    indent_size=2,  # 基本インデント（タイプ別オプション省略時に使用）
    width=80,  # 行折り返し幅；0 で折り返し無効
    indent_mapping=4,  # ブロックマッピングのレベルごとのインデント
    indent_sequence=2,  # ブロックシーケンスのレベルごとのインデント
    indent_offset=0,  # ドキュメント全体の基本オフセット
    note_placement="note_first",  # "note_first"（既定）または "header_first"
)
```

`indent_mapping` / `indent_sequence` / `indent_offset` を省略すると、それぞれ `indent_size` / `indent_size` / `0` になるため、`indent_size=4` でもすべてのレベルが 4 つインデントされます。

`note_placement` は、注釈が自分の行に乗れず、その直上に `&a` / `!tag` ヘッダー行があるときの位置を決めます: `note_first`（既定）はヘッダーの上に書きます — 読み戻したときもそこへまとまるので、最初の出力がすでに不動点です。`header_first` はヘッダーを上に保ち、その形では不動点になりません。それ以外の値は `YamlSerializeError` をスローします。手順の説明は [シリアライゼーション](guides/serialization.md) を参照してください。

## カスタムタグハンドラ

カスタム YAML タグのハンドラを登録し、スカラー値を変換します：

=== "デコレータ"

    ```python
    import pyrs_yaml


    @pyrs_yaml.register_tag("!custom")
    def custom_handler(node):
        return f"custom:{node}"
    ```

=== "命令形式"

    ```python
    import pyrs_yaml


    pyrs_yaml.register_tag("!custom", lambda node: node.upper())
    ```

```python title="カスタムタグを使用"
doc = pyrs_yaml.parse("name: !custom value")
doc.get("name")  # "custom:value"
```

- 同じタグの複数のハンドラは `priority` の昇順で実行されます。`YamlTagSkip` をスローすると次のハンドラに委任されます。
- ハンドラは文字列を返す必要があります。それ以外の場合、`YamlTagError` がスローされます。
- `remove_tag("!custom")` と `clear_tag_handlers()` でハンドラを登録解除します。

## コミュニティプラグイン

シリアライズとデシリアライズに統合されるカスタム YAML ノードタイプを定義します：

```python title="CustomType プラグイン"
import pyrs_yaml
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


# 命令形式またはデコレータで登録
pyrs_yaml.register_type("!timestamp", TimestampType())

# 読み込み: タグ付きスカラー → Python オブジェクト
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# ダンプ: Python オブジェクト → タグ付きスカラー
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out contains: !!timestamp 2026-08-11T10:30:00
```

**組み込みプラグイン**（インポート時に登録）:
`!!timestamp` → `datetime` と `datetime.date`（テキストが決めます）、`!time` → `datetime.time`、
`!uuid` → `uuid.UUID`、`!decimal` → `decimal.Decimal`、`!!binary` → `bytes`、
`!regex` → `re.Pattern`、`!set` → `str`

**オプションのサードパーティプラグイン**（ライブラリがインストールされている場合に自動登録）:
`!duration` → `pendulum.Duration`、`!arrow` → `arrow.Arrow`、`!ulid` → `ulid.ULID`

| メソッド | 説明 |
|--------|------|
| `can_parse(node)` | このタイプが指定された AST ノードを処理するかどうか |
| `from_yaml(value)` | YAML 文字列 → Python オブジェクトに変換 |
| `to_yaml(obj)` | Python オブジェクト → YAML 文字列に変換 |
| `validate(obj)` | Python オブジェクトを検証します（`bool` を返します） |

## Pydantic 統合

Pydantic モデルに直接 YAML をパース、またはモデルを YAML にシリアライズ：

```python title="Pydantic 統合"
from pydantic import BaseModel
import pyrs_yaml


class User(BaseModel):
    name: str
    age: int


# Pydantic モデルに YAML をパース
user = pyrs_yaml.parse_as(User, "name: Alice\nage: 30")
print(user.name)  # Alice

# モデルを YAML 文字列にシリアライズ
yaml_str = pyrs_yaml.dump_pydantic(user)
print(yaml_str)
```

### pydantic-settings

`PyrsYamlConfigSettingsSource` は `pydantic_settings.YamlConfigSettingsSource` のドロップイン代替です。同じ `BaseSettings` + `SettingsConfigDict(yaml_file=...)` のワークフローにフィードしますが、PyYAML ではなく pyrs-yaml でパースします。値は YAML 1.2 コアスキーマに従い（例：`on` は文字列のまま）、pyrs-yaml の性能を設定読み込みにも活かせます。

```python title="pydantic-settings ソース"
from pydantic_settings import BaseSettings, SettingsConfigDict
import pyrs_yaml


class Settings(BaseSettings):
    app_name: str

    model_config = SettingsConfigDict(yaml_file="config.yaml")

    @classmethod
    def settings_customise_sources(
        cls, settings_cls, init_settings, env_settings, dotenv_settings, file_secret_settings
    ):
        return (
            init_settings,
            env_settings,
            dotenv_settings,
            file_secret_settings,
            pyrs_yaml.PyrsYamlConfigSettingsSource(settings_cls),
        )


settings = Settings()  # pyrs-yaml で config.yaml から読み込み
```

`pip install "pyrs-yaml[settings]"` でインストールします（Python 3.10+ が必要）。

## インクリメンタル再パース

異なるオプションで保存されたソーステキストをその場で再パース：

```python title="インクリメンタル再パース"
doc = pyrs_yaml.parse("x: on")
print(doc.get("x"))  # "on" (string, core schema)

doc.reparse(schema="yaml1.1")
print(doc.get("x"))  # True (bool, yaml1.1 schema)
```

## インプレース編集

解析済みドキュメントを**フォーマットメタデータを一切失わずに**編集します — コメント、アンカー、タグ、スカラースタイル、フロー/ブロックスタイルはすべて保持されます：

```python title="インプレース編集"
doc = pyrs_yaml.parse("""
server:
  host: localhost  # bind address
  ports:
    - 8080
""")

doc.set("$.server.host", "0.0.0.0")  # (1)!
doc.insert("$.server.ports", 0, 80)  # (2)!
doc.append("$.server.ports", 443)  # (3)!
doc.rename("$.server", "srv")  # (4)!
del doc["server"]  # または: doc.delete("$.server")
```

1. :material-arrow-down: `set` はパスの値を置換し、インラインコメントを保持します。
2. :material-arrow-down: `insert` はシーケンスのインデックス位置に要素を挿入します。
3. :material-arrow-down: `append` はシーケンスの末尾に追加します。
4. :material-arrow-down: `rename` はマッピングキーをその場でリネームし、位置とコメントを保持します。

- **パス API** — JSONPath スタイルのパス（`$.a.b[0]`）、ルート用糖衣構文（`doc["k"] = v`、`del doc["k"]`）
- **ノード API** — `doc.node().find(path)` は `Node` オブジェクトを返し、`set_value` / `insert` / `append` / `delete` / `rename` とツリー走査（`parent`、`children`、`walk`、`filter`）をサポート
- **原子性** — 失敗した編集はドキュメント（リビジョンを含む）を変更しません
- **メタデータ保持** — 置換されたスカラーはコメント/アンカー/タグ/クォートを保持；リネームされたキーは位置とコメントを保持
- **エイリアス対応** — エイリアス自身のパスへの設定はその場で置換；エイリアス*経由*の編集は `YamlEditError` をスロー

詳細は [インプレース編集ガイド](guides/editing.md) を参照してください。

## NumPy ndarray サポート

pyrs-yaml は任意次元の `numpy.ndarray` オブジェクトを直接 YAML にシリアライズできます：

```python title="NumPy ndarray シリアライズ"
import numpy as np
import pyrs_yaml

# 1-D array
arr = np.array([1, 2, 3], dtype="int32")
yaml_str = pyrs_yaml.safe_dump(arr)
# - 1
# - 2
# - 3

# 2-D matrix
matrix = np.array([[1, 2], [3, 4]], dtype="float64")
yaml_str = pyrs_yaml.safe_dump(matrix)
# -
#   - 1.0
#   - 2.0
# -
#   - 3.0
#   - 4.0

# Round-trip
loaded = pyrs_yaml.safe_load(yaml_str)
assert loaded == [[1.0, 2.0], [3.0, 4.0]]
```

### サポートされるデータ型

| 型 | Rust バックエンド | YAML 出力 |
|----|------------------|----------|
| `int8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<i8/i16/i32/i64>` | プレーン整数（負の場合は引用符付き） |
| `uint8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<u8/u16/u32/u64>` | プレーン整数 |
| `float32/64` | `PyUntypedArray` → `PyArrayDyn<f32/f64>` | プレーン浮動小数点（負の場合は引用符付き） |
| `complex64/128` | `PyUntypedArray` → `PyArrayDyn<Complex64/Complex32>` | `(re+imj)` 文字列 |
| `bool` | `PyUntypedArray` → `PyArrayDyn<bool>` | `true` / `false` |
| `nan` / `inf` | — | `NaN` / `.inf` / `-.inf` |

!!! warning "ブロックシーケンス内の負のスカラー"
    YAML 1.2 では、ブロックシーケンスの項目は `-` で始まるため、負の値は自動的に引用符で囲まれます。この動作は `safe_load` で正しくラウンドトリップします。

#### 注記

- **ゼロコピー**：`numpy` Rust クレートの `PyUntypedArray` を使用して型消去された配列アクセスを行い、正しい型付き `PyArrayDyn<T>` にディスパッチしてゼロコピー切片反復を実行
- **GIL リリース**：切片反復は GIL 外で実行され、大きな配列で最大のパフォーマンスを発揮
- **負の数**：YAML 1.2 ブロックシーケンスには `-` で始まるプレーンスカラーを含めることはできません。負の値は自動的に引用符で囲まれ、ラウンドトリップ時に正しくパースされます
- **0 次元配列**：1 次元にリシェイプされ、単一アイテムリストとしてシリアライズされます
- **複数**：YAML にはネイティブの複数型がありません。(re+imj)` 文字列としてシリアライズされます。`safe_load` は Python `complex` ではなく文字列として返します
- **Markdown frontmatter 抽出** — `read_markdown()` ブログ/コンテンツツール用
- **JSON ↔ YAML 変換** — `from_json()` / `from_dict()`
- **複数ドキュメントパース** — `parse_all_docs()`
- **国際化エラーメッセージ** — `set_language("ja")` バイリンガルエラー用
- **型ヒント** — IDE サポート用の完全な `.pyi` スタブ

## サポートされる YAML 構造

| 機能 | サポート |
|------|---------|
| YAML 1.2 仕様 | :material-check: 完全 |
| コメント（独立） | :material-check: 保持 |
| コメント（インライン） | :material-check: 保持 |
| アンカーとエイリアス | :material-check: 保持 |
| タグ（明示的） | :material-check: 保持 |
| ブロックスカラー（`|`、`>`） | :material-check: 保持 |
| チョンピング インジケーター | :material-check: 保持 |
| フローコレクション（`{}`、`[]`） | :material-check: 保持 |
| マージキー（`<<`） | :material-check: 解決 |
| 複合キー | :material-check: サポート |
| エスケープシーケンス | :material-check: サポート |
| 複数ドキュメント | :material-check: サポート |
| **非同期 I/O** | **:material-check: `safe_*_async`** |
| **JSON Schema 検証** | **:material-check: `doc.validate()`** |
| **インクリメンタル再パース** | **:material-check: `doc.reparse()`** |
| **インプレース編集** | **:material-check: `doc.set()` / `insert()` / `append()` / `delete()` / `rename()`** |
| **JSON エクスポート** | **:material-check: `doc.to_json()`** |
| **Metadata editing** | **:material-check: `Node.set_comment()` / `set_anchor()` / `set_tag()`** |
| **Style/format control** | **:material-check: `Node.set_scalar_style()` / `set_flow_style()` / `set_chomping()`** |
| **Deep editing** | **:material-check: `doc.set_many()` / `sort_keys()` / `Node.move()` / `copy()`** |
| **Schema file IO** | **:material-check: `load_schema()` / `list_schemas()`** |
