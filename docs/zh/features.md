---
title: Features
lang: zh-CN
description: pyrs-yaml 的功能特性总览，包括 YAML 1.2 合规、往返保留、性能、自定义 AST、NumPy 支持和 Pydantic 集成等。
tags:
  - docs
status: new
---

pyrs-yaml 旨在成为 PyYAML 的**直接替代品**，同时添加 PyYAML 缺少的强大功能。

## YAML 1.2 合规

由 **granit-parser** 驱动，pyrs-yaml 在 YAML 测试套件中达到 **99.75% 的通过率（405/406）**。

## 完美的往返

与 PyYAML 不同，pyrs-yaml **保留所有格式和元数据**：

- **注释** — 独立注释和行内注释
- **锚点** (`&name`) 和 **别名** (`*name`)
- **标签** (`!!str`、`!!int` 等)
- **chomping 指示符** (`|-`、`|+`、`>-`、`>+`)
- **标量样式**（无引号、单引号、双引号、字面量、折叠）
- **流式/块式格式** — 保留 `[]`/`{}` 与块式风格

!!! note "基准测试环境"
    CodSpeed CI 以模拟模式运行（统计指令数而非墙钟时间）。下表的数字由 `scripts/bench_snapshot.py` 于 2026-11-04 分批计时记录；相对加速比仅供参考，会随解释器、硬件和文档变化。

## 性能

Rust 后端比 PyYAML 解析快 **27–40 倍**、序列化快 **276–316 倍**：

<!-- bench: layout=operations format=yaml operation=parse,serialize,roundtrip size=large -->
| Operation | pyrs-yaml | PyYAML |
|-----------|-----------|--------|
| Parse (large) | 69 µs | 2.3 ms |
| Serialize (large) | 4.8 µs | 1.3 ms |
| Round-trip | 77 µs | 3.9 ms |

## 自定义 AST

**CustomNode** AST 让您完全控制 YAML 结构：

- 以编程方式检查和修改节点
- 添加自定义元数据（注释、锚点、标签）
- 从头构建 YAML，完全控制格式
- 高级用例：模板引擎、配置生成器、代码格式化器

## 与 PyYAML 兼容

直接替换，API 熟悉易用：

```python title="PyYAML 兼容 API"
import pyrs_yaml as yaml  # Use as 'yaml' for easy migration

yaml.safe_load(yaml_text)
yaml.safe_dump(data)
yaml.safe_loads(yaml_text)
yaml.safe_dumps(data)
```

## 行分隔 JSON

`load_json_lines` 读取 NDJSON / `.jsonl` — 每行一个完整文档 — 返回的 `JsonLines` 迭代器只在被索取时才解析那一行，因此大分片同一时刻只持有一条记录，而不是整条流：

```python title="load_json_lines"
import pyrs_yaml

records = pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n')
next(records)  # {'a': 1}
list(pyrs_yaml.load_json_lines('{"a": 1}\n{"b": 2}\n'))  # [{'a': 1}, {'b': 2}]
```

每个取值都是 `load_json` 对那一行返回的结果。格式未定义的行 — 空行、只有注释的行、或需要下一行才能完成的值 — 会抛出 `YamlParseError`，消息里点名它在整个输入中的位置，而游标不会移动，于是被拒绝的那条记录会被再次报告。`load_json` 本身只接受一个文档，不是流：第二行属于尾部字符。确切的拒绝见 [行分隔 JSON](guides/formats.md#json-lines)。

## 异步 I/O

通过 `asyncio` 进行非阻塞序列化和解析：

```python title="异步导出和加载"
import asyncio
import pyrs_yaml


async def main():
    yaml = await pyrs_yaml.safe_dumps_async({"a": 1})
    data = await pyrs_yaml.safe_loads_async(yaml)
    print(data)  # {'a': 1}


asyncio.run(main())
```

可用函数：`safe_dump_async`、`safe_load_async`、`safe_loads_async`。

## JSON Schema 验证

根据 JSON Schema 验证解析后的 YAML 文档：

```python title="JSON Schema 验证"
doc = pyrs_yaml.parse("name: Alice\nage: 30")
doc.validate({"type": "object", "properties": {"name": {"type": "string"}}})

# Schema as JSON string
doc.validate('{"type": "object", "required": ["name"]}')
```

验证失败时抛出 `YamlValidateError`。

求值器需要另行安装。`jsonschema` 不是 pyrs-yaml 的依赖 — 基础安装只依赖 `typing-extensions`，而 extras 是 `cli`、`pydantic` 与 `settings` — 所以校验前请先运行 `pip install jsonschema`。环境里没有可导入的求值器时，`validate()` 回的不是裸 `ModuleNotFoundError`，而是点名这条安装途径的 `YamlValidateError`，即便文档本会通过该 schema。求值器不随库发布是这一表面的已知边界，不是本版本的缺陷，而自研求值器是另一个设计问题。上面示例中的 schema 文本是 JSON：YAML 拼法的 schema 会被 `YamlValidateError` 拒绝，其消息点名该参数接受的形式 — 这样的 schema 请以 `dict` 传入。

## 重复键

默认情况下重复的映射键抛出 `YamlDuplicateKeyError`：

```python title="重复键错误"
pyrs_yaml.parse("key: first\nkey: second")
# pyrs_yaml.YamlDuplicateKeyError: duplicate key: key
```

传入 `allow_duplicate_keys=True` 则保留**最后一个值**：

```python title="允许重复键"
doc = pyrs_yaml.parse("key: first\nkey: second", allow_duplicate_keys=True)
doc.get("key")  # "second"
```

该开关适用于 `parse`、`safe_load`、`safe_loads`、`parse_file`、`parse_all_docs` 以及 `YAML(allow_duplicate_keys=True)`。往返模式下，允许重复键的文档序列化时输出最后一个出现的键值对。

要直接点名这个选择，`duplicate_keys` 可取 `"as_is"`（默认，即上面按类别给出的答案）、`"error"`（每一类都拒绝，包括默认会折叠的空键与合并键）、`"last_wins"`（也就是 `allow_duplicate_keys=True` 的意思），或 `"first_wins"`（保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键）。两种写法是并列的替代，不是叠加的层次：同时传入会被拒绝。每个读取 YAML 的命令行子命令也收同一个选择，写作 `--duplicate-keys`。

## 序列化选项

`to_yaml_with_options()` 控制缩进与换行：

```python title="序列化选项"
yaml_str = doc.to_yaml_with_options(
    indent_size=2,  # 基础缩进（省略按类型选项时使用）
    width=80,  # 换行宽度；0 表示不换行
    indent_mapping=4,  # 块映射每级缩进
    indent_sequence=2,  # 块序列每级缩进
    indent_offset=0,  # 整个文档的基础偏移
    note_placement="note_first",  # "note_first"（默认）或 "header_first"
)
```

`indent_mapping` / `indent_sequence` / `indent_offset` 省略时分别默认等于 `indent_size` / 0，因此 `indent_size=4` 仍然让所有层级缩进 4。

`note_placement` 决定注释行无法与自己那一行同处、而其正上方就是 `&a` / `!tag` 头行时的落点：`note_first`（默认）把它写在头行之上，也就是读回时注释归档的位置，因此第一次发射已经是不动点；`header_first` 让头行留在上面，对该形状不是不动点。其他任何取值都抛出 `YamlSerializeError`。逐步说明见 [序列化](guides/serialization.md)。

## 自定义标签处理器

为自定义 YAML 标签注册处理器，转换标量值：

```python title="导入"
import pyrs_yaml
```

=== "装饰器"

    ```python
    @pyrs_yaml.register_tag("!custom")
    def custom_handler(node):
        return f"custom:{node}"
    ```

=== "命令式"

    ```python
    pyrs_yaml.register_tag("!custom", lambda node: node.upper())
    ```

```python title="使用自定义标签"
doc = pyrs_yaml.parse("name: !custom value")
doc.get("name")  # "custom:value"
```

- 同一标签的多个处理器按 `priority` 升序执行；抛出 `YamlTagSkip` 会交给下一个处理器。
- 处理器必须返回字符串，否则抛出 `YamlTagError`。
- `remove_tag("!custom")` 与 `clear_tag_handlers()` 用于注销处理器。

## 社区插件

定义与序列化和反序列化集成的自定义 YAML 节点类型：

```python title="CustomType 插件"
import pyrs_yaml
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


# 命令式或装饰器注册
pyrs_yaml.register_type("!timestamp", TimestampType())

# 加载: 带标签的标量 → Python 对象
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# 转储: Python 对象 → 带标签的标量
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out contains: !!timestamp 2026-08-11T10:30:00
```

**内置插件**（导入时注册）:
`!!timestamp` → `datetime` 与 `datetime.date`（由文本决定）、`!time` → `datetime.time`、
`!uuid` → `uuid.UUID`、`!decimal` → `decimal.Decimal`、`!!binary` → `bytes`、
`!regex` → `re.Pattern`、`!set` → `str`

**可选的第三方插件**（安装对应库后自动注册）:
`!duration` → `pendulum.Duration`、`!arrow` → `arrow.Arrow`、`!ulid` → `ulid.ULID`

| 方法 | 说明 |
|------|------|
| `can_parse(node)` | 该类型是否处理给定的 AST 节点 |
| `from_yaml(value)` | 将 YAML 字符串转换为 Python 对象 |
| `to_yaml(obj)` | 将 Python 对象转换为 YAML 字符串 |
| `validate(obj)` | 验证 Python 对象（返回 `bool`） |

## 增量重新解析

使用不同选项就地重新解析存储的源文本：

```python title="增量重新解析"
doc = pyrs_yaml.parse("x: on")
print(doc.get("x"))  # "on" (string, core schema)

doc.reparse(schema="yaml1.1")
print(doc.get("x"))  # True (bool, yaml1.1 schema)
```

## 就地编辑

编辑已解析的文档，**不丢失任何格式元数据** — 注释、锚点、标签、标量样式和流式/块式风格全部保留：

```python title="就地编辑"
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
del doc["server"]  # 或: doc.delete("$.server")
```

1. :material-arrow-down: `set` 按路径替换值，保留行内注释。
2. :material-arrow-down: `insert` 在序列索引处插入元素。
3. :material-arrow-down: `append` 向序列末尾追加。
4. :material-arrow-down: `rename` 就地重命名映射键，保留位置和注释。

- **路径 API** — JSONPath 风格路径（`$.a.b[0]`），根节点语法糖（`doc["k"] = v`、`del doc["k"]`）
- **节点 API** — `doc.node().find(path)` 返回 `Node` 对象，支持 `set_value` / `insert` / `append` / `delete` / `rename`，以及树遍历（`parent`、`children`、`walk`、`filter`）
- **原子性** — 失败的编辑不会改动文档（及其修订号）
- **元数据保留** — 被替换的标量保留其注释/锚点/标签/引号；重命名的键保留位置和注释
- **别名感知** — 设置别名自身路径会就地替换它；*穿过*别名编辑会引发 `YamlEditError`

参见 [就地编辑指南](guides/editing.md) 了解更多详情。

## NumPy ndarray 支持

pyrs-yaml 可以将任意维度的 `numpy.ndarray` 对象直接序列化为 YAML：

```python title="NumPy ndarray 序列化"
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

### 支持的数据类型

| 类型 | Rust 后端 | YAML 输出 |
|------|----------|----------|
| `int8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<i8/i16/i32/i64>` | 普通整数（负数时加引号） |
| `uint8/16/32/64` | `PyUntypedArray` → `PyArrayDyn<u8/u16/u32/u64>` | 普通整数 |
| `float32/64` | `PyUntypedArray` → `PyArrayDyn<f32/f64>` | 普通浮点数（负数时加引号） |
| `complex64/128` | `PyUntypedArray` → `PyArrayDyn<Complex64/Complex32>` | `(re+imj)` 字符串 |
| `bool` | `PyUntypedArray` → `PyArrayDyn<bool>` | `true` / `false` |
| `nan` / `inf` | — | `NaN` / `.inf` / `-.inf` |

!!! warning "块序列中的负标量"
    YAML 1.2 块序列不能包含以 `-` 开头的纯标量；负数值会由 pyrs-yaml 自动加引号并正确往返。

#### 说明

- **零拷贝**：使用 `numpy` Rust crate 的 `PyUntypedArray` 进行类型擦除的数组访问，然后调度到正确的类型化 `PyArrayDyn<T>` 进行零拷贝切片迭代
- **GIL 释放**：切片迭代在 GIL 外运行，以在大数组上获得最大性能
- **负数**：YAML 1.2 块序列不能包含以 `-` 开头的普通标量；负数值会自动加引号并在往返时正确解析回
- **0 维数组**：重塑为 1 维并序列化为单元素列表
- **复数**：YAML 没有原生复数类型；序列化为 `(re+imj)` 字符串。`safe_load` 返回字符串而非 Python `complex`
- **Markdown frontmatter 提取** — `read_markdown()` 用于博客/内容工具
- **JSON ↔ YAML 转换** — `from_json()` / `from_dict()`
- **多文档解析** — `parse_all_docs()`
- **国际化错误消息** — `set_language("zh")` 支持双语错误报告
- **类型提示** — 完整的 `.pyi` 存根文件，支持 IDE

## Pydantic 模型

直接将 YAML 解析为 Pydantic v2 模型：

```python title="Pydantic 集成"
from pydantic import BaseModel
import pyrs_yaml


class Config(BaseModel):
    name: str
    age: int


cfg = pyrs_yaml.parse_as(Config, "name: Alice\nage: 30")
cfg.name  # "Alice"
```

`parse_as` 对非 `BaseModel` 目标抛出 `TypeError`，并在 YAML 不匹配模型时传播 Pydantic 的 `ValidationError`。

### pydantic-settings

`PyrsYamlConfigSettingsSource` 是 `pydantic_settings.YamlConfigSettingsSource` 的即插即用替代：它接入相同的 `BaseSettings` + `SettingsConfigDict(yaml_file=...)` 工作流，但用 pyrs-yaml 代替 PyYAML 解析——值遵循 YAML 1.2 核心 schema（例如 `on` 保持为字符串），并把 pyrs-yaml 的性能带入配置加载。

```python title="pydantic-settings 来源"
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


settings = Settings()  # 通过 pyrs-yaml 从 config.yaml 加载
```

使用 `pip install "pyrs-yaml[settings]"` 安装（需要 Python 3.10+）。

## 支持的 YAML 构造

| 功能 | 支持情况 |
|------|---------|
| YAML 1.2 规范 | :material-check: 完全支持 |
| 注释（独立） | :material-check: 保留 |
| 注释（行内） | :material-check: 保留 |
| 锚点和别名 | :material-check: 保留 |
| 标签（显式） | :material-check: 保留 |
| 块标量（`|`、`>`） | :material-check: 保留 |
| chomping 指示符 | :material-check: 保留 |
| 流式集合（`{}`、`[]`） | :material-check: 保留 |
| 合并键（`<<`） | :material-check: 解析 |
| 复杂键 | :material-check: 支持 |
| 转义序列 | :material-check: 支持 |
| 多文档 | :material-check: 支持 |
| **异步 I/O** | **:material-check: `safe_*_async`** |
| **JSON Schema 验证** | **:material-check: `doc.validate()`** |
| **增量重新解析** | **:material-check: `doc.reparse()`** |
| **就地编辑** | **:material-check: `doc.set()` / `insert()` / `append()` / `delete()` / `rename()`** |
| **JSON 导出** | **:material-check: `doc.to_json()`** |
| **Metadata editing** | **:material-check:  `Node.set_comment()` / `set_anchor()` / `set_tag()`** |
| **Style/format control** | **:material-check:  `Node.set_scalar_style()` / `set_flow_style()` / `set_chomping()`** |
| **Deep editing** | **:material-check:  `doc.set_many()` / `sort_keys()` / `Node.move()` / `copy()`** |
| **Schema file IO** | **:material-check:  `load_schema()` / `list_schemas()`** |
| **重复键** | **:material-check: 可配置（`YamlDuplicateKeyError` / 后值胜出）** |
| **自定义标签处理器** | **:material-check: `register_tag` 优先级链式处理** |
| **Pydantic 模型** | **:material-check: `parse_as()` 校验** |
