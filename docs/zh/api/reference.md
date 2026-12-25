---
title: 模块参考
lang: zh-CN
description: pyrs-yaml 模块的完整 API 参考文档，涵盖核心函数、PyYAML 兼容函数、转换函数、Pydantic 集成等。
tags:
  - docs
status: new
---

`pyrs_yaml` 模块的完整 API 参考。

!!! tip "版本兼容"
    pyrs-yaml 以 ABI3 wheel 格式构建，单个 wheel 支持 Python 3.8 到 3.15，无需重新编译。

## :material-code-braces: 核心函数

### `parse()`

将 YAML 字符串或字节解析为 `YamlDocument`。

```python
parse(yaml: str | bytes, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**参数:**

- `yaml` — `str` 或 `bytes` 的 YAML 内容
- `resolve_merges` — 解析后是否解析合并键 (`<<: *alias`)（默认：`True`）
- `schema` — Schema 名称 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 或已注册的自定义名称)，或内联 schema dict（参见 [YAML Schema Language](#yaml-schema-language)）
- `max_depth` — 最大嵌套深度（默认：`1000`）
- `allow_duplicate_keys` — 是否允许重复映射键（默认：`None`，等同 `"as_is"`）
- `duplicate_keys` — 一个映射里出现两个被 YAML 算作同一个的键时，读取怎么做（默认：`"as_is"`）。`"as_is"` 按身份类别给出它一直给出的答案：标量键冲突、普通写法与引号写法的冲突都被拒绝；第二个空键或合并键折叠进第一个槽位；带 tag 的两个键在任何取值下都算两个键。`"error"` 连默认被豁免的类别也拒绝；`"last_wins"` 静默折叠到后一对，这就是 `allow_duplicate_keys=True` 的意思；`"first_wins"` 保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键。同时传入本项和 `allow_duplicate_keys` 会被拒绝，而不是按优先级决出。

`"error"` 拒绝某个键时，抛出的 `YamlDuplicateKeyError` 还带 `path`、`line`、`col`：`path` 是以 `$` 为根的
JSONPath 风格字符串（`$.outer[0].k`），行列从 0 开始。`str(exc)` 仍只含键名的本地化消息。JSON 注释分隔的键
指向对象闭合处，YAML 带标签或复合键指向容器起点；两种路径都保持精确。

- `honor_version_directive` — 对显式 `%YAML` 指令做版本协商（默认：`False`）。取 `True` 时，声明 `%YAML 1.1` 的文档按 YAML 1.1 档位解析并重新发射该指令；显式 `schema` 仍然优先。

**返回值:** 包含解析后 YAML 的 `YamlDocument`

**引发:**

- `YamlParseError` — 无效的 YAML 语法
- `YamlTypeError` — 未找到指定的 Schema
- `TypeError` — 输入不是 `str` 或 `bytes`

**示例:**

```python
doc = pyrs_yaml.parse("key: value")
doc = pyrs_yaml.parse(b"key: value")
doc = pyrs_yaml.parse(yaml_str, schema="json")
doc = pyrs_yaml.parse(
    "addr: 0xFF", schema={"extends": "core", "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}]}
)
```

### `parse_file()`

解析 YAML 文件。

```python
parse_file(path: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> YamlDocument
```

**参数:**

- `path` — YAML 文件的路径
- `schema` — Schema 名称或内联 dict（默认：`"core"`）
- `max_depth` — 最大嵌套深度（默认：`1000`）
- `allow_duplicate_keys` — 是否允许重复映射键（默认：`None`，等同 `"as_is"`）
- `duplicate_keys` — 一个映射里出现两个被 YAML 算作同一个的键时，读取怎么做（默认：`"as_is"`）。`"as_is"` 按身份类别给出它一直给出的答案：标量键冲突、普通写法与引号写法的冲突都被拒绝；第二个空键或合并键折叠进第一个槽位；带 tag 的两个键在任何取值下都算两个键。`"error"` 连默认被豁免的类别也拒绝；`"last_wins"` 静默折叠到后一对，这就是 `allow_duplicate_keys=True` 的意思；`"first_wins"` 保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键。同时传入本项和 `allow_duplicate_keys` 会被拒绝，而不是按优先级决出。
- `honor_version_directive` — 对显式 `%YAML` 指令做版本协商（默认：`False`）。取 `True` 时，声明 `%YAML 1.1` 的文档按 YAML 1.1 档位解析并重新发射该指令；显式 `schema` 仍然优先。

**返回值:** `YamlDocument`

**引发:**

- `IOError` — 文件未找到或无法读取
- `YamlParseError` — 无效的 YAML

**示例:**

```python
doc = pyrs_yaml.parse_file("config.yaml")
```

### `parse_all_docs()`

从字符串解析多个 YAML 文档。

```python
parse_all_docs(yaml: str, resolve_merges: bool = True, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[YamlDocument]
```

**参数:**

- `yaml` — `str` 或 `bytes` 的 YAML 内容
- `resolve_merges` — 解析后是否解析合并键 (`<<: *alias`)（默认：`True`）
- `schema` — Schema 名称 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 或已注册的自定义名称)，或内联 schema dict（参见 [YAML Schema Language](#yaml-schema-language)）
- `max_depth` — 最大嵌套深度（默认：`1000`）
- `allow_duplicate_keys` — 是否允许重复映射键（默认：`None`，等同 `"as_is"`）
- `duplicate_keys` — 一个映射里出现两个被 YAML 算作同一个的键时，读取怎么做（默认：`"as_is"`）。`"as_is"` 按身份类别给出它一直给出的答案：标量键冲突、普通写法与引号写法的冲突都被拒绝；第二个空键或合并键折叠进第一个槽位；带 tag 的两个键在任何取值下都算两个键。`"error"` 连默认被豁免的类别也拒绝；`"last_wins"` 静默折叠到后一对，这就是 `allow_duplicate_keys=True` 的意思；`"first_wins"` 保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键。同时传入本项和 `allow_duplicate_keys` 会被拒绝，而不是按优先级决出。
- `honor_version_directive` — 对显式 `%YAML` 指令做版本协商（默认：`False`）。取 `True` 时，声明 `%YAML 1.1` 的文档按 YAML 1.1 档位解析并重新发射该指令；显式 `schema` 仍然优先。

**返回值:** `YamlDocument` 对象列表

**示例:**

```python
docs = pyrs_yaml.parse_all_docs("a: 1\n---\nb: 2")
```

## :material-swap-horizontal: PyYAML 兼容函数

### `safe_load()`

解析 YAML 并返回原生 Python 类型。

```python
safe_load(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> dict[Any, Any] | list[Any]
```

**参数:**

- `yaml` — `str` 或 `bytes` 的 YAML 内容
- `schema` — Schema 名称 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 或已注册的自定义名称)，或内联 schema dict（参见 [YAML Schema Language](#yaml-schema-language)）
- `max_depth` — 最大嵌套深度（默认：`1000`）
- `allow_duplicate_keys` — 是否允许重复映射键（默认：`None`，等同 `"as_is"`）
- `duplicate_keys` — 一个映射里出现两个被 YAML 算作同一个的键时，读取怎么做（默认：`"as_is"`）。`"as_is"` 按身份类别给出它一直给出的答案：标量键冲突、普通写法与引号写法的冲突都被拒绝；第二个空键或合并键折叠进第一个槽位；带 tag 的两个键在任何取值下都算两个键。`"error"` 连默认被豁免的类别也拒绝；`"last_wins"` 静默折叠到后一对，这就是 `allow_duplicate_keys=True` 的意思；`"first_wins"` 保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键。同时传入本项和 `allow_duplicate_keys` 会被拒绝，而不是按优先级决出。
- `honor_version_directive` — 对显式 `%YAML` 指令做版本协商（默认：`False`）。取 `True` 时，声明 `%YAML 1.1` 的文档按 YAML 1.1 档位解析并重新发射该指令；显式 `schema` 仍然优先。

**等价于:** PyYAML 的 `yaml.safe_load()`

**示例:**

```python
data = pyrs_yaml.safe_load("key: value")  # {'key': 'value'}
```

### `safe_loads()`

解析多个 YAML 文档。

```python
safe_loads(yaml: str, schema: str | dict = "core", max_depth: int = 1000, allow_duplicate_keys: bool | None = None, honor_version_directive: bool = False, duplicate_keys: str | None = None) -> list[dict[Any, Any] | list[Any]]
```

**参数:**

- `yaml` — `str` 或 `bytes` 的 YAML 内容
- `schema` — Schema 名称 (`"core"`, `"json"`, `"failsafe"`, `"yaml1.1"` 或已注册的自定义名称)，或内联 schema dict（参见 [YAML Schema Language](#yaml-schema-language)）
- `max_depth` — 最大嵌套深度（默认：`1000`）
- `allow_duplicate_keys` — 是否允许重复映射键（默认：`None`，等同 `"as_is"`）
- `duplicate_keys` — 一个映射里出现两个被 YAML 算作同一个的键时，读取怎么做（默认：`"as_is"`）。`"as_is"` 按身份类别给出它一直给出的答案：标量键冲突、普通写法与引号写法的冲突都被拒绝；第二个空键或合并键折叠进第一个槽位；带 tag 的两个键在任何取值下都算两个键。`"error"` 连默认被豁免的类别也拒绝；`"last_wins"` 静默折叠到后一对，这就是 `allow_duplicate_keys=True` 的意思；`"first_wins"` 保留前一对的值，并把被折叠那对的注释与锚点定义交给留下来的那个键。同时传入本项和 `allow_duplicate_keys` 会被拒绝，而不是按优先级决出。
- `honor_version_directive` — 对显式 `%YAML` 指令做版本协商（默认：`False`）。取 `True` 时，声明 `%YAML 1.1` 的文档按 YAML 1.1 档位解析并重新发射该指令；显式 `schema` 仍然优先。

**等价于:** PyYAML 的 `yaml.safe_loads()`

### `safe_dump()`

将 Python 对象序列化为 YAML。

```python
safe_dump(data: dict[str, Any] | list[Any] | ndarray, share_aliases: bool = False) -> str
```

**等价于:** PyYAML 的 `yaml.safe_dump()`
**`share_aliases`：** 取 `True` 时，对象图多次到达的 dict/list/tuple 在首次写出时携带
`&id001`，之后的引用写作 `*id001`；默认（`False`）拼写重复子树且无额外代价。两种模式都以
`YamlMaxDepthError` 拒绝环引用。完整语义见序列化指南。

**支持的输入类型:** `dict`, `list`, `str`, `int`, `float`, `bool`, `None`，以及 **`numpy.ndarray`**（所有维度和数值 dtype：`int8/16/32/64`, `uint8/16/32/64`, `float32/64`, `complex64/128`, `bool`）

### `safe_dumps()`

`safe_dump()` 的别名。

```python
safe_dumps(data: dict[str, Any] | list[Any] | ndarray) -> str
```

## :material-json: 转换函数

### `from_dict()`

将 Python dict 转换为 YAML 字符串。dict 的值中可以包含 `numpy.ndarray`。

```python
from_dict(data: dict[str, Any], share_aliases: bool = False) -> str
```

### `from_json()`

将 JSON 字符串转换为 YAML 字符串。

```python
from_json(json_str: str) -> str
```

### `to_ini()`

以确定的规范拼写将 YAML 文档渲染为 INI 文本。YAML 必须是写入器接受的枢纽形状：若干段组成的
映射，每段又是字符串键到字符串值的映射。INI 没有引号语法，写出时会剥掉标量样式；INI 无法承载的
形状（非映射根节点、序列、含换行的键或值）会被拒绝，抛出带稳定 `E-INI-*` 错误码的本地化
`ini-serialize-error`。续行（规则 A3）不在闭环域内，字节级往返不作承诺；存在 `[DEFAULT]` 段时，
Python `load_ini` 读回会多出继承键，那不是 Python 侧的 C1 承诺。

```python
to_ini(yaml: str) -> str
```

参见 [TOML、JSON、CSV/TSV 与 INI 格式](../guides/formats.md) §INI 及 `pyq to-ini`。

### `load_json()`

将严格 JSON 解析为 Python 值。`duplicate_keys` 决定重复成员名（按转义解码后比较、包含任意嵌套
层级）如何处置：`None` 与 `"as_is"` 采用 JSON 方言默认（后一个值胜出，位置为首次出现位置，绝不
拒绝）；`"last_wins"` 显式表达同一行为；`"first_wins"` 保留首次出现的值与其位置，并把被丢弃那侧
的注释迁到存活值；`"error"` 抛出 `YamlDuplicateKeyError`。`error` 与 `first_wins` 跳过字节快路径，
只做一次 AST 解析；事件流始终不读取本选项。

```python
load_json(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_jsonc()`

将 JSONC（带 `//` 与 `/* … */` 注释的 JSON）解析为 Python 值。`duplicate_keys` 接受同样的四个
取值，语义与 JSON 家族一致：`None` / `"as_is"` 为方言默认（后值胜出、不拒绝），`"last_wins"`
显式表达，`"first_wins"` 保留先前的值并迁移被折叠侧的注释，`"error"` 抛出带解码后键名的
`YamlDuplicateKeyError`。仅 `error` 与 `first_wins` 跳过字节快路径；四种策略下注释依旧接受、
尾逗号依旧拒绝。

```python
load_jsonc(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `load_json5()`

将 JSON5 解析为 Python 值。`duplicate_keys` 接受同样的四个取值：`None` / `"as_is"` 为方言默认
（后值胜出、不拒绝），`"last_wins"` 显式表达，`"first_wins"` 保留首次的值，`"error"` 抛出
`YamlDuplicateKeyError`。键名按完整 JSON5 转义解码后比较，因此 `key`、`'\x6bey'` 与
`"\u006bey"` 是同一个键，未加引号的标识符键与单引号键同样参与判定。`error` 与 `first_wins`
跳过两条字节快路径；JSON5 的文法扩展保持既有行为。

```python
load_json5(json_str: str, duplicate_keys: str | None = None) -> dict[str, Any] | list[Any]
```

### `dump_file()`

将 Python 对象序列化为 YAML 并写入文件。接受 `dict`、`list` 或 `numpy.ndarray`。

```python
dump_file(data: Any, path: str, share_aliases: bool = False) -> None
```

## :material-pillar: Pydantic 集成

### `dump_pydantic()`

将 Pydantic 模型序列化为 YAML 字符串。

```python
dump_pydantic(model: BaseModel) -> str
```

使用 `model_dump(mode='json')` 保持字符串类型（例如 `"10001"` 的邮政编码保持为字符串），然后委托给 `safe_dump`。

**引发:**

- `ImportError` — 未安装 pydantic
- `TypeError` — `model` 不是 Pydantic 的 `BaseModel` 实例

**示例:**

```python
from pydantic import BaseModel
import pyrs_yaml


class User(BaseModel):
    name: str
    age: int


yaml_str = pyrs_yaml.dump_pydantic(User(name="Alice", age=30))
```

### `parse_as()`

解析 YAML 字符串并针对 Pydantic 模型进行验证。

```python
parse_as(model: type[BaseModel], src: str, **yaml_kwargs: Any) -> BaseModel
```

**参数:**

- `model` — Pydantic 的 `BaseModel` 子类
- `src` — 要解析的 YAML 字符串
- `**yaml_kwargs` — 转发给 `YAML()` 构造函数的关键字参数

**引发:**

- `ImportError` — 未安装 pydantic
- `TypeError` — `model` 不是 Pydantic 的 `BaseModel` 子类
- `pydantic.ValidationError` — 解析的数据未通过模型验证

**示例:**

```python
user = pyrs_yaml.parse_as(User, "name: Alice\nage: 30")
print(user.name)  # Alice
```

### `PyrsYamlConfigSettingsSource`

基于 pyrs-yaml 的 pydantic-settings YAML 配置来源类。`pydantic_settings.YamlConfigSettingsSource` 的即插即用替代品，使用 pyrs-yaml 而非 PyYAML 作为解析器。

```python
PyrsYamlConfigSettingsSource(
    settings_cls: type[BaseSettings],
    yaml_file: ConfigFileSourceType | None = DEFAULT_PATH,
    yaml_file_encoding: str | None = None,
    yaml_config_section: str | None = None,
    deep_merge: bool = False,
)
```

从 `SettingsConfigDict(yaml_file=...)`（或直接传入）声明的 YAML 文件加载设置，并用 pyrs-yaml 解析器（YAML 1.2 核心 schema）解析。环境变量与 dotenv 覆盖、`yaml_config_section`（支持点号嵌套路径）、多文件 `deep_merge`、`yaml_file_encoding` 等其他 pydantic-settings 功能均与 `YamlConfigSettingsSource` 行为一致。

**异常：**

- `ImportError` — 未安装 pydantic-settings 时抛出（安装 `pyrs-yaml[settings]`）

**示例：**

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

> **注意：** 该类采用惰性导出——`import pyrs_yaml` 不依赖 pydantic-settings。在未安装 pydantic-settings 时访问 `pyrs_yaml.PyrsYamlConfigSettingsSource` 会抛出带有安装提示的 `ImportError`。

## :material-tag: 标签注册表 {#tag-registry}

### `register_tag()`

注册自定义标签处理器。支持装饰器和命令式两种形式。

```python
register_tag(name: str, handler: Callable | None = None, priority: int = 0) -> Callable
```

=== "装饰器"

    ```python
    @pyrs_yaml.register_tag("!custom")
    def handler(node):
        return f"custom:{node}"
    ```

=== "命令式"

    ```python
    pyrs_yaml.register_tag("!custom", handler_fn, priority=1)
    ```

### `remove_tag()`

移除标签处理器。

```python
remove_tag(name: str) -> None
```

### `clear_tag_handlers()`

移除所有已注册的标签处理器。

```python
clear_tag_handlers() -> None
```

## :material-file-document: YAML Schema Language {#yaml-schema-language}

定义自定义 Schema，控制纯标量如何解析为 Python 类型。

### `register_schema()`

注册一个自定义 Schema。

```python
register_schema(name: str, schema_yaml: str) -> None
```

**参数:**

- `name` — Schema 名称
- `schema_yaml` — YAML 字符串（包含 `extends`、`rules`、`validate` 键）；内联 dict 由 `YAML(schema=...)` 接受

**示例:**

```python
import pyrs_yaml

# 从 YAML 字符串注册自定义 Schema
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

# 使用自定义 Schema
y = pyrs_yaml.YAML(schema="hex")
doc = y.parse("addr: 0xFF")
assert doc.get("addr") == 255

d = pyrs_yaml.safe_load("addr: 0x1F", schema="hex")
assert d["addr"] == 31
```

### 内联 Schema dict

直接传入 dict 代替注册：

```python
d = pyrs_yaml.safe_load(
    "addr: 0xFF",
    schema={
        "extends": "core",
        "rules": [{"pattern": "^0x[0-9a-fA-F]+$", "type": "int"}],
    },
)
```

- **`extends`** — 可选的基 Schema（`core`、`json`、`failsafe`、`yaml1.1`）
- **`rules`** — 有序的 `{pattern, type}` 列表；首个匹配生效
- **支持的类型**：`null`、`bool`、`int`、`float`、`str`
- 内置 Core Schema 仍使用零成本 `match` 分发（不受影响）
- **文件 I/O** — `load_schema(name, path)` 从 YAML 文件加载 Schema；`list_schemas()` 返回所有已注册的 Schema

## :material-puzzle: 社区插件 {#community-plugins}

定义自定义 YAML 节点类型，集成序列化和反序列化。

### `CustomType`

自定义类型的基类。

```python
class CustomType:
    python_type: type

    def from_yaml(self, value: str) -> Any: ...
    def to_yaml(self, obj: Any) -> str: ...
    def can_parse(self, node: CustomNode) -> bool: ...
    def validate(self, obj: Any) -> bool: ...
```

### `register_type()`

注册自定义类型。

```python
register_type(name: str, handler: CustomType | None = None) -> None
```

**示例:**

```python
from datetime import datetime


class TimestampType(pyrs_yaml.CustomType):
    python_type = datetime

    def from_yaml(self, value: str):
        return datetime.fromisoformat(value)

    def to_yaml(self, obj) -> str:
        return obj.isoformat()


pyrs_yaml.register_type("!timestamp", TimestampType())

# 加载：带标签的标量 → Python 对象
doc = pyrs_yaml.parse("when: !timestamp 2026-08-11T10:30:00")
assert isinstance(doc.get("when"), datetime)

# 导出：Python 对象 → 带标签的标量
data = {"ts": datetime(2026, 8, 11, 10, 30)}
out = pyrs_yaml.safe_dump(data)
# out 包含：!!timestamp 2026-08-11T10:30:00
```

| 方法 | 描述 |
|------|------|
| `can_parse(node)` | 该类型是否处理给定的 AST 节点 |
| `from_yaml(value)` | 将 YAML 字符串转换为 Python 对象 |
| `to_yaml(obj)` | 将 Python 对象转换为 YAML 字符串 |
| `validate(obj)` | 校验 Python 对象（返回 `bool`） |

### `remove_type()`

移除已注册的类型。

```python
remove_type(name: str) -> None
```

### `clear_type_handlers()`

移除所有已注册的类型处理器。

```python
clear_type_handlers() -> None
```

## :material-check-decagram: 合规性

### `compliance_report()`

计算 YAML 测试套件的合规性报告。

```python
compliance_report() -> dict
```

返回 YAML 测试套件的通过率及每个测试的结果。

## :material-wave: 流式事件

### `parse_stream()`

增量解析一份文档，产出原始事件字典。

```python
parse_stream(
    yaml: str | bytes, on_event=None, max_depth=1000, *, format="yaml"
) -> StreamIterator | None
```

返回一个 `StreamIterator`，每步产出一个事件字典。与 `YAML().load_stream()`（解析为 Python 值）不同，这暴露了原始令牌流。

`format` 决定由哪个生产者来读：`yaml`（默认）、`json`、`jsonc`、`json5` 或 `toml`，而每个生产者报告的都是同一套词汇表，因此字典始终是那十个键（`type`、`value`、`style`、`anchor`、`tag`、`line`、`column`、`offset`、`end`、`flow`）。`offset` 与 `end` 是该事件自身令牌在源码中的字节区间——`source.encode()[event["offset"]:event["end"]]` 就能把它解码出来——而只记录位置的生产者，例如每一个 TOML 事件，其 `end` 等于 `offset`。一个 `comment` 事件还带着第十一个键 `owner`，指名这条注释被归档在哪个节点的哪个槽位下。某个格式无话可说的字段保持 `None`：`anchor` 是 YAML 自己的，`alias` 在其余格式里从不出现；TOML 的字面量 `'…'` 与基础串 `"…"` 读起来一样，因为用的是哪种引号并不留在中间表示里。JSON 或 TOML 的流只承载一个文档，而接受还是拒绝由同一个扫描器判定，与走树那条路给出的答复一致。逐键的表格见 [流式解析](../guides/streaming.md)。

### `YamlStream` { #yamlstream }

`YamlStream` 类是一个惰性事件迭代器，由 `YAML().load_stream()` 和 `YAML().load_stream_file()` 返回。它逐个产出解析后的事件字典，无需将整个文档加载到内存中。

```python
stream = yaml.load_stream_file("large.yaml")
for event in stream:
    print(event)
```

参见 [`YamlStream`](yaml-instance.md) 了解完整的 API 详情。

## :material-clock-fast: 异步函数

使用 `asyncio.run_in_executor` 的异步 I/O 包装器。在事件循环上下文中不阻塞。

### `safe_dumps_async()`

将 Python 对象序列化为 YAML 字符串（异步）。

```python
async def safe_dumps_async(data: Any) -> str
```

### `safe_dump_async()`

将 Python 对象以 YAML 格式输出到 stdout（异步）。

```python
async def safe_dump_async(data: Any) -> None
```

### `safe_loads_async()`

将 YAML 字符串解析为原生 Python 对象（异步）。

```python
async def safe_loads_async(yaml: str, schema: str = "core") -> Any
```

### `safe_load_async()`

将 YAML 字符串解析为原生 Python 对象（异步）。

```python
async def safe_load_async(yaml: str, schema: str = "core") -> Any
```

**示例:**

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

从 Markdown 文件提取 YAML Front Matter。

```python
read_markdown(path: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

**返回值:** `(frontmatter_dict, content_string)`。没有Front Matter时，`frontmatter` 为 `None`。

### `read_markdown_str()`

从 Markdown 字符串提取 YAML Front Matter。

```python
read_markdown_str(content: str, schema: str = "core", max_depth: int = 1000) -> tuple[dict[Any, Any] | None, str]
```

## :material-translate: i18n 函数 {#i18n-functions}

### `set_language()`

设置错误消息的语言。

```python
set_language(lang: str) -> None
```

支持：`"en"`, `"zh-CN"`, `"ja-JP"`, `"ko-KR"`

### `get_language()`

获取当前语言。

```python
get_language() -> str
```

### `list_languages()`

列出所有支持的语言。

```python
list_languages() -> list[str]
```

### `detect_language()`

从环境变量自动检测用户的首选语言。

```python
detect_language() -> str
```

### `negotiate_language()`

BCP 47 语言协商。

```python
negotiate_language(user_locales: list[str], default: str = "en") -> str
```

## :material-bug: 异常

- `YamlParseError` — YAML 解析错误（继承自 `ValueError`）
- `YamlSerializeError` — YAML 序列化错误（继承自 `ValueError`）
- `YamlTypeError` — 类型转换错误（继承自 `TypeError`）
- `YamlValidateError` — JSON Schema 验证错误（继承自 `ValueError`）
- `YamlEditError` — 就地编辑错误（继承自 `ValueError`）
- `YamlPathError` — YAML 路径错误（继承自 `ValueError`）
- `YamlDocumentError` — 过期的 `Node` 访问错误（继承自 `Exception`）
- `YamlDuplicateKeyError` — 重复的映射键（继承自 `ValueError`）
- `YamlMaxDepthError` — 超过最大嵌套深度（继承自 `ValueError`）
- `YamlTagError` — 标签处理器错误（继承自 `ValueError`）
- `YamlTagSkip` — 将节点交给下一个处理器的控制流哨兵（继承自 `YamlTagError`）

`Document.validate()` 全程在这个家族之内回答。它把规则委托给 `jsonschema`，这里没有任何东西会安装它 — 该包只依赖 `typing-extensions`，其 extras 是 `cli`、`pydantic` 与 `settings` — 所以校验前请先运行 `pip install jsonschema`。没有可导入的求值器时，这次调用抛出 `YamlValidateError`，其消息点名这条安装途径并带上 import 错误，哪怕文档本会通过那份 schema。以文本给出的 `schema` 是本包自己的门：求值之前先由 `json.loads` 读取，不是 JSON 的文本以 `YamlValidateError` 被拒绝（`schema text must be JSON (…); pass the schema as a dict if it is not JSON`），所以 YAML 拼法也留在了家族之内。求值器不随库发布是已知边界，面向用户的说明写在[快速开始](../quick-start.md)与[自定义 Schema](../guides/custom-schema.md)。

参见 [异常](exceptions.md) 页面了解完整详情。

## :material-information: 版本

```python
__version__ = "0.20.3"
```

## 生成的 API 参考

以下内容由 `mkdocstrings` 从库自身的 docstring 与生成的类型存根渲染，签名来自代码，不是手抄。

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
