---
title: アーキテクチャ
lang: ja-JP
description: pyrs-yaml の 12 クレートから成るワークスペース、4 つの依存レイヤー、YAML ハブを中心とする 6 つのエンジン、そして記述の陳腐化を防ぐゲート。
tags:
  - docs
status: new
---

<!-- workspace-crates: pyrs-ast, pyrs-event, pyrs-schema, pyrs-csv, pyrs-ini, pyrs-xml, pyrs-json, pyrs-toml, pyrs-yaml-core, pyrs-yaml, pyrs-yaml-cli, pyrs-direct-gate -->

## アーキテクチャ

pyrs-yaml は PyO3 バインディングと `pyq` CLI を備えた純 Rust のエンジン群です。YAML が唯一
編集可能なハブであり、他のフォーマットはすべてテキストをハブへ投影し、また戻す交換用の
スポークです。ワークスペースは 4 つのレイヤーに分かれた 12 クレートで構成され、依存は
下方向だけを指します。

### 4 つのレイヤー

- **L0 — 語彙。** `pyrs-ast` がノードモデルと共通エラーを所有し、`pyrs-schema` がエンジンに
  依存しないスカラー規則を所有します。
- **L1 — イベント。** `pyrs-event` が、生産者が発行しビルダーが読み取るイベント語彙を定義します。
- **L2 — エンジン。** `pyrs-yaml-core` が YAML ハブであり、`pyrs-json`、`pyrs-toml`、
  `pyrs-csv`、`pyrs-ini`、`pyrs-xml` が交換用スポークです。
- **L3 — 周縁。** `pyrs-yaml` が Python バインディング、`pyrs-yaml-cli` が `pyq` コマンドです。

ここで重要なのは方向だけです。あるレイヤーは下のレイヤーを使ってもよく、逆は決してありません。
したがって依存グラフは非循環です。個々の依存辺は
`scripts/check_rust_python_decoupling.py` がマニフェストから導出します。下の図は読者向けの
投影であり、ゲートの入力ではありません。

```mermaid title="4 つのレイヤー、単一の方向"
graph TB
    L3["L3 · 周縁 — pyrs-yaml, pyrs-yaml-cli"]
    L2["L2 · エンジン — pyrs-yaml-core, pyrs-json, pyrs-toml, pyrs-csv, pyrs-ini, pyrs-xml"]
    L1["L1 · イベント — pyrs-event"]
    L0["L0 · 語彙 — pyrs-ast, pyrs-schema, pyrs-direct-gate"]
    L3 --> L2
    L2 --> L1
    L1 --> L0
```

## ワークスペース構造

ルートの `Cargo.toml` が宣言する 12 のメンバーをレイヤー別に示します。

| クレート | レイヤー | 責務 |
|:--|:--|:--|
| `pyrs-ast` | L0 | `CustomNode`、`NodeMap` と共通エラー。AST はここで定義される |
| `pyrs-schema` | L0 | エンジンに依存しないスカラー解決規則 |
| `pyrs-direct-gate` | L0 | YAML 直接読み込みの適格判定。エンジンから分離してコード生成を安定化 |
| `pyrs-event` | L1 | イベント語彙。AST のスカラースタイルとタグを再利用する |
| `pyrs-yaml-core` | L2 | YAML ハブ：パーサー、往復シリアライザー、注釈保持編集、スプライス |
| `pyrs-json` | L2 | JSON、JSONC、JSON5。ツリー不要のイベント生産者を備える |
| `pyrs-toml` | L2 | TOML。ツリー不要のイベント生産者を備える |
| `pyrs-csv` | L2 | ネイティブな CSV と TSV |
| `pyrs-ini` | L2 | INI の読み書き |
| `pyrs-xml` | L2 | 双方向の XML |
| `pyrs-yaml` | L3 | PyO3 バインディング。`cdylib` と `lib` の両方をビルドする |
| `pyrs-yaml-cli` | L3 | `pyq` コマンド。エンジンへ直接リンクする |

上の `workspace-crates:` マーカーが機械的に検証される宣言です。アーキテクチャ鮮度ゲートは
この集合とマニフェストを比較し、すべてのクレート名が本ページの本文に現れることを要求します。
表と図は同じ集合の読者向け投影であり、片方だけを編集することこそがゲートの拒否する
ドリフトです。

## 共有語彙

AST は `pyrs-ast` で定義され、それ以外の場所にはありません。`CustomNode`、`NodeMap`、
共通エラー型はすべてこのクレートにあり、YAML コアは second AST を持ちません。
`crates/pyrs-yaml-core/src/lib.rs:37` では単に
`pub use pyrs_ast::{ast, error};` で再エクスポートしているだけです。したがってノードモデルの
変更は `pyrs-ast` から始まります。

`pyrs-schema` はパーサーやエンジンを読み込まずにスカラー解決規則を保持するため、
単独で再利用できます。`pyrs-event` はイベント語彙を定義し、AST の `ScalarStyle` と `Tag` を
再利用します。これによってイベント生産者とノードビルダーがスカラーの意味について
同じ判断をできます。

## 6 つのエンジン、1 つのハブ

| エンジン | クレート | フォーマット | 役割 |
|:--|:--|:--|:--|
| YAML | `pyrs-yaml-core` | YAML | 編集可能なハブ。完全な往復と編集 |
| JSON | `pyrs-json` | JSON、JSONC、JSON5 | ツリー不要のイベント生産者を備えた交換スポーク |
| TOML | `pyrs-toml` | TOML | ツリー不要のイベント生産者を備えた交換スポーク |
| CSV | `pyrs-csv` | CSV、TSV | ネイティブな交換スポーク |
| INI | `pyrs-ini` | INI | 双方向の交換スポーク |
| XML | `pyrs-xml` | XML | 双方向の交換スポーク |

ハブはパーサー、往復シリアライザー、注釈を保持する編集プリミティブ、そしてスプライスによる
テキスト組立を所有します。メモリマップ読み取り経路はオプションの機能であり、既定では
ありません。国際化メッセージと実行時スキーマ経路は `std` のみです。CSV と TSV は
各エンジンでネイティブに扱われ、INI と XML は共有 AST 上の双方向の交換スポークであり、
JSON と TOML のエンジンはツリーを構築せずにイベントを発行する生産者も公開しています。

```mermaid title="1 つの編集可能なハブ、5 つの交換スポーク"
graph LR
    JSON["pyrs-json<br/>JSON / JSONC / JSON5"] --> HUB["pyrs-yaml-core<br/>YAML ハブ"]
    TOML["pyrs-toml<br/>TOML"] --> HUB
    CSV["pyrs-csv<br/>CSV / TSV"] --> HUB
    INI["pyrs-ini<br/>INI、双方向"] --> HUB
    XML["pyrs-xml<br/>XML、双方向"] --> HUB
    HUB --> BIND["pyrs-yaml<br/>Python API"]
    HUB --> CLI["pyrs-yaml-cli<br/>pyq"]
```

値は常に往復します。再現できないのは特定の TOML 固有の書式だけです。詳細と固定された
テスト名はこのページではなく `docs/dev/boundaries.md` にあります。

## 依存方向

不変条件は L3 → L2 → L1 → L0 であり、逆向きの循環はありません。Rust と Python の分離は
主張ではなく測定です。`scripts/check_rust_python_decoupling.py` がマニフェストから
Python ランタイム・クレートを導出し、prek フックと CI がその結果を強制します。
`no_std` の member 集合も同じ方法で導出されます。クレートは自分のクレートルートで
`#![no_std]` を宣言することで加わり、`tests/test_no_std_gate.py` と `AGENTS.md` が
検査します。このページでは `no_std` クレートの一覧をあえて手書きしません。
二つ目の一覧は、二つ目に陳腐化しうるものだからです。

## テキストからオブジェクトへ、そして戻る

往復ルートはドキュメントのグラフを保持します。解析は `pyrs-ast::CustomNode` を書き、
イベントは `pyrs-event` が命名し、スカラーの型は `pyrs-schema` が決定します。

```mermaid title="解析フロー"
graph TD
    A["YAML テキスト"] --> B["生テキストからコメントとアンカーを走査"]
    B --> C["granit-parser → イベント"]
    C --> D["pyrs-event イベント語彙"]
    D --> E["pyrs-ast::CustomNode を構築"]
    E --> F["pyrs-schema がスカラー型を解決"]
    F --> G["必要ならマージキーを解決"]
    G --> H["往復可能なドキュメント"]
```

シリアライズは同じノードモデルをたどります。

```mermaid title="シリアライズ フロー"
graph TD
    A["pyrs-ast::CustomNode"] --> B["アンカーとタグを書き出す"]
    B --> C["キーと値を書き出す"]
    C --> D["行内コメントを書き出す"]
    D --> E["子ノードを再帰的に処理"]
    E --> F["YAML テキスト"]
```

Python オブジェクト経路は異なります。`safe_load` は各エイリアスを通常の Python オブジェクトに
展開し、`safe_dump` は `CustomNode` ではなく Python オブジェクトグラフをたどるため、
どちらもアンカー、エイリアス、コメントのスロットを保持しません。往復ルート
（`parse(...).to_yaml()`）はこれらを保持します。両方の振る舞いは
`docs/dev/boundaries.md` に固定されており、どちらかを変更する前に読むべき場所です。

## Python バインディングと CLI

`pyrs-yaml` はバインディング用クレートです。wheel 向けの `cdylib` と、他の Rust 利用者向けの
`lib` ターゲットを持ち、PyO3 型は `INPUT_TYPE`/`OUTPUT_TYPE` を実装し、シグネチャの型は
二重引用符で記述します。負荷の大きい純 Rust 処理——解析、編集、AST シリアライズ——は
`py.detach` 内で実行し、Python オブジェクトの走査が支配的な処理はインラインのままです。
`numpy` Cargo フィーチャーがゲートするのは ndarray の*経路*であり、依存関係ではありません。
このクレートは Rust テスト層を持たず、`[lib] test = false` を宣言しています。

`pyrs-yaml-cli` は `pyq` です。バインディングではなくエンジンに直接依存するため、
CLI の編集が Python 拡張の再ビルドを強制することはありません。

## パフォーマンスと境界

計算量に関する主張は測定値ではなくアルゴリズムの性質です。

| 操作 | 計算量 | 備考 |
|:--|:--|:--|
| 解析 | O(n) | YAML イベントを 1 パスで処理 |
| シリアライズ | O(n) | ノードツリーを 1 パスで処理 |
| 往復 | O(n) | 解析とシリアライズ |
| マージ解決 | O(n × m) | n はドキュメント数、m はドキュメントごとのマージ数 |
| コメント抽出 | O(n) | 生テキストを 1 パスで処理 |

すべての数値には対応するコマンドがあるため、ここでは繰り返しません。依存クロージャの
計数とインクリメンタル・コンパイルのプローブは `docs/dev/boundaries.md` の
"What the split actually buys, counted" に、テスト層の比較は同じファイルの
"The Rust test tier against the Python runtime" にあります。古い読み値を引用するのではなく、
その節の `cargo tree` とウォームアップ済みの `cargo check` コマンドで再測定してください。
命令数フロアは `docs/dev/perf.md` と `.ci/ir-baseline.json` にあり、固定ツールチェーンで
`python scripts/ir_gate.py` が強制します。

| 主張 | 真実の情報源 | コマンド |
|:--|:--|:--|
| クレートごとの依存クロージャ | `docs/dev/boundaries.md` の "What the split actually buys, counted" | `cargo tree -p <crate> -e normal --prefix none` |
| インクリメンタル再検査のコスト | 同じ節 | `cargo check --workspace` をウォームアップし、コメント行を 1 行追加して `Checking` 単位を数える |
| Rust テストと Python ランタイム | `docs/dev/boundaries.md` の "The Rust test tier against the Python runtime" | `cargo test --workspace --no-run` の後、PE インポートテーブルを読む |
| 命令数フロア | `docs/dev/perf.md` と `.ci/ir-baseline.json` | 固定ツールチェーンで `python scripts/ir_gate.py` |

## 主張の根拠

| 主張 | 真実の情報源 | ゲート |
|:--|:--|:--|
| 11 のワークスペース・クレート | ルートの `Cargo.toml` | `scripts/check_architecture_freshness.py` |
| `no_std` の member | 各クレートルートの `#![no_std]` 宣言 | `tests/test_no_std_gate.py` と `AGENTS.md` |
| フォーマット族 | `scripts/quality_matrix.py` の `FORMAT_ROWS` | `scripts/check_doc_freshness.py` |
| Rust/Python の分離 | 各クレートの `Cargo.toml` | `scripts/check_rust_python_decoupling.py` |
| エンジンの境界 | characterization テスト | `docs/dev/boundaries.md` と pytest |
| Ir 命令数フロア | `.ci/ir-baseline.json` | `scripts/ir_gate.py` |
