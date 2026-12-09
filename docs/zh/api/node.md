---
title: Node 类
lang: zh-CN
description: pyrs-yaml 中 Node 类的 API 参考文档，用于遍历和操作 YAML AST 节点。
tags:
  - docs
status: new
---

## Node 类

`Node` 类提供对 `YamlDocument` AST 的借用视图，支持树遍历、查询和修改操作。节点通过 `doc.node()`、`doc.find("$.path")` 或 `doc.walk()` 创建。

### 概述

```python
class Node:
    """A node in the YAML AST, backed by a YamlDocument and a path."""
```

每个 `Node` 存储对其父 `YamlDocument` 的引用以及一个路径元组，该元组定位到文档 AST 中的目标节点。当文档被修改或释放时，节点会过期。

### 构造函数

#### `Node.__init__()`

```python
Node.__init__(document: YamlDocument, path: tuple = ()) -> None
```

**Parameters:**

- `document` — 父 `YamlDocument`
- `path` — 定位到目标节点的路径段（键/索引）元组

### 属性

#### `value`

获取此节点的标量值。

```python
value -> Any | None
```

对于非标量节点（映射、序列）返回 `None`。

读取失败会抛出异常：路径不存在时是 `KeyError`，两个不同的 YAML 键落到同一个 Python
键时是 `YamlTypeError`（`to_dict()` 在同一处拒绝）。后一种拒绝属于文档而不是路径，因此
这样的文档里任何 `Node` 读取都会抛出它。写入不走这条读取：`set_value()` 直接编辑 AST，
名字重合时落在折叠到该名的第一对。

#### `root_type`

获取此节点的类型。

```python
root_type -> str
```

返回 `"scalar"`、`"mapping"`、`"sequence"`、`"null"` 之一。

别名节点报告的是它*目标*的类型，从不用自己的拼法：在 `defaults: &d\n  timeout: 30\nprod: *d\n` 与 `src: &s\n  - a\nref: *s\n` 上实测，`$.prod` 与 `$.ref` 处的节点分别回 `"mapping"` 与 `"sequence"`，而 `base: &x 1\nuse: *x\n` 里 `$.use` 处的标量别名回 `"scalar"`。

#### `_path`

定位到文档 AST 中此节点的路径元组。

```python
_path -> tuple
```

#### `path`

Get this node's path segments (tuple of keys and indices). The public accessor for logging, error messages, and re-finding a node after it becomes stale.

```python
path -> tuple
```

#### `children`

获取此节点的子节点。

```python
children -> list[Node]
```

对于标量/空节点返回空列表。

#### `parent`

获取父 `Node`，如果是根节点则返回 `None`。

```python
parent -> Node | None
```

#### `comment`

获取此节点的注释文本，无注释时返回 `None`。

```python
comment -> str | None
```

#### `anchor`

获取此节点的锚点名称，无锚点时返回 `None`。

```python
anchor -> str | None
```

#### `tag`

获取此节点的 YAML 标签字符串（如 `!!str`），无标签时返回 `None`。

```python
tag -> str | None
```

#### `scalar_style`

获取标量 style（`"plain"`、`"single_quoted"`、`"double_quoted"`、`"literal"`、`"folded"`），非标量节点返回 `None`。

```python
scalar_style -> str | None
```

#### `flow_style`

获取 flow style（`True` = flow `{}`/`[]`，`False` = block），非容器节点返回 `None`。

```python
flow_style -> bool | None
```

#### `chomping`

获取 chomping 指示符（`"strip"`、`"clip"`、`"keep"`），非标量节点返回 `None`。

```python
chomping -> str | None
```

### 方法

#### `find()`

通过 JSONPath 类路径查找节点。

```python
find(path: str) -> Node | list[Node]
```

**支持的路径语法：**

| Pattern | 描述 |
| --- | --- |
| `$.key` | 根键 |
| `$.key.subkey` | 嵌套键 |
| `$.arr[0]` | 序列索引 |
| `$.arr[*]` | 序列中所有项 |
| `$..key` | 任意深度搜索键 |
| `$..*` | 所有后代节点 |

**返回：** 精确路径返回单个 `Node`，通配符/深度扫描查询返回 `list[Node]`。

#### `find_first()`

Find the first matching node by JSONPath-like path. Always returns a single `Node` or `None` (never a list) — for wildcard paths (`[*]`), returns the first element.

```python
find_first(path: str) -> Node | None
```

#### `walk()`

遍历所有后代节点（深度优先前序）。

```python
walk() -> Iterator[Node]
```

**生成：** 节点自身，然后递归所有后代。

#### `filter()`

通过谓词函数过滤后代节点。

```python
filter(predicate: Callable[[Node], bool]) -> list[Node]
```

**Parameters:**

- `predicate` — 接收 `Node` 并返回 `bool` 的函数

**Example:**

```python
scalars = root.filter(lambda n: n.root_type == "scalar")
```

#### `set_value()`

替换此节点的值，保留其元数据（注释、锚点、标签、样式）。

```python
set_value(value: Any, create_missing: bool = False) -> None
```

当 `create_missing=True` 时，路径上缺失的中间映射键会被创建为嵌套映射。索引段缺失仍然会报错。

实测到的边界：

- `find()` 解析不到的节点 — 那个 `Node(invalid)` 对象 — 依然能写：`doc.node().find("$.zz").set_value(3)` 会加上 `zz: 3`。被拒绝的是读取它的 `value`（`KeyError`），不是这次写入
- 在**别名**节点上这次调用同样不是拒绝 — 它就地重写那个别名：`parse("base: &x 1\nuse: *x\n").node().find("$.use").set_value(42)` 发射 `base: &x 1\nuse: 42\n`
- **穿透**别名写入会被拒绝：`edit failed: cannot-edit-alias`
- 在过期节点上它发出 `RuntimeWarning` 并抛出 `YamlDocumentError: document has been modified; re-find the node`
- 写入器不认识的 Python 值是一条 `YamlTypeError`（`Unsupported Python type for YAML conversion`），不是编辑错误

#### `append()`

向序列节点追加值。

```python
append(value: Any) -> None
```

#### `insert()`

在序列节点的指定索引处插入值。

```python
insert(index: int, value: Any) -> None
```

#### `delete()`

移除该节点及其注释。之后节点变为过期。

```python
delete(on_duplicate: str = "one") -> None
```

实测到的拒绝：根节点回 `YamlEditError: edit failed: edit-error`，锚点仍被某个别名引用的节点回 `edit failed: anchor-is-referenced`，而在两对键拼出同一个名字的文档上 `on_duplicate="error"` 回 `edit failed: duplicate-key-target`。删除一个**别名**那一对并不是拒绝 — 在 `defaults: &d\n  timeout: 30\nprod: *d\n` 上 `find("$.prod").delete()` 留下 `defaults: &d\n  timeout: 30\n`。过期的节点在下次访问时回 `YamlDocumentError`，但 `is_valid()` 依然回 `True`。

#### `rename()`

重命名此节点的映射键。该节点必须是映射值。

```python
rename(new_key: str) -> None
```

实测到的拒绝：根节点回 `YamlEditError: edit failed: cannot-rename-root`，序列元素 — 它没有键 — 回 `edit failed: cannot-rename-complex-key`，映射里已经持有的 `new_key` 回 `edit failed: rename-key-exists`，而键本身是复杂节点的那个节点根本到不了引擎：`parse("? [1, 2]\n: value\n").node().children[0].rename("b")` 回 `YamlEditError: ValueError: segment must be str or int`。重命名为同一个键是空操作，而在别名那一对上，这次调用重命名的是键而不是给出拒绝 — 在 `defaults: &d\n  timeout: 30\nprod: *d\n` 上 `find("$.prod").rename("prod2")` 留下 `defaults: &d\n  timeout: 30\nprod2: *d\n`。

#### `set_comment()`

设置（或替换）此节点的注释。`standalone=True`（默认）时注释输出在节点上方独立行；`standalone=False` 时注释内联输出在节点之后。

```python
set_comment(text: str, standalone: bool = True) -> None
```

#### `remove_comment()`

删除此节点的注释。

```python
remove_comment() -> None
```

#### `set_anchor()`

设置（或替换）此节点的锚点。

```python
set_anchor(name: str) -> None
```

只要还有别名指向当前锚点，这次调用就以 `YamlEditError: edit failed: anchor-is-referenced` 被拒绝 — 在 `base: &x 1\nuse: *x\n` 上实测，`find("$.base").set_anchor("renamed")` 会失败；而别名不在了之后，同一个调用在 `base: &x 1\n` 上发射 `base: &renamed 1`。在别名节点本身上，它回 `edit failed: cannot-edit-alias`。

#### `remove_anchor()`

删除此节点的锚点。

```python
remove_anchor() -> None
```

与 `set_anchor()` 是同一道守卫：在 `base: &x 1\nuse: *x\n` 上实测，`find("$.base").remove_anchor()` 回 `YamlEditError: edit failed: anchor-is-referenced`。

#### `set_tag()`

设置（或替换）此节点的 YAML 标签。`"!custom"` 生成局部标签，`"!!int"` 生成主（`!!`）标签，`"!<tag:yaml.org,2002:str>"` 生成 verbatim 标签。

```python
set_tag(tag: str) -> None
```

#### `remove_tag()`

删除此节点的 YAML 标签。

```python
remove_tag() -> None
```

#### `set_scalar_style()`

设置（或替换）此节点的标量 style。非标量节点 no-op。值：`"plain"`、`"single_quoted"`、`"double_quoted"`、`"literal"`、`"folded"`。

```python
set_scalar_style(style: str) -> None
```

#### `set_flow_style()`

设置（或替换）此节点的 flow style。`True` 输出 flow（`{}`/`[]`），`False` 输出 block。非容器节点 no-op。

```python
set_flow_style(flow: bool) -> None
```

#### `set_chomping()`

设置（或替换）此节点的 chomping 指示符。值：`"strip"`（`-`）、`"clip"`（默认）、`"keep"`（`+`）。非标量节点 no-op。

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

实测到的边界：父节点存在的目标不必自己就存在 — 在 `src:\n  x: 1\n` 上 `find("$.src").move("$.nope")` 留下 `nope:\n  x: 1\n` — 而中间键缺失的目标回 `YamlEditError: edit failed: missing-path:deep`。替换一个标量目标同样可行：`dst: 2` 变成 `dst:\n  x: 1\n`。移动根节点回 `edit failed: edit-error`，把子树移到它自己所在的路径上会把文档清空（`find("$.src").move("$.src")` 留下 `{}\n`），而目标位置上的值仍被某个别名引用时回 `edit failed: anchor-is-referenced`。

#### `to_yaml()`

将此子树序列化为 YAML 字符串。

```python
to_yaml() -> str
```

#### `copy()`

深度复制此子树为与文档分离的独立 Python 值（dict/list/scalar）。可用于通过 `set_value()` 将子树复制粘贴到别处。

```python
copy() -> Any
```

#### `is_valid()`

检查父文档是否仍然存活。

```python
is_valid() -> bool
```

这回答的是文档的问题，而不是路径的问题。路径解析不到内容的节点依然有效——键不
存在、两个 YAML 键落到同一个 Python 名，或者后续编辑让节点过期——所以 `is_valid()`
不能用来判断 `value` 是否会应答。那个信号由 `__repr__` 给出。

#### `release()`

释放对父文档的引用，将此节点标记为过期。

```python
release() -> None
```

调用 `release()` 后，对该节点的任何访问都会发出 `RuntimeWarning` 并抛出 `YamlDocumentError`。

### 特殊方法

#### `__repr__()`

```python
__repr__() -> str
```

路径解析成功时返回 `Node(root_type=<type>, path=<path>)`，调用 `release()` 之后返回
`Node(released)`，解析不到时返回 `Node(invalid)`——文档被改过、路径没有指向任何内容，
或者取值被拒绝（见 `value`）。

#### `__eq__()`

```python
__eq__(other: object) -> bool
```

两个 `Node` 实例在共享相同文档、路径和存活状态时相等。

#### `value_eq()`

Compare this node's resolved value with another node or Python value. Unlike `__eq__` (reference identity), this compares the actual YAML value.

```python
value_eq(other: object) -> bool
```

### 过期节点行为

!!! warning "过期节点"
    `Node` 与文档的修订号绑定，文档编辑后之前获取的 `Node` 会过期。每次编辑后重新查找节点以继续工作。

节点在以下情况下过期：

- 父 `YamlDocument` 被垃圾回收
- 显式调用 `release()`
- 创建节点后文档被修改

访问过期节点会发出 `RuntimeWarning` 并抛出 `YamlDocumentError`：

```python title="过期节点示例"
>>> node = doc.node()
>>> doc.set("$.key", "new_value")
>>> node.value  # (1)!
RuntimeWarning: Node is stale: the document was modified after this node was created
YamlDocumentError: document has been modified; re-find the node  # (2)!
```

1. :material-alert: 访问过期节点会先触发 `RuntimeWarning`。
2. :material-close: 然后抛出 `YamlDocumentError`。请通过 `doc.node().find(path)` 重新获取节点。

### 示例

```python
import pyrs_yaml

doc = pyrs_yaml.parse("""
a:
  b: 1
  c: [2, 3, 4]
d: hello
""")

# 获取根节点
root = doc.node()
print(root.root_type)  # "mapping"

# 导航
node = root.find("$.a.c[1]")
print(node.value)  # 3

# 遍历
for n in root.walk():
    print(n._path, n.root_type)

# 过滤
numbers = root.filter(lambda n: n.root_type == "scalar" and isinstance(n.value, int))
for n in numbers:
    print(n._path, n.value)  # ('a', 'b') 1, ('a', 'c', 0) 2, ...

# 修改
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

## 生成的 API 参考

以下内容由 `mkdocstrings` 从库自身的 docstring 与生成的类型存根渲染，签名来自代码，不是手抄。

::: pyrs_yaml.Node
