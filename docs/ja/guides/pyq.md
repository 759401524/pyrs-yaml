---
title: pyq - Rust ネイティブ CLI
lang: ja-JP
description: pyrs-yaml-core ベースの jq/yq スタイル Rust CLI。YAML・JSON・TOML・INI・CSV/TSV・双方向 XML を実行時 Python なしで処理。
tags:
  - docs
status: new
---

`pyq` は Rust ネイティブのコマンドラインツールです。`pyrs-yaml-core` を
jq/yq スタイルのインターフェースに直結し、実行時に Python を必要としません。
Python 版の [pyrs-yaml CLI](cli.md) と補完関係にあり、両者は同じコアと
終了コード・エラーメッセージの仕様を共有します。

## インストール

```bash
cargo install --path crates/pyrs-yaml-cli   # ソースツリーから
# もしくはリポジトリ内でビルド：
cargo build -p pyrs-yaml-cli --release      # -> target/release/pyq
```

## クエリ（jq スタイル）

```bash
# JSONPath-lite：ドットキー、[n]、[-n]（Python 式負インデックス）、['key']、[*]
# 先頭のドットは省略可、`.` 単体はドキュメント全体
$ pyq get '.servers[-1].host' inventory.yaml
web-3

# ワイルドカードは全マッチに展開され jq のようにストリーム出力：
# マッチごとに YAML ドキュメント（--json では 1 行 1 値）
$ pyq get '.servers[*].port' --json inventory.yaml
8080
8081

# ファイルが `-` または省略時は stdin、--raw で素のスカラー
$ cat services.yaml | pyq get --raw .db.pool.size
20

# JSON 出力（キー順序保持）
$ pyq get '.servers' --json services.yaml
[ { "host": "web-1", "port": 8080 }, ... ]
```

## 絞り込み動詞（jq スタイルの後処理）

式言語ではなく構造化フラグ——コマンドラインの順序に関係なく、
マッチ列に固定パイプライン `select -> sort -> unique -> slice`、最後に `join` を適用。

```bash
pyq get '.servers[*]' --select 'port >= 1000' services.yaml
pyq get '.servers[*]' --sort-by host --desc services.yaml
pyq get '.tags[*]' --unique --skip 2 --take 5 blob.yaml
pyq get '.hosts[*]' --join ',' --raw inventory.yaml   # 1 行のむき出しテキスト
```

| フラグ | jq 対応 | 備考 |
|--------|---------|------|
| `--select 'PATH OP LITERAL'` | `select(.PATH OP LITERAL)` | OP は `== != > >= < <=`。リテラルは YAML。パス欠損・型不一致は false（jq の全順序なし） |
| `--sort-by PATH` / `--desc` | `sort_by(.PATH)` | 安定ソート。キー欠損は最後 |
| `--unique` | `unique` | ソート後の重複排除、jq と同じ |
| `--first` / `--last` | `.[0]` / `.[-1]` | 排他 |
| `--skip N` / `--take N` | `.[N:][…]` | 列スライス |
| `--join SEP` | `join(SEP)` | 全スカラー列のみ |

## 編集（yq スタイル）

```bash
# 値は YAML 式（JSON も可、YAML はその上位互集合）
pyq set '.db.pool.size' 50 services.yaml          # 編集後ドキュメントを表示
pyq set -i '.db.pool.size' 50 services.yaml       # ファイルをその場で書き換え
pyq set --create-missing '.a.b.c' 1 empty.yaml    # 中間マッピングを自動生成
pyq delete '.legacy_field' -i config.yaml
pyq sort-keys '$' -i config.yaml                  # マッピング 1 階層をキー順に
```

すべての編集は共有 splice エンジンを経由します：レイアウトが条件を満たせば、
触れていない行（コメント・空行・不規則な空白）は 1 バイトも変わりません。

編集後の出力は `fmt` と同じラウンドトリップ・シリアライザを経由します：
コメント・アンカー・キー順序は保持され、注入した値は自身の表記スタイルを
保ちます（`[1, two]` はフローのまま、`"true"` はクォート文字列のまま）。

## 変換

```bash
pyq fmt k8s.yaml                 # コメント保持の正規化
pyq fmt --explicit-start cfg.yaml
pyq fmt --indent 4 --width 0 cfg.yaml   # ブロックインデント 4、スカラー折り返しなし
pyq fmt --sort-keys cfg.yaml     # 全ての mapping をキー順に（ドキュメント全体）
pyq fmt --indent 4 -i cfg.yaml   # ファイルをその場で書き換え
pyq to-json config.yaml          # YAML -> JSON（キー順序保持）
pyq to-json --jsonc config.yaml  # AST に載ったコメントをそのまま再出力
pyq to-json --json5 config.yaml  # JSON5 表記（'x'、.5、+7、Infinity）
pyq to-toml compose.yaml
pyq from-toml Cargo.toml         # TOML -> YAML
pyq from-json package.json       # JSON -> YAML
pyq from-json --duplicate-keys first_wins package.json # 重複キーは最初の値を保持
pyq from-json --duplicate-keys error config.json       # 重複キーを拒否: stderr + 終了コード 1
pyq from-json --jsonc --duplicate-keys error app.jsonc # JSONC でも同じポリシー
pyq to-json --input jsonc --duplicate-keys error config.jsonc # --input 経路でも同じポリシー
pyq get '.a' --input json5 --duplicate-keys first_wins data.json5 # load_json5(first_wins) と一致
pyq validate --input jsonc --duplicate-keys error config.jsonc # 検査のみ、出力なし
pyq to-json --input json --duplicate-keys error config.json # JSON ファミリも同じ 4 ポリシー
pyq validate --input json config.json       # JSONC/JSON5 と同じエンジンで構文検査
pyq from-ini settings.ini        # INI -> YAML（値はすべて文字列）
pyq to-ini config.yaml           # YAML ハブ -> INI（正規化された単一の表記）
pyq from-csv table.csv           # CSV -> YAML（ヘッダ行が各行のキーになる）
pyq to-csv config.yaml           # YAML -> CSV
pyq from-csv --input tsv rows.tsv # TSV: 同じエンジン、タブ区切り
pyq from-xml document.xml       # XML -> YAML
pyq to-xml document.yaml        # YAML ハブ -> XML（正規化された単行表記）
pyq validate k8s.yaml            # 構文チェック: 成功なら `ok` を出力、解析エラーは終了コード 1
pyq frontmatter README.md --body-out body.md # Markdown フロントマター分割
```

上の表にある `validate` は構文チェックのみです。成功すると `ok` を出力して終了コード `0`、
失敗すると解析エラーを stderr に出して終了コード `1` になります。JSON Schema による検証は
Python 版 CLI の動詞です: `pyrs-yaml validate --schema <schema.json>` を実行してください。

`from-json --duplicate-keys` は解析時に重複したメンバー名をどう扱うかを選びます:
`as_is`（既定、最後の値を最初の位置に保持）、`last_wins`（同じ意味の明示指定）、
`first_wins`（最初の値と位置を保持）、`error`（文書全体を拒否し、キー・パス・
0 起点の位置を stderr に出して終了コード `1`）。`--jsonc` / `--json5` や `--json` と
組み合わせられます。ポリシーは解析時に適用されるため、再シリアライズした JSON にも
選ばれた値が反映されます。4 つの綴りは Python API `load_json*` の `duplicate_keys`
引数と同一です。

共有の `--input` オプション経由で読み込むコマンド（`get`、`diff`、`merge`、
`to-json`、`to-toml`、`validate`）も同じフラグを受け付け、4 つの値と既定値
`as_is` は同一です。対象は**JSON ファミリ全体**です: `--input json|jsonc|json5`、
`--input auto` が見つけた `.json*` ファイル、そして `--input json` を明示した
stdin です。重複キーは既定で最後の値が勝ちます。`error` はキー・JSONPath・
0 起点の位置を含む `pyq: JSON parse error:` で拒否します（終了コード `1`、
stdout 空）。`--schema` は JSON ファミリでは効果がなく、数値はソースの綴りを
保持します。他の形式と `to-csv` は影響を受けず、`--input` を明示しない stdin は
引き続き YAML エンジンに流れます。

入力形式は拡張子で判定（`.json`・`.jsonc`・`.json5`・`.toml`・`.ini`・`.csv`・`.tsv`）され、
`--input yaml|json|jsonc|json5|toml|ini|csv|tsv` で上書きできます。JSON ファミリは
ネイティブの `pyrs-json` リーダーを使い、`--input json` は厳密な RFC 8259 です:
16/8 進数、`.5`、末尾カンマ、引用符なしキー、コメントは拒否されます（必要なら
`--input json5` を使ってください）。JSONC/JSON5 のコメントは AST に載るため、
`pyq to-json --input jsonc --jsonc` でコメント保持の往復が可能です。`--all-docs` では
JSON を単一文書として読み（`to-json -A` は 1 要素の配列で包む）、YAML の `---`
区切りは明示的に拒否します。`validate --input json` も同じ経路を通ります。

## 比較とマージ

```bash
pyq diff base.yaml head.yaml           # 意味的比較：一致 0、差異 1
pyq merge base.yaml overrides.yaml     # ディープマージ、右優先（yq `*+` 同型）
pyq merge a.yaml b.yaml --replace-arrays
```

`diff` は解決後の値・構造・タグを比較します——コメント、引用指定、
レイアウトは整形ノイズとして一切現れません。差異は
`- .keep: x` / `+ .c: 4` / `~ .b: 2 -> 3` 形式で出力。`merge` は mapping を
再帰的に合体し、sequence は末尾に追加（`--replace-arrays` で丸ごと置換）、
ラウンドトリップ YAML で出力します。

## 終了コード

- `0` 成功；
- `1`：パス未検出・解析失敗・TOML で表現不能な構造（null 値、テーブル
  以外ルート）では stderr に `pyq: <メッセージ>` — Python API と同じ
  安定メッセージ。

## シェル補完

```bash
pyq completion bash > /etc/bash_completion.d/pyq   # bash
pyq completion zsh  > "${functions[@]:0:1}/_pyq"   # zsh
pyq completion fish | source                        # fish
pyq completion powershell > pyq.ps1                 # PowerShell
```

## jq / yq 互換シェル

先頭の引数が pyq 自身のサブコマンドではない argv は `jq` 1.8 か mikefarah `yq` v4 として読まれ、
等価なサブコマンドへ翻訳されます。両者のために書かれたスクリプトはこのバイナリでそのまま動きます。
方言は実行時の名前が決まるので、このバイナリを指す `jq` や `yq` のシンボリックリンクは置き換える
側と同じ振る舞いをします。`--as jq|yq` で明示することもできます。

| 受け入れる | 意味 |
|------------|------|
| `.a.b`、`.list[]`、`$.a`、`[0]` | 経路 → `pyq get`（yq の `[]` は pyq の `[*]`） |
| `.a.b = <リテラル>` | 代入 → `pyq set --create-missing` |
| `del(<経路>)` | 単一の経路 → `pyq delete` |
| `select(<相対経路 OP リテラル>)` | → `pyq get --select`、および末尾の `\| select` 1 本 |
| `jq -r`、`yq -r/--unwrapScalar` | スカラーを素の値で（yq では既定で有効） |
| `yq -i/--inplace` | ファイルをその場で更新 |
| `yq -N/--no-doc` | ストリームを `---` 区切りなしで出力（yq では既定で有効） |
| `-o json\|yaml`、`-p json\|yaml\|toml\|ini` | 出力・入力形式 |
| `-f PROG`、`--from-file F` | ファイルから式を読み、通常の式と同じく判別 |

実物と同じ文書を返せないものは、すべて**名前を挙げて拒否**し、終了コード 2 で stdout は空です。
黙って無視することはありません。拒否は少なくとも jq の `--arg`/`--argjson`、`-s`、`-c`、`-S`、
`--stream` と jq モードでのすべての編集式（pyq は YAML を書き jq は JSON を書く）、yq の `-n`、
`-e`、`-P`、`--expression`、`--split-exp`、`--front-matter`、`--xml-*`/`--lua-*`/`--csv-*`
の各群と文字列補間、
末尾の `select` 1 本以外のパイプ、シーケンスのスライス（`[a:b]` — 実物 2 つとも受け付けるが
この選択子は辿れない）、そしてすべての関数（`keys`、`length`、`map`、`to_entries`、
`env` など）です。

二つの形は実物と同じ答え方をします。文書にないパスは `null` を
出力して 0 で終わり、何も選ばれなかった `select` は何も出力せず 0 で終わる。
ネイティブの `pyq get` はこの両方を失敗として報告します。見た目の違いを一つ、
あえて残しています：引用符つきリテラルの代入（`yq '.a.b = "x"'`）は pyq が受け取った
綴りを保ち、yq v4 は素の形に書き直します。読み直した文書は同一です。

受け入れ表は手書きの期待値ではありません。
`crates/pyrs-yaml-cli/tests/dialect_vs_reference.rs` は `PATH` に本物の `jq` と `yq` があれば
それらを実行し、stdout を 1 バイトから比較します。そしてこのワークスペース内のファイルを
参照として受け付けません——自分自身の写しを比較対象にするプローブは何も証明しないからです。

## 対応範囲

| 機能 | pyq | pyrs-yaml CLI（Python） |
|------|-----|--------------------------|
| クエリ / set / delete / 整形 / 変換 | ✅ | ✅ |
| 動詞後処理（`select`/`sort`/`unique`/…） | ✅ | — |
| レイアウト保持編集（splice エンジン） | ✅ | ✅ |
| パス指定 sort-keys | ✅ | ✅ |
| マルチドキュメント照会（`-A`：get/fmt/to-json） | ✅ | ✅ |
| rename / move / frontmatter / `validate`（構文チェック） | ✅ | ✅ |
| マルチドキュメント編集（`-A` 全編集コマンド、`to-json -A`） | ✅ | ✅ |
| append / insert / diff / merge / to-csv / to-ini / to-xml / from-csv / from-ini / from-xml / completion | ✅ | — |
| JSON Schema 検証（`validate --schema`）、to-jsonc / from-jsonc / to-json5 / from-json5 / compliance | — | ✅ |

両者とも同一のコア plan/splice エンジンでレイアウト保持編集を行います。
ストリームでは `pyq -A` が一歩先を行く：ドキュメントごとに独立した splice
状態を持つため、触れていないドキュメントもすべての `---` 区切り行もバイト単位で
そのまま保たれ、レイアウトが異常なドキュメントだけ個別にフォールバックします
（`to-json -A` は JSON 配列を出力）。Python 版 CLI の残る優位点は CustomType
登録による検証で、これは Python 層の概念です。

## もう片方の CLI との違い

`pyrs-yaml` と `pyq` は 13 個の動詞——`fmt`、`get`、`set`、`delete`、`rename`、
`sort-keys`、`move`、`frontmatter`、`validate`、`to-json`、`from-json`、`to-toml`、
`from-toml`——を共有しますが、どちらももう片方の代わりにはなりません。両方を
スクリプトから使う前に知っておきたい違いが三つあります:

- **引数の順序。** Python 版 CLI はファイルを先に取ります。`pyq` はパスを先に、
  ファイルを最後に取ります:

    ```bash
    pyrs-yaml set config.yaml "$.port" 8080
    pyq set '.port' 8080 config.yaml
    ```

    同じ FILE と PATH の位置差は `get`、`delete`、`rename`、`sort-keys`、`move` にも
    当てはまります。
- **フラグ。** `--string`、`--on-duplicate` と `--format`/`-f`/`-o` は
  `pyrs-yaml` だけに存在します。`--raw`、`--json`、`--no-doc` と絞り込み動詞
  （`select`、`sort`、`unique`、…）は `pyq` だけです。両 CLI に
  `--duplicate-keys` はありますが、対象コマンドが異なります: `pyq` では
  `from-json --json|--jsonc|--json5` と `--input json|jsonc|json5` の読み込み経路
  （`get`、`diff`、`merge`、`to-json`、`to-toml`、`validate`）が
  `as_is`、`error`、`last_wins`、`first_wins`（既定 `as_is`）を受け付けます。
  Python CLI の `from-json*` コマンドにはこのフラグがありません。Python CLI で
  YAML を読むコマンドは YAML キーに対してこのフラグを使います。
- **パス構文。** `pyrs-yaml get` は深走査（`$..host`）を含む完全な JSONPath を
  評価します。`pyq get` は JSONPath-lite のセレクタを使い、同じ対象に絞り込み
  動詞で到達します。

## 関連

- [コマンドラインインターフェース](cli.md) — Python 版 `pyrs-yaml` コマンド
- [TOML・JSON・INI 形式](formats.md) — ライブラリ側の変換 API
- [インプレース編集](editing.md) — `pyq` が使うラウンドトリップモデル
