---
title: Node クラス
lang: ja-JP
description: Node クラスの API リファレンス。プロパティ、メソッド、期限切れノードの動作をカバーします。
tags:
  - docs
status: new
---

## Node クラス

`Node` クラスは、`YamlDocument` の AST への借用ビューを提供し、ツリーの走査、クエリ、および変更操作を可能にします。ノードは `doc.node()`、`doc.find("$.path")`、または `doc.walk()` で作成されます。

### 概要

```python
class Node:
    """A node in the YAML AST, backed by a YamlDocument and a path."""
```

各 `Node` は、親 `YamlDocument` への参照と、ドキュメントの AST 内のターゲットノードに移動するパス タプルを保持します。ノードは、ドキュメントが変更または解放されると期限切れになります。

### コンストラクタ

#### `Node.__init__()`

```python
Node.__init__(document: YamlDocument, path: tuple = ()) -> None
```

**Parameters:**

- `document` — 親 `YamlDocument`
- `path` — ターゲットノードに移動するパスセグメント（キー/インデックス）のタプル

### プロパティ

#### `value`

このノードのスカラー値を取得します。

```python
value -> Any | None
```

非スカラーノード（マッピング、シーケンス）の場合は `None` を返します。

取得に失敗すると例外が出ます。パスが存在しなければ `KeyError`、異なる二つの YAML キーが
同じ Python キーに畳まれる場合は `YamlTypeError` です（`to_dict()` が同じ地点で拒否します）。
後者の拒否はパスではなくドキュメントに属する性質なので、そのようなドキュメントではどのパス
でも `Node` の取得が例外を投げます。書き込みはこの取得を通りません。`set_value()` は AST を
直接たどるため、名前が重なるときはその名前に畳まれる最初のペアに反映されます。

#### `root_type`

このノードの型を取得します。

```python
root_type -> str
```

`"scalar"`、`"mapping"`、`"sequence"`、`"null"` のいずれかを返します。

エイリアスノードは**参照先**の型を報告し、自分専用の型名を決して返しません：
`defaults: &d\n  timeout: 30\nprod: *d\n` と `src: &s\n  - a\nref: *s\n` で実測すると、
`$.prod` と `$.ref` のノードは `"mapping"` と `"sequence"` と答え、`base: &x 1\nuse: *x\n` の
`$.use` にあるスカラーのエイリアスは `"scalar"` と答えます。

#### `_path`

このノードをドキュメントの AST 内に位置付けるパス タプルです。

```python
_path -> tuple
```

#### `path`

Get this node's path segments (tuple of keys and indices). The public accessor for logging, error messages, and re-finding a node after it becomes stale.

```python
path -> tuple
```

#### `children`

このノードの子ノードを取得します。

```python
children -> list[Node]
```

スカラー/Null ノードの場合は空のリストを返します。

#### `parent`

親 `Node` を取得します。ルートの場合は `None` を返します。

```python
parent -> Node | None
```

#### `comment`

このノードのコメントテキストを取得します。コメントがない場合は `None` を返します。

```python
comment -> str | None
```

#### `anchor`

このノードのアンカー名を取得します。アンカーがない場合は `None` を返します。

```python
anchor -> str | None
```

#### `tag`

このノードの YAML タグ文字列（例: `!!str`）を取得します。タグがない場合は `None` を返します。

```python
tag -> str | None
```

#### `scalar_style`

スカラー style を取得します（`"plain"`、`"single_quoted"`、`"double_quoted"`、`"literal"`、`"folded"`）。非スカラーノードは `None` を返します。

```python
scalar_style -> str | None
```

#### `flow_style`

flow style を取得します（`True` = flow `{}`/`[]`、`False` = block）。非コンテナノードは `None` を返します。

```python
flow_style -> bool | None
```

#### `chomping`

chomping 指示子を取得します（`"strip"`、`"clip"`、`"keep"`）。非スカラーノードは `None` を返します。

```python
chomping -> str | None
```

### メソッド

#### `find()`

JSONPath ライクなパスでノードを検索します。

```python
find(path: str) -> Node | list[Node]
```

**対応するパス構文:**

| Pattern | Description |
| --- | --- |
| `$.key` | ルートキー |
| `$.key.subkey` | ネストされたキー |
| `$.arr[0]` | シーケンスへのインデックス |
| `$.arr[*]` | シーケンス内のすべてのアイテム |
| `$..key` | 任意の深さでキーを検索 |
| `$..*` | すべての子孫ノード |

**戻り値:** 厳密なパスには単一の `Node`、ワイルドカード/深層検索クエリには `list[Node]`。

#### `find_first()`

Find the first matching node by JSONPath-like path. Always returns a single `Node` or `None` (never a list) — for wildcard paths (`[*]`), returns the first element.

```python
find_first(path: str) -> Node | None
```

#### `walk()`

すべての子孫ノードを走査します（深さ優先の先行順）。

```python
walk() -> Iterator[Node]
```

**生成:** ノード自体、次にすべての子孫を再帰的に生成します。

#### `filter()`

述語関数で子孫ノードをフィルタリングします。

```python
filter(predicate: Callable[[Node], bool]) -> list[Node]
```

**Parameters:**

- `predicate` — `Node` を受け取り `bool` を返す関数

**Example:**

```python
scalars = root.filter(lambda n: n.root_type == "scalar")
```

#### `set_value()`

このノードの値を置き換え、メタデータ（コメント、アンカー、タグ、スタイル）を保持します。

```python
set_value(value: Any, create_missing: bool = False) -> None
```

`create_missing=True` の場合、パスに沿った欠落している中間マッピングキーがネストされたマッピングとして作成されます。インデックスセグメントが欠落している場合は引き続きエラーになります。

実測した境界：

- `find()` が解決できなかったノード——`Node(invalid)` のオブジェクト——も引き続き書き込みます：
  `doc.node().find("$.zz").set_value(3)` は `zz: 3` を追加します。拒否されるのは書き込みではなく、
  その `value` を読むことです（`KeyError`）
- **エイリアス**ノードでもこの呼び出しは拒否ではなく、エイリアスをその場で書き換えます：
  `parse("base: &x 1\nuse: *x\n").node().find("$.use").set_value(42)` は
  `base: &x 1\nuse: 42\n` を出力します
- エイリアス**経由**の書き込みは拒否されます：`edit failed: cannot-edit-alias`
- 期限切れノードでは `RuntimeWarning` を発行し、
  `YamlDocumentError: document has been modified; re-find the node` を発生させます
- 書き手が知らない Python の値は編集エラーではなく `YamlTypeError`
  （`Unsupported Python type for YAML conversion`）です

#### `append()`

シーケンスノードに値を追加します。

```python
append(value: Any) -> None
```

#### `insert()`

シーケンスノードのインデックスに挿入します。

```python
insert(index: int, value: Any) -> None
```

#### `delete()`

このノードとそのコメントを削除します。その後、ノードは期限切れになります。

```python
delete(on_duplicate: str = "one") -> None
```

実測した拒否：ルートノードは `YamlEditError: edit failed: edit-error`、そのアンカーを
エイリアスがいまだ参照しているノードは `edit failed: anchor-is-referenced`、二つの組が
同じキーをつづる文書での `on_duplicate="error"` は `edit failed: duplicate-key-target` と
答えます。**エイリアス**の組の削除は拒否ではありません——
`defaults: &d\n  timeout: 30\nprod: *d\n` で `find("$.prod").delete()` は
`defaults: &d\n  timeout: 30\n` を残します。期限切れのノードは次のアクセスで
`YamlDocumentError` と答えますが、`is_valid()` は依然として `True` と答えます。

#### `rename()`

このノードのマッピングキーの名前を変更します。ノードはマッピングの値である必要があります。

```python
rename(new_key: str) -> None
```

実測した拒否：ルートは `YamlEditError: edit failed: cannot-rename-root`、キーを持たない
シーケンス要素は `edit failed: cannot-rename-complex-key`、マッピングがすでに持つ `new_key` は
`edit failed: rename-key-exists` と答えます。キーが複合ノードであるノードはエンジンにすら
届きません：`parse("? [1, 2]\n: value\n").node().children[0].rename("b")` は
`YamlEditError: ValueError: segment must be str or int` と答えます。同じキーへのリネームは
no-op で、エイリアスの組ではこの呼び出しは拒否せずキーをリネームします——
`defaults: &d\n  timeout: 30\nprod: *d\n` で `find("$.prod").rename("prod2")` は
`defaults: &d\n  timeout: 30\nprod2: *d\n` を残します。

#### `set_comment()`

このノードのコメントを設定（または置換）します。`standalone=True`（デフォルト）ではコメントがノードの上の独立した行に出力され、`standalone=False` ではノードの後ろにインラインで出力されます。

```python
set_comment(text: str, standalone: bool = True) -> None
```

#### `remove_comment()`

このノードのコメントを削除します。

```python
remove_comment() -> None
```

#### `set_anchor()`

このノードのアンカーを設定（または置換）します。

```python
set_anchor(name: str) -> None
```

現在のアンカーをエイリアスがいまだ指しているあいだは
`YamlEditError: edit failed: anchor-is-referenced` で拒否されます——`base: &x 1\nuse: *x\n` で
実測すると `find("$.base").set_anchor("renamed")` は失敗し、エイリアスを無くせば同じ呼び出しは
`base: &x 1\n` に対して `base: &renamed 1` を出力します。エイリアスノード自身では
`edit failed: cannot-edit-alias` と答えます。

#### `remove_anchor()`

このノードのアンカーを削除します。

```python
remove_anchor() -> None
```

`set_anchor()` と同じガードです：`base: &x 1\nuse: *x\n` で実測すると、
`find("$.base").remove_anchor()` は `YamlEditError: edit failed: anchor-is-referenced` と答えます。

#### `set_tag()`

このノードの YAML タグを設定（または置換）します。`"!custom"` はローカルタグ、`"!!int"` はプライマリ（`!!`）タグ、`"!<tag:yaml.org,2002:str>"` はバーベイタムタグになります。

```python
set_tag(tag: str) -> None
```

#### `remove_tag()`

このノードの YAML タグを削除します。

```python
remove_tag() -> None
```

#### `set_scalar_style()`

スカラー style を設定（または置換）します。非スカラーノードでは no-op。値: `"plain"`, `"single_quoted"`, `"double_quoted"`, `"literal"`, `"folded"`。

```python
set_scalar_style(style: str) -> None
```

#### `set_flow_style()`

flow style を設定（または置換）します。`True` は flow（`{}`/`[]`）、`False` は block。非コンテナノードでは no-op。

```python
set_flow_style(flow: bool) -> None
```

#### `set_chomping()`

chomping 指示子を設定（または置換）します。値: `"strip"`（`-`）, `"clip"`（デフォルト）, `"keep"`（`+`）。非スカラーノードでは no-op。

```python
set_chomping(chomp: str) -> None
```

#### `sort_keys()`

Sort the keys of this mapping node in place. No-op on non-mapping nodes.

```python
sort_keys() -> None
```

#### `move()`

Move this subtree to a new path in the same document (copies the subtree to `new_path`, then removes the source). `new_path` is an absolute JSONPath.

```python
move(new_path: str) -> None
```

実測した境界：行き先そのものは存在しなくても、その親が存在していればよい——
`src:\n  x: 1\n` で `find("$.src").move("$.nope")` は `nope:\n  x: 1\n` を残します——一方で、
中間キーが欠けた行き先は `YamlEditError: edit failed: missing-path:deep` と答えます。スカラーの
行き先を置き換えるのは動きます：`dst: 2` は `dst:\n  x: 1\n` になります。ルートの移動は
`edit failed: edit-error`、部分木を自分のパスへ移すのは文書を空にし（
`find("$.src").move("$.src")` は `{}\n` を残します）、参照中のエイリアスをまだ値に持つ行き先は
`edit failed: anchor-is-referenced` と答えます。

#### `to_yaml()`

このサブツリーを YAML 文字列にシリアライズします。

```python
to_yaml() -> str
```

#### `copy()`

このサブツリーをドキュメントから切り離された独立した Python 値（dict/list/scalar）として深くコピーします。`set_value()` で別の場所に貼り付ける際などに使えます。

```python
copy() -> Any
```

#### `is_valid()`

親ドキュメントがまだ有効かどうかを確認します。

```python
is_valid() -> bool
```

これはドキュメントについての問いであり、パスについての問いではありません。パスが
何も解決できないノード（キーが存在しない、二つの YAML キーが同じ Python 名に畳まれる、
後続の編集でノードが期限切れになった）も依然として有効なので、`is_valid()` で `value`
が応答するかどうかは判定できません。その信号は `__repr__` が伝えます。

#### `release()`

親ドキュメントへの参照を解放し、このノードを期限切れとしてマークします。

```python
release() -> None
```

`release()` を呼び出した後、このノードへのアクセスは `RuntimeWarning` を発行し、`YamlDocumentError` を発生させます。

### ダンダーメソッド

#### `__repr__()`

```python
__repr__() -> str
```

パスが解決できる場合は `Node(root_type=<type>, path=<path>)`、`release()` を呼び出した
後は `Node(released)`、解決できない場合は `Node(invalid)` を返します。後者は、ドキュメントが
変更されたか、パスが何も指していないか、値の取得が拒否された（`value` を参照）場合に現れます。

#### `__eq__()`

```python
__eq__(other: object) -> bool
```

2 つの `Node` インスタンスは、同じドキュメント、パス、および有効状態を共有する場合に等しいとみなされます。

#### `value_eq()`

Compare this node's resolved value with another node or Python value. Unlike `__eq__` (reference identity), this compares the actual YAML value.

```python
value_eq(other: object) -> bool
```

### 無効なノードの動作

!!! warning "期限切れノード"
    `Node` はドキュメントのリビジョンに結び付けられています。ドキュメントが編集されるとリビジョンが増加し、以前に取得したノードは期限切れになり、`YamlDocumentError` をスローします。編集後はノードを再取得してください。

ノードは次の場合に期限切れになります:

- 親 `YamlDocument` がガベージコレクションされた
- `release()` が明示的に呼び出された
- ノード作成後にドキュメントが変更された

期限切れのノードにアクセスすると、`RuntimeWarning` が発行され、`YamlDocumentError` が発生します:

```python title="期限切れノードの例"
>>> node = doc.node()
>>> doc.set("$.key", "new_value")
>>> node.value  # (1)!
RuntimeWarning: Node is stale: the document was modified after this node was created
YamlDocumentError: document has been modified; re-find the node  # (2)!
```

1. :material-alert: 期限切れのノードにアクセスすると、最初に `RuntimeWarning` がトリガーされます。
2. :material-close: 次に `YamlDocumentError` が発生します。`doc.node().find(path)` でノードを再取得してください。

### 例

```python
import pyrs_yaml

doc = pyrs_yaml.parse("""
a:
  b: 1
  c: [2, 3, 4]
d: hello
""")

# Get root node
root = doc.node()
print(root.root_type)  # "mapping"

# Navigate
node = root.find("$.a.c[1]")
print(node.value)  # 3

# Walk
for n in root.walk():
    print(n._path, n.root_type)

# Filter
numbers = root.filter(lambda n: n.root_type == "scalar" and isinstance(n.value, int))
for n in numbers:
    print(n._path, n.value)  # ('a', 'b') 1, ('a', 'c', 0) 2, ...

# Mutate
root.find("$.a.b").set_value(42)
root.find("$.a.c").append(5)
root.find("$.d").rename("greeting")
root.find("$.a.c[0]").delete()

print(doc.to_yaml())
# a:
#   b: 42
#   c: [3, 4, 5]
# greeting: hello
```

## 自動生成の API リファレンス

以下の内容は `mkdocstrings` がライブラリ自身の docstring と生成された型スタブから描画するため、署名はコード由来であり書き写しではありません。

::: pyrs_yaml.Node
