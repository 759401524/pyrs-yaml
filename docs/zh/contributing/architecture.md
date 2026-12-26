---
title: 架构
lang: zh-CN
description: pyrs-yaml 的十二 crate 工作区、四个依赖层级、围绕 YAML 枢纽的六种格式引擎，以及保证描述不过时的门禁。
tags:
  - docs
status: new
---

<!-- workspace-crates: pyrs-ast, pyrs-event, pyrs-schema, pyrs-csv, pyrs-ini, pyrs-xml, pyrs-json, pyrs-toml, pyrs-yaml-core, pyrs-yaml, pyrs-yaml-cli, pyrs-direct-gate -->

## 架构

pyrs-yaml 是一组纯 Rust 引擎，配合 PyO3 绑定与 `pyq` 命令行工具。YAML 是唯一可编辑的枢纽；
其它格式都是交换辐条，文本被投影进枢纽再投影回去。工作区包含十二个 crate，分为四个层级，
所有依赖都只向下指向。

### 四个层级

- **L0 — 词汇。** `pyrs-ast` 持有节点模型与共享错误；`pyrs-schema` 持有不依赖任何引擎的标量规则。
- **L1 — 事件。** `pyrs-event` 定义事件词表，供事件生产者输出、供节点构建器读取。
- **L2 — 引擎。** `pyrs-yaml-core` 是 YAML 枢纽；`pyrs-json`、`pyrs-toml`、`pyrs-csv`、
  `pyrs-ini` 与 `pyrs-xml` 是交换辐条。
- **L3 — 边缘。** `pyrs-yaml` 是 Python 绑定，`pyrs-yaml-cli` 是 `pyq` 命令。

这里重要的只有方向：一个层级可以使用它下面的层级，绝不能反向使用，因此依赖图无环。
具体的依赖边由 `scripts/check_rust_python_decoupling.py` 从清单派生；本图是给读者看的投影，
不是门禁的输入。

```mermaid title="四个层级，单一方向"
graph TB
    L3["L3 · 边缘 — pyrs-yaml, pyrs-yaml-cli"]
    L2["L2 · 引擎 — pyrs-yaml-core, pyrs-json, pyrs-toml, pyrs-csv, pyrs-ini, pyrs-xml"]
    L1["L1 · 事件 — pyrs-event"]
    L0["L0 · 词汇 — pyrs-ast, pyrs-schema, pyrs-direct-gate"]
    L3 --> L2
    L2 --> L1
    L1 --> L0
```

## 工作区结构

根 `Cargo.toml` 声明的十二个成员，按层级分组：

| Crate | 层级 | 职责 |
|:--|:--|:--|
| `pyrs-ast` | L0 | `CustomNode`、`NodeMap` 与共享错误；AST 定义在这里 |
| `pyrs-schema` | L0 | 标量解析规则，不依赖任何引擎 |
| `pyrs-direct-gate` | L0 | YAML 直读资格判定，物理隔离于引擎以保持代码生成稳定 |
| `pyrs-event` | L1 | 事件词表，复用 AST 的标量样式与标签 |
| `pyrs-yaml-core` | L2 | YAML 枢纽：解析器、往返序列化器、保留注释的编辑、splice 文本拼装 |
| `pyrs-json` | L2 | JSON、JSONC 与 JSON5，带无树事件生产者 |
| `pyrs-toml` | L2 | TOML，带无树事件生产者 |
| `pyrs-csv` | L2 | 原生 CSV 与 TSV |
| `pyrs-ini` | L2 | INI 读写引擎 |
| `pyrs-xml` | L2 | 双向 XML |
| `pyrs-yaml` | L3 | PyO3 绑定，同时构建为 `cdylib` 与 `lib` |
| `pyrs-yaml-cli` | L3 | `pyq` 命令，直接链接引擎 |

上方的 `workspace-crates:` 标记是机器校验的声明。架构时效门禁会把它与清单中的成员集合比对，
并要求每个 crate 名都出现在本页正文中。表格和下图是同一集合的读者投影：只改其中一边，
正是门禁要拒绝的漂移。

## 共享词汇

AST 定义在 `pyrs-ast`，不在别处。`CustomNode`、`NodeMap` 与共享错误类型都在该 crate 中；
YAML 核心并不拥有第二套 AST。在 `crates/pyrs-yaml-core/src/lib.rs:37` 处，它只是用
`pub use pyrs_ast::{ast, error};` 重新导出。因此节点模型的修改总是从 `pyrs-ast` 开始。

`pyrs-schema` 持有标量解析规则，不需要拉入解析器或引擎，所以解析器可以单独复用。
`pyrs-event` 定义事件词表并复用 AST 的 `ScalarStyle` 与 `Tag`，这才让事件生产者与节点构建器
对标量含义达成一致。

## 六种引擎，一个枢纽

| 引擎 | Crate | 格式 | 角色 |
|:--|:--|:--|:--|
| YAML | `pyrs-yaml-core` | YAML | 可编辑枢纽；完整往返与编辑 |
| JSON | `pyrs-json` | JSON、JSONC、JSON5 | 交换辐条，带无树事件生产者 |
| TOML | `pyrs-toml` | TOML | 交换辐条，带无树事件生产者 |
| CSV | `pyrs-csv` | CSV、TSV | 原生交换辐条 |
| INI | `pyrs-ini` | INI | 双向交换辐条 |
| XML | `pyrs-xml` | XML | 双向交换辐条 |

枢纽拥有解析器、往返序列化器、保留注释的编辑原语以及基于 splice 的文本拼装。
内存映射读取路径是可选特性，不是默认行为。国际化消息与运行时 schema 路径仅支持 `std`。
CSV 与 TSV 由各自的引擎原生处理，INI 与 XML 是共享 AST 上的双向交换辐条，JSON 与 TOML
引擎还额外提供无需构建树的事件生产者。

```mermaid title="一个可编辑枢纽，五条交换辐条"
graph LR
    JSON["pyrs-json<br/>JSON / JSONC / JSON5"] --> HUB["pyrs-yaml-core<br/>YAML 枢纽"]
    TOML["pyrs-toml<br/>TOML"] --> HUB
    CSV["pyrs-csv<br/>CSV / TSV"] --> HUB
    INI["pyrs-ini<br/>INI，双向"] --> HUB
    XML["pyrs-xml<br/>XML，双向"] --> HUB
    HUB --> BIND["pyrs-yaml<br/>Python API"]
    HUB --> CLI["pyrs-yaml-cli<br/>pyq"]
```

值总能往返；只有某些 TOML 专属的排版形式无法复现。细节与固定的测试名在
`docs/dev/boundaries.md`，不在本页。

## 依赖方向

不变式是 L3 → L2 → L1 → L0，且没有回环。Rust/Python 解耦是测量出来的，不是声称出来的：
`scripts/check_rust_python_decoupling.py` 从各清单派生 Python 运行时 crate，
prek 钩子与 CI 强制执行结果。`no_std` 成员集合以同样方式派生——某个 crate 在自己的 crate 根
声明 `#![no_std]` 即加入——并由 `tests/test_no_std_gate.py` 与 `AGENTS.md` 检查。
本页刻意不手抄 `no_std` crate 清单：第二份清单就是第二个会过时的东西。

## 从文本到对象再回到文本

往返路由保留文档图。解析写入 `pyrs-ast::CustomNode` 值，事件由 `pyrs-event` 命名，
标量类型由 `pyrs-schema` 决定：

```mermaid title="解析流程"
graph TD
    A["YAML 文本"] --> B["从原始文本扫描注释与锚点"]
    B --> C["granit-parser → 事件"]
    C --> D["pyrs-event 事件词表"]
    D --> E["构建 pyrs-ast::CustomNode"]
    E --> F["pyrs-schema 解析标量类型"]
    F --> G["可选：合并键解析"]
    G --> H["可往返文档"]
```

序列化遍历同一个节点模型：

```mermaid title="序列化流程"
graph TD
    A["pyrs-ast::CustomNode"] --> B["写入锚点与标签"]
    B --> C["写入键与值"]
    C --> D["写入行内注释"]
    D --> E["递归处理子节点"]
    E --> F["YAML 文本"]
```

Python 对象路由则不同。`safe_load` 把每个别名展开成普通 Python 对象，
`safe_dump` 遍历的是 Python 对象图而非 `CustomNode`，所以两条路由都不保留锚点、别名或注释位。
往返路由（`parse(...).to_yaml()`）保留它们。两种行为都已在 `docs/dev/boundaries.md` 中固定，
改动任一条路由之前都应先读该文件。

## Python 绑定与 CLI

`pyrs-yaml` 是绑定 crate：为 wheel 构建 `cdylib`，为其它 Rust 使用者构建 `lib`；
PyO3 类型实现 `INPUT_TYPE`/`OUTPUT_TYPE`，签名类型使用双引号。昂贵的纯 Rust 工作——
解析、编辑、AST 序列化——运行于 `py.detach` 内；以遍历 Python 对象为主的工作保持内联。
`numpy` Cargo 特性门控的是 ndarray *路由*，而非某个依赖。该 crate 不持有 Rust 测试层，
并声明 `[lib] test = false`。

`pyrs-yaml-cli` 是 `pyq`。它直接依赖引擎而不依赖绑定，因此修改 CLI 永远不会触发
Python 扩展重建。

## 性能与边界

复杂度声明是算法性质，不是测量结果：

| 操作 | 复杂度 | 说明 |
|:--|:--|:--|
| 解析 | O(n) | 单遍处理 YAML 事件 |
| 序列化 | O(n) | 单遍处理节点树 |
| 往返 | O(n) | 解析加序列化 |
| 合并解析 | O(n × m) | n 个文档，每个文档 m 处合并 |
| 注释提取 | O(n) | 单遍处理原始文本 |

每个数字都是带命令的测量结果，所以本页不复述。`docs/dev/boundaries.md` 的
"What the split actually buys, counted" 一节给出依赖闭包计数与增量编译探针；
同一文件的 "The Rust test tier against the Python runtime" 一节给出测试层对比。
请用该节的 `cargo tree` 与预热后的 `cargo check` 命令复测，而不是引用旧读数。
指令数地板在 `docs/dev/perf.md` 与 `.ci/ir-baseline.json`，由 `python scripts/ir_gate.py`
在固定工具链上执行。

| 声明 | 真相源 | 命令 |
|:--|:--|:--|
| 每个 crate 的依赖闭包 | `docs/dev/boundaries.md` 的 "What the split actually buys, counted" | `cargo tree -p <crate> -e normal --prefix none` |
| 增量复检成本 | 同一节 | 预热 `cargo check --workspace`，加一行注释，统计 `Checking` 单元 |
| Rust 测试与 Python 运行时 | `docs/dev/boundaries.md` 的 "The Rust test tier against the Python runtime" | `cargo test --workspace --no-run`，再读 PE 导入表 |
| 指令数地板 | `docs/dev/perf.md` 与 `.ci/ir-baseline.json` | `python scripts/ir_gate.py`，使用固定工具链 |

## 这些声明的锚点

| 声明 | 真相源 | 门禁 |
|:--|:--|:--|
| 十二个 workspace crate | 根 `Cargo.toml` | `scripts/check_architecture_freshness.py` |
| `no_std` 成员 | 各 crate 根的 `#![no_std]` 声明 | `tests/test_no_std_gate.py` 与 `AGENTS.md` |
| 格式族 | `scripts/quality_matrix.py` 的 `FORMAT_ROWS` | `scripts/check_doc_freshness.py` |
| Rust/Python 解耦 | 各 crate 的 `Cargo.toml` | `scripts/check_rust_python_decoupling.py` |
| 引擎边界 | characterization 测试 | `docs/dev/boundaries.md` 与 pytest |
| Ir 指令数地板 | `.ci/ir-baseline.json` | `scripts/ir_gate.py` |
