---
title: pyq - Rust 原生 CLI
lang: zh-CN
description: 基于 pyrs-yaml-core 的 jq/yq 风格 Rust 命令行工具，支持 YAML、JSON、TOML、INI、CSV/TSV 与双向 XML，运行时无需 Python。
tags:
  - docs
status: new
---

`pyq` 是 Rust 原生命令行工具：`pyrs-yaml-core` 直接接入 jq/yq 风格接口，
运行时无需 Python。它与 Python 版 [pyrs-yaml CLI](cli.md) 互补；两者共享
同一内核以及一致的退出码与错误消息语义。

## 安装

```bash
cargo install --path crates/pyrs-yaml-cli   # 从源码检出安装
# 或在仓库内构建：
cargo build -p pyrs-yaml-cli --release      # -> target/release/pyq
```

## 查询（jq 风格）

```bash
# JSONPath-lite：点键、[n]、[-n]（Python 式负索引）、['key']、[*]
# 前导点可省略，单独 `.` 表示整个文档
$ pyq get '.servers[-1].host' inventory.yaml
web-3

# 通配符展开全部匹配，像 jq 一样流式输出：每个匹配一个
# YAML 文档（加 --json 则每行一个 JSON 值）
$ pyq get '.servers[*].port' --json inventory.yaml
8080
8081

# 文件为 `-` 或省略时读 stdin；--raw 输出裸标量
$ cat services.yaml | pyq get --raw .db.pool.size
20

# JSON 输出（保持键序）
$ pyq get '.servers' --json services.yaml
[ { "host": "web-1", "port": 8080 }, ... ]
```

## 过滤动词（jq 风格后处理）

结构化旗标，不是表达式语言——无论命令行旗标顺序如何，始终按固定管线
作用于匹配流：`select -> sort -> unique -> slice`，最后是 `join`。

```bash
pyq get '.servers[*]' --select 'port >= 1000' services.yaml
pyq get '.servers[*]' --sort-by host --desc services.yaml
pyq get '.tags[*]' --unique --skip 2 --take 5 blob.yaml
pyq get '.hosts[*]' --join ',' --raw inventory.yaml   # 单行裸文本
```

| 旗标 | jq 对应 | 说明 |
|------|---------|------|
| `--select 'PATH OP LITERAL'` | `select(.PATH OP LITERAL)` | OP 为 `== != > >= < <=`；字面量按 YAML 解析；路径缺失或类型不匹配一律 false（无 jq 全序） |
| `--sort-by PATH` / `--desc` | `sort_by(.PATH)` | 稳定排序；缺键排最后 |
| `--unique` | `unique` | 排序后去重，与 jq 一致 |
| `--first` / `--last` | `.[0]` / `.[-1]` | 互斥 |
| `--skip N` / `--take N` | `.[N:][…]` | 流切片 |
| `--join SEP` | `join(SEP)` | 仅限全标量流 |

## 编辑（yq 风格）

```bash
# 值是 YAML 表达式（JSON 也可，YAML 是其超集）
pyq set '.db.pool.size' 50 services.yaml          # 打印编辑后文档
pyq set -i '.db.pool.size' 50 services.yaml       # 原地回写文件
pyq set --create-missing '.a.b.c' 1 empty.yaml    # 自动创建中间层
pyq delete '.legacy_field' -i config.yaml
pyq sort-keys '$' -i config.yaml                  # 排序一层映射键
```

所有编辑都经由共享的 splice 引擎：只要文档布局符合条件，未触碰的行
（注释、空行、特殊空格）逐字节保持不变。

编辑后的文档经由与 `fmt` 相同的往返序列化器输出：注释、锚点与键序
全部保留；注入的值保持自身书写风格（`[1, two]` 保持 flow 风格，
`"true"` 保持带引号字符串）。

## 转换

```bash
pyq fmt k8s.yaml                 # 保留注释的规范化
pyq fmt --explicit-start cfg.yaml
pyq fmt --indent 4 --width 0 cfg.yaml   # 块缩进 4，纯量不换行
pyq fmt --sort-keys cfg.yaml     # 排序全部映射（整篇文档）
pyq fmt --indent 4 -i cfg.yaml   # 就地改写文件
pyq to-json config.yaml          # YAML -> JSON（保持键序）
pyq to-json --jsonc config.yaml  # AST 上保留的注释原样回写
pyq to-json --json5 config.yaml  # JSON5 写法（'x'、.5、+7、Infinity）
pyq to-toml compose.yaml
pyq from-toml Cargo.toml         # TOML -> YAML
pyq from-json package.json       # JSON -> YAML
pyq from-json --duplicate-keys first_wins package.json # 重复键保留首次值
pyq from-json --duplicate-keys error config.json       # 拒绝重复键：stderr + 退出码 1
pyq from-json --jsonc --duplicate-keys error app.jsonc # JSONC 上同样应用策略
pyq to-json --input jsonc --duplicate-keys error config.jsonc # `--input` 路径上同样应用策略
pyq get '.a' --input json5 --duplicate-keys first_wins data.json5 # 与 load_json5(first_wins) 一致
pyq validate --input jsonc --duplicate-keys error config.jsonc # 只校验、不输出
pyq to-json --input json --duplicate-keys error config.json # JSON 家族同样适用四种策略
pyq validate --input json config.json       # 与 JSONC/JSON5 共用引擎与解析检查
pyq from-ini settings.ini        # INI -> YAML（值均为字符串）
pyq to-ini config.yaml           # YAML 枢纽 -> INI（规范的单种拼写）
pyq from-csv table.csv           # CSV -> YAML（表头行成为各行的键）
pyq to-csv config.yaml           # YAML -> CSV
pyq from-csv --input tsv rows.tsv # TSV：同一引擎，改用制表符
pyq from-xml document.xml       # XML -> YAML
pyq to-xml document.yaml        # YAML 枢纽 -> XML（规范的单行拼写）
pyq validate k8s.yaml            # 解析检查：成功打印 `ok`，解析错误则退出码 1
pyq frontmatter README.md --body-out body.md # 分离 Markdown front matter
```

上表中的 `validate` 只做解析检查：成功时打印 `ok` 并以 `0` 退出；失败时把解析错误写到
stderr，以 `1` 退出。JSON Schema 校验是 Python CLI 的动词：请使用
`pyrs-yaml validate --schema <schema.json>`。

`from-json --duplicate-keys` 决定解析时如何处理重复的成员名：`as_is`（默认，保留最后一个值与
首次键位）、`last_wins`（同上，语义显式）、`first_wins`（保留第一次的值与键位）、`error`
（拒绝整篇文档：键名、路径与 0 起始位置写入 stderr，退出码 1）。该标志可与 `--jsonc` /
`--json5` 及 `--json` 组合：策略作用于解析期，因此重新序列化出的 JSON 也反映胜出的值。
四个取值与 Python API `load_json*` 的 `duplicate_keys` 参数逐字一致。

所有通过共享 `--input` 选项读取的命令（`get`、`diff`、`merge`、`to-json`、
`to-toml`、`validate`）也接受该标志，取值与默认值 `as_is` 完全相同。它现在作用于
**整个 JSON 家族**：`--input json|jsonc|json5`、`--input auto` 命中的 `.json*` 文件，
以及显式指定 `--input json` 的 stdin。重复键默认保留最后一个值；`error` 以
`pyq: JSON parse error:` 文案拒绝，消息含键名、JSON 路径与从 0 开始的位置
（退出码 1、stdout 为空）。`--schema` 对 JSON 家族无效果；数值保留源码拼写。
其他格式与 `to-csv` 不受影响，未显式指定 `--input` 的 stdin 仍走 YAML 引擎。

输入格式按文件扩展名识别（`.json`、`.jsonc`、`.json5`、`.toml`、`.ini`、`.csv`、`.tsv`），
可用 `--input yaml|json|jsonc|json5|toml|ini|csv|tsv` 覆盖。JSON 家族统一使用原生
`pyrs-json` 读取器：`--input json` 遵循严格 RFC 8259，十六进制/八进制数值、`.5`、
尾逗号、无引号键与注释都会被拒绝（需要这些写法请用 `--input json5`）。JSONC/JSON5
的注释挂在 AST 上——`pyq to-json --input jsonc --jsonc` 可完成保留注释的往返。
`--all-docs` 下 JSON 按单文档读取（`to-json -A` 会包成单元素数组），遇到 YAML 的
`---` 分隔符则显式拒绝；`validate --input json` 走同一路径。

## 对比与合并

```bash
pyq diff base.yaml head.yaml           # 语义对比：相同退 0，有差异退 1
pyq merge base.yaml overrides.yaml     # 深度合并，右侧优先（同 yq `*+`）
pyq merge a.yaml b.yaml --replace-arrays
```

`diff` 比较解析后的值、结构与标签——注释、引号和排版属于格式噪声，
永不出现；差异路径以 `- .keep: x` / `+ .c: 4` / `~ .b: 2 -> 3` 形式打印。
`merge` 递归合并映射、追加倍列（`--replace-arrays` 则整体替换），
输出往返保留的 YAML。

## 退出码

- `0` 成功；
- `1`：路径缺失、解析失败或 TOML 无法表达的结构（null 值、非表格
  根）时向 stderr 输出 `pyq: <消息>`——与 Python API 相同的稳定消息。

## Shell 补全

```bash
pyq completion bash > /etc/bash_completion.d/pyq   # bash
pyq completion zsh  > "${functions[@]:0:1}/_pyq"   # zsh
pyq completion fish | source                        # fish
pyq completion powershell > pyq.ps1                 # PowerShell
```

## jq / yq 兼容壳

首个参数不是 pyq 子命令的 argv 会按 `jq` 1.8 或 mikefarah `yq` v4 解读，并翻译成等价子命令，为
这两个工具写的脚本可以原样跑在本二进制上。方言由二进制被调用的名字决定，所以指向本二进制的 `jq`
或 `yq` 软链接就像它替代的那个工具；`--as jq|yq` 可显式指定。

| 接受 | 含义 |
|------|------|
| `.a.b`、`.list[]`、`$.a`、`[0]` | 路径 → `pyq get`（yq 的 `[]` 即 pyq 的 `[*]`） |
| `.a.b = <字面量>` | 赋值 → `pyq set --create-missing` |
| `del(<路径>)` | 单个路径 → `pyq delete` |
| `select(<相对路径 OP 字面量>)` | → `pyq get --select`，以及单个尾部 `\| select` 管道 |
| `jq -r`、`yq -r/--unwrapScalar` | 裸标量（yq 下默认开启） |
| `yq -i/--inplace` | 原地改写文件 |
| `yq -N/--no-doc` | 打印流时不带 `---` 分隔符（yq 下默认开启） |
| `-o json\|yaml`、`-p json\|yaml\|toml\|ini` | 输出与输入格式 |
| `-f PROG`、`--from-file F` | 从文件取表达式，再按普通表达式判定 |

凡是壳无法给出与真工具同一份文档的，一律**点名拒绝**、退出码 2、stdout 为空，绝不静默忽略。集合至少包含 jq 的
`--arg`/`--argjson`、`-s`、`-c`、`-S`、`--stream` 以及 jq 模式下的任何编辑表达式（pyq 写 YAML，
jq 写 JSON）；yq 的 `-n`、`-e`、`-P`、`--expression`、`--split-exp`、`--front-matter`、
`--xml-*`/`--lua-*`/`--csv-*` 各家族与字符串插值；除单个尾部 `select` 之外的管道；序列切片
（`[a:b]`，两个真工具都收，而这个选择器无法寻址）；以及一切函数（`keys`、`length`、
`map`、`to_entries`、`env` 等）。

两种形状按真工具的方式作答：文档里没有的路径打印 `null`
并以 0 退出，一条都没选中的 `select` 什么都不打印并以 0 退出，而原生
`pyq get` 把这两者都报成失败。有一处外观差异是有意保留的：字面量带引号的
赋值（`yq '.a.b = "x"'`）照 pyq 收到的写法保留引号，yq v4 则改写成不带引号
的形式；重新读入的文档完全一致。

接受表不是手写的期望值。`crates/pyrs-yaml-cli/tests/dialect_vs_reference.rs` 在 `PATH` 上能找到
真 `jq` 与真 `yq` 时就去跑它们，并逐字节比较 stdout；它拒绝把工作区内的任何文件当参考——拿自己的
副本做比较对象的探针什么都证明不了。

## 能力范围

| 能力 | pyq | pyrs-yaml CLI（Python） |
|------|-----|--------------------------|
| 查询 / set / delete / 格式化 / 转换 | ✅ | ✅ |
| 动词后处理（`select`/`sort`/`unique`/…） | ✅ | — |
| 布局钉死编辑（splice 引擎） | ✅ | ✅ |
| 路径级 sort-keys | ✅ | ✅ |
| 多文档查询流（`-A`：get/fmt/to-json） | ✅ | ✅ |
| rename / move / frontmatter / `validate`（解析检查） | ✅ | ✅ |
| 多文档编辑（`-A` 覆盖全部编辑命令，`to-json -A`） | ✅ | ✅ |
| append / insert / diff / merge / to-csv / to-ini / to-xml / from-csv / from-ini / from-xml / completion | ✅ | — |
| JSON Schema 校验（`validate --schema`）、to-jsonc / from-jsonc / to-json5 / from-json5 / compliance | — | ✅ |

两者均经由同一核心 plan/splice 引擎做版式钉死的编辑。对多文档流，`pyq -A` 更进一步：每个文档独立 splice 状态，未触碰的文档和所有 `---` 分隔行逐字节保持原样，布局异常的文档单独回退（`to-json -A` 输出 JSON 数组）。Python CLI 仅存的差异是按注册的 CustomType 校验——那是 Python 层的概念。

## 与另一个 CLI 的差异

`pyrs-yaml` 与 `pyq` 共享 13 个动词——`fmt`、`get`、`set`、`delete`、`rename`、
`sort-keys`、`move`、`frontmatter`、`validate`、`to-json`、`from-json`、`to-toml`
和 `from-toml`——但二者并非彼此的替代品。在同时驱动两者写脚本之前，有三点差异
值得了解：

- **参数顺序。** Python CLI 把文件参数放在最前；`pyq` 把路径放在最前、文件放在
  最后：

    ```bash
    pyrs-yaml set config.yaml "$.port" 8080
    pyq set '.port' 8080 config.yaml
    ```

    同样的 FILE 与 PATH 位置差异也适用于 `get`、`delete`、`rename`、`sort-keys`
    和 `move`。
- **旗标。** `--string`、`--on-duplicate` 与 `--format`/`-f`/`-o` 只存在于
  `pyrs-yaml`；`--raw`、`--json`、`--no-doc` 与过滤动词（`select`、`sort`、
  `unique`、…）只存在于 `pyq`。两个 CLI 都有 `--duplicate-keys`，但命令范围不同：
  `pyq` 的 `from-json --json|--jsonc|--json5` 与 `--input json|jsonc|json5` 读取路径
  （`get`、`diff`、`merge`、`to-json`、`to-toml`、`validate`）都接受
  `as_is`、`error`、`last_wins`、`first_wins`（默认 `as_is`）；
  Python CLI 的 `from-json*` 命令没有该参数；其读取 YAML 的命令用它处理 YAML 键。
- **路径语法。** `pyrs-yaml get` 求值完整的 JSONPath，包括深扫（`$..host`）；
  `pyq get` 使用 JSONPath-lite 选择器，并借助过滤动词覆盖同样的目标。

## 另见

- [命令行工具](cli.md) — Python 版 `pyrs-yaml` 命令
- [TOML、JSON 与 INI 格式](formats.md) — 库侧转换 API
- [原地编辑](editing.md) — `pyq` 编辑所依赖的往返模型
