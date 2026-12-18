---
title: モジュール リファレンス
lang: ja-JP
description: pyrs_yaml モジュールの完全な API リファレンス。コア関数、変換関数、タグレジストリ、例外をカバーします。
tags:
  - docs
status: new
---

!!! tip "バージョン互換性"
    pyrs-yaml は ABI3 アプローチにより、単一のホイールで Python 3.8 から 3.15 まで対応しています。再コンパイルは不要です。

`pyrs_yaml` モジュールの完全な API リファレンス。

## :material-code-braces: コア関数

### `parse()`

YAML 文字列またはバイト列をパースして `YamlDocument` に変換します。

```python
parse(yaml: str | bytes, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**パラメータ:**

- `yaml` — `str` または `bytes` の YAML コンテンツ
- `resolve_merges` — パース後にマージキー (`<<: *alias`) を解決するかどうか (デフォルト: `True`)
- `schema` — スキーマ名 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` または登録済みカスタム名)、またはインラインスキーマ dict（[YAML スキーマ言語](#yaml-schema-language) 参照）
- `max_depth` — 最大ネスト深度 (デフォルト: `1000`)
- `allow_duplicate_keys` — 重複マッピングキーを許可するかどうか (デフォルト: `None`、`"as_is"` と同じ)
- `duplicate_keys` — 一つのマッピングに YAML が同じと数えるキーが二つあるとき、読み手がどう動くか (デフォルト: `"as_is"`)。`"as_is"` は身分のクラスごとにこれまでの答を返す: スカラーの衝突と普通/引用表記の衝突は拒否、二つ目の null キーとマージキーは最初の枠に畳み込み、タグはどの値でも二つのキーを区別する。`"error"` は既定が免除するクラスも拒否する。`"last_wins"` は後のペアへ黙って畳み込み、これは `allow_duplicate_keys=True` の意味にあたる。`"first_wins"` は先のペアの値を保ち、畳み込まれる側のコメントとアンカー定義は生き残りのキーへ引き継ぐ。本項目と `allow_duplicate_keys` を同時に渡すと、優先順では決めず拒否する。

`"error"` がキーを拒否すると、送出される `YamlDuplicateKeyError` には `path`、`line`、`col` も付きます。
`path` は `$` を根とする JSONPath 形式（`$.outer[0].k`）、位置は 0 始まりです。`str(exc)` はキー名だけの
ローカライズされたメッセージのままです。JSON のコメントで分かれたキーはオブジェクトの閉じ括弧を、
YAML のタグ付き／複合キーはコンテナの開始を指します。パスはいずれも正確です。

- `honor_version_directive` — 明示された `%YAML` ディレクティブのバージョン交渉 (デフォルト: `False`)。`True` なら `%YAML 1.1` を宣言する文書は YAML 1.1 プロファイルで解決され、ディレクティブも再出力されます。明示した `schema` が引き続き優先します。

**戻り値:** パースされた YAML を含む `YamlDocument`

**スロー:**

- `YamlParseError` — 無効な YAML 構文
- `YamlTypeError` — 指定されたスキーマが見つかりません
- `TypeError` — 入力が `str` または `bytes` でない

**例:**

```python
doc = pyrs_yaml.parse("key: value")
doc = pyrs_yaml.parse(b"key: value")
doc = pyrs_yaml.parse(yaml_str, schema="json")
doc = pyrs_yaml.parse(
    "addr: 0xFF", schema={"extends": "core", "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}]}
)
```

### `parse_file()`

YAML ファイルをパースします。

```python
parse_file(path: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**パラメータ:**

- `path` — YAML ファイルへのパス

**戻り値:** `YamlDocument`

**スロー:**

- `IOError` — ファイルが見つからないまたは読み取り不可
- `YamlParseError` — 無効な YAML

**例:**

```python
doc = pyrs_yaml.parse_file("config.yaml")
```

### `parse_all_docs()`

文字列から複数の YAML ドキュメントをパースします。

```python
parse_all_docs(yaml: str, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[YamlDocument]
```

**パラメータ:**

- `yaml` — `str` または `bytes` の YAML コンテンツ
- `resolve_merges` — パース後にマージキー (`<<: *alias`) を解決するかどうか (デフォルト: `True`)
- `schema` — スキーマ名 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` または登録済みカスタム名)、またはインラインスキーマ dict（[YAML スキーマ言語](#yaml-schema-language) 参照）
- `max_depth` — 最大ネスト深度 (デフォルト: `1000`)
- `allow_duplicate_keys` — 重複マッピングキーを許可するかどうか (デフォルト: `None`、`"as_is"` と同じ)
- `duplicate_keys` — 一つのマッピングに YAML が同じと数えるキーが二つあるとき、読み手がどう動くか (デフォルト: `"as_is"`)。`"as_is"` は身分のクラスごとにこれまでの答を返す: スカラーの衝突と普通/引用表記の衝突は拒否、二つ目の null キーとマージキーは最初の枠に畳み込み、タグはどの値でも二つのキーを区別する。`"error"` は既定が免除するクラスも拒否する。`"last_wins"` は後のペアへ黙って畳み込み、これは `allow_duplicate_keys=True` の意味にあたる。`"first_wins"` は先のペアの値を保ち、畳み込まれる側のコメントとアンカー定義は生き残りのキーへ引き継ぐ。本項目と `allow_duplicate_keys` を同時に渡すと、優先順では決めず拒否する。
- `honor_version_directive` — 明示された `%YAML` ディレクティブのバージョン交渉 (デフォルト: `False`)。`True` なら `%YAML 1.1` を宣言する文書は YAML 1.1 プロファイルで解決され、ディレクティブも再出力されます。明示した `schema` が引き続き優先します。

**戻り値:** `YamlDocument` オブジェクトのリスト

**例:**

```python
docs = pyrs_yaml.parse_all_docs("a: 1\n---\nb: 2")
```

## :material-swap-horizontal: PyYAML 互換関数

### `safe_load()`

YAML をパースしてネイティブ Python 型を返します。

```python
safe_load(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> dict[Any, Any] | list[Any]
```

**パラメータ:**

- `yaml` — `str` または `bytes` の YAML コンテンツ
- `schema` — スキーマ名 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` または登録済みカスタム名)、またはインラインスキーマ dict（[YAML スキーマ言語](#yaml-schema-language) 参照）
- `max_depth` — 最大ネスト深度 (デフォルト: `1000`)
- `allow_duplicate_keys` — 重複マッピングキーを許可するかどうか (デフォルト: `None`、`"as_is"` と同じ)
- `duplicate_keys` — 一つのマッピングに YAML が同じと数えるキーが二つあるとき、読み手がどう動くか (デフォルト: `"as_is"`)。`"as_is"` は身分のクラスごとにこれまでの答を返す: スカラーの衝突と普通/引用表記の衝突は拒否、二つ目の null キーとマージキーは最初の枠に畳み込み、タグはどの値でも二つのキーを区別する。`"error"` は既定が免除するクラスも拒否する。`"last_wins"` は後のペアへ黙って畳み込み、これは `allow_duplicate_keys=True` の意味にあたる。`"first_wins"` は先のペアの値を保ち、畳み込まれる側のコメントとアンカー定義は生き残りのキーへ引き継ぐ。本項目と `allow_duplicate_keys` を同時に渡すと、優先順では決めず拒否する。
- `honor_version_directive` — 明示された `%YAML` ディレクティブのバージョン交渉 (デフォルト: `False`)。`True` なら `%YAML 1.1` を宣言する文書は YAML 1.1 プロファイルで解決され、ディレクティブも再出力されます。明示した `schema` が引き続き優先します。

**以下と同等:** PyYAML の `yaml.safe_load()`

**例:**

```python
data = pyrs_yaml.safe_load("key: value")  # {'key': 'value'}
```

### `safe_loads()`

複数の YAML ドキュメントをパースします。

```python
safe_loads(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[dict[Any, Any] | list[Any]]
```

**パラメータ:**

- `yaml` — `str` または `bytes` の YAML コンテンツ
- `schema` — スキーマ名 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` または登録済みカスタム名)、またはインラインスキーマ dict（[YAML スキーマ言語](#yaml-schema-language) 参照）
- `max_depth` — 最大ネスト深度 (デフォルト: `1000`)
- `allow_duplicate_keys` — 重複マッピングキーを許可するかどうか (デフォルト: `None`、`"as_is"` と同じ)
- `duplicate_keys` — 一つのマッピングに YAML が同じと数えるキーが二つあるとき、読み手がどう動くか (デフォルト: `"as_is"`)。`"as_is"` は身分のクラスごとにこれまでの答を返す: スカラーの衝突と普通/引用表記の衝突は拒否、二つ目の null キーとマージキーは最初の枠に畳み込み、タグはどの値でも二つのキーを区別する。`"error"` は既定が免除するクラスも拒否する。`"last_wins"` は後のペアへ黙って畳み込み、これは `allow_duplicate_keys=True` の意味にあたる。`"first_wins"` は先のペアの値を保ち、畳み込まれる側のコメントとアンカー定義は生き残りのキーへ引き継ぐ。本項目と `allow_duplicate_keys` を同時に渡すと、優先順では決めず拒否する。
- `honor_version_directive` — 明示された `%YAML` ディレクティブのバージョン交渉 (デフォルト: `False`)。`True` なら `%YAML 1.1` を宣言する文書は YAML 1.1 プロファイルで解決され、ディレクティブも再出力されます。明示した `schema` が引き続き優先します。

**以下と同等:** PyYAML の `yaml.safe_loads()`

### `safe_dump()`

Python オブジェクトを YAML にシリアライズします。

```python
safe_dump(data: dict[str, Any] | list[Any] | ndarray, share_aliases: bool = False) -> str
```

**以下と同等:** PyYAML の `yaml.safe_dump()`
**`share_aliases`：** `True` のとき、オブジェクトグラフから複数回到達される dict/list/tuple は
最初の書き出しで `&id001` を、以降の参照で `*id001` を受けます。既定（`False`）は部分木を二度
綴り、追加の代償はありません。両モードとも環を `YamlMaxDepthError` で拒否します。完全な意味論は
シリアライゼーションガイドを参照してください。

**サポートされる入力型:** `dict`, `list`, `str`, `int`, `float`, `bool`, `None`, および **`numpy.ndarray`** (すべての次元と数値 dtype: `int8/16/32/64`, `uint8/16/32/64`, `float32/64`, `complex64/128`, `bool`)

### `safe_dumps()`

`safe_dump()` のエイリアス。

```python
safe_dumps(data: dict[str, Any] | list[Any] | ndarray) -> str
```

## :material-json: 変換関数

### `from_dict()`

Python dict を YAML 文字列に変換します。dict の値として `numpy.ndarray` も受け付けます。

```python
from_dict(data: dict[str, Any], share_aliases: bool = False) -> str
```

### `from_json()`

JSON 文字列を YAML 文字列に変換します。

```python
from_json(json_str: str) -> str
```

### `to_ini()`

YAML ドキュメントを決定的な正規表記で INI テキストにレンダリングします。YAML は writer が
受け付けるハブの形状でなければなりません: セクションのマッピングで、各セクションは文字列キー
から文字列値へのマッピングです。INI には引用構文がないため、書き出し時にスカラーのスタイルは
落とされます。INI が保持できない形状（非マッピングのルート、シーケンス、改行を含むキーや値）は
安定した `E-INI-*` コードを持つローカライズ済み `ini-serialize-error` で拒否されます。継続行
（規則 A3）は閉じた域の外で、バイト単位の往復は約束されません。`[DEFAULT]` セクションがある
場合、Python の `load_ini` は継承キーを追加して読み戻しますが、それは Python 側の C1 約束では
ありません。

```python
to_ini(yaml: str) -> str
```

[TOML・JSON・CSV/TSV・INI 形式](../guides/formats.md) §INI と `pyq to-ini` を参照してください。

### `load_json()`

厳密 JSON を Python 値として解析します。`duplicate_keys` は（エスケープ復号後の名前で比較し、
入れ子オブジェクトも調べる）重複メンバー名の扱いを決めます。`None` と `"as_is"` は JSON
方言の既定（後の値が最初の位置で勝ち、拒否しない）、`"last_wins"` はその動作の明示、
`"first_wins"` は最初の値とその位置を保ち、捨てられた側のコメントを残る値へ移し、
`"error"` は `YamlDuplicateKeyError` を投げます。`error` と `first_wins` はバイト高速路を
飛ばして AST 解析を一度だけ行い、イベントストリームはこの選択を読みません。

```python
load_json(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_jsonc()`

JSONC（`//` と `/* … */` のコメントを持つ JSON）を Python 値として解析します。`duplicate_keys`
は同じ四つの値を受け取り、JSON ファミリーと同じ意味です。`None` / `"as_is"` は方言既定（後勝ち、
拒否しない）、`"last_wins"` は明示、`"first_wins"` は先の値を保って捨てる側のコメントを移し、
`"error"` は復号後のキー名を含む `YamlDuplicateKeyError` を投げます。`error` と `first_wins`
だけがバイト高速路を飛ばし、どの値でもコメントは受理され尾のカンマは拒否されます。

```python
load_jsonc(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_json5()`

JSON5 を Python 値として解析します。`duplicate_keys` は同じ四つの値を受け取ります。`None` /
`"as_is"` は方言既定（後勝ち、拒否しない）、`"last_wins"` は明示、`"first_wins"` は先の値を保ち、
`"error"` は `YamlDuplicateKeyError` を投げます。キー名は JSON5 のエスケープ復号後に比較される
ため `key`、`'\x6bey'`、`"\u006bey"` は同じキーで、識別子キーと単引用符キーも対象です。
`error` と `first_wins` は二つのバイト高速路を飛ばし、JSON5 の文法拡張は従来どおりです。

```python
load_json5(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `dump_file()`

Python オブジェクトを YAML にシリアライズしてファイルに書き込みます。`dict`, `list`, または `numpy.ndarray` を受け付けます。

```python
dump_file(data: Any, path: str, share_aliases: bool = False) -> None
```

## :material-pillar: Pydantic 統合

### `dump_pydantic()`

Pydantic モデルを YAML 文字列にシリアライズします。

```python
dump_pydantic(model: BaseModel) -> str
```

`model_dump(mode='json')` を使用して文字列型を保持してから（例：`"10001"` の郵便番号は文字列のまま）、`safe_dump` に委譲します。

**スロー:**

- `ImportError` — pydantic がインストールされていない
- `TypeError` — `model` が Pydantic の `BaseModel` インスタンスでない

**例:**

```python
from pydantic import BaseModel
import pyrs_yaml


class User(BaseModel):
    name: str
    age: int


yaml_str = pyrs_yaml.dump_pydantic(User(name="Alice", age=30))
```

### `parse_as()`

YAML 文字列をパースし、Pydantic モデルに対して検証します。

```python
parse_as(model: type[BaseModel], src: str, **yaml_kwargs: Any) -> BaseModel
```

**パラメータ:**

- `model` — Pydantic の `BaseModel` サブクラス
- `src` — パースする YAML 文字列
- `**yaml_kwargs` — `YAML()` コンストラクタに転送されるキーワード引数

**スロー:**

- `ImportError` — pydantic がインストールされていない
- `TypeError` — `model` が Pydantic の `BaseModel` サブクラスでない
- `pydantic.ValidationError` — パースされたデータがモデル検証に失敗

**例:**

```python
user = pyrs_yaml.parse_as(User, "name: Alice\nage: 30")
print(user.name)  # Alice
```

### `PyrsYamlConfigSettingsSource`

pydantic-settings の YAML ソースを pyrs-yaml で実現するクラス。`pydantic_settings.YamlConfigSettingsSource` のドロップイン代替で、PyYAML の代わりに pyrs-yaml をパーサとして使用します。

```python
PyrsYamlConfigSettingsSource(
    settings_cls: type[BaseSettings],
    yaml_file: ConfigFileSourceType | None = DEFAULT_PATH,
    yaml_file_encoding: str | None = None,
    yaml_config_section: str | None = None,
    deep_merge: bool = False,
)
```

`SettingsConfigDict(yaml_file=...)`（または直接渡された）で宣言された YAML ファイルから設定を読み込み、pyrs-yaml のパーサ（YAML 1.2 コアスキーマ）で解析します。環境変数・dotenv 上書き、`yaml_config_section`（ドット記法パス対応）、複数ファイルの `deep_merge`、`yaml_file_encoding` など、他の pydantic-settings の機能は `YamlConfigSettingsSource` と同一に動作します。

**例外:**

- `ImportError` — pydantic-settings がインストールされていない場合（`pyrs-yaml[settings]` をインストール）

**例:**

```python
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
```

> **注:** このクラスは遅延エクスポートされます — `import pyrs_yaml` に pydantic-settings は不要です。pydantic-settings が未インストールの状態で `pyrs_yaml.PyrsYamlConfigSettingsSource` にアクセスすると、インストール方法を示す `ImportError` が発生します。

## :material-tag: タグレジストリ {#tag-registry}

### `register_tag()`

カスタムタグハンドラを登録します。デコレータ形式と命令形式の両方をサポートします。

```python
register_tag(name: str, handler: Callable | None = None, priority: int = 0) -> Callable
```

=== "デコレータ"

    ```python
    @pyrs_yaml.register_tag("!custom")
    def handler(node):
        return f"custom:{node}"
    ```

=== "命令形式"

    ```python
    pyrs_yaml.register_tag("!custom", handler_fn, priority=1)
    ```

### `remove_tag()`

タグハンドラを削除します。

```python
remove_tag(name: str) -> None
```

### `clear_tag_handlers()`

登録済みのすべてのタグハンドラを削除します。

```python
clear_tag_handlers() -> None
```

## :material-file-document: YAML スキーマ言語 {#yaml-schema-language}

カスタムスキーマを定義して、プレーンスカラーが Python 型にどのように解決されるかを制御します。

### `register_schema()`

カスタムスキーマを登録します。

```python
register_schema(name: str, schema_yaml: str) -> None
```

**パラメーター:**

- `name` — スキーマ名
- `schema_yaml` — YAML 文字列（`extends`、`rules`、`validate` キーを含む）。インライン dict は `YAML(schema=...)`
  の方が受け付けます

**例:**

```python
import pyrs_yaml

# YAML 文字列からカスタムスキーマを登録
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

# カスタムスキーマを使用
y = pyrs_yaml.YAML(schema="hex")
doc = y.parse("addr: 0xFF")
assert doc.get("addr") == 255

d = pyrs_yaml.safe_load("addr: 0x1F", schema="hex")
assert d["addr"] == 31
```

### インラインスキーマ dict

登録せずに dict を直接渡す：

```python
d = pyrs_yaml.safe_load(
    "addr: 0xFF",
    schema={
        "extends": "core",
        "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}],
    },
)
```

- **`extends`** — オプションのベーススキーマ（`core`、`json`、`failsafe`、`yaml1.1`）
- **`rules`** — 順序付きの `{pattern, type}` リスト；最初にマッチしたものが適用
- **対応型**：`null`、`bool`、`int`、`float`、`str`
- 組み込み Core スキーマは引き続きゼロコスト `match` ディスパッチを使用（影響なし）
- **ファイル I/O** — `load_schema(name, path)` で YAML ファイルからスキーマを読み込み；`list_schemas()` で登録済みの全スキーマを取得

## :material-puzzle: コミュニティプラグイン {#community-plugins}

カスタム YAML ノードタイプを定義して、シリアライズとデシリアライズに統合します。

### `CustomType`

カスタムタイプの基底クラス。

```python
class CustomType:
    python_type: type

    def from_yaml(self, value: str) -> Any: ...
    def to_yaml(self, obj: Any) -> str: ...
    def can_parse(self, node: CustomNode) -> bool: ...
    def validate(self, obj: Any) -> bool: ...
```

### `register_type()`

カスタムタイプを登録します。

```python
register_type(name: str, handler: CustomType | None = None) -> None
```

**例:**

```python
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


pyrs_yaml.register_type("!timestamp", TimestampType())

# ロード：タグ付きスカラー → Python オブジェクト
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# ダンプ：Python オブジェクト → タグ付きスカラー
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out には次が含まれる：!!timestamp 2026-08-11T10:30:00
```

| メソッド | 説明 |
|---------|------|
| `can_parse(node)` | このタイプが指定された AST ノードを処理するかどうか |
| `from_yaml(value)` | YAML 文字列を Python オブジェクトに変換 |
| `to_yaml(obj)` | Python オブジェクトを YAML 文字列に変換 |
| `validate(obj)` | Python オブジェクトを検証（`bool` を返す） |

### `remove_type()`

登録済みのタイプを削除します。

```python
remove_type(name: str) -> None
```

### `clear_type_handlers()`

登録済みのすべてのタイプハンドラを削除します。

```python
clear_type_handlers() -> None
```

## :material-check-decagram: コンプライアンス

### `compliance_report()`

YAML テストスイートのコンプライアンスレポートを計算します。

```python
compliance_report() -> dict
```

YAML テストスイートの合格率とテストごとの結果を返します。

## :material-wave: ストリーミングイベント

### `parse_stream()`

ドキュメントをインクリメンタルにパースし、生のイベント dict を生成します。

```python
parse_stream(
    yaml: str | bytes, on_event=None, max_depth=1000, *, format="yaml"
) -> StreamIterator | None
```

各ステップで 1 つのイベント dict を生成する `StreamIterator` を返します。`YAML().load_stream()`（Python 値に解決される）とは異なり、生のトークンストリームを公開します。

`format` はどの生産者が読むかを決めます — `yaml`（既定）、`json`、`jsonc`、`json5`、`toml`。どの生産者も同じ語彙を報告するので、dict は常に同じ 10 個のキー（`type`、`value`、`style`、`anchor`、`tag`、`line`、`column`、`offset`、`end`、`flow`）を持ちます。`offset` と `end` はそのイベント自身のトークンのソースバイト範囲です — `source.encode()[event["offset"]:event["end"]]` でデコードできます。位置だけを記録する生産者では（すべての TOML イベントがそうです）、`end` は `offset` と等しくなります。`comment` イベントは 11 番目のキー `owner` を持ち、注釈がどのノードのどのスロットにまとめられているかを名乗ります。そのフォーマットが何も言えないフィールドは `None` のままです。`anchor` も `alias` も YAML 固有で、他の形式では現れません。TOML のリテラル `'…'` は基本文字列 `"…"` と同じ読みになります — どちらの引用符を使ったかは中間表現に残らないためです。JSON と TOML のストリームは 1 つのドキュメントだけを運び、採用か拒否かの判定はツリーを歩く経路と同じ答えになります。同じスキャナーが応えるからです。キーごとの表は [ストリーミングイベント](../guides/streaming.md) を参照してください。

### `YamlStream` { #yamlstream }

`YamlStream` クラスは、`YAML().load_stream()` と `YAML().load_stream_file()` が返す遅延イベントイテレータです。ドキュメント全体をメモリに読み込まずに、パース済みのイベント dict を一度に 1 つ生成します。

```python
stream = yaml.load_stream_file("large.yaml")
for event in stream:
    print(event)
```

完全な API の詳細は [`YamlStream`](yaml-instance.md) を参照してください。

## :material-clock-fast: 非同期関数

`asyncio.run_in_executor` を使用した非同期 I/O ラッパー。イベントループコンテキストではノンブロッキング。

### `safe_dumps_async()`

Python オブジェクトを YAML 文字列にシリアライズ (非同期)。

```python
async def safe_dumps_async(data: Any) -> str
```

### `safe_dump_async()`

Python オブジェクトを stdout に YAML として出力 (非同期)。

```python
async def safe_dump_async(data: Any) -> None
```

### `safe_loads_async()`

YAML 文字列をネイティブ Python オブジェクトにパース (非同期)。

```python
async def safe_loads_async(yaml: str, schema: str = "core") -> Any
```

### `safe_load_async()`

YAML 文字列をネイティブ Python オブジェクトにパース (非同期)。

```python
async def safe_load_async(yaml: str, schema: str = "core") -> Any
```

**例:**

```python
import asyncio, pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dumps_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

## :material-page-layout-body: Markdown Front Matter {#markdown-frontmatter}

### `read_markdown()`

Markdown ファイルから YAML Front Matterを抽出します。

```python
read_markdown(path: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

**戻り値:** `(frontmatter_dict, content_string)`。Front Matterがない場合、`frontmatter` は `None`。

### `read_markdown_str()`

Markdown 文字列から YAML Front Matterを抽出します。

```python
read_markdown_str(content: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

## :material-translate: i18n 関数 {#i18n-functions}

### `set_language()`

エラーメッセージの言語を設定します。

```python
set_language(lang: str) -> None
```

サポート: `"en"`, `"zh-CN"`, `"ja-JP"`, `"ko-KR"`

### `get_language()`

現在の言語を取得します。

```python
get_language() -> str
```

### `list_languages()`

すべてのサポートされる言語を一覧表示します。

```python
list_languages() -> list[str]
```

### `detect_language()`

環境変数からユーザーの優先言語を自動検出します。

```python
detect_language() -> str
```

### `negotiate_language()`

BCP 47 言語ネゴシエーション。

```python
negotiate_language(user_locales: list[str], default: str = "en") -> str
```

## :material-bug: 例外

- `YamlParseError` — YAML パースエラー (`ValueError` を継承)
- `YamlSerializeError` — YAML シリアライズエラー (`ValueError` を継承)
- `YamlTypeError` — 型変換エラー (`TypeError` を継承)
- `YamlValidateError` — JSON Schema 検証エラー (`ValueError` を継承)
- `YamlEditError` — インプレース編集エラー (`ValueError` を継承)
- `YamlPathError` — YAML パスエラー (`ValueError` を継承)
- `YamlDocumentError` — 陳腐化した `Node` アクセスエラー (`Exception` を継承)
- `YamlDuplicateKeyError` — 重複マッピングキーエラー (`ValueError` を継承)
- `YamlMaxDepthError` — 最大ネスト深度超過 (`ValueError` を継承)
- `YamlTagError` — タグハンドラエラー (`ValueError` を継承)
- `YamlTagSkip` — ノードを次のハンドラへ渡す制御フローセンチネル (`YamlTagError` を継承)

`Document.validate()` はこの一族の内側で答えます。規則は `jsonschema` へ委譲しますが、ここにある
どれもそれをインストールしません——パッケージは `typing-extensions` のみに依存し、extra は
`cli`、`pydantic`、`settings` です——だから検証の前に `pip install jsonschema` を実行して
ください。評価器が import できないとき、この呼び出しはそのインストール経路を名乗り import
エラーを添えた `YamlValidateError` を投げます。スキーマなら通す文書でも同じです。テキストで
与えた `schema` はこのパッケージ自身の扉で、評価の前に `json.loads` で読まれ、JSON でない
テキストは `YamlValidateError`
（`schema text must be JSON (…); pass the schema as a dict if it is not JSON`）で拒否されるため、
YAML の綴りも一族の内側に留まります。評価器が出荷物に無いことは既知の境界で、利用者向けの
説明は [クイックスタート](../quick-start.md) と
[カスタムスキーマ](../guides/custom-schema.md) に置いています。

詳細は [例外](exceptions.md) ページを参照してください。

## :material-information: バージョン

```python
__version__ = "0.20.2"
```

## 自動生成の API リファレンス

以下の内容は `mkdocstrings` がライブラリ自身の docstring と生成された型スタブから描画するため、署名はコード由来であり書き写しではありません。

::: pyrs_yaml
    options:
      members:
        - parse
        - parse_file
        - parse_all_docs
        - parse_stream
        - safe_load
        - safe_loads
        - safe_dump
        - dump_file
        - from_dict
        - from_json
        - from_jsonc
        - from_json5
        - from_toml
        - from_csv
        - from_xml
        - load_json
        - load_jsonc
        - load_json5
        - load_json_lines
        - load_toml
        - load_csv
        - load_xml
        - load_ini
        - to_ini
        - to_toml
        - to_csv
        - to_xml
        - read_markdown
        - read_markdown_str
        - register_tag
        - remove_tag
        - clear_tag_handlers
        - register_type
        - remove_type
        - clear_type_handlers
        - register_schema
        - list_schemas
        - load_schema
        - compliance_report
        - validate_custom_types
        - CustomType
        - JsonLines
        - YamlStream
        - detect_language
        - get_language
        - set_language
        - list_languages
        - negotiate_language
        - discover_plugins
        - get_plugin
        - list_plugins
        - get_discovery_errors
      show_submodules: false
