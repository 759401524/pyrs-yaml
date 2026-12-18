---
title: TOML・JSON・CSV/TSV・INI 形式
lang: ja-JP
description: pyrs-yaml で TOML・JSON・CSV/TSV・INI をやり取りし、編集可能な表現は YAML のままにするガイド。
tags:
  - docs
status: new
---

TOML・JSON・CSV/TSV・INI の読み書き — ハブは YAML。

## ハブ・スポークモデル

pyrs-yaml は複数の設定形式に対応しますが、**編集可能なのは YAML のみ**です:
ラウンドトリップ編集（コメント・アンカー・インプレースsplice）は YAML 専用で、
交換形式は入出力の変換を担います。

```text
load_toml / load_ini / load_csv / JSON テキスト ──▶ 値と YAML ──▶ parse() / edit() / dump
to_toml  ◀── YAML テキスト ◀──────────────────────────────┘
```

## JSON: もともとネイティブ

YAML 1.2 は JSON の上位互集合なので、すべての JSON ドキュメントは YAML を
受け付ける場所ならどこでもそのまま読み込めます。専用 API は不要です:

```python title="JSON 入力"
import pyrs_yaml

data = pyrs_yaml.safe_load('{"a": [1, 2], "b": true}')
# {'a': [1, 2], 'b': True}
```

専用の `json` スキーマ（[カスタムスキーマ](custom-schema.md) 参照）は
スカラー解決を JSON 互換の規則に限定し、`from_json` と CLI の `to-json` で
明示的変換ができます。

### 行区切りの JSON: `load_json_lines` { #json-lines }

`.jsonl` / NDJSON ファイルは 1 つの JSON ドキュメントではないため、ドキュメントを受け取る
どの API もそれを読めません — 2 レコードのファイルに対する `load_json` は 2 行目を末尾の
余分な文字として拒否します。読める経路が `load_json_lines` で、`JsonLines` イテレータを
返して `__next__` ごとに 1 ドキュメントだけ解決するので、同時にメモリにある行は 1 行だけです:

```python title="JSON Lines"
import pyrs_yaml

records = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n')
next(records)  # {'a': 1}
list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n'))
# [{'a': 1}, {'b': 2}]
```

各値は `load_json` がその行に対して返すものそのままです。そしてストリームはエンジンの
契約を保ちます — フォーマットが定義していない行は `YamlParseError` を投げ、入力全体に
対するその行の位置を名乗り、カーソルは動きません。つまり再び尋ねれば、次のレコードでは
なく同じレコードが報告されます。

```python title="拒否された行が伝える内容"
list(pyrs_yaml.load_json_lines('{"a": 1}\n\n'))
# pyrs_yaml.YamlParseError: a blank line carries no document in
# a line-delimited JSON stream at line 2 column 1

next(pyrs_yaml.load_json_lines("// note\n"))
# pyrs_yaml.YamlParseError: expected a JSON value at line 1 column 1

next(pyrs_yaml.load_json_lines('{"a": 1,\n'))
# pyrs_yaml.YamlParseError: expected a quoted object key at line 1 column 9
```

空行は、どこにある場合でも拒否されます — ファイルの末尾に余分に付く 1 行も含みます。
`{"a": 1}\n\n` に `[]` で答えるストリームは、作者がどの行を落としたかったのかを推測する
ことになるからです。1 行に 1 つの完全な値があることが必要であり、それで足ります —
区切りなし、末尾カンマなし、1 行 1 ドキュメント。

## TOML

JSON 変換ファミリーと同型の 3 関数:

```python title="TOML の入出力"
import pyrs_yaml

# TOML テキスト -> Python 値（中間ドキュメントなしの高速パス）
config = pyrs_yaml.load_toml('s = "true"\nn = 42\n')
# {'s': 'true', 'n': 42}   <- TOML 文字列は再解決されない: "true" は文字列のまま

# TOML テキスト -> YAML テキスト（以降は通常の編集が可能）
yaml_text = pyrs_yaml.from_toml('title = "app"\nport = 8080\n')
# 'title: "app"\nport: 8080\n'

# YAML テキスト -> TOML テキスト
toml_text = pyrs_yaml.to_toml("name: app\ncount: 3\nnested:\n  a: 1\n  b: two\n")
# 'name = "app"\ncount = 3\nnested = { a = 1, b = "two" }\n'
```

!!! note "日付と時刻"

    TOML の datetime は内蔵 `!!timestamp` プラグイン経由で本物の
    `datetime.datetime` として届きます:

    ```python
    pyrs_yaml.load_toml("when = 2026-01-02T03:04:05Z\n")
    # {'when': datetime.datetime(2026, 1, 2, 3, 4, 5, tzinfo=datetime.timezone.utc)}
    ```

### `to_toml` が拒否するもの

TOML で表現できない YAML 構造は、黙ってデータを落とす代わりに安定した
メッセージの `ValueError` になります:

- null 値（TOML に null は存在しない）
- 非テーブルのドキュメント（ルートがスカラーや配列）
- アンカー / エイリアス、および `!!timestamp` 以外のタグ
- 非スカラーのマップキー

## CSV / TSV

文書ではなく表です: ヘッダ行が列名を示し、各データ行がマッピングになります。
セルは YAML コアスキーマで型付けされ、`42` は整数、`true` は真偽値になります。
ただし運ばれるのは常にセルの**原文**なので、CSV → YAML → CSV の往復は各セルの
原文を保ちます。バイト単位の一致は**正規拼写の部分集合**でのみ成り立ちます
（下の動作説明を参照）: 行全体が空のレコードは再読み込みでスキップされるため、
一度のテキスト等式は全域の契約ではなく、パイプラインは一回の正規化の後に
定点に収束します:

```python title="CSV 入力"
import pyrs_yaml

table = pyrs_yaml.load_csv("name,port\nweb-1,8080\n")
# [{'name': 'web-1', 'port': 8080}]

yaml_text = pyrs_yaml.from_csv("name,port\nweb-1,8080\n")
# - name: web-1\n  port: 8080\n
```

動作の要点:

- 区切り文字は既定で `,`、TSV は `\t`。`;` と `|` も受け付けます（Python 側では
  `delimiter=`、`pyq` では `--input csv|tsv`）;
- クォートは RFC 4180 に従います — クォート内のフィールドは区切り文字や改行を
  含み、`""` は 1 つのクォート;
- 先頭の UTF-8 BOM は取り除かれ、CRLF と LF のどちらも受け付けます;
- 空セルは null。先頭ゼロのあるセルは綴じを保ち（`007` は `007` のまま）整数に解決;
- エンジン自身の往復は**正規拼写の部分集合でのみ**バイト単位で一致します——CRLF ファイルは
  入力から読み取った改行で書き戻され、先頭の BOM は比較前に剥がされます。YAML の
  **テキスト**を経由すると三つ正規化されます——CRLF は LF になり、BOM は剥がれて
  書き戻されず、空セルと `null` と書かれたセルは同じ文書になります
  （YAML の null の書き方は一種類のため）。**行全体**が空のレコードは再読み込みで
  スキップされるため、一度のテキスト等式は全域の契約ではなく、パイプラインは
  一回の正規化の後に定点に収束します;
- 引用符はここでは構文であり型の宣言ではありません。`"true"` と書かれたセルは真偽値と
  推論されるため、引用符はテキスト経由では保持されません。すべてのセルを文字列に保つには
  `--no-infer`（または `infer=False`）を使ってください。数字や日付に見える文字列も同様です;
- ヘッダと列数が違う行、同じ列名が重複するヘッダは、**位置を添えて拒否**され、
  黙って埋めたり直したりはされません;
- TSV はタブ区切りにすれば同じエンジンであり、別形式ではありません。

書き出しも同じ向きに動き、CSV が持てないものは拒否します — セル内の入れ子
マッピングに CSV での書き方はありません:

```python title="YAML から CSV へ"
import pyrs_yaml

csv_text = pyrs_yaml.to_csv("- name: web-1\n  port: 8080\n")
# name,port\nweb-1,8080\n
```

## XML

双方向です。XML から YAML へ変換し、`to_xml` で編集済みハブを書き戻せます。
要素、属性、コメント、 processing instruction、文字データは保持され、XML 宣言、BOM、
CDATA の区切り、実体の綴り、自己閉じ形、属性の引用符スタイル、属性間の空白は正規化されます。
したがって約束は木レベルの定点であり、バイト単位の一致ではありません。

```python title="XML 入力"
import pyrs_yaml

values = pyrs_yaml.load_xml('<root id="7"><name>Ada</name></root>')
# {'root': {'+@id': '7', 'name': 'Ada'}}

yaml_text = pyrs_yaml.from_xml("<root><item>a</item><item>b</item></root>")
# root:\n  item:\n    - a\n    - b\n

xml_text = pyrs_yaml.to_xml(yaml_text)
# <root><item>a</item><item>b</item></root>
```

動作の注意点:

- 予約キーは `+` 接頭辞を持ちます: `+@attr`、`+content`、コメントは `+c_<n>`、
  processing instruction は `+p_<n>`。属性のないテキストだけの要素は裸のスカラーのままです。
- `007`、`true`、`null` のような文字データは文字列のままなので、YAML ハブを渡っても
  型が黙って変わりません。
- DTD、`<!ENTITY`、宣言のない `&name;` は安定した `E-XML-*` コードで拒否されます。
  実体展開も外部参照もありません。
- `comments=False` / `pi=False`（CLI では `--no-comments` / `--no-pi`）で該当部分を
  捨てられます。
- CLI は `pyq from-xml` で読み、`pyq to-xml` でハブを書き戻します。
- 書き込めない形状は `xml-serialize-error` の `E-XML-015`..`E-XML-018` で拒否され、
  読み取り拒否は従来どおり `xml-parse-error` です。
- 往復は木レベル（`R(W(t)) == C(t)`、N1–N8）とテキストレベルの定点
  （`W(R(W(R(x)))) == W(R(x))`）であり、バイト単位ではありません。

## INI

INI は双方向になりました。`pyrs-ini` が `ini_to_node` エンジンで読み、
`to_ini(yaml)`（CLI は `pyq to-ini`）で YAML ハブを決定的な正規表記に書き戻します。
INI には正式な文法がないため、この表記は標準ではなく慣例です:

```python title="INI 入力"
import pyrs_yaml

config = pyrs_yaml.load_ini("[server]\nHost = 127.0.0.1\nPort = 8080\n")
# {'server': {'Host': '127.0.0.1', 'Port': '8080'}}
```

```python title="YAML ハブから INI へ"
import pyrs_yaml

yaml_text = "server:\n  Host: 127.0.0.1\n  Port: '8080'\n"
ini_text = pyrs_yaml.to_ini(yaml_text)
# '[server]\nHost = 127.0.0.1\nPort = 8080\n'
```

挙動のメモ:

- キーの大文字小文字は保持されます（`host` ではなく `Host`）; 読み取りでは
  セクション、`;`/`#` コメント、複数行値は厳格モードの
  `configparser.RawConfigParser` の意味論に従います — 重複キーやセクションヘッダー
  欠落は `ValueError` を送出;
- すべての値は文字列です。型が必要なら自前で変換するか、YAML 経由で;
- CLI は `pyq from-ini` で読み、`pyq to-ini` でハブを書き戻します;
- 書き込めない形状（非マッピングのルート、シーケンス、改行を含むキーや値）は
  `ini-serialize-error` の `E-INI-001`..`E-INI-004` で拒否されます;
- バイト単位の往復は明示的に**約束しません**: 行全体の `;` コメント、`=` と `:` の
  選択と任意の周辺空白、インデントされた継続行、空の値と末尾空白、CRLF 行末、
  `[DEFAULT]` セクション、reader のバージョンに依存する行末コメントはすべて同じ木に
  正規化され、writer は元のバイトを復元できません。UTF-8 BOM と引用符で囲まれた値は
  反例ではありません — BOM は受付域の外で、引用符はデータです;
- 往復は木レベル（`R(W(t)) == C_R(t)`、閉じた N1–N6）とテキストレベルの定点
  （`W(R(W(R(x)))) == W(R(x))`）であり、バイト単位ではありません。インデントされた
  継続行（規則 A3）は閉じた域の外です — 標準ライブラリの reader は受け付けますが、
  writer が使う Rust の `ini_to_node` reader は受け付けません;
- `[DEFAULT]` セクションがある場合、Python の `load_ini` は継承されたキーを各セクション
  に追加して読み戻します。これは Python 側の C1 約束では**ありません**: C1 は継承を
  行わない Rust の `ini_to_node` 木に対して定義されます。

```python title="INI から YAML へ"
import pyrs_yaml

yaml_text = pyrs_yaml.safe_dump(pyrs_yaml.load_ini("[s]\nport = 8080\n"))
# s:\n  port: '8080'\n
```

## 関連

- [カスタムスキーマ](custom-schema.md) — `json` スカラー解決スキーマ
- [コマンドラインインターフェース](cli.md) — `to-json` / `from-json` / `to-csv` / `from-csv`
- [ラウンドトリップ保持](round-trip.md) — YAML が編集ハブである理由
