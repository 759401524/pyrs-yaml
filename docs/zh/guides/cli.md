---
title: 命令行工具
lang: zh-CN
description: 使用 pyrs-yaml CLI 在终端中格式化、查询、编辑、校验和转换 YAML 文件，并保持往返保真。
tags:
  - docs
status: new
---

## 命令行工具

pyrs-yaml 提供可选的命令行工具 `pyrs-yaml`，将库的核心能力——往返格式化、JSONPath 查询、就地编辑、Schema 校验与格式转换——直接带到你的终端。

!!! note "环境要求"
    CLI 依赖可选的 `cli` extra，且需要 **Python >= 3.10**。库本身继续支持更旧的解释器版本。

### 安装

=== "pip"

    ```bash
    pip install "pyrs-yaml[cli]"
    ```

=== "uv"

    ```bash
    uv add --optional cli pyrs-yaml
    ```

验证安装：

```bash
pyrs-yaml --version
```

### 命令总览

| 命令 | 用途 |
|------|------|
| [`fmt`](#cmd-fmt) | 重新格式化 YAML，保留注释、锚点与顺序 |
| [`get`](#cmd-get) | 按 JSONPath 表达式查询值 |
| [`set`](#cmd-edit) | 设置路径处的值 |
| [`delete`](#cmd-edit) | 删除路径处的节点 |
| [`rename`](#cmd-edit) | 重命名映射键 |
| [`sort-keys`](#cmd-edit) | 对路径处的映射键排序 |
| [`move`](#cmd-edit) | 将子树移动到另一个已存在的路径 |
| [`frontmatter`](#cmd-frontmatter) | 提取 Markdown front matter 为 YAML |
| [`validate`](#cmd-validate) | 按 Schema 校验 YAML |
| [`to-json`](#cmd-convert) | 将 YAML 转为 JSON |
| [`from-json`](#cmd-convert) | 将 JSON 转为 YAML |
| [`compliance`](#cmd-compliance) | 报告 YAML Test Suite 合规率 |

文件参数为 `-` 或省略时从 **stdin** 读取；除非指定 `-o/--output` 或 `-i/--inplace`，结果一律输出到 **stdout**。流式输入通过 [`-A/--all-docs`](#multi-doc) 处理。

每个读取 YAML 的子命令都接受 `--duplicate-keys` — `fmt`、`get`、`set`、`delete`、`rename`、`sort-keys`、`move`、`validate`、`to-json`、`to-toml`、`to-jsonc` 与 `to-json5`。它是一个映射里持有两个被 YAML 算作一个的键时，读取器给出的答复：`as_is`（默认）、`error`、`last_wins` 或 `first_wins`。四种之外的取值会在 stderr 上被拒绝并点名这四个，退出码为 `1`；在 `as_is` 或 `error` 下拒绝读取重复键的是 `YamlDuplicateKeyError`。

```bash
$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys last_wins    # 后出现的一对胜出
2

$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys first_wins   # 先出现的一对胜出
1

$ pyrs-yaml get twins.yaml '$.a' --duplicate-keys newest       # 不属于这四种
error: unknown duplicate_keys "newest"; expected as_is, error, last_wins or first_wins
```

那里的 `twins.yaml` 持有普通重复键 `a: 1` / `a: 2`，在 `as_is` 或 `error` 下读取它就是上面点名的那个拒绝。`last_wins` 即库里的 `allow_duplicate_keys=True` 的含义；`as_is` 按身份类别各自答什么，见 [重复键](../features.md)。

### 格式化（`fmt`） { #cmd-fmt }

`fmt` 通过往返 AST 重新序列化文档——注释、锚点、键顺序与样式全部保留：

```bash
$ echo "a:    1 # keep me" | pyrs-yaml fmt -
a: 1  # keep me
```

常用选项：

```bash
pyrs-yaml fmt config.yaml --indent 4        # 4 空格缩进
pyrs-yaml fmt config.yaml --inplace         # 就地重写文件（-i）
pyrs-yaml fmt config.yaml -o formatted.yaml # 输出到其他文件
```

### 查询（`get`） { #cmd-get }

`get` 计算 [JSONPath](editing.md) 风格的表达式并打印每个匹配项：

```bash
$ pyrs-yaml get deploy.yaml '$.servers[0].host'
db.example.com

$ pyrs-yaml get deploy.yaml '$..name' --format text   # 深度扫描
web
db

$ pyrs-yaml get deploy.yaml '$.servers[*]'            # 子树以 YAML 输出（默认）
```

通过 `--format/-f` 指定输出格式：`yaml`（默认）、`json` 或 `text`（原始标量值）。

### 编辑（`set`、`delete`、`rename`） { #cmd-edit }

编辑命令要求路径精确命中单个节点（不允许通配符）：

```bash
# VALUE 按 YAML 解析——数字、布尔与嵌套结构开箱即用
pyrs-yaml set config.yaml "$.retries" 5
pyrs-yaml set config.yaml "$.tags" '[a, b]'
pyrs-yaml set config.yaml "$.token" '12345' --string          # 强制按字符串处理
pyrs-yaml set config.yaml "$.a.b.c" new --create-missing      # 自动创建父级

pyrs-yaml delete config.yaml "$.legacy_key"
pyrs-yaml rename config.yaml "$.old_name" new_name

pyrs-yaml set config.yaml "$.port" 8080 --inplace             # 就地修改文件

pyrs-yaml sort-keys config.yaml                               # 对根映射键排序
pyrs-yaml sort-keys config.yaml "$.meta"                      # 对单个嵌套映射排序
pyrs-yaml move deploy.yaml "$.staging" "$.environments.dev"   # 移动子树
```

编辑会保留周边元数据——被编辑节点上方或行内的注释原样不动。

「每条路径恰好命中一个节点」命中的是一个*键值对*，而一个文档可以持有拼写同一个键的两个对 — 只能靠读取器保留的标签或锚点把它们区分开。`delete` 就是询问该怎么处理它们的命令：`--on-duplicate` 接受 `one`（默认，路径解析到的那一对）、`all`（该键可能应答的每一对，因此这个名字也从输出里一并消失）或 `error`（还剩多于一对时拒绝）。

```bash
$ cat dup.yaml
a: 1
!!str a: 2
b: 3

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate all
b: 3

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate error
error: cannot delete '$.a': edit failed: duplicate-key-target

$ pyrs-yaml delete dup.yaml '$.a' --on-duplicate both
error: cannot delete '$.a': edit failed: unknown on_duplicate "both"; expected one, all or error
```

对每个键只有一对的文档，`--on-duplicate error` 是空操作 — 只有确实还剩重复时拒绝才会发生。`set`、`rename`、`sort-keys` 与 `move` 保持 `one` 的行为，也不接受这个标志。

注意：

- 父级已存在时，`set` 即使不加 `--create-missing` 也会添加路径的末级键；该标志仅用于缺失的**中间**键。
- `sort-keys` 对 `path` 处映射的键排序（默认根节点）；不递归。
- `move` 的目标必须已存在，其值会被移动来的子树替换；两端均不允许通配符。

### 校验（`validate`） { #cmd-validate }

`validate` 按 JSON Schema 文件检查文档。`--schema` 是 `--schema-file` 的别名；两者都不给时，命令只检查语法：

```bash
pyrs-yaml validate app.yaml --schema-file schema.json
pyrs-yaml validate app.yaml --schema schema.json        # 同一个参数
```

求值委托给 Python 的 `jsonschema`，因此该文件是标准 JSON Schema 文档：

```json
{
  "type": "object",
  "properties": {"port": {"type": "integer"}},
  "required": ["port"]
}
```

成功时静默退出 `0`；失败时参考引擎的消息打印到 stderr 且退出码为 `1`——非常适合 CI。实测：通过的文档两个流都不写任何东西并退出 `0`，被 schema 拒绝的文档在 stderr 打出 `error: 'port' is a required property` 并退出 `1`，而无法解析的文档打出 `error: YAML parse error: mapping values are not allowed in this context at char 4 line 1 column 5`，退出码同样是 `1`。

不是 JSON 的 schema 文件 — 正是读者会伸手去拿的那种 YAML 拼法 — 在读取文本时就被拒绝，拒绝属于 `YamlValidateError`，于是命令打出 `error: schema text must be JSON (Expecting value: line 1 column 1 (char 0)); pass the schema as a dict if it is not JSON` 并退出 `1`（通过 console script 实测：stderr 装着这一行，stdout 保持为空）。

是 JSON 的那种仍然依赖求值器，因为求值委托给 Python 的 `jsonschema`，而本项目发布的任何东西都不安装它 — 基础依赖只有 `typing-extensions`，extras 是 `cli`、`pydantic` 与 `settings`。在这样的安装上，命令打出 `error: JSON Schema evaluation needs the jsonschema package, which this distribution does not install; install it with pip install jsonschema (…)` 并以 `1` 退出；拒绝属于 `YamlValidateError`，于是和其他失败一样走同一个 `except YamlValidateError` 分支。这一行是在进程内用 `sys.modules["jsonschema"] = None` 实测的 — 测试套件用的就是这段复现 — 因为本开发 venv 里装着求值器，那里括号内的 import 细节读作 `import of jsonschema halted; None in sys.modules`。参见 [异常 — YamlValidateError](../api/exceptions.md#yamlvalidateerror)。

标量解析用的 Schema 与 `Document.validate()` API 参见[自定义 Schema](custom-schema.md)。

### 转换（`to-json`、`from-json`） { #cmd-convert }

两个方向的命令都能自然地组合进管道：

```bash
$ pyrs-yaml to-json config.yaml
{
  "b": {
    "c": 2
  }
}

$ echo '{"name": "x"}' | pyrs-yaml from-json -
name: x
```

### 多文档流 { #multi-doc }

添加 `-A/--all-docs` 将输入视为 `---` 分隔的文档流，而非仅处理第一个文档：

```bash
pyrs-yaml fmt stream.yaml -A                              # 重新格式化每个文档
pyrs-yaml get stream.yaml '$..name' --format text -A      # 跨文档查询
pyrs-yaml to-json stream.yaml -A                          # 输出文档 JSON 数组
pyrs-yaml set stream.yaml "$.retries" 5 -A                # 编辑每个文档
pyrs-yaml move stream.yaml "$.src" "$.nested" -A          # 在两端路径可解析的文档上移动
pyrs-yaml validate stream.yaml --schema-file s.yaml -A    # 失败时报 "document N"
```

支持 `fmt`、`get`、`set`、`delete`、`rename`、`sort-keys`、`move`、`validate` 与 `to-json`。输出以标准 `---` 分隔符连接；编辑命令在路径可解析的文档上生效，仅当无任何文档匹配时失败。

### Markdown front matter（`frontmatter`） { #cmd-frontmatter }

```bash
$ pyrs-yaml frontmatter post.md
title: Hello

$ pyrs-yaml frontmatter post.md --body-out body.md   # 同时拆分正文
```

页面没有 front matter 时退出码为 `1`。库 API 详见 [Markdown 头信息](frontmatter.md)。

### YAML Test Suite 合规率（`compliance`） { #cmd-compliance }

```bash
pyrs-yaml compliance [--json] [SUITE_DIR]
```

针对 [yaml-test-suite](https://github.com/yaml/yaml-test-suite) 语料运行解析器（默认检出位置：`./Reference/yaml-test-suite`），按套件分区打印通过/失败统计——便于将 pyrs-yaml 与其他 YAML 实现进行对比评估。

### 与另一个 CLI（`pyq`）的差异 { #diffs-pyq }

`pyrs-yaml` 与 `pyq` 共享 13 个动词——`fmt`、`get`、`set`、`delete`、`rename`、
`sort-keys`、`move`、`frontmatter`、`validate`、`to-json`、`from-json`、`to-toml`
和 `from-toml`——但二者并非彼此的替代品。在同时驱动两者写脚本之前，有三点差异
值得了解：

- **参数顺序。** 本 CLI 把文件参数放在最前；`pyq` 把路径放在最前、文件放在
  最后：

    ```bash
    pyrs-yaml set config.yaml "$.port" 8080
    pyq set '.port' 8080 config.yaml
    ```

    同样的 FILE 与 PATH 位置差异也适用于 `get`、`delete`、`rename`、`sort-keys`
    和 `move`。
- **旗标。** `--string`、`--on-duplicate`、`--duplicate-keys` 与
  `--format`/`-f`/`-o` 只存在于 `pyrs-yaml`；`--raw`、`--json`、`--no-doc` 与
  过滤动词（`select`、`sort`、`unique`、…）只存在于 `pyq`。
- **路径语法。** `pyrs-yaml get` 求值完整的 JSONPath，包括深扫（`$..host`）；
  `pyq get` 使用 JSONPath-lite 选择器，并借助过滤动词覆盖同样的目标。

### 退出码

| 退出码 | 含义 |
|--------|------|
| `0` | 成功 |
| `1` | 运行时错误——输入不可读、解析失败、无匹配、校验失败 |
| `2` | 用法错误——未知命令或选项 |

!!! tip "脚本化"
    错误走 stderr、数据走 stdout，因此 `pyrs-yaml` 可以干净地组合进管道：`pyrs-yaml get deploy.yaml '$..host' | sort -u`。
