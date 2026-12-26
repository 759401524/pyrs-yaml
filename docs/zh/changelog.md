---
title: Changelog
lang: zh-CN
description: pyrs-yaml 项目的完整变更日志，记录所有版本的重要变更、新增功能和性能优化。
tags:

- docs
status: new

---

## 变更日志

本文件记录该项目的所有重要变更。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-cn/1.1.0/)，
本项目遵循 [语义化版本](https://semver.org/spec/v2.0.0.html)。

### [Unreleased]

#### 新增

- **发布说明现从规范 changelog 派生** —— `publish.yml` 用
  `scripts/release_notes.py --tag "$TAG" --notes-file` 取代 `gh release create --generate-notes`，
  从 `CHANGELOG.md` 提取对应版本的折叠块与 `<summary>`（标签、折叠、摘要或正文缺失时退出 2）。
  `tests/test_release_notes.py` 锁定提取逻辑与 workflow 接线；`AGENTS.md` 补记 OIDC 可信发布与
  PyPI 按版本不可变约束，因此滞后的 v0.20.3 summary 只能在下个版本纠正。

- **对外能力声明现由 `FORMAT_ROWS.writer` 派生** —— 五处 storefront、两份 README 与四语首页和架构页
  均将 INI 与 XML 声明为双向，与 v0.20.3 已发布的 `to_ini` / `to_xml` 写入器一致。
  `scripts/check_doc_freshness.py` 新增 R5 规则：禁止对任何 `writer=True` 家族使用只读或无写入器
  限定，并要求正向双向表述；`prek.toml` 的钩子也覆盖这些页面。

### [v0.20.3] — 2026-12-25

<details markdown="1">
<summary>INI 与 XML 写回 · 内存安全边界契约 · fuzz、CI 与链接修复</summary>

#### 新增

- **本地化许可证页面链接已指向改名后的仓库** —— `docs/{en,zh,ja,ko}/license.md` 中的 8 条
  MIT/Apache 链接此前仍指向改名前的账号，现统一为 `Malone-Dev-X`，与树内其余链接一致。
  `tests/test_repository_links.py` 检查所有受跟踪文本文件中的旧仓库/文档 URL，并校验四份
  许可证镜像。本次不改版本。

- **仓库与文档链接迁移至新的 GitHub 账号** —— 所有仓库、徽章、文档、CodSpeed 与 zread 链接
  现指向 `Malone-Dev-X`；旧文档域名已返回 404。历史 GitHub actor 名与作者邮箱保持不变。
  本次不改版本。

- **内存安全边界成为可测量契约** —— 工作区中全部 11 处 `unsafe` 块（5 处 SSE2 载入、
  5 处 TOML 裸指针下钻、1 处 opt-in mmap 读路径）以及为其他地方 unsafe 辩护的 4 条
  不变量，现已登记在 `.ci/memory-boundary.json`。`scripts/check_memory_boundary.py`
  以 `(文件, 函数, 序号)` 而非行号锚定每处块，并双向失败：新增未登记块、已消失的
  登记项、被破坏的不变量，或 `py.detach` 内使用地址派生的身份键，都会使门禁变红；
  无法测量时退出 2。`tests/test_memory_boundary.py` 用变异测试证明每一种失败形态，
  并在运行时校验 `VALIDATOR_CACHE` 的 ABA 强引用。新的 `memory-boundary` CI job
  运行覆盖全部 unsafe 原语的 5 条定向 Miri 测试，并接入合并判定。

- **INI 写回开放：`to_ini` 与 `pyq to-ini`** —— INI 辐条现在是双向的。
  新的 `pyrs-ini` crate 迁入 `ini_to_node` reader，并新增确定性规范 writer
  （`key = value`、单空格、插入序、LF 行尾、无 BOM、无续行）。INI 没有官方语法，
  因此该拼写是约定而非标准。契约是分层的：C0 不承诺逐字节往返（注释、`=`/`:`
  与空白、缩进续行、空值、CRLF、`DEFAULT`、与版本绑定的行尾注释都会归一为同一棵树），
  C1 保证封闭 N1–N6 规则下的 `R(W(t)) == C_R(t)`，C2 保证
  `W(R(W(R(x)))) == W(R(x))`。A3 续行不在闭环域内；有 `[DEFAULT]` 时，Python
  `load_ini` 读回会多出继承键，那不是 Python 侧的 C1 承诺。无法写回的枢纽形状通过
  `ini-serialize-error` 以 `E-INI-001`..`E-INI-004` 拒绝。`parse_ini` 与
  `ini_roundtrip` 两个 fuzz target 已注册并加种，质量矩阵现读 INI
  `fuzz parse=yes`、`round-trip=yes`，parity 仍为 `n/a`。本次不改版本。

- **XML 写回开放：`to_xml` 与 `pyq to-xml`** —— XML 辐条现在是双向的。
  `pyrs-xml` 新增 `no_std` 写入器，把枢纽里单根的 `+` 前缀映射渲染为确定的单行 XML：
  属性按插入序、一律双引号、空元素统一 `<e/>`。往返是分层契约而非逐字节承诺：
  C0 明确放弃读取器规范化掉的七项字面拼写，C1 保证封闭 N1–N8 规则下的
  `R(W(t)) == C(t)`，C2 保证 `W(R(W(R(x)))) == W(R(x))` 且写入器输出必被自身读取器接受。
  无法写回的枢纽形状以 `E-XML-015`..`E-XML-018` 拒绝；`is_parse_error()` 现在区分
  十四个未改号的读取码与四个写入码，Python 绑定通过四语新增的 `xml-serialize-error`
  路由后者。新增 `xml_roundtrip` fuzz target、N1–N8 property tier、选项矩阵、
  ElementTree 对照、spec 表写入义务与 fixture 三元组。质量矩阵现把 XML 的
  `fuzz round trip` 记为 `yes`；本次不升版本。

- **XML 补上 parse-only fuzz target** —— `fuzz/fuzz_targets/parse_xml.rs` 对每段 UTF-8 字节流提出
  两个问题：默认上限（深度 256 / 节点一百万）下的 `from_xml`，以及紧上限（深度 1 / 节点 3）下的
  `from_xml_with_options` —— 后者让 E-XML-011 与 E-XML-012 分支几字节即可到达。两路结果都放在
  `let _ =` 中：typed `XmlError`（包括 DTD/ENTITY 拒绝）是引擎的答案、算 pass；只有 panic、
  栈溢出或 OOM 才是 bug，非 UTF-8 字节在两路调用之前就返回。三个单层 seed 分别覆盖 `+` 前缀映射、
  DTD 拒绝与嵌套多字节名称/实体。target 已注册进 `fuzz/Cargo.toml` 与 CI matrix，
  `seed_reach` 将其与 `parse_schema` 一并归入 `EXPLAINED_ABSENT` —— 两路都是 `let _ =`，
  被拒绝的 seed 仍会到达「两路不崩」断言。质量矩阵现在把 XML 的 fuzz parse 记为 `yes`；
  只读引擎本身未改动——此说法仅适用于 v0.20.0 时代的仅读引擎；XML 写回与 C0/C1/C2 分层往返
  同在本版本发布，见上方 `to_ini` 与 `to_xml` 条目。

- **CSV 的读写契约由两个 fuzz target 分别守护** ——
  `fuzz/fuzz_targets/parse_csv.rs` 要求 `from_csv` 接受的每棵树都能被 `to_csv_text` 写出、
  并被同一读取器重读；typed 拒绝算 pass，写入器拒绝自己读取器的产物则是 bug。
  `csv_roundtrip.rs` 要求写入器在规范化后收敛，断言 `S2 == S3` 与 `A1 == A2`，
  而不是照搬 TOML 的一次定点 `S1 == S2`：空字段会写成空行并被读取器跳过，
  因此 `a\n""\n` 第一轮漂移、下一轮收敛。U+FEFF 不再需要入口收窄：writer 现在把它作为
  plain 字段无法承载的字符加引号，于是 `bom-first-name.seed` 能到达断言而不再被跳过。
  质量矩阵现在把 CSV 的 fuzz parse 与 fuzz round trip 都记为 `yes`；
  两个 target 已进入 CI matrix、配有 seed，并纳入 `seed_reach` 测量。

#### 修复

- **合并门禁仅对有正证据的 macOS 排队超时取消做有限容忍** —— GitHub 的 `toJSON(needs)` 在矩阵 leg
  被队列放弃时给出 `abandoned` 而非 `cancelled`，macOS runner 迟迟未分配时会卡住 PR。
  `scripts/check_matrix_verdict.py` 现通过分页读取 run 的全部 jobs，仅豁免满足
  `conclusion=cancelled`、`status=completed`、`runner_name=""`、`runner_id=0`、`steps=[]`、
  `created_at==started_at` 且排队 840–1560 秒的 macOS leg，以及其引发的下游 skip
  （`release-wheels` 后的 `compliance-report`，`build` 后的 `test` 与 `wheel-smoke`）；检查以
  `success` 解锁合并，同时输出显式 `DEGRADED` 审计表与 `::warning`，绝不宣称 GREEN。
  `ACCEPTED = ("success",)` 与严格 `verdict()` 基线不变：真 failure、无正证据或短时取消、
  Linux/Windows 取消一律 RED；连续 DEGRADED 改为渐进式豁免预算（streak 3→4、4→3、≥5→2 保底，
  仅正证据 macOS leg 计数，超出预算才 RED），取代曾令 PR #892 九轮重跑死锁的硬熔断。本次不改版本。
- **fuzz 轮次现在如实报告执行量、展示 libFuzzer 统计并跑满预算** —— `scripts/fuzz_rounds.sh`
  此前在仅跑 1 个 clean 轮后就打印 `no crash in 3 round(s)`、丢弃 clean 轮日志并 `break`，使最需要
  灵敏度的干净期只消耗三分之一预算，而有 crash 的 run 却跑满全部轮次。现在末行报告真实执行轮数与
  耗时（相对总预算），每轮从日志有界打印最多 12 行 `INITED`/`stat::`/`exec/s` 统计，clean 轮不再
  提前停止（无新 crash 输入的停止条件保留）。同时捕获 `cargo fuzz` 退出码：无 crash 文件且退出非零、
  日志含明确编译/启动错误标记时，把日志尾部打到 stderr 并以 3 退出（基础设施失败），把静默假健康
  变成显式 CI 失败；其余非零退出仅告警。以上行为均由 `tests/test_fuzz_rounds.py` 覆盖。
  本次不升版本。
- **wheel-smoke 改为按 OS 串行批处理** —— smoke 层原先展开为 12 个并发 leg（每个 OS 六个）；在
  PR #887 中 `macos-latest, 3.10` 连续五次被取消且日志为空，同批其他 macOS smoke 仅需 11–30 秒。现在
  每个 OS 只启一个 runner，用 `uv` 安装全部六个降级版本并逐个运行方言校验，并发峰值从 12 降至 2。所
  有 cell 与断言保持不变：覆盖契约不变、不删任何版本，verdict 仍将 `cancelled` 判为拒绝。本次不升版
  本。
- **Dependabot 的 lockfile 豁免现在按 PR author 判定，而非事件触发者** —— coupling 门禁只向 bot 授予
  `--allow-lockfile-bumps`，但 `ci.yml` 曾从 `github.actor`（workflow run 的**触发者**）判断调用方
  是不是 bot。手动 re-run 时该字段变成按键的人类（#878/#883 上为 `759401524`），于是 flag 被撤回、
  bot 的仅 lockfile PR 被当成需要 release note 的产品变更，required coupling check 一直红、
  automerge 再也不触发。该步骤现在读取 `github.event.pull_request.user.login`，即 PR author——
  无论谁触发或 re-run workflow，它都稳定为 `dependabot[bot]`。三种已知表示
  （`app/dependabot`、`dependabot[bot]`、`dependabot`）全部保留，与 merge gate 使用的精确集合一致。
  其他 author 仍需写 release note，且门禁仍要求所有变更路径都是 lockfile，所以这不是提权。
  本次不改版本。
- **Dependabot 的 lockfile 豁免适配了 GitHub 实际发送的 actor** —— coupling 门禁只向 bot 授予
  `--allow-lockfile-bumps`，但 `ci.yml` 只匹配 REST 拼写 `dependabot[bot]`。GitHub 实际把 actor
  报为 `app/dependabot`，导致该 flag 从未传入；所有仅改 lockfile 的 bump 都被当成需要 release note
  的产品变更，required check 一直红、PR 无法合并。该步骤现在接受三种已知表示
  （`app/dependabot`、`dependabot[bot]`、`dependabot`），与 merge gate 使用的精确集合一致。
  其他 actor 仍需写 release note。本次不改版本。
- **`main` 在合并前前进时，全绿的依赖 PR 不再失败** —— `main` 的分支保护启用了 strict，因此
  `Test matrix (all legs)` 为绿只在 head 等于 base 最新 commit 时才足以合并。当依赖 PR 的 CI
  结束后有另一个 PR 先落地，`gh pr merge` 会以「not up to date」拒绝落后的 head，automerge
  run 以 exit 2 结束。现在门禁只在该特定错误上重试一次：执行
  `gh pr update-branch <pr> --rebase`，再执行一次 `gh pr merge <pr> --rebase`。更新分支会触发
  新的 CI，新 head 必须在之后的 CI completed 事件里重新通过 required check 才会合并——PR 是
  重新进入门禁，而不是绕过门禁。其他合并失败、分支更新失败、或第二次仍落后都返回 2；
  `--explain` 不合并也不更新分支。automerge workflow 现在同时授予 `contents: write` 与
  `pull-requests: write`：更新 PR 分支会写 head ref，GitHub App token 只有该 scope 才被允许。
  本次不改版本。
- **`gh pr view` 返回 `OPEN` 与 `MERGEABLE` 时依赖更新也能再次自动合并** —— 门禁此前把 PR state
  与小写 `open` 精确比较，并用真值判断 `mergeable`；但 CLI 把这两个字段序列化为枚举
  `OPEN`（REST 为 `open`）与 `MERGEABLE`/`CONFLICTING`（REST 为布尔值）。因此全绿、仅改
  lockfile 的 PR #878 与 #883 两次被拒。现在 state 用 `casefold` 忽略大小写比较，
  `mergeable` 改为与精确集合（`mergeable`、`true`、`1`）匹配，非空的 `CONFLICTING` 再也不会
  借真值判断蒙混过关；`closed`、`MERGED`、其他枚举、`false` 与空值仍会被拒。
  这两处比较之外的行为没有变化。
- **Dependabot 不再提交会让 YAML 解析回归的 `granit-parser` minor 更新** —— 原先 cargo
  ignore 只挡 major，于是 `cargo-routine` group 的 PR 带来 `granit-parser` 2.0→2.2
  （minor），实测 YAML 合规率降到 99.26%，低于 99.5% 门槛（`DK95#2` / `QB6E#1`
  的无效 YAML 被接受）。两个 cargo entry 现在都 ignore `granit-parser` 的 major 与
  minor；patch 更新仍会提交，3.x 迁移另立 charter。根 entry 还整包 ignore
  `pyo3-build-config`：0.30 抬高 Python 3.8 floor，与 `abi3-py38` 冲突，floor
  变更与 `pyo3` 一样需要人工决策。两个有问题的 PR（#879、#880）已关闭；
  仅改 lockfile 的 `/fuzz` PR #878 不受影响。
- **GitHub 把机器人写成 `app/dependabot` 时依赖更新也能再次自动合并** —— 合并门禁此前只把
  `gh pr view` 的作者 login 与单一字符串 `dependabot[bot]` 比较，CLI 给出的
  `app/dependabot` 因此被拒；即使 verdict 为 success、改动仅限 lockfile，Dependabot PR
  也会一直挂着。现在门禁用精确集合识别三种已知表示（CLI 的 `app/dependabot`、REST 的
  `dependabot[bot]`、GraphQL 的 `dependabot`），未知 login（包括其他 bot）仍会被拒。
  作者判定之外无行为变更。
- **CI 改用 `rustup` 安装工具链，不再有可被 bump 的 action ref** —— 16 处 workflow 工具链步骤
  现在直接调用 runner 预装的 `rustup`。旧的第三方工具链 action 的 ref 被 dependabot 当成 action
  版本，反复提出对不存在的版本的 bump（如 `1.120`）并让 MSRV job 变红；`1.96` 下限现在是
  `rustup toolchain install` 的普通参数，没有 ref 可供 bump。工具链版本、component、target
  与 `CARGO_INCREMENTAL=0` 均保持不变，指令计数与运行时 baseline 仍可比；失效的 dependabot
  ignore 规则已删除（issue #875）。
- **Dependabot 不再因重复的 cargo entry 丢掉全部更新** —— 两个 cargo entry 都覆盖 `main` 上的
  根 workspace，导致 Dependabot 拒绝整个配置并停止所有 ecosystem。fuzz entry 现在只管 `/fuzz`；
  根 entry 承担常规更新分组与 granit major ignore，并用 merge gate 的 `Cargo.toml` 路径规则
  替代原先仅针对 PyO3 的 `allow` 加 `python-floor` label，以保护 Python 3.8 下限。
  `python-floor` label 仍可作为通用的人工停止标记。
- **XML 注释的规范化项计数改为七** —— 两处 `pyrs-xml` 模块注释列举了七项却写"六项"，
  现已与引擎及四语格式指南一致。仅注释改动，行为不变。
- **补齐 XML 文档的只读契约声明** —— 四语格式指南补上引擎一直在做的第 7 项规范化（属性间
  空白），四语 pyq 指南的转换示例补上 `pyq from-xml`，front matter 同时列出 CSV/TSV 与
  XML。引擎行为未变，所有 XML 示例仍可运行且输出与注释一致。该只读契约仅指 v0.20.0 时代范围；
  v0.20.3 的双向 XML 契约与七项规范化见上方 `to_xml` 条目。
- **列名为 U+FEFF 的 CSV 列不再被当成文档 BOM** —— `must_quote` 过去给分隔符、引号、换行与
  边缘空白加引号，却漏了 U+FEFF；于是首列名恰好是 BOM 时会被原样写到 byte 0，
  下一次读取被当作文档 BOM 剥掉，两个空列名以 `E-CSV-003` 被拒绝（issue #863）。
  现在 writer 对字段中任意位置的 U+FEFF 都加引号 —— 与 `pyrs-schema` 对 YAML 标量的既有
  规则一致 —— `"\u{FEFF}",\n1,2\n` 因而能走过 CSV → AST → CSV → AST 往返，
  而真正的文档 BOM 仍会被剥掉。两个 CSV fuzz target 去掉了入口收窄并配上 BOM seed。
- **无 tag 的 alias 键不再让 writer 输出重复键** —— 当第二个 null 键令 `push_node` 丢掉某个值带
  锚定义的条目后，`repair_orphaned_anchors` 会把该定义内联进作为键的 alias。重建后的映射同时
  持有原有的 `k` 与内联的 `&b k`：整节点相等因 anchor 把它们分开，而 reader 对无 tag 标量键
  只按文本判等，于是 `to_yaml` 发射的文本被自己的 reader 以 `duplicate key` 拒绝
  （issue #865，libFuzzer `yaml_roundtrip` crash-bb3903fa / crash-8cbf0059）。
  `fold_rewritten_key` 现在也用 merge filter 的 `same_emitted_key` 身份折叠无 tag 标量键 ——
  这是 issue #810 bug A 的 tagged 分支的同族兄弟。两个 1-最小复现分别为 31 与 45 字节，
  已归档为 `former-crash-*` seed。
- **补齐 INI 在双读一致子集上的 property tier** —— `tests/test_property_ini.py` 从字母起始的文法
  生成任意段、键与值，并对每段文本提出两条不变量：`load_ini` 与仓库外的 iniconfig 2.1.x
  读取器必须得到同一棵树，且该树经过 YAML hub 的 `safe_dump` / `safe_load` 后保持不变。
  生成器只取 spec table 已一致定稿的形状（`=` 与 `:`、保留大小写的键、单行续行、值内冒号、
  空值），排除版本敏感的 `;` / `#` 尾注与整行注释，并在生成期就杜绝 DEFAULT、重名、裸行与
  缺失段头。质量矩阵的 INI 由 `no` 变为 `property=yes`。
- **INI 解析规则由独立实现交叉验证** —— INI 没有官方语法，
  `tests/test_ini_spec_table.py` 在每个 leg 对 iniconfig 2.1.x（本仓库之外独立维护）与
  `load_ini` 双读八条一致规则和五条显式钉死的分歧，全程不跳过。质量矩阵的 INI
  `authority` 现为 `yes`，对应盲区登记已闭合。CLI 的 `ini_to_node` mirror
  不在本次双读声明内。
- **merge 重挂到 alias 键上的注释在重新读取后保持原位** —— 读取器现在会接管写在 `? *alias`
  键上方的独立注释，也就是写入器发射该注释的同一个槽位。此前 merge 阶段把 `<<` 的注释搬到
  alias 键上，但重新读取时该注释仍处于待定状态，随后被值纯量收走，导致每次序列化都把它
  再缩进一层，`yaml_roundtrip` 永远无法收敛（libFuzzer crash-8fe3f76d）。alias 作为值或
  序列项时的行为不变：其注释仍交给下一个可以发射注释的节点。
- **补齐已发布 INI 的对外声明** —— `load_ini` 与 `pyq from-ini` 自 v0.16.0 起就已公开，
  但 README 格式 marker、包与 storefront 描述以及本地化首页都漏掉了 INI。现在这些声明将
  INI 标为只读，质量矩阵如实把缺席的测试层记为 `no` / `n/a`；文档一致性门禁也会报出
  storefront 漏掉的已发布格式。将 INI 标为只读仅描述 v0.20.0 时代范围；INI 双向写回与分层往返
  同在本版本发布，见上方 `to_ini` 条目。
- **空块标量与未闭合撇号同行时仍保留 chomping 指示符** —— 块头扫描现在只在该行引号确实闭合时
  才开启引用区域。纯量键文本以 `? ` 后的撇号结尾时（`< ? ': |+`），此前会开启一个不存在的
  单引号区域并吞掉 `|+`；第一次发射被重读为 Clip，第二次就丢掉 `+`（issue #852，libFuzzer
  crash-354b3046）。这是 issue #810 bug B 的同族情形——那一例的 `?` 跟在非空白字符之后，
  既有 run check 已将其拒绝；真正带引号的键仍在 sigil 之前闭合，行为保持不变。原输入末尾的
  CR 只是诱因：纯 LF 写法同样漂移，CRLF 写法反而收敛。

</details>

### [v0.20.2] — 2026-12-15

<details markdown="1">
<summary>wheel 构建 leg 的发布修复 · 无 `cargo` 时跳过 parity · `numpy` 可选依赖</summary>

#### 修复

- **无 `cargo` 或 `numpy` 时 wheel 构建 leg 不再失败** —— CLI parity 测试现在在模块级跳过，
  而不是在无 `cargo` 的 arch 容器中发生 collection 失败；文档 smoke 把 `numpy` 声明为可选依赖，
  free-threaded leg 缺少 `numpy` 时计为 skip，不再误报 finding。

</details>

### [v0.20.1] — 2026-12-15

<details markdown="1">
<summary>纯取值加载快路径扩展 · JSON 家族重复键策略 · 无 AST 的 JSON5 路线 · 统一 `pyq` JSON
引擎 · 本地 candidate-sync 守卫</summary>

#### 新增

- **更多纯取值 YAML 加载无需构建树** —— 当引号内、纯量或注释中出现 `&`（例如 URL 查询串
  `?a=1&b=2`），或出现合法的单文档结束标记 `...` 时，`safe_load` / `safe_loads` /
  `YAML().safe_load*` 仍走事件直接生成对象的快路径。产出、键序与诊断保持不变；真 anchor、
  alias、tag、merge key、隐式键和多文档流仍走 AST 路径，并由其给出权威诊断。

- **Rust 版 `pyq from-json` 现支持 `--duplicate-keys`** —— `as_is`（默认）、`error`、
  `last_wins`、`first_wins` 在严格 JSON、JSONC、JSON5 下与 Python API `load_json*` 的同名参数
  一一对应。该标志可与 `--json`、`--get` 及过滤动词组合；`error` 拒绝时把键名、JSONPath
  与从 0 开始的位置写入 stderr 后以 1 退出，非法取值由 clap 以退出码 2 拒绝。不传该标志时
  行为逐字节保持原样。

- **Rust 版 `pyq --input jsonc|json5` 读取路径现支持 `--duplicate-keys`** —— `get`、`diff`、
  `merge`、`to-json`、`to-toml`、`validate` 现提供与 `from-json` 及 Python `load_jsonc` /
  `load_json5` API 相同的四个策略：`as_is`（默认）、`error`、`last_wins`、`first_wins`。
  基于扩展名的 `auto` 识别会激活该策略；stdin 需显式指定 `--input jsonc|json5`。
  本条最初的范围说明（`--input json` 不纳入、`--all-docs` 不受影响）已由下方
  统一引擎迁移公告取代。对 JSONC/JSON5 而言，不传该标志时输出仍逐字节保持原样。

#### 变更

- **破坏性变更：`pyq` 用同一引擎读取整个 JSON 家族** —— `--input json|jsonc|json5` 现在
  统一经由 `pyrs-json`，四种 `--duplicate-keys` 策略因此对严格 JSON 同样生效。
  默认值为 last-wins（`as_is`）：显式 `--input json`、`--input auto` 命中 `.json` 文件、
  以及 stdin 显式传入 `--input json` 三条路径均是；重复键默认不再报错。`error` 以
  `pyq: JSON parse error: duplicate key: ... at $.path (line N, col N, 0-indexed)` 拒绝；
  语法错误统一使用该文案、退出码 1 且 stdout 为空。`--schema` 对 JSON 家族无效果，
  `--all-docs` 按单文档读取 JSON 并显式拒绝 YAML `---` 分隔符，`validate --input json`
  走同一路径。有意迁移影响逐条列出：(1) 过去被拒绝的重复键现在默认取最后一个值，
  需保留拒绝请传 `--duplicate-keys error`；(2) `get $ --input json` 由 flow 风格
  （`{"a": 1, "b": 2}`）改为 block 风格（`a: 1\nb: 2`），值不变；(3) 旧 YAML 读取器
  接受的非 JSON 写法（`0x1F`、`010`、`.5`、尾逗号、无引号键、注释）在 `--input json`
  下全部拒绝，需要这些写法请用 `--input json5`。Python API 行为不变，数值保留源码拼写。

- **重复键拒绝现在携带键路径和源码位置** — `ParseError::DuplicateKey` 的载荷改为
  `DuplicateKeyInfo`；元组变体、`Display` 和四语消息保持逐字节不变，`str(exc)` 与既有的键名比较不
  变。拒绝时 `YamlDuplicateKeyError` 实例带 `exc.path`、`exc.line`、`exc.col`；路径为 JSONPath 风格
  （`$.outer[0].k`），行列从 0 开始。JSON 注释折叠拒绝指向对象闭合处，YAML 带标签/复合键指向容器起
  点，两条路径都保持精确。默认、`as_is`、`last_wins` 与 `first_wins` 的每键开销不变。

- **新增 `load_json5_medium` 指令数门禁，锁定 #843 加入 `load_json5` 的
  `json5_fast` AST-free 路线** —— 回退到二遍 AST 结算或每键成本膨胀都会推动该地板；
  复合路线守卫要求 `json5_fast` 接受文档且 `json_fast` 必须 bail，拒绝按错误路线定价。
  binding harness 通过新 seam `bench_load_json5` 复用共享 `MEDIUM_JSON5` fixture 测量；
  enforcing image 权威地板为 63,873,270 条指令；容差仍为 0.5%，`session.rs` 不变。
  该地板锁定路线，不宣称复现 3.52 倍的同 session wall-clock 比值。

- **JSON / JSONC / JSON5 加载器现在完整支持四种重复键策略** —— `load_json`、`load_jsonc` 与
  `load_json5` 均接受 `duplicate_keys` 的四个取值：`"as_is"`、`"error"`、`"last_wins"` 与
  `"first_wins"`。`as_is` 为方言默认：后一个值胜出、键位保持首次出现位置，绝不拒绝；
  `first_wins` 保留首次的值并把被折叠侧的注释迁到存活值；`error` 抛出带解码后键名的
  `YamlDuplicateKeyError`，包括此前被注释分键折叠掩盖的重复。两个 opt-in 策略跳过全部字节快路径，
  只做一次 AST 解析；默认值与文法均未改变。

- **load_json 现在可以在一次严格解析中拒绝重复键** —— `load_json(text, duplicate_keys="error")`
  对重复成员名抛出 `YamlDuplicateKeyError`，键名按转义解码后比较并检查嵌套对象；默认值和其余取值
  保持 last-wins。opt-in 跳过 AST-free 快路径，只做一次严格解析；事件流不变，非重复的语法错误
  仍使用 `json-parse-error`。

- **load_json5 现在可以直接读取配置型 JSON5，无需构建 AST** —— 有界字节扫描器直接处理注释、两种
  引号、ASCII 标识符键、尾逗号以及 JSON5 数值拼写；其余形式（`\u`、代理对、行续行、非 ASCII 文本、
  特殊空白、超出 `i64` 的整数）整篇回退到 AST 路线。值与错误语义不变；受控九批测量中，83 字节配置
  文档从回退的 1.855 µs 降到 0.527 µs（3.52 倍），比 `pyjson5` 的 0.788 µs 快 1.50 倍。两个字节
  扫描器现在都在 AST 的 1000 层容器上限处回退；路线测试改用强制 AST 回退作对照，不再经由
  Emit→YAML 重读（后者会把带符号十六进制整数变成字符串）。新增负十六进制对照语料，钉住
  `-0x1F` 必须为 `-31` 而不是源文本。

- **流事件现在在容器开始处携带源码的 flow 记法** —— 决策 7a（从暂缓的 YAML `from_events` 一半中拆
  分）：`MappingStart` 与 `SequenceStart` 带有 `flow` 标志，YAML 生产者直接从 granit 的
  `StructureStyle` 映射，TOML 对内联表与数组报告该值，JSON 因语法无此区分而始终报告 `false`。Python
  事件字典在每个事件上都带有该键。新的逐方言层级测试检查流与树在树序上的记法一致（含嵌套），
  event-stream 设计文档记录拆分，ledger 记录暂缓的另一半。本次未添加 YAML `from_events`。

- **每个翻译文档页现在都在 front matter 中声明自己的语言** —— 四语 `site-i18n.md` 一直要求
  `lang` 字段，但 `docs/{zh,ja,ko}` 下的 123 页无一携带：该字段只出现在规范自己的代码示例里。
  现在每个翻译页都带有 `lang: zh-CN`、`lang: ja-JP` 或 `lang: ko-KR`；`check_doc_metadata.py`
  会拒绝缺失或写错标签的翻译页，以及带 `lang` 字段的规范英文页，四语规范页面也写明同一规则。
  这是源码级门禁——站点的语言切换按目录键控，渲染出的页面无法暴露错误标签。

- **safe_dump 现在可以保留真正共享容器的身份，opt-in**——调用 `safe_dump(graph, share_aliases=True)`
  时，对象图多次到达的 dict/list/tuple 在首次写出时携带 `&id001`，之后的引用写作 `*id001`，与
  PyYAML、ruamel 对同一对象图的输出形态一致（默认拼写重复子树，是已记录的形状丢失）。默认输出逐字节
  保持历史形态且完全不运行身份扫描：enforcing image 实测默认开启版本使 `safe_dump_*` 的 Ir 上升
  13-29%，裁决改为 opt-in。标量不进入身份表——Python 会驻留小整数与短字符串——因此无共享图在两种模式下
  逐字节相同。环引用在两种模式下都以 `YamlMaxDepthError` 拒绝：默认走满深度守卫，opt-in 在精确重入点
  拒绝；load 侧不变，重读带锚文档仍返回全新对象。`.pyi` 已为新参数再生成。safe_dump_small 的 Ir
  floor 已按维护者裁决重钉到 enforcing image 实测值（+0.55%），这是 opt-in 参数的固有 API 代价。

- **alias 节点现在携带元数据，包括 `*name` token 的字节区间** —— `CustomNode::Alias`
  此前是唯一不带 `NodeMeta` 的变体：alias 没有 `source_range` 也没有注释槽，下游所有
  alias 特判都能追溯到这个缺口。解析器现在为每个解析出的 alias 记录 `*name` token 的
  精确区间；布局契约自我复核通过（`size_of::<CustomNode>()` 仍为 128 字节）。身份语义
  不变：alias 仍按名字哈希与比较，alias-as-key 折叠不受影响。行为红线全部保持——尾注
  仍 re-home 到所属键；alias 用作键或列表项的文档仍从 splice 路径回退（由缺区间的偶然
  排除改为显式排除）；所有 alias 编辑动词（含根路径）仍以 `cannot-edit-alias` 拒绝。

- **运行时证据门禁转为带标定容忍度的必需合并检查** —— 基于同一 commit 的 5 次 pinned-runner
  影子运行，容忍度标定为各场景最终成本比跨 run 最大向上偏差的 `1.5 ×`（`0.7329`）；最大偏差
  由 `parse_holdout_ndjson`（成本比约 0.26，进程启动抖动是最大噪声源）主导。作业从独立影子
  workflow 移入 `ci.yml` 并加入 `matrix-verdict` fan-in，影子 workflow 删除；基线中记录了标定
  方法、逐场景偏差明细与 runner 运行来源供审计。超线的性能回归现在会使 `Test matrix (all legs)`
  转红，而不再只是被报告。

- **jq/yq 兼容外壳的原生命令清单现在由测试钉在 clap 命令树上** —— `compat.rs` 的
  `NATIVE_COMMANDS` 判定 argv 首词是 pyq 自身语法还是 jq/yq 表达式，但此前没有任何测试把它
  与 clap `Command` 枚举绑定：只往 `lib.rs` 加新 verb 时，壳会把它当表达式无声翻译，而所有
  门禁保持全绿。新增 crate 测试从 clap 运行时 API 派生子命令集合（绝不手抄第四份清单）并
  断言全等，失败消息点名漂移的一侧。cli-parity prek 钩子的触发文件现在也包含 `compat.rs`。

- **CLI parity 门禁将两条命令面绑定在一起，并修好它发现的两处文档漂移** ——
  `scripts/check_cli_parity.py` 从 `app.py` 度量 Python CLI 的动词（装有 cli extra
  时还会与已注册的 cyclopts `App` 交叉核对），从 `lib.rs` 里的 clap `Command` 枚举
  度量 pyq 的动词——绝不抄手写清单——并把两者对齐到三组声明集合：13 个共享、
  5 个 Python 独有、9 个 pyq 独有。某一侧无法度量时以退出码 2 拒绝，绝不读作
  通过。prek 钩子覆盖两侧 CLI 源码，门禁自测在合成树上反证每一种判定。支撑它的
  审计还暴露了两处文档失实，已在四种语言中修复：pyq 指南记载了 pyq 从未有过的
  `pyq validate --schema`（JSON Schema 校验是 `pyrs-yaml validate --schema`），
  其能力范围表把只有 pyq 实现的 `append` 与 `insert` 记在了 Python CLI 名下；
  两份 README 的命令清单漏了 6 个转换动词与 `completion`。两份指南各新增
  “与另一个 CLI 的差异”小节，覆盖参数顺序、单侧旗标与路径语法。门禁的静态与 live 交叉核对——
  app.py 装饰器对已注册的 cyclopts `App`——现在也有了自己的反证测试。

- **运行时证据门禁对不完整的 bootstrap 子集改为拒绝，而非崩溃** ——
  `--bootstrap --update --only <场景>` 此前会在测量之后因未选中场景在空壳基线里留下的空
  ratios 列表而带 traceback 崩溃（`ValueError: median of no rounds`）。门禁现在在任何样本
  预算被消耗之前就拒绝，逐一列出将保持为空的场景，且绝不写入不完整基线；已提交证据中格式
  损坏的行（缺计时数组的样本、非对象的样本行、非数值的记录比值）同样以干净的 exit 2 拒绝，
  而不是崩溃。

- **新增影子期运行时证据门禁，记录留出集真实输入上的墙钟成本** —— 独立 workflow 将逐进程
  样本、以节奏探针归一化的成本比与完整来源信息作为产物报告，但不加入必需的 fan-in。调参集与
  留出集互不重叠且经哈希校验；不计时的重算钩子核对全部已提交比值；后续切换为强制门禁由显式
  开关守护。

- **架构门禁堵住两处声明绕过** —— R2 现在按完整词匹配 crate 名，`pyrs-yaml` 不再能从
  `pyrs-yaml-core` 或 `pyrs-yaml-cli` 借名通过；同一行出现第二个 `workspace-crates:` 标记时
  直接拒绝测量，不再静默忽略。

- **四语架构页现在列出全部十个 workspace crate** —— 工作区从两个 crate 增长到十个之后，四语
  页面仍画着两 crate 的结构树。新增 `check_architecture_freshness.py` 门禁从根 `Cargo.toml`
  派生 crate 集合，要求四语页面各有匹配的 `workspace-crates:` 标记，并拒绝标记中的 crate 名
  未出现在该页正文的情况；prek 钩子同时覆盖声明与真相源两侧。

- **对外描述现已列出所有已发布格式** —— PyPI、文档站点、crate 清单、Rust crate 文档与
  Python 包 docstring 在 CSV/TSV 与 XML 发布后仍只列五种格式。文档时效门禁现在从
  `FORMAT_ROWS` 派生已拥有格式，并逐一核对每处对外描述；新增引擎会让门禁变红，直到
  所有读者可见的描述都更新。

- **指令门禁现在覆盖 CSV 桥接** —— 跨格式 writer 检测改为从 `FORMAT_ROWS` 派生，而非手写清单，
  新的 writer family 会自动进入盲区检测。新增两个场景计量 `to_csv`/`from_csv`，enforcing image
  基线已包含两者。

- **文本到文本的转换会释放 GIL** —— 六个 `from_*` 格式转换器以及 `to_toml`/`to_csv` 的序列化段
  现在运行于 `py.detach` 内，大型转换不再在整段调用期间阻塞其它 Python 线程。Python 可见签名不变。

- **指南示例会与实际构建产物校验** —— 新门禁执行四种语言指南中的 Python 代码块（486 块），
  跳过签名桩、I/O 与预期异常示例；扩展缺失或陈旧时拒绝测量，不报无法验证的绿。

- **对外格式表述现已与代码树和最近发布相互核对** — 新增 `check_doc_freshness.py` 门禁，将两份
  README 与最近发布段的显式格式标记，同 `FORMAT_ROWS` 实际拥有的引擎进行比对；若 `ROADMAP.md`
  的 Planned 表仍把已发布格式标为进行中，或「No scope」版本早于最新发布，则拒绝通过。v0.20.0
  正是踩过这一类问题：CSV/XML 已发布，README 却还写着五种格式，路线图仍把它们列为进行中。

- **Ir baseline 刷新可一次重指所有引用地板** — 检查脚本的 `--fix` 从 `.ci/ir-baseline.json`
  重写每个带 `ir-floor:` 标记的数值；按键控镜像的场景取指定 `@image` 行，其余取平铺列。标记本身
  不变，无法解析的行会被拒绝，并以 LF 写回以免触发换行门禁。

- **CSV 与 XML 新增 property tier** — 生成的 CSV 网格经 `from_csv` / `to_csv` 必须逐字节复现，
  畸形输入被两个读取器一致拒绝；生成的 XML 文档中 `from_xml` 与 `load_xml` 必须给出相同值图。
  格式矩阵的 property 格从 `no` 变 `yes`，XML 无 writer，round-trip 格仍为 `n/a`。

- **musllinux wheel leg 的 apk 依赖现已在 tag 前检查** — 每周镜像漂移哨兵在
  `alpine:latest` 实跑 wheel 套件所需的依赖，免 Docker 检查器在 `publish.yml` 漏掉
  `py3-packaging` 等必需包时失败。

- **已知残留项现在带 owner 与每三个版本的复查期限** — `.ci/known-residuals.json` 的每一项记录
  角色 owner（与 `QUALITY_MATRIX.md` 一致）和上一次核对退出条件的版本。v0.20.0 复查发现五项
  均未达标，已在质量 ledger 中逐项写明理由并延期；下次复查在 v0.23.0，届时未复查则门禁变红。

#### 修复

- **XML 扫描器不再呈平方复杂度** —— 行/列定位改为从前置同步点推进，不再为每个 token 重扫整段
  前缀。两万元素文档从约 23 秒降到约 0.07 秒，错误位置逐字节不变。

- **修正三处 P0 文档不一致** —— 配置教程里点号的 `get()` 调用改用 `find()`（get 只做字面键查找），
  i18n 指南不再声称解析错误可本地化，路线图的失败 tag 段不再与已发布的 v0.20.0 冲突。

- **`workflow_dispatch` 触发的 `Publish` 现在标注 `SKIP_PUBLISH`，且不再调度 Release job** —
  非 tag ref 上曾出现所有 leg 全绿、三个发布步骤却全部跳过的运行，容易被误读为发布成功。
  运行标题现在明确标记为构建 canary，Release job 仅在 `refs/tags/` 上运行，
  `tests/test_publish_toolchain.py` 同时锁定这两个条件。

</details>

### [v0.20.0] — 2026-12-05

<details markdown="1">
<summary>CSV/TSV 与只读 XML 引擎 · pyq 拼写提示 · 显式键后空主体的截断标记</summary>

#### 新增

- **`pyrs-csv` 通过 YAML 枢纽所用的同一棵 AST 读写 CSV/TSV** —— 与 `pyrs-json`、`pyrs-toml`
  并列的新引擎 crate：表头行成为一组映射的键，每个单元格按 YAML 核心 schema 定型（`007` 仍是
  `007` 且解析为整数，`true` 是布尔值，空单元格是 null），而行走的始终是单元格的**源文本**，
  于是 CSV → YAML → CSV 一轮往返能逐字节复现原文。列数不齐的行与重名列名会被带位置拒绝，绝不
  悄悄补齐。调用点是 `pyq from-csv` / `pyq to-csv` 与 `pyrs_yaml.from_csv` / `to_csv` /
  `load_csv`；TSV 是同一个引擎换用制表符。CSV 在这里是交换格式 —— YAML 仍是唯一可编辑的表示。

- **`pyrs-xml` 只读地把 XML 读入共享 AST** —— 与 `pyrs-csv` 并列的新 `#![no_std]`
  引擎 crate：元素、属性、注释、处理指令和字符数据以 `+` 前缀映射（`+@attr`、
  `+content`、`+c_<n>`、`+p_<n>`），没有属性的纯文本元素仍是普通标量。`007`、
  `true` 这类文本保持字符串。DTD、`<!ENTITY` 和未声明的引用会在标记边界以稳定的
  `E-XML-*` 代码被拒绝，因此实体展开与外部读取从结构上不可能发生。调用点是
  `pyq from-xml` 与 `pyrs_yaml.from_xml` / `load_xml`，可用 `--no-comments` /
  `--no-pi` 与 `comments=` / `pi=` 丢弃相应部分。本切片没有写入方向：既无
  `to-xml` 也无 `to_xml`。

- **`pyq` 为拼错的命令和写偏的兼容表达式给出最接近的写法** ——
  `fro-xml` 提示 `from-xml`，`slect(...)` 提示 `select(...)`；刻意不存在的
  `to-xml` 仍按名拒绝，不给提示。没有文件参数、本应从 stdin 读取的命令，在 stdin
  是交互终端时改为打印一小段帮助并退出，不再挂起等待；管道输入与显式文件完全不变。

#### 变更

- **显式键自身含 block sigil 时，不再丢失空 body 的 chomping** —— issue #814 的三个
  `yaml_roundtrip` 崩溃输入都有形如 `0|,': |+` 的键：reader 的显式键 fallback 取行内
  *第一个* `|`，其后是 `,': |+`，头部文法拒绝，真正的行尾 `|+` 从未被尝试，空 body
  于是读回 Clip（每轮丢一个字节，八组 writer 形态全中）。fallback 现遍历行内所有 sigil，
  取第一个尾部文法规格合法的——与主扫描相同的"首个合法尾部"规则，因此引号键或 anchor
  内的 sigil 仍被拒绝（#800）。三个输入已作为可达 seed 落到 `fuzz/seeds/yaml_roundtrip/`。

- **属性层不再把 issue #812 形态的 chomping 漂移归入 `BlockRestyled`** —— 空 block body 声明
  `Keep` 且处于 block 上下文时，是唯一一处写入器逐字拼写 header、读取器也逐字读回的位置；
  因此 `|+` 读回 `|` 是丢失 header，而非归一化。`diff_trees` 现以 `effective_chomping` 判定该情形
  并记为 residual；引号/行内/flow 上下文/映射键位置没有 header 可丢，非 `Keep` 声明在声明与读回
  之间有读写规则，故均保留具名归一化。block scalar 生成器现可抽出空 body，使该形态由属性层而非
  仅由 fuzz 覆盖；新可达的空 plain token 写作 `~` 时归入 `NullToken`，不再当作 value 变化。
  最小 seed `? 0?,': |+` 由具名回归测试重放，在本次改动前该测试会失败。

- **幂等语料门禁现在把 issue #808 的两个发现输入作为可达 seed 收进语料** —— 显式键 seed 按
  解析出的 AST 计数（全语料 103，下限 93）；写入器里重复的 note 归属谓词（pair 行槽位、
  header 位置、marker 形态）合并为单一函数，且已记录的 1,944 条逐 shape 的 seed emission
  逐字节不变。

#### 修复

- **显式键后的空块标量在往返中保留 chomping 指示符** —— reader 报出的此类标量 span 起点落在
  结束键体的 `:` 上，比其 `|`/`>` 头部所在行低一行，导致指示符落在头部扫描范围之外，`|+`
  被读回为 `|`；下一次输出又丢掉 `+`（GitHub issue #812，libFuzzer `yaml_roundtrip`
  crash-5f393a17）。现在头部从显式键闭合行的上一行恢复，并沿用同一套尾部文法，避免把引号键内
  的 sigil 误认成头部。

- **Fuzzing 发现写入器会产出自家 reader 拒绝的文档** —— merge 展开的孤儿锚修复会把一个已被
  兄弟别名键碰撞掉的带 tag 键复活，于是一个映射里出现两个 `! ""` 键；被重写的带 tag 键现在用
  与 merge 过滤相同的身份谓词折叠。Chomping Keep 也能在显式键文本含 `?` 字符时存活：块标量头
  部扫描器不再把打开引号的 `?` 当指示符，除非它处于 token 起始位。

- **`to_yaml` 对 issue #800 找到的两种形态重新一轮收敛** —— 带注释值的 merge key 不再让键
  自身的注释在第二次格式化时于 pair 行与上一行之间来回迁移；显式键所对应的块标量，若引号键里
  含指示字符，其 `>` 不再遮蔽真正的 `|` 截断指示符。两个最小化输入现为具名回归测试与可达的
  fuzz seed。

</details>

### [v0.19.1] — 2026-11-23

<details markdown="1">
<summary>在调用点命名的策略 · 重复键 · 注释落点 · 读取器的注释上限 · 一轮收敛的编辑与发射 ·
按执法镜像键控的地板</summary>

测量历史 — 哪一次运行拒绝了什么、哪一处归因后来被撤回 — 住在
[`docs/dev/quality-ledger.md`](https://github.com/Malone-Dev-X/pyrs-yaml/blob/main/docs/dev/quality-ledger.md)。
这些说明只写调用者这边的变化。

#### 新增

- **`duplicate_keys=` 在调用点命名读者的重复键策略** — 一个开关，今天按身份给出四种答案：`a: 1` 挨着
  `a: 2` 抛 `YamlDuplicateKeyError`，`: 1` 挨着 `: 2` 折成后一对，`0set: 1` 挨着 `!base 0set: 2` 两
  对都保住、只有 `to_dict()` 拒绝，`'a': 1` 挨着 `a: 2` 抛错。`as_is`（默认）*就是*这些答案；`error`
  连空键与合并键一并拒绝，`last_wins` 正是 `allow_duplicate_keys=True` 一直以来的含义，而
  `first_wins` 保留先出现的那一对，并把被折叠那对的注释与锚点搬回幸存者身上。同时传入两种写法会被拒
  绝，一个无法识别的取值会说出它想指的四个值，每个读取入口点与十二个 CLI 命令都收
  `--duplicate-keys`。fuzz 目标按默认值解析，所以那三个具名的替代值还没进那一层。
- **`note_placement=` 与 `on_duplicate=` 把剩下的歧义交到调用点** — 在一对 `&a` / `!tag` 标头之下，
  写器曾把一个键对的行尾注释停在标头的缝隙里，而读者把它归档在上方；`note_first`（默认）按读取给出的
  位置写，所以第一次发射就是不动点，`header_first` 保留旧落点并注明它不安定。两个键也能拼出同一个名
  字，只靠一个标记或锚点区分，于是删掉其中一个后，重读时另一个仍应答那个名字；
  `delete(path, on_duplicate=...)` 答 `one`（默认）、`all` 或 `error`（`duplicate-key-target`，树不
  动），而 `delete_path_with_policy` 重跑锚点守卫，所以一个别名还在指着的定义是被拒绝，而不是悬空发
  出。
- **`load_json_lines(text)` 一次一行地读 NDJSON** — 一个每次 `__next__` 解出一个文档的迭代器，所以
  10,000 条记录的流整条读作 3.861 ms、读到首条记录 0.343 ms，对照逐行 `load_json` 的 8.440 ms；空
  行、只有注释的行与续行都以点名该行的方式抛出。可选的 `parallel` feature 给每个分片自己的汇与线程：
  200,000 行走一个汇是 112.3 ms、走 24 个是 18.9 ms（5.96x）。`parse_file` 增加一条可选的 `mmap` 路
  径，省掉一次整文件分配，默认关闭。
- **流在消费者说停时停下，而每个事件点名它的字节** — `parse_stream(..., on_event=...)` 原先把一切都
  收集完才第一次回调，所以回 `False` 仍要付整次扫描的代价；`EventSink` 现在返回 `ControlFlow`。
  `False` 停住的是一个格式事实：JSON/JSON5 在下一个事件的字节之前停住，TOML 停止发出（于是一个被拒的
  文档仍先抛），YAML 的适配器在不可中断的解析之后停止交付，于是 `load_stream` 仍是 YAML 的增量表面。
  每个 `StreamEvent` 都带 `offset`/`end`，事件字典也得到这两个键。dumper 接受加载器交回的那个元组
  （`safe_dump(safe_load("? [a, b]\n"))` 曾在被接受的输入上抛错）；一个嵌套的键序列仍抛
  `unhashable type: 'list'`。
- **测试层得到原先是暗的那几副面孔** — 跨格式的注释桥（`json -> jsonc` 与另外四对单向格式对从未被走
  过）、一层针对 JSON Schema 表面在 YAML 类型键上的属性测试、跨三种方言的 JSON 树等值，还会点名旧生
  成器到不了的那些家族的 Python 生成叶子（`bytes`、日期、`Decimal`、无界整数），以及一条拒绝任何没有
  调用点的公开可调用对象的 API 调用表面门禁 — 它发现 `get_plugin` 与 `YamlDocument.flush_source` 从
  未被调用。fuzz 语料也做了内务：未带种子的 artifact 归档为 `former-crash-*.seed`，每个目标带着它的
  发现开一张 issue，而每目标的种子计数被发布并被门禁管住。

#### 修复

- **一个别名唯一的定义被一次折叠丢掉时，现在在引用够得着的地方补一个** — 重复键折叠丢掉了定义 `x` 的
  那一对，而活下来的 `&x` 骑在一个落在别名之后的键上，于是 `*x` 出现在所有 `&x` 之上，而读者以自己的
  发射回一个 `found unknown anchor` 拒绝它。修复现在问的是这个名字是否在这次引用*之前*被定义，合并那
  一遍内联它删掉的幸存者，而 `delete_path` 也读键节点上的锚点。一个从别名改写而来的键在它落地的地方
  折叠，而以引号结尾的锚点名保住那个名字，不再在重读时打开一个被引节点。
- **五种往返形状在第一次发射就到达不动点** — 第一个条目在 `?` 标记体内的注释不再爬到标记之上，一个块
  序列的第一项保住它自己横杠之下的前置栈，一次标记提升不再跨过一层它不该跨的标头，一个注释不再于一个
  只带标记的闭合把它下方的行拉长时把一个值劈成两行，而删掉一个容器的最后一对也不再把自己的注释拖到键
  值对行上。每一个都曾是一条 `yaml_roundtrip` 或 `edit_yaml` 的 crash 输入；这些输入已归档为种子。
- **只有节点元数据能区分的键被拒绝** — 读者把带标记的键当作整节点比较，而写器正是拿样式与锚点做选
  择，于是它自己的发射回来是 `duplicate key`。键现在按标记与值跟踪，也就是 YAML 的标量等值，一次合并
  问同一个问题；两个被写器拼成一样的容器键会问写器一个容器键拼成什么，两个读回来相等就拒绝那份源。投
  影按键的文本取键，所以 `c: 0` 挨着 `!A c: "!"` 发出的条目被 TOML 读者拒绝、并被 `json.loads` 折成
  一项：两个写器现在都抛 `YamlSerializeError`，而 `to_dict`/`safe_load` 抛点名那段文本的
  `YamlTypeError`。`to_yaml()` 不变。
- **重复的 JSON 键把注释留在它替换掉的那个值内部** — 重复键折叠保住第一个位置与最后一个值，却只带着
  被丢掉的键与值节点上的注释，于是一个被丢容器*内部*的注释随之消失，而事件流仍在报告它。
  `subtree_notes` 现在按源次序收集一个节点及其之下的一切，而一个带注释的键夹在几个重复之间时留下最后
  一个值、不是倒数第二个。一个元素的两组注释落进同一个槽位而不是互相覆盖，而根的行尾注释由每一个入口
  点写出：`{"a": 1} // after` 不再往返成 `{"a": 1}`。
- **JSON5 引起一个只是看着像数字的字符串，而它的拒绝点名它自己的语法** — 裸令牌测试在自己的数字检查
  之前剥掉一个前导正负号，于是 `+-33337333333373333333733333` 被当成裸令牌发出，而这台引擎的读者拒绝
  它；只有落在一个无符号主体之上的前导 `+` 才是 JSON5 拼法，于是 `+7` 与 `+1.5` 保住它们的裸令牌，而
  这样的字符串被引起来。在键位置上，消息要求一个被引的键，而 JSON5 也接受一个裸标识符；措辞现在来自
  方言自己的那个标志，而严格 JSON 与 JSONC 保住它们自己的。
- **TOML 里那些没有槽位可住的注释现在被读了** — `to_toml("sec: # note\n  x: 1\n")` 返回
  `[sec]\nx = 1\n`：小节那一遍只读映射自己的行内槽位，而中枢把键行注释交在键节点上。同样没人读的还有
  五个成员注释槽位，而一个元素注释被写了两次。每一对都要付：执法镜像上 `to_toml_medium` +1.58 %、
  `to_toml_long_strings` +1.25 %。
- **一条点号路径像其它下降一样被限界** — `parse_inline_table` 把成员键路径铺在 `parse_value` 之外，
  而那里正是 `DEFAULT_MAX_DEPTH` 起作用的地方，于是 1,059 段被 `from_toml` 接受、被 1.1 的读者拒绝，
  一条长路径还能溢出原生栈（一个 2 MiB 线程上的 `0xC00000FD`）。两条下降现在共用一份预算：1,000 段可
  往返并定居，1,001 段是一个带类型的 `max depth exceeded`。
- **一个注册的处理器拥有它声称的那个标量** — 两个写器都先向数组路由与数字协议要答案、再问注册表，所
  以带 `numpy.ndarray` 的处理器输了，而一个只带 `__bool__` 的类写在 AST 路由发出的那一行之外；那项检
  查当初只为浮点形状写，于是一个带 `__index__` 的 `python_type` 被绕过，`Money(500)` dump 成一个裸整
  数。处理器查找现在在每一个位置都排在最前；一个 `int` 或 `int` 的子类保住整数拼法，而一个 `str` 处
  理器仍然不动文本。
- **转储一个 NumPy 数组不再终结进程（Python 3.15）** — 数组路由经 `rust-numpy` 强转那个对象并读它的
  内存，而 `cp315-abi3t` wheel 无法可靠地做这件事：`safe_dump(numpy.arange(8))` 以 segmentation
  fault（退出 139）死掉。这条路由现在向数组自己要它的 `dtype`、`shape` 与 `tobytes()`，并在 Rust 里
  解码那个缓冲区，于是没有任何制品触及 numpy 的 C API。两个缺陷随之倒下：一个转置视图写出未转置的网
  格，而数字协议对一个单元素数组丢掉维度答出来，于是一台安装写 `1.5`、另一台写 `- 1.5`。
- **一个注释不再折断它自己的行，而一个块标量能拼出它携带的那个断行** — 生成器只从可打印 ASCII 里抽注
  释文本，所以没有任何属性测试能到达一个单行注释载体欠下的那个展平；连断行一起抽就让四条属性判红，因
  为两个写器会把断行之后的文本放进文档。两个写器现在都把断行展平成一格空格，而一个携带断行的块标量把
  它引起来，不再丢成 `~`。
- **一行文档的流式重新回到线性时间** — `LineTable::line_col` 为每一个事件从行首重数一遍字符，所以一
  份没有换行的源为每个事件付 O(n)：一个 1.5 MB 压缩后的 JSON 数组为了报出它 224,006 个事件花掉 4.9
  s。它现在用 19 ms 流完。JSON 与 TOML 共用这张表；YAML 自己算位置，从来没有这个代价。
- **那些能在什么都没测的情况下报成功的门禁与守卫** — 六个 checker 脚本在一份空通配、一个读不了的路径
  清单，或一个匹配不到任何东西的 `--only` 名字上打印 OK，这六个现在都退出 2；十条原本在空可迭代对象
  上就通过的套件断言各得到一条写明实测数量的地板。一条经 `importorskip` 要 `psutil` 的内存上限，而没
  有任何需求文件写过它 — 每条腿都报一个看着像覆盖的跳过 — 现在是一个 stdlib `tracemalloc` 的标度不变
  量（2,000 行与 200,000 行都追踪到 3,168 字节，对照一条缓冲式行走的 199,854,440）。`yaml_edit` 排行
  榜那一行怪罪「较新的发布」，而钉住的构建在三个夹具上全都抛：装的是 0.2.0，而那一行由它量到的东西把
  关。
- **被报告过的 fuzz 发现不再消失** — 下载原先把归档的两个根目录直接解进 crash 目录，于是造出两个名叫
  `artifacts` 与 `collected` 的幽灵目标，一个归档的三份输入被开成两张 issue；计数用的是
  `-eo pipefail` 下的 `grep -c .`，于是一个空归档在该步结束、开单从不发生；而 panic 签名停在第一个冒
  号，这就是连续五次定时运行回来全红却没有一样可分诊的原因。目标现在是任一根之后的那一段，零是一个可
  报告的计数，而签名保住位置与消息的第一行。
- **已发布文档的更正** — `Node.is_valid()` 曾被说道会拒绝一个被改过的文档，可它只测文档引用；同一个
  `repr` 把一个过期节点、一条缺失路径与被字典投影拒绝的路径混为一谈，这些都读得穿 `to_dict()`。
  `rumdl fmt` 对 MD038 的一次「修复」删掉了代码跨度*内部*的空格，在钩子打印 `Passed` 的同时悄悄改写
  了五个镜像与台账，`MD038` 现已关闭。本地化的 changelog 页面把自己的小节放在版本标题自身的层级上，
  于是站点把每一个都渲成它所在版本的兄弟，而镜像检查现在也读这一点。
- **note 栈不再必须塞进读取器的注释缓冲区，而标记提升会先问这个栈实际会写到哪里** — #795 合并后
  main 上冒出的三个 fuzz crash 背后是两个系统性根因。当 collection entry 的值尚未解析时，读取器会
  缓冲连续的注释，并在超过 granit 的 `max_buffered_comment_events`（96）时拒绝；但块体的 note 栈无
  法在不改变读取器所报主人的前提下上移到它的 entry 之上，所以更长的注释墙不存在稳定拼写，任何有限
  上限都是留给 fuzzer 的定时炸弹（`former-crash-b1e3bb70` / `former-crash-dc3ade22`，
  104 条被缓冲的注释；它们 100 条 note 的前辈 `former-crash-c5f32014` 跨过的是同一个上限）。AST 与
  流式两条接收路径的上限现在不再设界。另外，explicit key 的提升把一个 flow 拼写 item 的 note 栈留
  在了短横线之下，而写器把这个 item 写在短横线行上，于是读取器把该行记在 sequence 名下，下一轮发
  射便把栈提到 `?` 之上（`former-crash-7c96b92b`）；提升的谓词现在镜像写器的落点规则
  （`docs/dev/quality-ledger.md` (mw)）。
- **把 `<<` 藏在自身键位之下的映射型 merge 源，会在 orphan 修复内联它之前完成解析** — 判断 merge 值
  是否需要解析的那项检查只读源自身的键，于是深一层的 `<<`（`<<: &b` 之下再放 ` : <<: *b`）在 merge
  消费掉它的条目后、由 orphan 修复内联的那个克隆里仍未解析：第一次发射保住 merge 行，第二次读取才
  解析它，而条目坍缩成 `~: {}`（fuzz 种子 `former-crash-ec31f2ea`；它的序列源孪生
  `former-crash-b3c57280` 早已收敛，因为序列源会检查自己的条目）。检查现在走遍整棵子树，映射源与
  序列源按同样的条件完成解析（`docs/dev/quality-ledger.md` (mv)）。
- **序列项的 note 提到它所属的标头之上** — 块容器把 note 栈留在短横线之下，而当该项的值以 `&a` /
  `!tag` 标头行开头时，那个尾部正是标头之下的缝隙，granit 把 note 记在*标头*的节点上：第一次发射写
  出 `- ` / `  !fuzz6 ` / `  # fuzz 47` / `  - &a0 [{}]`，第二次才把 note 提到 `!fuzz6` 之上
  （fuzz 种子 `former-crash-fb62e776`，记录 7，由 `edit_yaml` 语料新增的确定性回放发现）。note 栈
  现在走那条在项自己的列上跨过标头的写行路径，而上方没有标头时，落点与它原先的完全一致
  （`docs/dev/quality-ledger.md` (mr)）。
- **排序后的发射在第一轮就收敛** — 前导提升读的是源里的第一个 pair，而排序后的发射写的是另一个，于
  是那个 pair 的栈留在标头与正文之间，发射要到第二轮才收敛（fuzz 种子
  `former-crash-8d630b22`）。提升现在取发射最先写出的那个下标，`sort_keys` 开启时由排序次序提供。
  而排序也可能把一次使用排到它的定义之上：把 `use: *x` 发到 `~: {abase: &x 1}` 之上产生的文本，本引
  擎自己的读取器以 "found unknown anchor" 拒绝，而解析期的 orphan 修复救不了一个这样产出文本的写
  器，于是既在局部定义又在局部使用某锚点名的映射保留它的源顺序 — 在映射外围定义的名字本来就在作用
  域内，所以这次重排只可能打破局部 pair（`docs/dev/quality-ledger.md` (mp)）。
- **写器的几何算术拿调用方知道的那一列** — 在 `indent_offset: 2` 下，骑不上 pair 行的 note 被写到
  它的 `&a` / `!tag` 标头之下，下一轮再把它提上来：空隙游走从尾部尚未写出的文本量正文缩进，读到
  0，就停在缩进 2 的标头处；游走现在拿调用方知道的那一列并跨过标头，note 在第一次发射就留在标头之
  上。而在 `indent_sequence: 4` 下、第一个 pair 开在 `- ` 之后的紧凑项，把第二个 pair 写在
  `indent_width + 4`，而第一个键坐在 `indent_width + 2`，读取器拒绝更浅的那一行（"mapping values
  are not allowed in this context"，fuzz 种子 `former-crash-094d4d6a`）；pair 列是第一个键落下的位
  置，不是块体的步进，写器现在用前者（`docs/dev/quality-ledger.md` (mp)）。
- **被一次合并消费掉节点的锚点能到达 orphan 修复** — 四个 `yaml_roundtrip` 形状出过问题。三个以发
  射里有一个别名、而任何地方都没有定义收尾：嵌套的 `<<` 在克隆上被解析，而修复内联的是原始体
  （`<<: &b` / ` <<:` / `  : *b`，crash-91652883）；锚点落在一个展开会拆散的项映射上（`<<:` /
  `- &b` / ` : *b`，crash-0fae03be）；一个非映射项让整个序列源失效，树里留着它的锚点，而文档仍在
  别名指向其中一个（`<<:` / `-` / `- &b : *b` / `: *b`，crash-8baf41a3）。第四个让原始体的 `<<` 穿
  过一个合并该被消费条目所定义锚点的序列项保留下来（`<<: &b` / `- <<: *b` / `: *b`，
  crash-b3c57280），下一轮读取把该项变成 `{}`。修复现在拿到展开解析过的那个体，登记被拆散项自己的
  锚点，并把失效源的锚点交给修复，而不是随条目一起丢掉（`docs/dev/quality-ledger.md` (mc)）。
- **重复键折叠问的是合并那一遍自己的身份，而不是键文本** — 两种形状从按键文本比较的折叠里漏了过去：
  `! <<: ~` 之上再加 `!G <<: ~` 读回成一对，于是写器已经发射过的那个对在下一轮读取时消失
  （libFuzzer `yaml_roundtrip` crash-85764e37），而两个写出同一键行的映射（`? ! "": ~`，一个用空的
  plain、一个用空的 literal）都活过折叠，发射把这个对带了两遍 — 这是本引擎自己的读取器拒绝的文本
  （libFuzzer `yaml_roundtrip` crash-0810c8b4）。值键检查现在问合并那一遍自己的身份 — 只有不带标记
  的 plain `<<` 才合并 — 而折叠问读取器自己的键探针，即写出去再读回来的 `duplicate_complex_key`，
  在接收映射的 flow 拼写下发问（`docs/dev/quality-ledger.md` (md)、(ly)）。
- **序列项上的 note 栈写在它的短横线之上** — 短横线之下的 note 落在读取器尚未解析条目值的位置，所
  以它缓冲这条 note 直到解析完成，并在超过 granit 的 96 事件上限时拒绝：一个携带 100 条前导 note
  的标量项把短横线之下的每一行都发射出来，而输出停止重新解析（"too many consecutive comments
  before resolving collection entry"，libFuzzer `yaml_roundtrip` crash-c5f32014；100 条 note 是最
  窄的失败计数）。标量项与 flow 项现在把栈带在短横线之上，那里任何长度都读得回来；块容器把自己的
  栈留在下方，因为在短横线之上读取器会把 note 报在外层 sequence 上，每轮都再提升一层
  （`docs/dev/quality-ledger.md` (me)）。
- **点名 `<<` 的一次编辑写出读取器会保留的键** — 写成 plain 的目标，在其值是别名或容器时被读成合并
  运算符，于是被移动的 pair 发射成 `<<: *x`，下一次读取就把它消费掉，调用方放下的条目不见了
  （libFuzzer `edit_yaml` crash-32aeadbf）。编辑创建的键现在带引号发射（`"<<"`），与一条 YAML 1.1
  拼写已有的规则相同；而文档自己拼成 plain `<<:` 的目标，在新值会被消费时被拒绝
  （`cannot-edit-merge-key`），因为重新加引号交回的键不再是文档持有的那个
  （`docs/dev/quality-ledger.md` (mc)）。
- **提到短横线之上的 note 会结清它落点之下那行只带标记的行** — 一个 note 无处可去的序列项被放在它
  的短横线之上；当前一项是空的带标记标量时，`!t:` 还在等闭合它的 `~`，插在两者之间的 note 让挂起
  的标记失效：第一次发射留下一个裸 `!t:`，只有下一轮才写出 `~`（libFuzzer `edit_yaml`
  crash-beb3428d）。闭合现在跑在 note 插入之前，与 pair 写器已经在做的一样
  （`docs/dev/quality-ledger.md` (mu)）。
- **被受整数界限约束的解析器读成文本的令牌，跨过 JSON5 的各道门都保住它的引号与拼写** — 只要
  JSON5 解析器把它判成字符串，读取器就把带引号的字符串存成 plain，但那个解析器受整数界限约束：一
  个超出 `i64` 的十六进制串（`0Xeeee…`）答 `Str`，被存成 plain，写器的裸令牌游走随后把它发射成一
  个句子从未说过的数字 — 一轮、两种拼写（libFuzzer `edit_yaml` crash-3291d29b）。`quoted_or_plain`
  现在问写器自己的令牌问题 `is_json5_number`，它为第二位调用者改成了 `pub(crate)`
  （`docs/dev/quality-ledger.md` (mu)）。导出曾给出相反的答案：一个超出解析器整数解析的十六进制串
  解析成文本，中枢写器把它引起来，于是一次 `from_json5` → `to_json5` 往返把一个 JSON5 数字变成了
  字符串。`write_plain` 现在在文本按该出口自身文法拼出数字令牌时原样透传 — JSON 的文法，外加
  JSON5 模式下 JSON5 的十六进制、裸点与前导 `+` 形式 — 并先问 JSON 文法，常见拼写只付一次游走
  （`docs/dev/quality-ledger.md` (lh)、(li)）。
- **保住的合并条目由发射出的键决定，而不是整节点等值** — 决定合并贡献什么的那个折叠，把源的 pair
  与映射自己的键按整节点比较，于是只在注释或拼写上不同的 pair 活过收集、又被覆盖过滤器的发射身份
  丢掉：注释所挂的条目晚一轮才离开（libFuzzer `yaml_roundtrip` crash-a3dded4d / crash-860ec5b7）。
  收集现在问覆盖过滤器所问的同一个发射身份，绝不把它即将消费的条目算作自有键，也绝不把源的 `<<`
  标记当作 pair 携带 — 而带引号的 `"<<"` 仍是数据键，正如 PyYAML 与 ruamel 读取
  `<<: {"<<": {x: 1}}` 那样（`docs/dev/quality-ledger.md` (mb)）。
- **键的行内 note 留在 pair 行上，压在下一行才打开的容器体之上** — 写器问的是值、不是那一行，pair
  的槽位是否空闲，而一个带着自己 note 的值即使它的体在下一行才打开也答不空闲：键的 note 被提到
  pair 之上，下一轮读回来时落在值上，发射不再是不动点（libFuzzer `yaml_roundtrip`
  crash-200342d3）。槽位的问题现在看那一行；只有合并键仍把 note 留在上方，因为 `<<: # note` 读回
  来是一个字面键（`docs/dev/quality-ledger.md` (lz)）。
- **不贡献任何东西的合并不再丢掉 pair 或锚点** — `&b` 内部的 `<<: *b` 只能带回映射已经拥有的
  pair，所以它被当作空合并消费掉；orphan 修复晚一步内联的定义仍带着那个键，于是第一轮发射拼出
  `<<: *b`，第二轮把它丢掉（libFuzzer `yaml_roundtrip` crash-b8fa5a3a）。源点名容纳它的那个映射的
  合并现在保住自己的 pair，而离开树的空合并源把锚点交给修复那一遍，而不是随 pair 一起丢掉
  （crash-87a2073f）（`docs/dev/quality-ledger.md` (ma)）。
- **块标头不再被键文本里的 sigil 遮住** — 标头游走取标头行上第一个尾部能通过校验的 `|`/`>`，而带
  引号键（`"h>+#"`）或锚点名（`&>#`）里的 `>` 有这样的尾部：`+#` 读作 Keep 加一条注释，于是下一行
  真正的标头从未被读到，发射凭空多出一个源从未写出的 chomping 指示符（libFuzzer `yaml_roundtrip`
  crash-6d0caaa2 / crash-3411a423 / crash-418d64b8）。sigil 只在一个令牌可能开始的位置才是候选
  — 它自己那一行的行首或一个空行之后（`docs/dev/quality-ledger.md` (lx)）。
- **Ir 门禁在镜像之外的失败诊断会读镜像的行** — 在 runner 镜像之外的一次运行给每个失败场景配上最
  近一行的地板，但那个辅助函数拿到的是这次运行受判的展平 `{scenario: int}` 映射，于是第一个失败就
  死在 `'int' object has no attribute 'get'` 上，丢掉了这次运行已经测到的读数；CI 的执法腿在镜像
  上，从不走到那条路径。诊断现在自己读 `image_floors`，跳过一个陈旧的地板（它有自己的补救办
  法），并在文件里没有行时什么都不打印（`docs/dev/quality-ledger.md` (lt)）。
- **简单键的窗口在每个写器拼出键的地方量** — 简单键必须在 1024 个字符内到达它的 `:`，而节点写器从
  节点种类重新推导 `?` 标记形式，于是长键上的显式标记坍回简单形式，发射出本引擎自己的读取器拒绝
  的文本（libFuzzer `yaml_roundtrip` crash-b8731e07 / crash-dd90d50e）。窗口现在在写器选择的拼写
  上量 — 一个制表符在双引号形式下花六个字符 — 在块 pair、紧凑项的守卫与 flow pair 三处
  （`docs/dev/quality-ledger.md` (lq)）。直接写器拿同一个窗口：`safe_dump` 不建节点来量，任何长度
  的键都拼得出来，于是 `:` 距首字符超过 1024 个字符的键产出它自己的读取器拒绝的文本（"mapping
  values are not allowed in this context"，在 1200 字符的键上量得）；它现在数自己刚发射的字符
  — 先数字节，放得下的键跳过游走 — 并把越过窗口的 pair 交给核心写器，在映射 pair 与紧凑序列项内
  部两处（`docs/dev/quality-ledger.md` (lr)）。
- **别名尾上的 note 在重读归档它的地方定居** — 别名不携带元数据，所以三种形状把 note 放在了重读不
  再归档的槽位上。挂在最后一个值为别名（`*x`）的映射上的 note 骑着那个 pair 的行尾槽，重读把它归
  在 pair 的*键*上，而键的写器会把它提到外层 `&a` 标头之上；写器现在在块以别名值收尾时，于第一次
  发射就把它提到标头之上，那正是重读把它定居的位置（`docs/dev/quality-ledger.md` (lm)）。以带行内
  note 的别名收尾的序列（`- *x  # A`）没有容纳 `A` 的槽位，于是读取器把它搁浅在一条真正的列 0 行
  尾 note（`# B`）之前，而文档结束时的冲刷把 `B` 顶到根之上（libFuzzer `edit_yaml`
  crash-e3294ab5）；别名尾部的 note 现在骑着序列自己的行内槽，任何多余的行尾 note 被保留为前置
  note 而不是被丢掉（`docs/dev/quality-ledger.md` (ln)）。而最后一个项是带头映射、该映射最后一个
  pair 的值是别名的块序列，把它自己的 note 写在那个别名的行尾槽上，读取器把它归在那个子节点上，
  其写器会把它提到 `&a` 标头之上（libFuzzer `edit_yaml` crash-09e50854）；容器现在问它刚写完的那
  一行是否坐在标头之下，并把 note 放在它自己块的第一行之上（`docs/dev/quality-ledger.md` (ls)）。
- **被内联的锚点定义会修复它仍然持有的别名** — 重复键折叠丢掉定义锚点的那一对，并从被丢子树内联幸
  存的使用，但游走在它改写的那处使用上停了，于是内联副本*内部*的别名可能仍指向同一轮折叠丢掉的锚
  点，发射带着一个未定义的锚点（libFuzzer `yaml_roundtrip` crash-e1e921af）。副本现在被就地游走，
  登记它自己的锚点并内联它仍然点名的使用。
- **TOML 浮点数保住它被写下时的正负号** — 读取器记录指数浮点数的数字并只重新加前缀 `-`，于是前导
  `+` 被丢掉：`+0e8` 重读为 `0e8`，第二次发射挪动了（libFuzzer `edit_yaml` crash-8a14f730，
  crash-d161db83 的拼写那一半）。整个令牌现在连同符号一起被记录，源的拼写因而是不动点。
- **紧凑序列项里的别名键不再被拼成 `null`** — 作为序列项的块映射取紧凑的 `- key: value` 形式，它
  的键写器把任何非标量拼成 `null`，于是别名键 `*x` 变成一个字面的 `null:`，紧挨着该项自己的 null
  键。重读把两个 null 键折成一个并丢掉一对，发射从未在一轮里收敛（libFuzzer `yaml_roundtrip`
  crash-cd7fab01）。紧凑形式的守卫现在像它已经排除映射键与序列键那样排除别名键，于是该项取块体
  形式，由 pair 写器发射 `? *x`，别名保住它的身份（`docs/dev/quality-ledger.md` (lp)）。
- **嵌套块序列里的 note 跨轮保住它所在的那一行** — 两个槽位搬迁了一条注释，编辑器的发射从未在一轮
  里收敛。写器把块容器项的前置 note 提到序列标记之上、高了一层，下一轮读取又把它再提一次
  （libFuzzer `edit_yaml` crash-92e7b87c）；它现在把 note 留在项自己的体内。而 granit 把空标量的
  事件推迟到它下方的注释行之后，于是读取器把坐在标量*下方*的 note 吞成它的前置 note，写器再把它
  提到标量的标头之上（crash-12c96086）；下方 note 现在只在标量那一行已完整、且文档结束前有真实节
  点跟随时才改骑下一个兄弟，否则仍是值自己的前置 note（`docs/dev/quality-ledger.md` (lo)）。
- **把别名提到它的锚点之上的移动被拒绝** — 把携带 `*x` 的子树移到它点名的 `&x` 之上的目的地，发射
  出读取器以 `found unknown anchor` 拒绝的文本（libFuzzer `edit_yaml` crash-aaf32b09）。set 门现
  在在载荷携带别名时问：定义是否在目的地之前 — 载荷内部的定义随它一起走，外部的定义必须已经坐在
  上方。否则它答 `anchor-is-referenced` 并让文档不变（`docs/dev/quality-ledger.md` (ll)）。
- **chomping 指示符在空块标量旁边的注释行旁活下来** — 标头搜索可能去读空体前面那一行而不是标头：
  一条文本以 `>` 或 `|` 开头的独立注释（如 `# >`）坐在空块标量上方，标头探测器把注释的 sigil 读成
  标头，于是 `>+\n` 重读成 `>\n`，`Keep` 指示符在第二轮衰减成 `Clip`；探测器现在停在注释开头并读
  真正的标头，作者的 chomping 因而是不动点（`docs/dev/quality-ledger.md` (lk)）。一条 note 行从另
  一个方向引来同样的答案：标头搜索从正文回退到最近一条非空行，找到的是 note 而不是标头，答成
  Clip 并丢掉作者的 `+` — `>+4` 上的 `# Irrr` 先发射 `>+` 再发射 `>`。标头扫描现在回落到 sigil 自
  己那一行，且只在上面那次回退找不到标头之后才用，这让一条只是以 `>` 开头的正文行留在正常路径上。
  实测：引来这个问题的两条 fuzz 输入（`crash-aa8a0447`、`crash-95b66309`）离开失败集合，
  `yaml_roundtrip` 从 9 到 7，`edit_yaml` 不变仍为 14，两条都归档为种子 — 语料从 284 到 286，
  `seed_reach` 仍在那四个往返目标当时的 242 个种子里报 11 条不可达（这道门现在走六个目标，报 259
  条里的 10 条）。
- **schema 文本门给出字典门所给的答案** — `register_schema` 与 `load_schema` 接受内联字典门拒绝的
  形状。一个未知的 `extends` 名退化成完全没有基础：`extends: cored` 让所有标量保持文本，
  `type: int` 拒绝 `port: 80`，而没有任何东西点名那个拼写错误 — 门现在答
  `unknown schema 'cored' in extends` 并列出已知的集合，而字典门把 `extends` 写进同一段文本，一处
  拒绝同时盖住两道门（`docs/dev/quality-ledger.md` (kh)）。空的 `rules` 列表注册一个不做任何强
  转、也不说任何话的 schema：`rules: []`、缺失的 `rules` 键与拼错的 `rule:` 现在都被答以
  `schema must contain a non-empty 'rules' list`。schema 语言做的是强转而不是校验，所以这条拒绝恢
  复的是一条诊断，不是一道校验门（`docs/dev/quality-ledger.md` (kg)）。
- **拒绝点名拒绝它的那个格式** — `ParseError::Syntax` 由 YAML、JSON、TOML 与 schema 读取器共同构
  造，而它的 `Display` 给每条消息加 `YAML parse error:` 前缀。于是一条 TOML 拒绝读作
  `YAML parse error: TOML parse error: unterminated array …`，四道 JSON 门把 JSON 的拒绝叫成
  YAML 的，schema 语法拒绝在 YAML 明明解析成功时被标成 YAML 解析错误，而 `register_schema` 在一次
  YAML 透传上把前缀带了两遍。标签现在归写下消息的那一方。前后各量 53 条门的回答：36 条 YAML 的逐
  字节相同，16 条改变，每一条都是 JSON、TOML 或 schema 门丢掉一个从来不属于它的标签
  （`docs/dev/quality-ledger.md` (kc)）。
- **编辑那几页点名了三种不会发生的拒绝** — 穿过别名的一次写入被文档写成抛 `cannot-edit-alias`，
  而 `set()` 被写成答 `anchor-is-referenced`；在已发布的构建上量得，`set`、`delete` 与 `rename`
  都改写 `use: *x`，而没有任何 `set` 路由到达 `cannot-edit-alias` — 那个令牌住在 delete、rename、
  move 与元数据路径上。别名的*父节点*仍被拒绝，别名节点上的十二个元数据动词也一样。
  `api/exceptions.md` 现在列出十五个可达的原因令牌与应答每一个的那次调用，而 `validate()` 的两个
  依赖在使用者碰到它们的地方写明：本项目发布的任何东西都不安装 `jsonschema`，而作为文本传入的
  schema 先由 `json.loads` 读取，所以 YAML 拼法的 schema 被点名该参数所接受形式的
  `YamlValidateError` 拒绝。
- **打开文档的标记标头之下的 note 在第一次发射就定居** — 骑不上自己那一行的 note 被写在读取器报告
  它的那个标头之上，而找标头的游走问的是标头行*之前*的换行，于是打开文档的标头从未被跨过：note
  留在缝隙里，重读把它归在根上，下一次发射把它挪到标头之上。`!base:` 领着一个不缩进的序列，量得
  `!base: ` / `# fuzz 47` / `- etss: &a0 !s: ~  # fuzz 47`，对照把 note 行放到最前的第二轮；
  crash-92f3fc65 与 crash-e392c402（81 与 82 字节）以及它们的 29 字节缩减现在一轮回来逐字节相同，
  `fuzz/seeds/edit_yaml` 回放 47 条中的 47 条干净，`cargo nextest run --all` 895 条通过。这一批的
  第三条输入是另一种落点 — 一条被读者归到上一节点的行内 note — 仍作为 issue #732 开着。
- **从嵌套 `?` 标记提上来的 note 不再落进标头的缝隙** — `hoist_marker_note` 把骑着内层标记的 note
  提到那个标记自己的层级，那正是读取器报告它的地方，而提上来的那一行随后被接在写器的末尾写下。当
  那个标记坐在一个 `&a !tag:` 领头的 pair 的值里，末尾就是标头之下的缝隙；granit 把节点的范围一直
  算到结束那一行的换行，于是重读把 note 归给高一层的主人，第二次发射把它提到标头之上。
  `note_line_above` 已经在用的那条缝隙规则现在也是这次写所用的规则，取的时机在挂起的只带标记行被
  闭合之后。逐一回放 issue #732 与 #733 点名的每个输入，把 17 条 `yaml_roundtrip` 输入从
  `serialization not idempotent` 挪到不动点（44 字节最小），受审集合从 36 条失败降到 19 条；
  `yaml_roundtrip` 回放 128 条种子中的 128 条，`edit_yaml` 47 条中的 47 条，
  `cargo nextest run --all` 896 条通过。其余 19 条仍在那些 issue 上开着。
- **1000 层深的 TOML 文档以带类型的错误转换，而不是 Rust panic** — `from_toml` 能读点分键链恰好
  1000 层深的文档，因为那是读取器的预算，然后向 YAML 写器要文本形式，而写器在同一个数上拒绝。拒
  绝曾落在 `serializer::to_yaml` 的 `expect` 里，于是 Python 看到
  `PanicException: serialization failed: MaxDepthExceeded(DepthError(1000))` — 不是
  `Exception`，于是径直穿过语言里每一个 `except Exception`。四个转换（`from_json`、`from_jsonc`、
  `from_json5`、`from_toml`）现在共用一条可失败路径，在已有的 `max-depth-exceeded` 键下答
  `YamlMaxDepthError`；JSON 方言从未现出这个症状，因为它们的读取器早一层停下。实测：深度 999 仍
  通过四者各发射 1,000,001 字节，`tests/test_max_depth.py` 的三条新用例钉住边界 — 把 helper 改回
  经 `to_yaml` 会让其中一条恰好以那个 panic 变红。这条没有修的：YAML 读取器跑 granit 的两条默认嵌
  套限制各 255（`block_nesting_limit` 与 `flow_nesting_limit`，都按容器计数），而本库宣传的其它每
  一个深度预算都是 1000，所以超过第 255 个容器的转换仍会交回它自己的读取器拒绝的文本
  （`docs/dev/quality-ledger.md` (jq)）。
- **schema `type` 的拒绝列出五个拼写、却接受九个** — `YamlTypeKind::from_name` 除五个规范名之外还
  应答 `boolean`、`integer`、`double` 与 `string`，于是写下 `type: integer` 的作者被照单服务，而
  写下 `type: number` 的作者被告知有效集合是 `null, bool, int, float, str`，被打发去找一个从来不
  缺的同义词。拒绝现在补上 `(aliases accepted: boolean, integer, double, string)`；接受的集合不
  变，指南那张五行的表也原样留着，等一道关于这些别名算表面能力还是意外的裁定
  （`docs/dev/quality-ledger.md` (jz)）。实测：`register_schema` 接受全部四个别名并拒绝 `number`
  与 `Int`；新的具名测试同时断言消息里的别名清单与四个拼写被接受，丢掉任何一半都会让运行变红。
- **空的合并源是普通的键，不是被合并的条目** — 同一映射只装 `<<: <nothing>` 时，两条已发布的规则
  对哪些层级活下来给出相反答案：一条规则贡献一个产不出任何东西作合并内容的合并键（消费掉外层的
  `<<`），另一条把这样的源读成普通键。同一文件里的其它陈述（尤其是把注释或锚点当元数据而不是身份
  的 `is_merge_key`）让 note 的行槽位成了唯一决定拼写的东西 — `860ec5b7`、`a3dded4d`、
  `d360e9fd` 与 `f3a2f8cf` 在一种拼写下量得两个层级、另一种拼写下量得一个。`collect_inline_pairs`
  现在跳过键是合并键且源为 null、标量或别名的 pair，于是空的合并源没有可解析的身份、不贡献任何东
  西：链式形状的两种拼写都保住两个合并层级，而钉住两个答案的那条 (jg) 断言收成一条，断言另一种拼
  写到达它（`docs/dev/quality-ledger.md` (jg)、(lj)）。实测：30 条 merge 测试、500 条
  `pyrs-yaml-core` 测试、`cargo nextest run --all` 共 919 条，clippy 两个范围干净，
  `prek run --all-files` 干净。
- **Document.validate 在文档写明的家族之内拒绝** — 文本门裸跑 `json.loads`，于是
  `doc.validate("type: object\nrequired: [port]\n")` 抛 `json.JSONDecodeError` — 一个在这十个
  `Yaml*` 类之外的标准库类，CLI 的 `except YamlValidateError` 分支接不住它，于是
  `pyrs-yaml validate doc.yaml --schema-file schema.yaml` 打印 traceback。门现在包住那次解析 —
  `schema text must be JSON (Expecting value: line 1 column 1 (char 0)); pass the schema as a
  dict if it is not JSON` — docstring 点名该参数接受的形式，而关闭残差的那条测试断言这一句，于是
  删掉它的 docstring 编辑让运行变红；经 console script 量得：退出 1，stderr 一行 `error:`，
  stdout 为空，而 `api:validate-schema-text-is-json-only` 残差从 `.ci/known-residuals.json` 与
  `QUALITY_MATRIX.md` 消失，写下旧拒绝的九页改说新拒绝
  （`docs/dev/quality-ledger.md` (lv)）。基础安装不附带 `jsonschema`，而 `Document.validate` 背
  后的三处导入让导入错误以裸 `ModuleNotFoundError` 冒出来，于是照着 `docs/en/quick-start.md` 唯一
  一行 `pip install pyrs-yaml` 走下来的调用者，落进一个该家族从不点名的拒绝。导入现在经过一个抛
  出点名安装途径的 `YamlValidateError` 的 helper —
  `JSON Schema evaluation needs the jsonschema package, which this distribution does not install;
  install it with pip install jsonschema (…)` — 导入错误保留在文本里，坏掉的安装仍可诊断，
  docstring 也带着同一条途径；关闭残差的测试用 `sys.modules["jsonschema"] = None` 强造失败，断言
  类、途径与 docstring 那一句，于是无论本机装没装求值器，每条腿都量到它，而
  `api:validate-evaluator-is-not-installed-by-anything-we-ship` 残差从
  `.ci/known-residuals.json` 与 `QUALITY_MATRIX.md` 消失，每个 locale 里记录裸类的那七页现在记录
  这次拒绝（`docs/dev/quality-ledger.md` (lw)）。
- **wheel 腿的 parity 参考库钉在套件实测过的那个 PyYAML 上** — v0.19.0 的 publish run
  45136780406 把刚发布的 PyYAML 6.0.4 解析进了 `.ci/requirements-test.txt` 的 `PyYAML>=6.0`，
  而它的 merge 链式解析在 parity 测试眼皮底下变了：`<<: {<<: {x: 1}, x: 9}` 在 6.0.3 读作
  `{'x': 9}`、在 6.0.4 读作 `{'x': 1}`；`<<: {<<: {x: 1, y: 1}, y: 2}` 在 6.0.3 读作
  `{'x': 1, 'y': 2}`、在 6.0.4 读作 `{'x': 1, 'y': 1}` — 源自身的显式键输给了它继承的 merge，
  一个丢数据的形状，本引擎跟随 6.0.3，于是 wheel 腿的测试层变红、0.19.0 的 wheel 一条也没上
  传。约束现在写作 `PyYAML>=6.0,!=6.0.4`，让门重新对着套件实测过的活参考库量；该排除在上游对
  此行为作出裁决时重估，或在本引擎采纳 deliberate divergence 时重估。
- **ir-baseline workflow 的测试只在有 bash 的地方问它的问题** — publish run 45136780406 的四个失败
  里两个是 parity 测试，另两个是 `tests/test_ir_baseline_workflow.py` 的 newline-profile 与
  drift-guard 测试，于是修好 parity 那一半的钉子让 v0.20.0 tag 的 publish run 45146831755 只红
  一条腿、恰好就是这两个。它们的 helper `_run_step` 先做 `bash = shutil.which("bash")` 再
  `assert bash`，而 musllinux aarch64 容器是 Alpine/busybox `sh`，镜像里根本没有 bash —
  x86_64 与 x86 的 musllinux 镜像却带着 bash，同一套件在旁边全绿，失败看着像架构 bug，其实是镜像变体
  的分歧。同族套件早已知道这个惯例：`tests/test_fuzz_rounds.py` 在没有 bash 时整模块 skip，
  `tests/test_fuzz_file_issues.py` 用与本 helper 现在相同的理由行 skip 那个用例。这两个测试读的是
  `.github/workflows/ir-baseline.yml`，把它的 step 体交给 bash 跑；它们不问被测 wheel 的任何事，所以
  问题的 owner 是有 bash 的 CI ubuntu 腿，helper 现在带理由 skip 而不是 assert
  （`docs/dev/quality-ledger.md` (my)）。

#### 变更

- **向只读单文档的路由要一个流现在被拒绝** — `parse`、`parse_file`、`safe_load`、`to_toml` 与
  `YAML()` 的等价物读一个文档，而两份文档的输入回的是行走最后停在哪一个：`a: 1\n---\nb: 2\n` 回来是
  `b: 2`。它们现在抛一个以 `multi-document-input` 开头、带着第二个文档位置的 `YamlParseError`，并指
  向 `parse_all_docs`、`safe_loads` 与 `parse_stream`。PyYAML 与 ruamel.yaml 在同样十种形状上抛，却
  仍接受一个前导 `---`、一个尾随 `...`、一个裸 `---` 或空输入，而守卫不可在这些上过度触发。CLI 里
  `-A/--all-docs` 说的是同一件事。
- **指令计数门禁现在在每个计数区触及 CPython 的运行镜像上各带一条地板** — 同一棵树、harness 摘要相
  同，`load_toml_medium` 读到 142,467,241 与 144,904,012，一个 1.71 % 的差是一条地板兜不住的，所以
  `.ci/ir-baseline.json` 得到 `image_floors`，而 `scripts/ir_gate.py` 按运行所在镜像的那一行判定这次
  运行；没有对应行的镜像以退出 2 被拒绝，而不是被猜。harness 变大时会移动这次变更从未进入的地板，所
  以越过容差的名字由一次刷新运行的拒绝点名而不是预测，而 `tolerance_hint` 留在 0.5 %。
- **每个 Rust 基准都在自己的进程里跑，而两份 lockfile 都移到它们的范围允许的最新版本** —
  `codspeed-divan-compat` 5.0 → 6.0 为每个 Divan 基准 fork，于是一个基准留下的分配器状态不再染下一
  个。没有任何决定合并的东西被移动，但跨过这次 bump 的 CodSpeed 趋势不是一次测量。`similar` 3.2.0 →
  3.2.1 是八个 crate 的 MSRV 1.96 地板之下唯一剩下的 Rust 步骤，九个 Python 包动了；`maturin` 留在
  1.15.0、`pyo3` 留在 0.29 线，因为最新的 `pytest`、`hypothesis`、`pydantic` 与 `numpy` 要一个 3.8
  地板之上的解释器。
- **`no_std` 的宿主测试在 Windows 与 Ubuntu 上都跑，而单元测试那条腿跑它名字里写着的那个配置** —
  wheel 发向三个宿主，而那个作业钉在一个上。那次六 crate 的调用把它够到的包里的 `std` 统一了，所以关
  于 112 条测试在无 std 下跑过的断言其实是在 std 构建上量的；三处清单边补上，而
  `tests/test_no_std_gate.py` 现在读清单、而不是信一份 `-p` 名单。无 std 的命令在 23 个目标上跑 724
  条测试、Windows 上 0 失败。
- **bump 机器人既不递出地板的那台编译器，也不拼错自己的配置** — 每周的 `github-actions` 组把
  `dtolnay/rust-toolchain@1.96` 改写成 `@1.120`，而那个 ref 正是 `msrv-check` 安装的编译器；这个名字
  现在被排除，而三个把 `ignore`/`allow` 的词表用在 `update-types`（它只收短形式）上的 `groups` 条目
  已改正并由一条测试钉住。
- **文档工具链移到它的范围允许的最新 `zensical`** — `zensical` 0.0.72 → 0.0.74，`zensical-ui`
  0.0.41 随之而来，`zensical>=0.0.69` 约束不变。一次绿色的 `Docs` 运行不构成关于某个页面的证据：
  被锁定的 0.0.56 发布过 front matter 不是映射的页面，而 0.0.69 直接让构建失败，所以这次 bump 由
  `scripts/check_doc_metadata.py`（165 个页面带着生成器读得懂的元数据）与一次四 locale 的 strict
  构建来判定。

#### 性能

- **写器的输出不再为中间分配付费** — 每个写器都从 `String::new()` 起，而那七次涨到 512 字节的重新分
  配就是一次配置大小写入的大半。在门禁钉住的 `rustc 1.97.1` 上：`to_json_medium` 22,884,635 →
  17,718,056（−22.6 %）、`to_toml_notes` 16,468,905 → 12,071,715（−26.7 %）、`serialize_block`
  14,518,712 → 10,899,301（−24.9 %）、`serialize_note_flow` 64,411,669 → 59,227,943（−8.1 %）— 十六
  个写器场景全降，最小的是 `to_toml_long_strings` −5.2 % — 而未变的树把 `to_json_medium` 的地板读到
  +0.002 %。一趟注释展平让 `to_jsonc_notes` 与 `to_json5_notes` 比它们那个 PR 提交的地板低 38.27 %
  与 38.11 %。没有一个输出字节改变。
- **字符串正文、TOML 的那一行与转义扫描在 SSE2 上一次十六字节** — SSE2 在 x86_64 的基线里：没有新依
  赖，没有 `std`。在宿主上，2 MB 带 5000 字节字符串的 JSON 2.47 → 1.97 ms，2 MB TOML 基本串 2.36 →
  0.99 ms、字面串 2.41 → 0.96、多行 3.37 → 1.01；执法镜像上 `from_toml_medium` −4.02 %、
  `from_jsonc_medium` −3.69 %、`from_json_medium` −3.55 %。那个转义问题量得 `to_json_long_strings`
  的 75.12 %，而四条长值写器的地板读作 −62.36 % 到 −60.37 %；短值是另一种形状（大约 26 %），有一个付
  了钱：`to_json_medium` +0.52 %。
- **一行 JSON 一次八个字节地建索引** — `pyrs_event::LineTable` 一步一步各数一个 UTF-8 字符，而在执法
  镜像上那趟行走读掉 `documents_long_strings` 的 51.79 %。一个 `u64` 一次答八个字节，而每一条候选道
  都要与它声称的那个字节核对。`documents_long_strings` 328,990,934 → 147,188,912（−55.26 %）与
  `documents_short_strings` 95,854,968 → 85,300,932（−11.01 %），外加 `stream_json_medium` −14.90 %
  与 `stream_json_stop` −27.17 %，因为同一个索引服务整条 JSON 流路由。位置不变。
- **`load_toml` 不再建它留不住的那棵树，而 `load_json5` 走了它的两个兄弟早就有的免 AST 路由** — TOML
  文本走扫描、表树、`CustomNode`、Python，于是一个普通 dict 为一棵保格式节点的模型付费；`read_toml`
  现在把 IR 走进调用方的 `TomlSink`，而任何处理器装着时的一次读走 AST 路由。对 `rtoml`，已发布那一行
  从落后 1.92x 与 1.91x 变成落后 1.47x 与 1.46x。`load_json5` 原先付的是整趟 `CustomNode` 往返（同一
  条 123 B 上 2.063 µs，对照 `load_json` 的 0.473 µs）；对照它自己的方言路由，它在 300 项上赢
  6.25x、在 1,200 项上 9.34x，值不变。
- **加载器路由、三个编辑动词与流停止都有了指令地板** — 以前没有 harness 进入它们：`load_toml` 读作
  `from_toml_medium` 与 `from_toml_long_strings` 的 1.20x 与 1.29x — 那个 Python 一半，此前没有任何
  计数数字描述过它；`load_json_*` 把 JSON 快路由钉在它们的节点模型孪生的 0.74x 与 0.86x 上，而
  `stream_json_medium` 对照 `stream_json_stop` 把停止放在整趟行走的 25.09 %。注释路由与元数据搬运也
  有了地板：`edit_set_metadata` 的 42,838,349 对照一份小 26 个字符的文档上 `edit_set_nested` 的
  36,483,730，那是搬运，而不是一棵更大的树。
- **门禁最宽的那个读数是解释器，而它现在被钉住了** — 三次刷新运行在同一个二进制摘要下记录绑定
  harness，并把 `load_json_long_strings` 在九次抽样之间散布 1.121 %，而同样字节上的引擎场景一致到
  0.00001 % 以内。那一项是 CPython 每进程的哈希种子：在 `PYTHONHASHSEED=0` 下七条绑定场景全部收敛到
  0.0000-0.0004 %，而在那一个 head 上跑的这一次刷新把全部 42 个场景都报在它们自身 0.0010 % 之内。
- **一个空的块体写出它声明的那个 chomping** — 映射等值读 `chomping`，所以读者把
  `? hF&a?k !tag o: |+1` 与 `? hF&a?k !tag o: |` 各留一份；写器对每一个空体强制 `Clip`、两者都拼成
  `|`，而它自己的读者把这次发射拒绝成 `DuplicateKey`。`effective_chomping` 现在对一个空值给出声明的
  chomping，于是只差在那里的两个容器键仍是两个键。

#### 内部

- **十个归档种子现在到达它们的 fuzz 目标所作的那条断言** — 把类型化拒绝当作通过的六个目标在输入被
  拒时跳过整个函数体，于是十个 `former-crash-*` 种子在没有被问任何写器承诺的情况下回放为绿：五个
  是被 TOML 深度守卫拒绝的 1,000 段以上点分键，五个是被后来一道裁定改为拒绝的重复键 YAML 文档。九
  个是重挖而非搬移 — TOML 输入保住它们的形状，只把最长的点分串截到 300 段（在守卫与写器的不动点
  测试之内），而 YAML 输入里每个靠后的显式键取一个不同的标记，键因而不重复，同时显式键、块标量与
  CR 家族活下来。第十个同时是引擎重复键拒绝测试的 `include_bytes!` 夹具，所以它按字节原样搬到
  `parse_yaml` 语料，那里的主张是两个入口点拒绝得一样。`.ci/seed-reach.txt` 只剩表头，而这份空是
  量出来的：门禁拒绝种子目录消失的目标，并让 `reaches` 继续拒绝一份深度被拒的 TOML 文档与一份重
  复键的 YAML 文档（`docs/dev/quality-ledger.md` (lu)）。
- **两处引擎形状满足 Rust 1.100.0 放宽后的 clippy** — stable 1.100.0 扩大了 `needless_bool` 与
  `needless_range_loop`，让未钉住的 `@stable` `rust-lint` 作业在 1.99.1 接受的代码上变红。JSON5
  数字写器 `is_json5_number` 现在直接返回它末尾的布尔表达式，而不是 `if … { return true } false`
  的尾部；TOML 注释扫描器 `take_comment` 把按索引的 `for i in start..self.pos` 字节循环换成
  `self.s[start..self.pos].iter().position(...)`，保住绝对偏移与只记首个违规的粘滞错误。两处改写
  在语义上等价 — 注释扫描省掉逐字节的边界检查 — 行为不变。
- **`edit_yaml` 数一个名字由几对回答，而不是问那个名字死没死** — rename 或 move 作用在查找的身份
  那一趟解析出的那一对上，而文档把那个键文本拼两遍时，兄弟那一对经查找回落到的那一趟能继续应答这
  个名字："旧名字没了"不是发射所作的主张。那是剩下的三条 2026-11-02 `edit_yaml` 发现
  （issue #732）所处的开放类，`!base k: 1` 挨着 `k: 2` 用 19 字节就能复现它。这一层现在向
  `duplicate_fold_count` — `on_duplicate` 方针已经在用的那个兄弟计数器 — 要求每个动词留下的名字
  之下恰好少一对，而 `move` 自己陈述这条主张，不再继承 `delete` 的 `all` 保证。改问"没有 pair 被
  动过"会让语料 45 个 `edit_yaml` 种子中的 15 个变红，所以这个计数扛住的远不止为它写下的那两条缩
  减；引擎的答案由
  `rename_moves_one_pair_of_a_name_the_document_spells_twice` 与它旁边的 move 钉住。三条输入与两
  条缩减加入那个语料，它在 `-runs=0` 下回放干净，矩阵读到 302 个种子上的 931 条 Rust `#[test]`。
- **被它的目标拒绝的种子现在被计数，而不是被记功** — 六个 fuzz 目标以一条类型化拒绝作为通过来开启
  函数体（`yaml_roundtrip` 与 `edit_yaml` 在 `parse(Schema::Core)` 上，`json_roundtrip` 与
  `parse_json` 在三种 JSON 方言上，`toml_roundtrip` 与 `parse_toml` 在两道 TOML 门上），于是读取
  器拒绝的一份归档输入在 `-runs=0` 下回放干净，而它被归档时所防的写器承诺从未被问，语料总数却仍
  把这个文件算在内。`crates/pyrs-yaml-core/tests/seed_reach.rs` 向每个目标问它自己的引擎调用，并
  在 `.ci/seed-reach.txt` 与实测在任一方向不一致时变红；在这六个目录的 259 个种子上它量出 10 条
  不可达，而 `scripts/quality_matrix.py` 为清单点名的每个目标导出一个 `seed-unreachable:<target>`
  洞 — 现在三条，都以移除它们所处的状态登记。`parse_json` 与 `parse_toml` 是在本条首次写下之后加
  入这个总体的：`parse_json.rs:36` 与 `parse_toml.rs:57` 遇拒绝就 `continue`，身后是全部断言，这
  是四个往返目标所具有的形状，而不是那条排除理由所声称的"对拒绝本身作断言" — 而且那句话还把补救
  说小了，因为把一条被拒的种子搬进 `fuzz/seeds/parse_toml/` 只是把盲区搬走，并没有关掉它。输入留
  在语料里：10 条中的 5 条答 `max depth exceeded (max=1000)`，那是 PR #694 自己的后置条件，所以它
  们保护那道拒绝，此外不记功。一条登记行此后被重挖出去：`shape-literal-and-folded` 原是 `l = |`，
  在两份 profile 里都非法，被改写成一条它解析得动的多行字面串与一条基本串并排，在 `-runs=0` 下回
  放干净并到达写器 — 所以 `seed-unreachable:toml_roundtrip` 现在三条里点名两条（ledger (jo)）。
  `edit_yaml` 有意比它的 harness 少量一条前置条件 — 目标还要一个 NUL 分隔符、一条完整的两字节记
  录、一份非空的路径清单与一个答 ok 的动词 — 而这道缺口是量出来的，不是假设的：对在每个前置条件
  上 panic 的插桩目标回放，它的 62 条种子有 62 条到达了断言，所以较弱的谓词与真谓词在今天的语料上
  意见一致（`docs/dev/quality-ledger.md` (jm)）。又有两条登记行走了同样的路：
  `cr-only-break-note-ownership` 被拒是因为它的 `- :` 空键而不是它的 CR 断行，`special-keys` 是因
  为一个裸 `@literal`；重挖 — 一条改成 note 行落在两个条目之间、跨越 lone CR 的序列，一条改成同
  样四种标量拼写、保留的那个加引号 — 每条现在都到达断言并在 `-runs=0` 下回放干净。第二个文件过去
  要的那条裸 `@` 开头拼写从合法 YAML 根本读不出来，仍由直接构造节点的 Rust 测试钉住。两条登记行
  此后被彻底关掉：`shape-comment-only-document` 被放宽成值*之前*的一条注释，那是配对测试早已向字
  面量要的、也是目标真能读的那一半；`former-crash-comment-feff` 丢掉只让它被拒的字节，保住它归档
  时所防的注释后接 BOM 的相邻关系。两者都在各自目标上于 `-runs=0` 回放干净，也都到达了断言，所以
  那两个 id 是从 `.ci/quality-holes.json` 里删掉的，而不是改了措辞。今天的读数是 259 条里的 10 条
  （`docs/dev/quality-ledger.md` (jp)、(jt)）。
- **fuzz 找到而什么都没留下的 23 条输入现已进入语料** — 今天回放干净的 2026-11-02 与 2026-11-03
  的发现（15 条 `edit_yaml`、8 条 `yaml_roundtrip`，45 到 234 字节）从未被归档，而缺席的种子什么
  也保护不了：矩阵按文件计数，所以那道缺口是看不见、而不是被量出为零。每条按原样登记在
  `fuzz/seeds/<target>/former-crash-<short>.seed` 下，并向它自己目标的引擎重新发问 — `seed_reach`
  走查的 259 条里报 10 条不可达，而这二十三条都不在其中，所以它们都到达为归档它们而设的那条断
  言，而不是靠一次拒绝通过；回放层 198 条里跑 198 条，零 artifact。仍在失败的 23 条发现留在它们
  的 issue 上开着，其中包括那条需要落点裁定的 `edit_yaml` 容器 note 形状。
- **数字的源拼写现在在导出路径里有一条具名的界限** — 到达 `to_json5` 或 `to_toml` 的树在第一轮保
  住文本、第二轮才规范化：`k: 0Xeeeeeeeeeeeeeeeeeeeeeeee4e6`（26 位十六进制，core schema 把它解析
  成*字符串*）被导出成裸令牌 `{"k":0Xeeeeeeeeeeeeeeeeeeeeeeee4e6}`，导出于是改变了它的类型；而
  `k: +83e6` 写出 `k = +83e6`，随后是 `k = 83e6`。
  `crates/pyrs-yaml-core/tests/exports_settle.rs` 把两个形状钉成它们现在所处的状态，因为两个写器
  都无法自己回答这个问题：在同一棵树上量得，`from_json5` 与 `parse` 对一个 JSON5 数字与一个只是看
  着像数字的 YAML 字符串交回的是同一个
  `Scalar { style: Plain, tag: None, fidelity: None }`。把源文本装进节点的 `fidelity` 槽、总是规
  范化、或做成按调用而定，是一个开放的决定，连同它的测量记在 `docs/dev/quality-ledger.md` (je)。
- **合并链的 note 冲突由一条具名测试钉住** — 合并源里只装另一个 `<<` 的 `<<`，按外层 note 是否骑
  着它的行有两种不同读法：`<<: #a` 之上放 `  <<: ":!"` 得一个层级，`# a` 放在 `<<:` 之上得两个，
  而这是同一棵树。两种拼写都在一轮里收敛，所以收敛预言机与属性层都看不见它。
  `test_note_slot_currently_changes_merge_consumption` 记下当前的两个答案，并点名规则一旦选定该
  收敛的那条断言；这里没有行为改变。两条已发布的规则在其中相撞 — `collect_inline_pairs` 把源的合
  并键贡献出来，而 v0.16.0 的"产不出东西，所以是普通键"规则把它们留住，`is_merge_key` 又陈述注
  释是元数据而不是身份 — 所以哪种读法正确是一个开放的决定，连同测量写在
  `docs/dev/quality-ledger.md` (jg)。
- **写器的保留指示符规则现在被端到端地问，而不只是被决定** —
  `serializer.rs::leading_indicator` 回答一段文本能否开一个 plain 令牌，而
  `needs_double_quoted_agrees_with_the_scan_for_every_code_point` 拿一份对全部 17 个字符的独立重
  述钉住那个决定。没有任何东西问过它的后果：文本以其中一个字符开头的标量，发射出来的样子要在键侧
  与值侧都重读成同一段文本，一轮收敛 — 那是 `fuzz/seeds/yaml_roundtrip/special-keys.seed` 过去所
  代表、如今不再携带的主张，因为它裸写的 `@literal` 让整份文档成了一次拒绝
  （`.ci/seed-reach.txt` 点了它的名）。
  `a_plain_scalar_leading_with_a_reserved_indicator_survives_the_round_trip` 走 17 × 2 侧：34 条
  中的 34 条今天都成立，而这条测试按突变定价 — 从规则里删掉 `b'@'`、`b'*'`、`b'|'`、`b'>'` 或反
  引号备选项会让它变红，点名发射的文本与读取器的消息。删掉 `b'?'` 不会，而那是边界而不是缺口：
  `?x` 对我们自己的读者是合法的 plain 标量，所以那个成员是互通性顺从，不是我们的往返契约。
- **只含注释的 JSON 文档现在在三种方言里都被具名拒绝** — 钉住它的那条语料输入
  （`fuzz/seeds/json_roundtrip/shape-comment-only-document.seed`）被它自己的目标跳过（没有方言接
  受文本时 `json_roundtrip` 会 `continue`），也被逐条重问每条种子的 JSON 语料门跳过，所以语料仍
  把该文件算在内、规则却无人断言。把当时不可达的 15 条登记行逐一审它们的类别由谁防守，只剩这一条
  是裸的：5 条深度守卫输入由 PR #694 发布的带类型 `MaxDepthExceeded` 拒绝断言，CR 断行与保留指示
  符两类由 `settles_in_one_round.rs` 里的具名测试断言，TOML 多行形状由四条读取器与写器测试断言，
  BOM 边界两个方向都有断言。
  `comment_only_documents_are_refused_by_every_dialect` 把主张配对 —
  `// nothing here`、`// c`、`/* x */` 与 `# hash` 接 `// c` 被 JSON、JSONC 与 JSON5 拒绝，而同样
  的注释放在值之前在两种带注释方言里读出、在严格 JSON 里仍被拒绝（实测：12 次拒绝、6 次接受）。
  其余 10 条保留它们的登记行：它们记录的是语料信用的丢失，不是防守的丢失。
- **文档门测量的是出厂的页面，而不只是它们过去豁免的那些行** — `--fix` 把正文重排到 100 显示列，
  它的排版规则此前只在 `tests/test_doc_wrapping_gate.py` 里由人工注入触发，而出厂的一万一千行没人
  问过同样的问题。从前几次会话带来的主张 — `--fix` 会把谚文粘在一起、把片假名拆开，所以本地化页
  面必须手工折行 — 追到底是一份草稿文件里的注释，而不是工具：`join_lines` 对每个边界问那里留一个
  空格是否是残渣，只在不是的地方粘起来，而 `_is_hangul` 的存在正是为了让韩语断在词空上。
  `test_reflowing_the_shipped_localized_pages_changes_only_line_breaks` 把三份本地化 changelog 的
  真实段落接成超长行，跑 `fix()` 写盘所用的那个函数，并守住五条不变量：去空白后文本不变、反引号
  不变、不切断韩语词、一轮之后按检查器自己累加的计数残渣为零、再来一轮什么都不动。3 页中的 3 页通
  过；把 `strip_residue` 中和会让两页变红，放开谚文断行会让第三页变红，工具事后按字节还原。把测量
  做对还拿掉了两个陷阱：检查器按*行*报一条、内里带一个缺口计数，所以比较 `len()` 量的是行数而不
  是排版。在同一道门上，散文宽度豁免问的是某种合法切分能否让一行的*第一段*落在 100 显示列之内，
  于是以更宽的代码跨度或链接开头的行无论后面跟着多少正文都答否，而 `_wrap_line` 随后把整段余文塞
  进同一行并宣布完成 — 在此量得：十一个受管页面中的七页有 18 条超限行未被报告，最宽的是账本里一
  段 1,410 列、带 169 个合法断点的段落，`--fix` 原样退回。修复器现在先发射那个不可回避的令牌、再
  折它后面的内容，而检查只对*整行就是一个原子令牌*的行让步 — 所以两半仍然一致，而被报告的任何东
  西都是修复能缩短的东西。这次重排把账本从 13,024 行挪到 13,083 行、一条 changelog 行，以去空白后
  文本相同、以及反引号、标题与表格行数证明了只动断行；19 条行仍以 101 到 153 列被豁免，每条都是
  一个跨度。
- **256 到 1000 的深度段得到了具名守卫，因为没有任何层能看见它** — 在转换修复的背后，同一次走查把
  其余的也量了：27 个转换形状的可调用对象对 1000 层深的文档以带类型的错误回答、完全没有
  `PanicException`，而由 `set` 长出来的一棵树拒绝通过深度 999，随后导出 1,000,100 字节的 YAML，
  本库自己的读取器在第 257 行拒绝它（`recursion limit exceeded`）。套件里本来没有任何东西能发现
  它：属性生成器是 `prop_recursive(6, 128, 8)`，往返 fuzz 目标按各格式自己的 1000 层预算重读，而
  YAML fuzz 输入早已通过按任一种风格都数容器的 granit 的 255。现在两道守卫钉住这个段 —
  `crates/pyrs-yaml-core/tests/depth_budgets.rs`（254 层一轮往返，300 层发射、随后在读被拒，写器
  在它自己的上限处以类型回答，而读取器无论哪种风格拼都在 255 个容器处停下）与
  `tests/test_binding_serializer_gate.py`（生产绑定路径不得调用必然成功的 `serializer::to_yaml`，
  带一次使用计数检查，空扫描读不成通过）；每条都按突变定价，各有一条红测试。预算是否应当一致仍是
  开放的决定（`docs/dev/quality-ledger.md` (jr)）。
- **fuzz 发现现在在到达断言时关闭，而不是在遭到拒绝时** — 报告步骤写的是"种子回放干净就关闭这个
  issue"，而它六个会到达的目标所走查的 259 条种子里有十条*正因为*目标拒绝输入才回放干净，于是一
  个 issue 可以在没有问过任何承诺的情况下关闭。这句话现在同时要求两半，而
  `tests/test_fuzz_file_issues.py::test_the_closure_criterion_demands_that_the_seed_reaches` 把它
  钉在那里：删掉到达那一半让那一条测试变红、其余十六条保持绿（恢复后 17 条通过）。按强化后的判据
  量得，今天开着的两条发现都满足它 — #732 的三条 `edit_yaml` 输入与 #733 的两条 `yaml_roundtrip`
  输入都已归档为种子，没有一条出现在十条不可达行里，且每条都在它自己的目标下以 `-runs=0` 回放
  `rc=0`。`QUALITY_MATRIX.md` 的 fuzz 行原本陈述较弱的主张，现在陈述带条件的那句
  （`docs/dev/quality-ledger.md` (ju)）。
- **`parse_yaml` 现在要两个 YAML 入口拒绝得一样** — 目标以两条 `let _ =` 语句调用 `parse` 与
  `parse_all`，所以它唯一的主张是"没有输入让解析器 panic"，而 `load_ast` 自己的注释说共享
  helper 的存在正是为了让单文档门与流门不漂移。现在断言的是：一次流拒绝在两道门上带着逐字相同的
  消息，最多一份被接受的文档意味着单文档门接受，两份或更多必须答
  `ParseError::SingleDocumentExpected`。`crates/pyrs-yaml-core/tests/reader_door_agreement.rs` 里
  的五个具名用例守住每个分支，而它们在第一次运行就抓到了第一版的错误 — 散文令牌
  `multi-document-input` 是绑定的映射（`py/mod.rs:51`），不是引擎的渲染
  （`pyrs-ast/src/error.rs:55`）。按出厂的文件量得（sha `3165fb959464`）：144 条归档的 YAML 输入
  回放为 145 次运行、无 panic，而变异后的期望在 18 字节的 `---\na: 1\n---\nb: 2\n` 上崩溃 — 一条
  直到这次变更才进归档的输入，这也是预言机的第一次定价在出厂构建与变异构建上都回放干净的原因。发
  现共 8 个作业 88,704 次运行、artifact 树为空，两条最薄的目标 14,786 与 13,165 次运行、同样为
  空。由于 PR 层以 `-runs=0` 回放种子，这是一道合并门（`docs/dev/quality-ledger.md` (jv)）。
- **JSON5 的非有限文档现在走 events 目标的拒绝分支** — `json_events_replay` 断言两次走查意见一
  致，而 `fuzz/fuzz_targets/json_events_replay.rs:105` 为"两次都接受文档、严格写器却拒绝它"的情
  形写着 `(Err(_), Err(_)) => {}`，注释点名的正是 JSON5 无穷。没有归档输入到达过它：对全部 21 条
  种子的插桩 `-runs=0` 回放，对两次走查都接受的每份文档打印了可写的裁决。`{"a": Infinity}` 的 16
  字节被登记为 `fuzz/seeds/json_events_replay/shape-json5-non-finite.seed`，所以 PR 层走的是那条
  拒绝而不只是描述它，22 条种子、23 次运行干净。同一次探针给已经稳固的主张定了价 — note 槽位等
  值由 12 条种子非空洞地到达，前导归属与行内归属的 note 都出现过 — 并把 `:106` 处非对称可写分支
  点名为按构造走不到，因为两棵树出自同一份文档（`docs/dev/quality-ledger.md` (jw)）。
- **`parse_schema` 的语料现在把语法走一遍** — 目标持有一条主张（任何输入都不 panic）与一条种子，
  所以新输入买不到断言信用；它们买到的是发现层的起始形状，以及一份哪些拒绝存在的记录。十四条输入
  加入 `fuzz/seeds/parse_schema/` — 每处拒绝点一条，从门的自身代码导出十三条 — 外加一条被接受的
  别名类型，每条都先经出厂的扩展量过：一个非映射的根、YAML 透传、五个非标量位置、一个不是序列的
  `rules:`、一条不是映射的规则、一个未知的 `type:` 名、一条缺 `pattern` 的规则、一条缺 `type` 的
  规则，以及一个编译不过的 pattern。目录现有 15 条，仅对这些文件直接以 `-runs=0` 回放读到
  `Done 17 runs`、`rc=0`、artifact 树为空；矩阵读到 302 个种子，最薄的目标现在是 6 条的
  `parse_yaml`（`docs/dev/quality-ledger.md` (kb)）。

</details>

### [v0.18.3] — 2026-10-22

<details markdown="1">
<summary>1.1 的数字家族 · `%YAML` 协商 · 时间戳标签 · 不带 std 的引擎 · 写入侧的外来读取器 ·
`pyq` 应答 jq 与 yq</summary>

#### 新增

- **`pyrs-yaml-core` 无需标准库也能构建** — 解析器、往返序列化器、保留注释的编辑层和 splice
  只依赖 `core` + `alloc`，其下的 `granit-parser` 本来就是不带 std 构建的。`std` 默认仍然开启，
  因此绑定、CLI 与各基准测试保持原有的 API，而 `ci.yml` 为该 crate 构建 `thumbv7em-none-eabi`
  目标、同时在宿主上运行它的单元测试；`std` 加上的是三面需要操作系统的表面：翻译过的错误消息
  目录、运行时 schema 注册表与基于 regex 的规则语言，而一个 `no_std` 调用方改为直接构造
  `pyrs_schema::types::Schema` 变体来选择 schema。引擎把已经见过的标量键记在它自己的有序节点
  映射里，因为 `alloc` 不带哈希器，这在 `parse_medium` 上代价是 74 次分配、而 std 构建是 67 次，
  每个映射多一次，而 `tests/alloc_gate.rs` 按 feature 集分别钉住一个上限。
- **`pyq` 应答 `jq` 与 `yq` 的命令行** — 凡一个 argv 不是 pyq 自己的子命令，现在就按 jq 1.8 或
  mikefarah yq v4 解读（由被调用的名字决定，也可以用 `--as jq|yq` 强制指定），再翻译成等价的
  子命令。被接受的写法在真实工具位于 `PATH` 上时逐字节拿去与它们判定 — 共 24 条调用，含 `.a.b`、
  `.list[] | select(.x > 1)`、`del(.a.n)`、`.a.n = 9`、`-o json`、`-r`、`-N`，还有一个拒绝把本
  工作区内任何文件当参考的探针。凡壳无法用同一份文档答出的，一律点名拒绝并以退出码 2 结束：jq 的
  函数（`keys`、`length`、`map`、`to_entries`）、jq 的编辑表达式、`--arg`/`-s`/`-c`/`-S`/
  `--stream`，以及 yq 的
  `-n`/`-e`/`-P`/`--split-exp`/`--front-matter`/`--xml-*`/`--lua-*`。`pyq get --no-doc` 是探针
  找出的唯一一处行为差异，因为 yq v4 打印多项流时不带 `---` 分隔符，而那现在就是方言的默认。
- **每种格式的写入侧都由一个不归本仓库所有的读取器判定** —
  `tests/test_json_writer_suite.py` 把 1,500 棵生成的树经 `to_json`、`to_jsonc` 与 `to_json5`
  写出，并要求 Python 的 `json` 与 `pyjson5` 交还写进去的那棵树；`tests/test_yaml_writer_suite.py`
  对 `safe_dump`、`from_json` 与编辑层做同样的事，裁判是 PyYAML 与 ruamel.yaml（每条路径 400 棵
  树）；`tests/test_toml_writer_suite.py` 把 `to_toml` 的输出交给 `tomlkit` 与 `tomllib` —
  1,200 棵树里有 1,074 棵以 0 次拒绝、0 次值变化写出，而从未到达陌生读取器的那 126 棵只对应一种
  带类型的拒绝，`toml-cannot-represent-null`。只被我们自己的读取器满足的不动点并不是不动点，而
  它前面那三个修复中有两个就属于这一类。
- **`Document.validate()` 以官方语料测量** —
  `tests/test_document_validate_suite.py` 回放提交 `0b4a7fa` 处的 JSON-Schema-Test-Suite（46 个
  文件、1,302 个用例），并在 `jsonschema` 4.26.0 下到达其中 1,261 个用例预期的结论。
  `refRemote.json` 整个文件按契约边界排除（接口不暴露解析器），另有十个 `dynamicRef`/
  `vocabulary`/`\p{...}` 用例被点名为被委托引擎的边界；同一语料直接经 `jsonschema.validate()`
  回放，在全部 1,302 个用例上结论一致，因此没有任何排除可归因于转换层。排除集按已安装的版本键控，
  且两侧都有断言 — 一个被点名的用例开始达成一致会让这次运行变红，一个未被点名的用例停止一致同样
  如此。
- **编辑层有了自己的 fuzz 目标** — `fuzz_targets/edit_yaml.rs` 是工作区的第九个目标，也是第一个
  驱动一次*修改*而非一份文档的目标：它读取 `document NUL script`，选取读取器真正找到的路径，并
  要求每一次被接受的编辑都能重新解析、把自己写入的值留在它声称写入的位置。它第一次种子回放就到达了
  上面那个锚点缺陷。
- **第二份登记表收纳矩阵无法测量的残留** — `.ci/known-residuals.json` 为每一处刻意保持开放的
  行为记下复现用的节点 id、归属层与一个可检查的退出条件；复现带着 `@pytest.mark.known_residual`，
  而 `tests/test_known_residuals.py` 双向失败，所以修好任何一条都会让它的特征化测试变红，并迫使
  同一次改动把这条登记项删出去。

#### 变更

- **声明过的 `%YAML` 版本按需生效** — 向 `parse`、`parse_file`、`parse_all_docs`、`safe_load`、
  `safe_loads` 或 `YAML(...)` 传入 `honor_version_directive=True`，就能让一个 `%YAML 1.1` 声明
  选定 1.1 档位（`flag: yes` 读作 `True`、`012` 读作 `10`），而 `1.2`、`1.3` 与一份未声明的文档
  仍按 Core 解析，一个显式的 `schema` 优先于该声明。标志开启时，被采信的声明会在它自己的 `---`
  之前重新发射为 `%YAML <version>` — 编辑之后与 `reparse()` 之后同样如此 — 所以一个 Core 读取器
  不会悄然重判这段文本的类型。默认值没有改动，而 `schema` 现在的默认是 `None`，好让「未给出」与
  「显式 Core」可以区分。
- **`schema="1.1"` 档位解析 1.1 所定义的各个数字家族，而写入器给它定型的文本加上引号** —
  `1_000` 是整数 1000、`0b101` 是 5、`+0x1f` 是 31、`+.inf` 是无穷而 `017` 是 15，每一个都是
  PyYAML 的加载器对同一文本给出的回答。加引号的守卫此前只问过本引擎自己的 Core 读取器，于是
  `safe_dump({"v": "1_000"})` 写出 `v: 1_000`，而 PyYAML 与 ruamel 都交回整数 1000；`8_0`、
  `0b101`、`+0x1f`、遗留布尔词 `yes`/`on`/`off`/`y`、只有日期的时间戳 `1990-06-23`，以及
  `0x_1f` 这类下划线紧跟进制前缀的写法，都是同一个缺陷在每条路径上的 26 种拼法。只有那些拼法的
  输出会变：`1_000` 现在写作 `"1_000"`。时间戳与六十进制仍是文本，而 `0o17` 在这里仍被判型、
  PyYAML 却把它读作文本，因为该档位是 Core *plus*。
- **TOML 整数保留它被写下时的拼法** — 解析器在记录之前清洗了 token，于是
  `to_toml(from_toml("a = 1_000"))` 回来成了 `a = 1000`，尽管下划线与显式正号都是合法的 TOML。
  token 文本现在整体保留，而投影只在一个拼法被 YAML Core 解析出不同取值时给它加标签：`0x1f` 与
  `+5` 保持无标签，`1_000`、`0b1101_0110` 与 `-1_000` 携带 `!!int`。取值不变并与 `tomllib`
  一致；一个无标签的带引号 `"42"` 仍是字符串。
- **事件流里的注释会说明它属于哪个节点** — `StreamEventType::Comment` 原本只带一个同时回答两个
  问题的标志位：这条注释是否独占一行（源码的事实），以及它被归档在哪个节点上（树的事实）。
  `owns_line` 保留前一个答案，而新增的 `NoteOwner` 承载后一个（`FollowingLeading`、
  `FollowingInline`、`PrecedingLeading`、`PrecedingInline`）。`parse_stream` 的 Python 调用方看到
  旧的 `style` 键保持不变，另外多出一个 `owner` 键。两处可见的细节来自生产者们从自己归档该注释的
  那个节点出发回答这个问题：写在逗号之后的 TOML 注释现在报告 `style: "inline"`，而此前报告
  `standalone`；而 TOML 表的注释现在排在它的键事件之后，而不是之前。
- **时间值以所有读取器都认识的标签离开** — `safe_dump()` 此前写出 `!date` 与 `!timestamp`，那是
  本库之外没有构造函数的本地标签：在主干上实测，`yaml.safe_load` 与 `ruamel.yaml` 对这样的文档都
  回答 `ConstructorError`，所以值不是被改了类型，而是根本读不回来。`date` 与 `datetime` 现在以
  `!!timestamp` 离开，那两个读取器会按本读取器所做的同一条分叉把它解析成 `date` 或 `datetime`，
  而 TOML 的投影也跟着它们一起移动（在 `parse_stream` 里可见为 `tag: "!!timestamp"`）。旧的标签
  保持注册并继续解析，所以更早的版本写出的文档仍然读得回来，而带着其中一个标签读入的文档也原样再
  写出。`!time` 仍是一个本地扩展：YAML 没有为一个裸的时刻定义标签。
- **标量路径上的 `sort_keys` 是有文档说明的空操作，而不是静默的成功** — `sort_keys("$.a")` 回答
  `None` 且不改动任何东西，而 `sort_keys("$.missing")` 抛出 `YamlEditError`，包所交付的任何东西
  都没有说过这件事。桩文件现在写明了它，而该残留从 `.ci/known-residuals.json` 移出，两侧都有
  断言。
- **站点上的每一项性能数字都来自一次已提交的实测** — 四种语言的页面上的墙钟表此前靠手工誊抄，而
  同一批调用现在的测量比它们背后的 2026-08-17 数字快 22–108×。
  `scripts/bench_snapshot.py --update` 对九个每批至少 0.1 秒的批次计时，并把读数连同它的解释器、
  库版本与夹具大小提交到 `.ci/perf-snapshot.json`；`--docs` 用它重写全部十二张表，而
  `tests/test_perf_docs.py` 把每一格对照回来。散文此前是单独漂移的，所以承载加速区间的 24 个
  页面上、每一段以散文形式引用的速度区间都由同一个门禁推导。页面现在写作：对 PyYAML 解析
  29–34×、序列化 223–368×，对 ruamel.yaml 68–81× 与 541–876×，往返指南为 45–59× / 102–125×。
- **指令数门禁成为一次合并判定，并且读两侧** — `Instruction-count baseline` 作业原本住在
  `codspeed.yml`，而 `Test matrix (all legs)` 只汇总 `ci.yml` 的作业，于是一次实测出的回退只是
  一份报告而非一次拒绝；该作业已经迁走，而结论现在等待它。门禁原本只读上侧，所以每次引擎变快都会
  让被容许的余量变宽 — 2026-10-14 那次刷新发现六个写手地板比它们自己的树低 22–46 %。一个场景低于
  它的地板超过 2 % 现在会警告 `FLOOR_STALE`，超过 5 % 则失败，并点名那次刷新派发作业而不是
  `--update`，后者会把地板搬到本地主机上。
- **防线矩阵改为派生，而它的外部权威列测量的是一个调用点** — `scripts/quality_matrix.py` 从声明
  防线的文件算出 `QUALITY_MATRIX.md` 的格式表，并新增一个 `external authority` 列，而
  `--write-rows` 现在由那次同时检查层级计数的测量把层级计数写下来（那处缺口让 PR #549 赔上了
  全部 14 条测试腿）。与推导对账之后，`schema validation` 是被低报的，而属性层是 27 个而不是 25
  个。这一列不再为一次 import 记账：一个 `test_*_suite.py` 只有真的伸进那个读取器才挣得读取器的
  记账，一个语料套件只有点出自己的语料才算，而一个 `partial` 的对拍格现在是一个已登记的洞、不再
  只是脚注，因为「JSON 家族有跨库层」这句话当时可以被引用到一条模块什么都不导入、只是跳过、却
  报告绿的腿上。
- **跨库参考读取器现在覆盖本包承诺的每一条腿** — 3.8 地板与 3.14+ 上，JSON5 与 JSONC 曾拿什么都
  不比较而那条腿报告绿，而 TOML 的三方一致在 3.8 到 3.10 上跳过，因为 `tomllib` 随 3.11 才到。
  纯 Python 的 `json5`（`>= 0.17.3`、`py3-none-any`）与 `tomli>=2.0` 回移包都声明在 test 组里，
  于是全部 24 条 TOML 比较和该方言的规范表在每个地方都运行；标准库 `json` 在装不上读取器的那些腿
  上充当一个 RFC 8259 的神谕（实测：29 条比较运行，而此前运行 0 条）。两个 JSON5 参考实现意见不
  一致的地方，本引擎的解读是被钉住而不是被藏起来：代理对在这里合成一个字符，而落单的代理在这里被
  拒绝。
- **MSRV 地板与 wheel 矩阵现在说出它们实际交付的东西** — `msrv-check` 安装的是 `@stable` 并把
  那称作最低版本，所以一个需要 1.97 的依赖会通过那个作业、却在用户的安装上失败；它现在钉住八个
  crate 所声明的 1.96，而在改钉之前，地板本身是在 `cargo +1.96.0 check --workspace --locked` 与
  `... test --workspace --locked` 上实测的。aarch64 的 glibc 与 musllinux wheel 腿在原生 arm64
  runner 上构建，s390x 成为唯一仍在模拟环境下运行套件的 wheel 目标。`.ci/requirements-test.txt` —
  Publish 唯一安装的需求文件 — 既没点名 `tomlkit` 也没点名 `json5`，而本次发布的第一次 Publish
  运行在上传任何一个 wheel 之前，就在收集阶段弄红了五条 wheel 腿。

#### 移除

- **自研的规则校验退役；`Document.validate()` 成为唯一的 schema 表面** —
  `validate_against_schema()` 与 `validate_against_registered_schema()` 被移除，schema 定义里的
  一个 `validate:` 小节也不再被读取。两者求值的是本仓库自创的一种规则语言，而
  `Document.validate()` 早已把求值交给 Python 的 `jsonschema`，所以两个校验器意味着两份错误契约、
  以及对「这份文档有效吗」的两个回答。调用方改走 `Document.validate(schema)`，它的
  `YamlValidateError` 携带参考引擎的那条消息，或者直接走 `jsonschema.validate()`。标量类型的解析
  没有被动过：`register_schema()`、`load_schema()`、`list_schemas()`、`YAML(schema=...)` 与
  `rules:` 列表仍然生效。CLI 的 `validate` 把 `--schema`/`--schema-file` 绑定到同一个 JSON Schema
  参数，并且在两者都没给出时只检查语法。`TypeSpec`、`ValidateKind`、`ValidateRule` 与
  `SchemaValidationError` 被删除，矩阵的 `schema validation` 行随之离开，而 fuzz 目标改名为
  `parse_schema`，因为它 fuzz 的是存活下来的那份语法。

#### 修复

- **八处注释落点现在在第一次发射就固定下来** — 一个块容器无法拼在自己 `&a` / `!tag` 行上方的注释
  每往返一轮就向上爬一个头部；写在头部与其正文之间的容器注释会移到那个头部之上；紧凑条目的注释落在
  它所属序列的头部之上；映射注释在嵌套序列上方时落到了某个条目的破折号上；块序列条目上的注释把整个
  映射推到各自独占的行上；一行只有标签（`- !fuzz2`、`{a: !t }`）时注释没有正文可待；而序列自身的
  注释移进了它的条目。八个里有七个曾是 `edit_yaml` 的崩溃输入，并被存成种子，好让这次修复继承那份
  输入；映射注释那一个由它的测试名钉住。任何一轮都没有丢失东西，这正是别的一个层级都看不见它们的
  原因。
- **一个空值按它所解析成的那个 null 拼写** — `k:` 与 `-` 会重读成一个拼法本身就是 `~` 的 null，
  于是第一次发射要到第二轮才固定。写手现在凡是正文会是空的地方都写出 null 的文本（嵌套值、根值、
  序列条目、flow 配对、flow 成员）。带标签的空值保持原样，因为标签压制了解析，而它的正文保留让它
  固定的 `''` 拼法；锚点不是同一个情形，所以 `- &a3` 写成 `- &a3 ~`。
- **让锚点失去引用者的编辑会被拒绝，而不是写下去** — 重命名一个锚点、在不带走其元数据的情况下替换
  它的节点、把一个定义移走，或者对一个成员带着 `&x` 的容器做 `set`，全都回答成功并发出本库自己的
  读取器所拒绝的文本（`found unknown anchor`），而每一次拒绝都回答 `anchor-is-referenced`。守卫
  本来就在引擎里；这四扇门绕过了它，所以现在这个问题在丢弃发生的地方被问出来。它故意比真正会悬空的
  别名集合更宽：一个别名绑定的是它这个名字*最近的前置*锚点，所以一次后来的 `&x` 本来能保住其引用的
  重命名也会被拒绝。多拒绝只花掉再一次编辑；少拒绝则写下一个谁都读不了的文件。
- **重复键折叠移走的锚点会被内联，而不是被抛弃** — 折叠丢掉的是*值子树*定义了 `&x` 的那个条目，
  修复遍拿到的只是被丢掉的那个条目自身的锚点，于是发出的文本点出了一个没有任何东西定义过的名字。
  折叠现在登记每一个离开这棵树的定义，所以存活下来的用法会和它的锚点一起被内联，输出也能在一轮之内
  读回来。
- **merge 不能再给同一个映射第二个 null 键** — `~`、`null`、空键与一个裸 `Null` 节点都解析为
  null，而读取器是有意折叠两个 null 键的；merge 的过滤器问的是另一个问题（无标签标量比文本，其余
  比整节点相等），于是一个 `<<` 源在映射本来就有的那个键旁边又贡献了一个 null 键，发出的文本写了
  两次 `~:`。由属性层在 20,000 例时发现。
- **JSON5 与 JSONC 接受自己语法所允许的东西** — `\xHH` 转义此前哪里都解析不了，而随包的桩文件却说
  `load_json5` "Accepts the full JSON5 grammar"（那两个数字是一次累积一个字节的，因为
  `from_str_radix` 会接受 `\x+1`；严格 JSON 与 JSONC 继续拒绝这种写法）；不带引号的键里的
  反斜杠-u 转义，以及字符串内 CRLF、LS 或 PS 之前的反斜杠，现在都能解析了；一个双引号 JSON5
  字符串携带除 CR 与 LF 之外的每个 C0 字节，而 RFC 8259 的那条规则此前被用到这个方言身上、而不是
  用在严格 JSON 身上；而一个除了 Unicode 空白（`U+2028`）什么都没有的键不再被丢成 `null`，因为
  JSON 解析器用 Unicode 规则裁剪纯标量，而加引号的规则只认识 ASCII 空格与 NBSP。全部 25 个 Unicode
  `White_Space` 码点都会在三种方言的键位置和值位置上扫一遍，而严格的加载器也被同样这些字节钉在 RFC
  上。
- **拼成长整数的 JSON 字符串在过中枢时保住自己的引号** — 对一长串放不下 `i64` 的数字，Core 回答
  `Str`，而 JSON 不给整数文本定边界，于是 `"9999999999999999999"` 被投影成一个纯标量，而
  `to_json` 把它写回成一个数字。投影现在在把一个字符串裸写出去之前，先问过 JSON 自己的数字语法。
- **目标格式拼不出来的值会被拒绝或重新拼写，绝不会被凭空发明** — 一个 TOML 没有语法可拼的 YAML
  浮点写法（`083e6` — Core 的指数形式允许前导零，TOML 的 `float-int-part` 不允许）是按取值渲染
  出来的，而不是原样透传；带符号的零写成 `0`，因为 TOML 没有负零，而 `ist = -0` 会重读成 `0`；
  一个 TOML 无法排在其配对之后的根表保住自己的位置、改为内联，而不是重排这个映射；而被清空的块
  序列保住它的破折号行。
- **省略 `extends` 的 schema 按它的文档所说的方式解析** — 默认值是 `core`，但解析器只在这个键存在
  且取值为空时才走到 Core，于是省略了它的 schema 会把每个标量都判成自己的文本，而结论的两个方向都
  在无声中翻转：`type: int` 拒绝 `port: 80`，而 `type: str` 接受它。一个本引擎找不到的基底名称
  仍然没有留下任何后备，那是关于公开错误表面的另一个决定。
- **逐字写出的 `!<tag:yaml.org,2002:X>` 也能命中以 `!!X` 注册的插件** — YAML 1.2 §6.8 说这两种
  拼法是同一个标签，而加载器对它手工点名的那五个标签本来已经两种都认；对其它任何名字，登记表是按
  渲染出的文本键控的，于是 `!<tag:yaml.org,2002:widget> 7` 会忽略一个 `!!widget` 插件、把整数
  `7` 加载进来。文档自己用的那种拼法先被试一次，所以只有未命中时才付出第二次查找，而 YAML 命名
  空间之外的 URI 保持它现有的解读。
- **`pyq` 把一个区间答成区间，并把 `--json` 两次都答成同一种样子** — `[0:2]` 掉到了键分支，于是
  `.list[0:2]` 去查一个名为 `0:2` 的键并回答 `null`；现在语法拒绝它无法寻址的 `:`，壳也点名拒绝
  这个构造，而带引号的方括号仍然是一个键。`pyq get --json` 对单条匹配用带缩进的排版、对多条匹配把
  每一条写在一行上，于是 `.servers` 与 `.servers[*]` 对这个标志的含义并不一致；现在每条匹配都得到
  同样的渲染。在 `--as jq|yq` 下，一条文档并不携带的路径打印 `null` 并以 0 退出，和两个真实工具
  一样，而原生 `pyq get` 仍然报告未命中并以 1 退出。
- **此前悄然漂移的文档已经改正** — 本地化的 API 页把 `parse_file`、`parse_all_docs`、`safe_load`
  与 `safe_loads` 记成一到两个参数，而随包的桩文件声明的是五个和六个；`honor_version_directive`
  在任何面向用户的页面上都没有出现过；而 `reparse()` 被记成一个本扩展并不使用的 `schema` 默认值；
  现在签名门禁在全部四种语言里都经 `ast` 比较两侧。`safe_dumps_async` 可以导入，却没有出现在
  `pyrs_yaml.__all__` 里。基准测试页面说 CodSpeed 以 `WallTime` 运行，而它自加入起跑的一直是
  `mode: simulation`，于是那些毫秒表格被标注为在一台机器上记录的墙钟读数、而不是 CodSpeed 的输出 —
  其中包括「small」那个 Rust 文档实为 19 B，而 Python 表格的是 95 B，所以同名的行之间并不可比。

</details>

### [v0.18.1] — 2026-10-17

<details markdown="1">
<summary>自由线程 3.15t wheel · Linux arm64 · 保住 merge 键的注释</summary>

#### 新增

- **面向 Python 3.15t 与 Linux arm64 的自由线程 wheel** — 发布矩阵在 Windows、macOS 与 glibc
  Linux（x86_64 与 arm64）上构建 `cp315-abi3.abi3t` wheel，3.15t 及更高版本因此可以直接安装预编译
  产物，不再从源码编译；Linux arm64 的 `cp314t` 与 `abi3t` wheel 改由原生 arm64 runner 构建，
  qemu 无法完成的目标解释器 exec 在这里是原生调用。每个 wheel 都会在它所面向的解释器上安装
  并运行完整测试套件。

#### 修复

- **以别名为值的合并键保留行内注释** — `<<: *d  # note` 过去在读取阶段丢失注释：别名没有元数据槽位，
  读取器却仍报告附挂成功。现在注释由所在键承载，块写入器正是从该槽位输出它，因此文档原样往返；
  解析合并键后，注释改挂到映射中存活条目上。

- **“只有标签”行之后的键行内注释保住归属** — 当 pair 的值自带注释时，键的注释要写在 pair 行上方；
  若正上方是一个只渲染成标签的值（`k: !:`），读取器会把注释判给该值，文档要到第二轮才稳定。写入器
  现在先用该值自己的 `~` 闭合该行，所用偏移在 pair 开始时即已捕获（libFuzzer `yaml_roundtrip`
  crash-08cf4fe4）。

</details>

### [v0.18.0] — 2026-10-17

<details markdown="1">
<summary>五格式事件流 · 显式标签语义 · 往返保真 · 更快的读取器与写入器</summary>

#### 新增

- **五格式事件流** — `parse_stream` 新增仅关键字参数
  `format="yaml"|"json"|"jsonc"|"json5"|"toml"`；事件字典保持同样的七个键，格式无法回答的字段为
  `None`，`anchor`/`alias` 仍为 YAML 专有。默认行为逐事件不变。`pyrs_json::parse_stream` 与带校验的
  `pyrs_json::from_events` 已公开，TOML 也有了无树生产者。
- **schema 语言可以命名容器** — `type: map` 与 `type: seq` 只断言节点形状、不约束内容；
  `mapping_of: seq` 表示映射的每个值都是序列；`mapping`、`object`、`sequence`、`array`、`list`
  均可作为拼写。
- **`no_std` 基础 crate** — `pyrs-ast`、`pyrs-schema`、`pyrs-json`、`pyrs-toml` 仅依赖 `alloc`
  即可构建；新增可选的 `std` feature 恢复 `std::error::Error` 与 `RandomState` 哈希器，且默认开启。
- **预编译 `pyq` 与 Linux free-threaded wheel** — 发布流程为六个平台构建 `pyq`（Linux
  manylinux2014，glibc 2.17）并附到 GitHub Release；wheel 矩阵新增 Linux free-threaded wheel。
- **CI 加入 Python 3.15** — 矩阵覆盖 3.8 到 3.15，包含 free-threaded 解释器。

#### 变更

- **标准 `!!` 标签决定加载类型** — `!!str 1.20` 是字符串 `"1.20"`（原为浮点 `1.2`，尾零丢失），
  `!!float 1` 是 `1.0`，`!!bool yes` 是 `True`，`!!binary aGk=` 是 `b'hi'`，超过 i64 的 `!!int`
  仍是整数。标签无法满足的文本抛 `YamlTypeError`；未知应用标签仍宽松处理。
- **裸 `!` 表示标量不做 schema 解读** — `! 12` 按 YAML 1.2 §6.8 加载为字符串 `"12"`。PyYAML 与
  ruamel 会隐式解析并得到 `12`；本版本遵循规范，注册在 `!` 上的插件也不再覆盖标签。这是 0.18.0
  的显式行为变更。
- **`version()` 报告文档的 `%YAML` 指令** — `%YAML 1.1` 报告 `1.1`，`%YAML 1.3` 报告 `1.3`，
  未声明的文档仍报告 `1.2`。写入器不回写该指令。
- **`bytes` 值写成 `!!binary`** — 内置插件原输出本地标签 `!binary`，PyYAML 读不了，空负载还会出错；
  加载时仍接受本地拼写。
- **TOML 二进制整数保留写法** — `b = 0b1010` 往返为 `0b1010`（原被改写成 `10`），以
  `!!int 0b1010` 承载，所有格式读到同一类型。`0b1101_0110` 仍丢分隔符，手工构造的无标签
  `0b1010` 仍读成字符串。
- **严格 JSON 拒绝 RFC 8259 无法拼写的值** — JSON 写入器对非有限浮点报错而非改写；JSON5 读取器
  拒绝其语法禁止的前导零；JSON5 写入器不再输出自家读取器拒绝的数字。
- **`granit-parser` 1.3 → 2.0** — 大版本升级无需改源码；注释、锚点与合规层全绿，`cargo tree`
  确认依赖图确实为 2.0。
- **`CustomNode` 从 208 字节降到 144 字节**（`no_std` 下 128）— 元数据改由访问器读写，罕用的
  anchor/tag 槽共享一个指针：`from_json_medium` −4.8%，`serialize_anchors` −4.0%，两个尺寸都纳入
  热路径契约。

#### 修复

- **注释、锚点与标签归属** — 注释沿自己的节点行穿过标记、标签、嵌套容器与紧凑 `- key: value`
  形式；首条注释提升到头部之上；流式集合中带锚点的成员保留名字；锚点能穿过只是看起来像注释的
  `#`、不配对引号和方括号。别名绑定它前面的锚点（键位置亦然），嵌套与别名 merge key
  会被应用而非丢弃。
- **块标量一次输出即稳定** — 空块标量保留头部写下的指示符，不再凭空增加或丢失结尾换行，
  指示符识别正确。
- **TOML 往返** — 内联表内的点分键会嵌套；根级内联表不再改写为节头；表头按各段识别，而不是按
  点连接后的文本；多行数组内的注释归其元素；内联表成员的注释会被写出；多行字符串保留首尾引号、
  转义换行与结尾分隔符。
- **写入器输出不会再被自家读取器拒绝** — `to_toml` 曾输出多处非法 TOML（现有门禁）；JSON5
  输出可被 JSON5 读取器读回；JSONC/JSON5 写入器过去丢弃的注释现在保留，实测代价为
  `to_jsonc_medium` +4.77%、`to_json5_medium` +3.78%、`to_json_medium` +0.94%。
- **重复键与空键** — 重复 JSON 键不再连带丢失注释；即使键上带注释，重复名也按名折叠；重复键按
  解析后的值拒绝；`null:` 与 `'null':` 是不同键。大量空键的文档解析为线性时间（2k 个不同键 +
  2k 个空键，4 倍输入曾增长 12.4 倍）。
- **映射键与同文本的值同义** — 键身份跟随读取器的解析结果，而不是 AST 的节点种类；解析为数字的
  裸写法也不例外；固定模型从 15 类键扩展到 18 类。
- **schema 校验先看标签** — `!!int 0b1010` 按整数 10 校验，`!!int hello` 被拒绝而不是被改写类型；
  命名路径的规则会断言路径选中的节点，而不是走过错误种类。`$` 现在是规则目标，非 ASCII
  规则路径不再使进程中止。
- **Python 契约完整交付** — 提交的 stub 能解析并在 mypy 与 ty 下通过类型检查，声明全部十个扩展
  异常类，40 个模块函数的参数名与运行对象一致；28 个 API 页面上发布的签名会对照包实测；内联
  dict schema 被接受且所有键都保留；生成的参考页渲染出此前遗漏的四个公开函数（`to_toml`、
  `validate_against_registered_schema`、`validate_against_schema`、`validate_custom_types`）。
- **边界输入** — 仅 CR 换行的文档第二轮不再移动注释；Unicode 空白、BOM 与标签后缀不再损坏文档；
  CJK 与 emoji 键的流位置按字符而非字节计数；超过 64 位的 Python 整数不再以浮点离开 dumper。
- **`pyq`** — `validate` 接受 `--input` 并遵循实际读取的格式；拒绝关闭 stdin 时测试 harness
  不再 panic。
- **防线端到端可测量** — 质量矩阵的计数来自代码树，JSON/TOML fuzz 目标断言自家写入器的输出可
  重新加载，PR 级 fuzz 为阻塞门禁，分配上限与指令数地板覆盖热路径。
- **`pyq` 发布任务的工具链步骤会收到矩阵目标** — `publish.yml` 曾写
  `targets: ${ matrix.platform.std }`；单层花括号不是 GitHub 表达式，rustup 会把 `${`、
  `matrix.platform.std` 与 `}` 当作三个字面目标名，所有 `pyq` 任务都在工具链安装处停下。
  该步骤现在传入 `${{ matrix.platform.std }}`，形式一旦回退，
  `tests/test_publish_toolchain.py` 就会失败。
- **发布 wheel 的测试环境会拿到套件用到的工具** — wheel 任务在构建完成后运行完整套件，
  环境里却既没有 `git`（Alpine 容器），也没有 `tomli-w`（所有腿），于是九个仓库门禁与
  脚本导入测试在 wheel 构建之后失败。`.ci/requirements-test.txt` 提供 `tomli-w`，容器步骤
  安装 `git`，套件主体现在放在 `.ci/pytest-wheel.sh`，由每条容器腿调用：此前它内嵌在
  `docker run ... sh -c '...'` 里，注释中的撇号（`container's`）提前结束了引用，Alpine 只
  执行了 `apk add`，其余命令落到 runner 的 toolcache Python 上。脚本还按路径直接调用 venv
  的可执行文件，因为 Alpine 的 `/bin/sh` 没有 `source`；上述任一输入消失，
  `tests/test_publish_toolchain.py` 都会失败。

#### 性能

- **读取器每字节做更少工作** — TOML 读取器每个标量只分配一次（`from_toml_medium` 148 → 97
  次分配，16,362 → 15,612 字节）；JSON 读取器的无转义字符串借用源文本（74 → 48 次分配，
  9,675 → 9,444 字节）；JSON 与 TOML 扫描器按段复制而非逐字符解码；标量解析器不再裁剪无需
  裁剪的文本。
- **写入器分配更少** — TOML 写入器直接写入缓冲区，不再为每个输出格式化临时对象（同一文档曾计数
  53.2M 指令，而 `to_json_medium` 为 21.3M）；YAML 写入器用一次字节扫描决定引号；标签输出改为
  查表，转义不再分配。
- **事件流借用标量文本** — `StreamEventType::Scalar` 不再把每个值从 granit 的 `Cow` 中复制出来；
  该改动在事件场景实测 −9.192%。
- **指令数地板，以固定的 `rustc 1.97.1` 测量** — 相对已提交基线：`from_toml_medium` −9.80%、
  `from_json_medium` −13.37%、`from_jsonc_medium` −11.28%、`from_json5_medium` −9.61%。
  发布 wheel 由测量地板所用的同一编译器构建。

</details>

### [v0.17.0] — 2026-10-01

<details markdown="1">
<summary>pyq 对齐参数 · JSONC/JSON5 输入 · diff/merge · Release 自动化</summary>

#### 新增

- **pyq CLI 对齐参数** — `pyq fmt` 新增 `--indent N`（块缩进，默认 2）、`--width N`（纯量软换行列
  宽，0 为关闭）、`--sort-keys`（序列化器级全文键排序）与 `-i/--inplace`（就地改写文件），暴露
  `pyrs-yaml-core::SerializeOptions` 全部旋钮并对齐 Python CLI 的 `fmt --indent`。`pyq to-json` 新增
  互斥的 `--jsonc` / `--json5` 方言输出，接入 `pyrs-json` 的注释保留与 JSON5 写法序列化器
  （`to_jsonc_text*`、`to_json5_text*`）。
- **pyq JSONC/JSON5 输入方言** — `Format` 枚举新增 `--input jsonc|json5`（自动识别同样支持 `.jsonc`
  / `.json5` 扩展名），经由 `pyrs-json` 原生方言解析器，注释与 JSON5 写法挂在 AST 上；配合
  `to-json --jsonc` 一条命令即可完成保留注释的 JSONC→JSONC 往返。`--all-docs` 对单文档方言报出稳定
  错误信息。
- **`pyq diff` / `pyq merge`** — 原生 CLI 新增语义文档对比与右侧优先的深度合并（yq `*+` 形态）。
  `diff` 遍历两棵 AST，比较解析后的值、结构与标签（注释/引号/排版永不出现），输出 `-`/`+`/`~` 路径
  行，相同退 0、有差异退 1。`merge` 递归叠加映射、追加倍列（`--replace-arrays` 整体替换），输出往返
  保留的 YAML；两命令均可通过 `--input`/扩展名识别读取任意支持的输入方言。

#### 变更

- **GitHub Release 改由 `publish.yml` 自动创建** — 过去每次发布后都需人工执行 `gh release create`，
  既多一个容易遗忘的步骤，也让已发布版本与 tag 多一个漂移点。现在 `release` job 在 `uv publish` 成功
  后自动执行 `gh release create`，复用同一个 `refs/tags/` 条件，自动生成 release notes 并附上构建出
  的 wheel —— notes 与产物均来自发布到 PyPI 的那个 tag。`workflow_dispatch` 运行行为不变（既不发布
  PyPI 也不建 Release），与原有行为一致。
- **`README.md` / `README.zh-CN.md` 补齐原生 `pyq` CLI 文档** — 两份 README
  在 Python CLI 小节旁新增 `pyq` 小节：从源码安装方式、三条实际可跑的示例，
  以及完整命令清单，并指向 pyq 指南获取细节。

#### 修复

- **`pyrs-json` 模块文档** — 旧文案仍声称注释读入即丢、不再回写；
  自 #122 起注释挂在 AST 注释槽位上，并由 JSONC/JSON5 序列化器还原。

</details>

### [v0.16.0] — 2026-10-01

<details markdown="1">
<summary>严格 `load_json` 与外部值对拍 · JSONC/JSON5 贯通中枢、包与 CLI · TOML 1.1 与 toml-test 要求
的拒绝 · 往返留住的注释与拼写 · TOML/INI 进中枢 · `pyrs-yaml` 与 `pyq` · 原生引擎核 · 解释器被中止 ·
快路径</summary>

#### 新增

- **`load_json`（严格 RFC 8259）补齐 `load_*` 家族** — `pyrs_yaml.load_json(s)` 只接受严格文法，
  对 `//` 与 `/* … */` 注释、尾逗号、单引号字符串、裸 `Infinity` / `NaN` 和 `0x…` 回答带类型的
  `YamlParseError`。它的快路径与 `load_jsonc` 共用 `json_fast::try_load`，后者遇到任何非规范字节就
  退出；被它拒下的走严格 `from_json` AST 解析器，绝不走 `from_jsonc`。它从 `pyrs_yaml.__init__`
  再导出进 `__all__` 并重新生成了 `.pyi`，于是 CLI 够到的每个格式（`to/from json|jsonc|json5|toml`）
  都有了一个 `load_*` 兄弟。
- **引擎的回答现在由它不拥有的读者打分** — PyYAML 与 ruamel.yaml 在 20 个规范 YAML Core 1.2 文档
  × 5 个对拍面 − 2 个文档化分歧（重复键严格性、YAML 1.1 遗留布尔的 schema 作用域）上值对拍 = 122
  次比较；pyrs / `tomlkit` / `tomllib` 三方在 11 个规范构造的 24 次比较上一致，`>i64` 钉为严格按
  规范（TOML v1.0 §Integers：64 位带符号），`-2^63` 仍穿过 `tomlkit`；
  `pyrs_yaml.load_json(doc) == orjson.loads(doc)` 覆盖 16 个文档。这些库此前只在计时里并排过，从未
  比过值；orjson 是权威，因为标准库 `json.loads` 在 `allow_nan=True` 下接受 `NaN` / `Infinity`。
- **JSONC 与 JSON5 通到核心、包与 CLI** — `pyrs_yaml_core::json::from_jsonc` 与 `from_json5` 坐在
  `from_json_with_options(text, JsonParseOptions)` 上，`JsonParseOptions` 一次拨一个轴：
  `allow_trailing_commas`、`allow_single_quoted`、`allow_unquoted_keys`、`allow_comments`，并出厂
  `STRICT`、`JSONC`、`JSON5` 三个预设。JSONC 在空白合法之处接受 `// line` 与 `/* block */`
  （即 `tsconfig.json` / `settings.json` 那一档），其余一律不收——它是 RFC 8259 的严格超集，
  `from_json` 仍守 RFC 8259；`to_json_text` / `to_json_text_pretty` 即便 AST 带着注释也忽略它们，
  所以保留是选用式的。`pyrs_yaml.from_jsonc` / `load_jsonc` / `from_json5` / `load_json5` 与
  `YamlDocument.to_jsonc()` / `to_json5()` 都改走原生引擎而不是 `json.dumps`（此前
  `pyrs_yaml.from_jsonc(...)` 抛 `AttributeError`），`emit_root_leading` 把根的
  `leading_comment` 写在最外层 `{`/`[` 之前，`pyq from-json` 得到 `--jsonc` / `--json5`。
- **JSON5 接受 JSON 拒绝的词法与数字，并把两者都写回** — 非引号键取完整 Unicode
  `ID_Start`/`ID_Continue` 集（新依赖 `unicode-ident`）；分隔符在 RFC 8259 的四个之外加上垂直制表、
  换页、NBSP U+00A0、所有 Unicode `Zs` 空格、U+2028/U+2029 与 ZWNBSP U+FEFF；字符串加上行终止符前的
  反斜杠、双引号内的 `\'`、`\v` 与 `\0`；数字加上 `0xDECAF`、`0XFF`、`-0x1F`、`.5`、`5.`、`+7`、
  `+.25`、`07`、`Infinity`、`NaN` 与 `-Infinity`，每个都在 plain 标量上保住自己的源文本。以上都以
  JSON5 为门：严格 `from_json` 与 `from_jsonc` 逐字节不变地仍要求这些键加引号并拒掉这些字节，
  `\uXXXX` 里的孤立 UTF-16 代理项继续被拒——Rust 的 `String` 装不下它。载入时 `Schema::Json5`
  把 `0x1F` 答成 `31`、`Infinity` 答成 `float('inf')`，`to_json5_text` / `to_json5_text_pretty`
  在同一个写手 `Mode`（Json / Jsonc / Json5）下还原拼写：任何标量为
  `ScalarStyle::SingleQuoted` 就用单引号、裸数字词元、注释归一为 `//`、键恒加引号。
- **TOML 拒掉 toml-test 标为无效的文档** — 官方语料经一个类型标签适配器重放到 toml-test 的
  `{"type": ..., "value": ...}` 形式并按字节读取，此前一处 `read_text()` 在解析器看到之前把裸 CR
  改写成了 LF。数字 UTC 偏移按范围检查（时 00..=23、分 00..=59），于是 `+12:60` / `+24:00` 失败；
  C0 控制码与 DEL U+007F 在 basic、literal 与多行字符串内被拒——只有 tab，以及多行形式里的换行合法
  ——注释体里同样被拒，CRLF 对之外的裸 `0x0D` 由解析入口的一次中心扫描拦下；由点键隐式创建的表对
  后续 `[header]` 关闭，`[tbl]` 之后 `[[tbl]]` 失败，在 1.0 与 1.1 下都无效，而合法的隐式超表照旧
  解析（30 → 21）；前导零（`01`、`007`、`-01`、`01.5`）、给进制前缀整数加号（`+0x1F`、`-0b101`、
  `+0o644`——`signed-int` 只包十进制整数）以及边缘或成对下划线（`1_`、`1__0`、`0x1_`）现在都是拒绝
  （71 → 48）；内联表拒绝等于、延伸或被已定义路径遮蔽的点键（`{ a = 1, a.b = 2 }`、
  `{ a.b = 1, a = 2 }`），而 `{ a.b = 1, a.c = 2 }` 仍合法（48 → 39）。
- **TOML 1.1.0 文法，以及它的日期时间终于能解码** — `from_toml` 解析 2025-12-18 发布的 v1.1.0
  规范：内联表可以跨行并以尾逗号结束（`{\n a = 1,\n b = 2, \n}`），`\xHH` 覆盖 0x00..=0xFF，`\e`
  拼出 U+001B（ESC），秒可省略，于是 `t = 14:15` 与 `dt = 2010-02-03 14:15` 字节稳定地往返。为钉住
  1.0.0 的使用者保留 `TomlDialect::V1_0` 与 `from_toml_v1_0`，每个 1.0.0 文档在两种模式下解析完全
  一致，并修掉让 1.0 模式认不出无 `T` 日期时间的 `space_time_sep` 差一错误。纯日期
  （`1979-05-27`）与纯时间（`07:32:00`）现在带各自 `!date` / `!time` 标签（本地与带偏移的日期时间
  仍用 `!timestamp`），并路由到 `date.fromisoformat` / `time.fromisoformat`，不再在*合法* TOML 上抛
  裸 `ValueError`；`!time` 为 3.8 地板补齐省略的秒，`!timestamp` 规范大小写 `t`/`z`，两者把任意精度
  的小数秒（TOML 允许 `.6`，而 3.11 前的 `fromisoformat` 只收 3 或 6 位）归一到微秒，`...Z` 变成
  `+00:00`，因为 `datetime.fromisoformat` 从 3.11 起才认 `Z`。
- **TOML 往返留住它的注释、形状与拼写** — 解析器把键或表头之上的独立 `# ...` 与
  `key = value # ...` / `[name] # ...` 的行内注释捕获到 `NodeMeta::comment`，
  `to_toml(from_toml(src))` 原位重发，于是 `pyq edit` 与 `YamlDocument.set()` 不再剥掉注释；文档开头
  的 `# note` 也活下来，无注释文档不再多出空行。内联表内部的注释落到成员自己的槽位，未装饰的表保持
  紧凑的 `{ a = 1, b = 2 }` 一行，数组里被装饰的表提升为多行内联形式，顶层被装饰的表成为
  `[section]`，修复还暴露出 `skip_all_blank` 把独立注释自身的结束换行算成了空行。多行字符串
  （`"""…"""` 或 `'''…'''`）投影为 `ScalarStyle::Literal` 的 YAML 块标量并重发为 `"""` 块，不再是
  一行转义文本，而单行的 `"a\nb"` 仍单行；除文档第一个键之前，`to_toml` 复现源文的空行分组
  （`a = 1\n\nb = 2` 字节稳定）；十六进制（`0xDEADBEEF`）、八进制（`0o755`）与指数浮点（`1e10`、
  `-3.14e-2`、`6.02E23`）保住进制前缀，而下划线分隔符、显式 `+` 与二进制（`0b101`）规范成十进制，
  因为 YAML Core 对它们没有规则。
- **一个独立注释，无论哪个引擎写的** — `NodeMeta` 长出 `leading_comment: Option<Comment>` 与
  `blank_before: bool`（两者都排除在结构 `Hash`/`PartialEq` 之外），于是一个节标题或表数组元素既带它
  上方的注释也带 `]` 之后的行内注释，JSONC 成员同样两者都带（上方 `// ...` 进 `leading_comment`，
  `... value // trailing` 进 `comment`）——这是单槽模型表达不了的形状。granit-parser 接收器是最后一个
  从 `comment(standalone = true)` 迁到 `NodeMeta::decor.leading_comment` 的引擎，`NodeMeta::eq` /
  `Hash` 让同一概念无论落在哪个槽都等价，因此解析出的 YAML 仍与每个手搭的夹具相等。
  `CustomNode::set_leading_comment` / `remove_leading_comment` / `remove_comment` 原子地清掉两个槽，
  写手在需要时回落到 `comment` 且 `standalone = true`，于是手搭节点照旧渲染、严格 JSON 仍不发 `//`；
  `to_yaml(toml_ast)` / `to_yaml(json_ast)` 保住前导注释，Python 侧在 `Node.remove_comment()` 旁边得
  到 `Node.leading_comment`。
- **TOML 与 INI 进中枢，文档自己能写 TOML** — `from_toml(toml: str) -> str` 与
  `to_toml(yaml: str, schema=...) -> str` 在 TOML ⇄ YAML 文本之间转换，
  `load_toml(toml: str) -> dict` 通过内置 `!timestamp` 插件生成 Python 值且不重解析 TOML 字符串
  （`"true"` 值仍是字符串），`load_ini(text: str) -> dict` 经标准库 configparser 读 INI——严格、保
  大小写、只读，因为 INI 没有官方文法。TOML 输出对表达不了的形状（null 值、非表根、别名、非标量键）
  以稳定消息拒绝，注释/锚点/拼接的往返编辑按设计仍是 YAML 专属；`YamlDocument.to_toml()` 从 AST 一次
  原生调用发出，而不是 `to_toml(doc.to_yaml())`，字节相同且比 `tomli_w` 快约 4.3x。
- **可选类型、可选设置来源，以及一个漏掉的导出** — `!duration`（`pendulum.Duration`）、`!arrow`
  （`arrow.Arrow`）与 `!ulid`（`ulid.ULID`）在对应库装好时自动注册，各占一个不同标签，所以
  `!timestamp` / `!date` / `!uuid` 不受影响，而标准库 `timedelta` 永不被 `!duration` 命中。
  `PyrsYamlConfigSettingsSource` 可直接替下 `pydantic_settings.YamlConfigSettingsSource`，用
  pyrs-yaml 的 YAML 1.2 core schema 而非 PyYAML 解析，并惰性导出，因此 `import pyrs_yaml` 绝不要求
  pydantic-settings（`pip install "pyrs-yaml[settings]"`，Python 3.10+）；`dump_pydantic` 与
  `parse_as` 用同一个模块级 `__getattr__` 模式。`YamlStream`——`YAML().load_stream*()` 一直返回的
  那个类——现在可以导入了。
- **`pyrs-yaml`，命令行** — `pip install "pyrs-yaml[cli]"`（Python 3.10+）加上 18 条纯 Python 命令，
  建在 Cyclopts 上，于是基础安装保持零额外依赖与 Python 3.8 支持：`fmt`（保留注释、锚点与顺序的
  往返重排）、`get`（JSONPath，配 `--format yaml|json|text`）、`set` / `delete` / `rename`
  （`--inplace`、`--string`、`--create-missing`）、`sort-keys`、`move`（目的地必须已存在）、
  `frontmatter`（Markdown front matter，可选切出正文）、`validate`（对 CI 友好的退出码，
  `validate --schema <name>` 与 `--schema-file <path>` 互斥）、`compliance`（YAML Test Suite 报告，
  `--json`）以及 `to-json` / `from-json`，全部经 `-` 读 stdin 并默认写 stdout。
  `to-toml` / `from-toml`、`to-jsonc` / `from-jsonc` 与 `to-json5` / `from-json5` 与 `to-json` /
  `from-json` 对齐，`-A/--all-docs` 覆盖每条编辑与转换动词，其中 `move` 作用于两条路径都能解析的
  每个文档。
- **`pyq`，运行时不含 Python 的原生 Rust CLI** — `crates/pyrs-yaml-cli`（基于 clap，
  `cargo install --path crates/pyrs-yaml-cli`）把 `pyrs-yaml-core` 放到 jq/yq 风格的命令行之后：
  `fmt`、`get <path>`（JSONPath-lite——点键、`[n]`/`[-n]`、方括号键、`*`；`--json`/`--raw`）、
  `set` / `delete`（`--create-missing`、`-i/--inplace`）重新序列化以保住注释与值的风格、
  `rename` / `move` / `append` / `insert`、任意路径上的 `sort-keys`（根写 `$`）、`validate` 可只作
  语法检查或按 schema 语言规则校验（`--schema rules.yaml`）、`frontmatter --body-out`、
  `to-json` / `to-toml`、导入侧 `from-json` / `from-toml` / `from-ini`、按扩展名定格式（`--input`
  覆盖）、经 `-` 读 stdin，以及带核心稳定错误文本的非零退出。
- **`pyq` 的过滤器是旗标，不是表达式语言** — `--select 'PATH OP LITERAL'`、`--sort-by PATH` /
  `--desc`、`--unique`、`--first` / `--last`、`--skip N` / `--take N` 与 `--join SEP` 按固定次序
  `select -> sort -> unique -> slice` 再 `join` 执行；因为是旗标而非表达式，混合比较种类答 `false`
  （一处文档化的与 jq 分歧）；`pyq completion` 经 `clap_complete` 打印 bash、zsh、fish 或
  PowerShell 脚本。`-A/--all-docs` 覆盖每条编辑命令与 `to-json -A`，每个文档只对自己那段流拼接
  （`MultiDocEditor` + `DirtyUnit::shifted`），未触碰的文档与每个 `---` 分隔符保持原字节；接上它时
  暴露出 `move_path` 只返回目的地的 INSERT 单元，从而复制了被移动的子树。

#### 变更

- **granit-parser 1.1 → 1.3，以及升级悄悄付出的严格性** — 1.2.0 为怪异文档上限加了可选 `Options`
  字段，1.2.1 把若干解析结果向 YAML 规范收紧，1.3.0 加了两个带默认值的 `Input` 方法
  （`fetch_block_scalar_line`、`take_quoted_scalar_ascii_chunk`）让扫描器更快地跨过块与引号标量的
  字节；本项目经 `Parser::new_from_str` 消费解析器，只实现 `EventReceiver` /
  `SpannedEventReceiver`，从不实现 `Input`，因此无需改源码。只有一个判定移动了：1.3 开始*接受*一个
  续行缩进不超过其所属块键的多行流集合（yaml-test-suite `9C9N`：`flow: [a,` 然后 0 列的 `b,`），
  把严格性从 `405/406 → 404/406`——仍在语料 ≥95% 门限内，所以 CI 报绿。树内一处解析后防护如今拒掉
  缩进不足的续行，恢复 `405/406`，且只读解析器已经算好的跨度。
- **原生 JSON 与 TOML 引擎核；`serde_json` 与 `toml_edit` 已移除** — `pyrs-yaml-core` 出厂一个
  RFC 8259 引擎（字节级扫描器、逐字的数字拼写以保 `from_json → to_json` 字节稳定且对大整数与 double
  保精度、带行列的类型化错误，并对尾逗号、前导零、孤立代理项、未转义控制字符与多根文档给出拒绝），
  以及覆盖全文法的 TOML 1.0 引擎——裸/引号/点键，basic/literal/多行字符串及每种转义形式，十/十六/八/
  二进制整数与下划线分隔，含 `inf` / `nan` 与指数形式的浮点，以及带偏移与本地的 date、time、
  date-time——每次拒绝都以 granit-parser 同风格的 `ParseError::Syntax` 携 0 基 `line`/`col` 浮出。
  CLI、绑定与打包面未变。
- **`YamlDocument.validate()` 缓存已编译的校验器** — 对同一 schema（JSON 文本*或* dict）首次成功的
  校验保住它编译好的 `jsonschema` 校验器，后续调用因此跳过 schema 解析、元 schema 检查与校验器构造；
  dict schema 以对象身份为键，背后有一层深拷贝快照守卫，能用 `==` 察觉就地修改并透明重编译。缓存路径
  抛 `exceptions.best_match(validator.iter_errors(instance))`，与 `jsonschema.validate()` 语义相同。
  WSL 墙钟：`document_validate` −98%（660µs → 13µs）。
- **与出厂构建不一致的文档已更正** — numpy 指南的 0-D 一节声称 0-D 数组"重塑成单元素列表"
  （`assert data == [42]`），出厂行为序列化的是裸标量（`assert data == 42`），四个 locale 的
  `docs/{en,zh,ja,ko}/guides/numpy.md` 都已更正并为 0-D `bool` → `1.0` 的 rust-numpy 怪癖加了警告。
  跨 locale 页面里 `saphyr-parser` 改成 `granit-parser`，YAML 合规 98.1% 改为 99.75%（405/406 例），
  ABI3 支持 3.9–3.13 改为 3.8–3.15，基准表换上当前 CodSpeed 数字（解析比 PyYAML 快 21–43x，序列化快
  55–177x），Rust 基准小节从 Criterion 迁到 divan。

#### 修复

- **恶意文本不再中止解释器** — 定宽转义读取按字节偏移切 `&self.text[pos..pos+width]`，假设每字符
  一字节，于是一个 JSON `\u` 或 `\x`、或 TOML 的 `\xHH` / `\uXXXX` / `\UXXXXXXXX` 后面跟着多字节字符
  时，切片落在字符中间并把进程 panic 掉；读取器现在切字节缓冲再做 UTF-8 校验，畸形转义返回干净的
  解析错误，而 TOML 的 basic 与多行 basic 字符串解析器——此前按字节前进、会在 U+00A0 或 U+0251 上把
  `&str` 切在字符中间——改为整字消费。另一类中止是 `0xC00000FD` STACK_OVERFLOW：TOML 解析器没有嵌套
  预算（不像 JSON 的 `DEFAULT_MAX_DEPTH` 与 YAML `parse` 的 `max_depth`），`parse_value` →
  `parse_array` 与 `parse_inline_table` 无限递归，`load_toml("a = " + "["*5000 + "]"*5000)` 在没有
  任何 Python 异常的情况下杀掉解释器。现在一个 `depth` 计数器在超过 1000 时回答带类型的
  `ParseError::MaxDepthExceeded`，与 JSON 对齐。
- **`<<` 只在源能合并时才合并，于是字面 `<<` 键活下来** — `safe_dump({"<<": None})` → `<<: null` →
  `load` 返回 `{}` 丢了键（`<<: 1`、`<<: "x"`，或 `<<:` 与其他键并列时同样），因为解析器把每个 `<<`
  都当合并键，把 Null 或标量源消费掉却什么都没合并。按 YAML，该键只对指向映射的别名、内联映射或它们
  的序列才是合并，所以 Null 或 plain 标量的 `<<`，以及不产生任何合并的无别名 `<<`（`<<: []`、
  `<<: [1, 2]`、`<<: {}`）是普通键，现在整趟往返存活；带别名的路径则恒被消费——`<<: [*a, *a]` 无法二
  次展开。合规仍是 `405/406`。
- **锚点守卫按路径作用域，于是自引用合并终止、重复别名能解析** — 一个展开指回自身锚点的 `<<`
  （含 `b: {<<: *a}` 的 `a: &a`）在 `resolve_merge_keys` 里无限展开并杀掉进程（Windows 退出
  `0xC00000FD`），因为环守卫只在*收集*被合并的对时生效，从不覆盖*走*展开。锚点名现在在其展开被走完
  之前留在递归路径上，解析回该路径上某祖先的合并以空展开结束；又因无环 AST 装不下 PyYAML 的循环
  dict，自引用合并最终落在 `{}`。同一次修复定了另外两条语义：`<<: {x: 1}` 现在会合并，合并序列里的
  非别名元素（`<<: [*a, {y: 2}]`）保住它的内联映射。`to_dict()` 有镜像缺陷：别名在一个*全局*
  已访问锚点集之后展开，而那集从未清空，所以只有第一个引用产出值、其后的每个都退化成 `None`
  （`{a: &x {p: 1}, b: {q: *x}, c: {q: *x}}` 给了 `b` 值而 `c` 一个 `None`）；守卫现在为一次展开
  压入、之后弹出，真正的环仍终止。
- **NumPy 序列化不再在无 GIL 时读 Python 内存** — ndarray 写手经 `unsafe { as_slice() }` 借数组缓
  冲，并在 `py.detach` *内部*、即释放 GIL 之后迭代这个借用；`&[T]` 不论来源都是 `Send`，所以借用检查
  器看不见那块内存归 Python 所有、别的线程可能同时改变数组大小或写入。缓冲现在在仍持 GIL 时被快照进
  Rust 拥有的内存（`slice.to_vec()`），只有标量→节点的转换在线程外跑。这是绑定层唯一的 `unsafe` 缓冲
  借用，其余每个 `py.detach` 位点都经审计为只触碰 Rust 拥有的状态（AST、源文本、
  `BufWriter<File>`）。
- **被丢弃、错置、重复或未修剪的注释** — JSONC/JSON5 值之前的文件首 `// note` 被分类为*行内*注释
  （空白扫描的启发式里 offset 0 之前没有换行），于是被第一个对象成员认领，而不是
  `emit_root_leading` 标注过的根容器，在空 `{}` 或根标量上干脆消失；JSON/JSONC/JSON5 **与 TOML**
  写手逐字发出注释体，而每个解析器都以修剪后的形式存储，所以 `text = " "` 在多次往返之间抖动尾随
  空白；只有注释的 TOML 文档（`# note` 没有键来消费它）把空根序列化成 `""`；YAML 解析器对所有在建
  容器共用一个注释槽，于是嵌套容器开始时会冲刷掉尚未进 AST 的独立表头注释——槽处理现在是一栈一容器；
  以及一个再生文本自带该对独立注释的拼接跳过了旧注释行，让两者都留下，放宽到注释行的范围后不再如此。
  五个格式现在都到达字节稳定的前导注释不动点；手搭的非空 TOML 根同时带独立注释与首元素注释时，渲染
  成两行相邻 `#`，那是任何 TOML 文本都无法重新归属、真实解析也不会产生的形状。
- **序列化器在任何深度只发可再解析的 YAML** — 嵌套键下的 literal 或 folded 标量（`a:` 然后 `b: |` 再
  正文）把正文发在距 0 列一个固定缩进步的位置，而不是 `b: |` 表头下一格，于是每个嵌套形状序列化的文
  本要么重解析为错误要么得到错值；标量写手现在把一个 `block_base`（父行的列）穿过每个发出位点，七种
  嵌套形状全部逐字正确。五种拼写倒在同一道门下：被强制单行的映射值会预发子节点的锚点/标签，即使子节
  点（标量、null、流容器）自己写表头，于是 `A: !a` 之后二次盖章 `!a null`；流集合内的块标量（`[|`、
  `{k: >}`）或键位置的块标量降级为双引号，因为流语法容不下缩进正文；自成一行的流容器丢了缩进，而复杂
  键（`? …`）把它的值标记 `:` 发在 0 列，闭合了任何外层集合；正文带独立注释或标签的复杂键序列化出歧
  义文本（行中的 `? # c`），于是注释移到 `?` 标记之上、正文各占深一格的新行；边缘带空白的 plain 标量
  （`" %"`、`" "`）或流集合内含嵌入式流指示符（`,` `[` `]` `{` `}`）的标量被加引号。带标签的空块容器
  把表头折进 `{}` / `[]` 那一行，而紧凑的 `- key: value` 条目拒绝内联带独立注释的值。
- **TOML 接受合法的最小 i64** — `from_toml` / `load_toml` 在 `-9223372036854775808`
  （`i64::MIN`，按 TOML 定义在范围内）上失败：带符号路径剥掉 `-`，把 `9223372036854775808` 读成无
  符号 i64，在取负之前就已溢出。现在符号与数字一起解析（`i64::from_str` 以负向累加），带符号浮点取负
  时保住指数拼写，`pyrs_yaml.load_toml("a = -9223372036854775808")` 返回 `{"a": -(2**63)}`。它来自
  TOML/JSON/JSONC/JSON5 对标准库 `json` / `tomllib` / `pyjson5` 权威、按类型严格相等的属性测试，那些
  测试也钉住两处已知的 AST 歧义拼写：裸 JSON5 的 `Infinity`/`NaN` 字面量，以及超出 i64 的位串在一个
  值必须解析成的数字与作为字符串保留其文本之间无法区分。

#### 性能

- **`safe_load` 在事件流上一趟生成 Python 对象** — `safe_load`、`safe_loads` 与
  `YAML().safe_load*` 不再先构造完整 `CustomNode` AST 再在 `convert.rs` 里走第二遍；plain 标量经同一
  条 schema 链解析，映射键保住裸文本语义，重复键错误报告方式一致，而带锚点、带标签、合并与多文档形状
  留在 AST 管线上，前面是零成本的预判（一次 `&` 字节扫描、一次分隔行扫描、一次负载级 `<<` 检查）。
  WSL 墙钟：`safe_load_scalar_types` −21~25%，`safe_load` 家族 −13~18%，回落路径未变。基于事件跨度的
  锚点重放变体曾实现并实测：带锚点文档 +48%，已回退。
- **JSON 在两个方向上都留在快路径上** — `load_jsonc` 把规范严格 JSON（对象与数组、`i64` 整数、布尔、
  `null`、无转义字符串）直接解析成 Python 对象，跳过中间 `CustomNode` AST：比 AST 路线快约 5-6x 并
  领先标准库 `json.loads`，任何非规范输入（浮点、转义、注释、越界整数、尾逗号、非法词元）回落到通用
  路径，因此值与错误报告不变。浮点（与 CPython `float` 一致的正确舍入解析）与八个简单双字节转义现在
  也进这条道——日志型负载上快约 15x，含 `\u` 或任何非法转义仍走 AST 路径。
  `YamlDocument.to_json` 用原生引擎而非 `to_dict()` + `json.dumps`，ASCII 字节相同且快约 10x（1200
  项文档从约 1450µs 降到约 120µs），映射键直接进输出缓冲，不再每键经 `key_text` 造一个 `String`
  （约 60µs，又约 2x），无需转义的字符串以一次 `push_str` 成块拷贝（约 35%，41 → 27 ns/项，字节
  相同）。JSON 序列化在安装环境的排名是 #2，只逊于 orjson。一处行为变化：`to_json` 像 `to_jsonc` /
  `to_json5` 那样把非 ASCII 发成裸 UTF-8 而不再是 `\uXXXX` 转义——仍是合法 JSON，`json.loads` 解析
  结果相同。
- **容器、接收器与错误契约被单一来源化** — 映射与序列渲染共用一个 `write_container_node` 骨架（输出
  字节相同，`serialize_*` 中位数 −5~11%），解析入口共用一个 `load_ast` 错误契约，schema 链共用
  `bool_word`/`numeric_tail`，`register_anchor` 与独立-行内分类法（`is_standalone_placement`）在各
  接收器之间单一来源，路径编辑方法委托给 `apply_metadata_edit`，重复率降到 5.25% → 3.45% → 2.60%。
- **读取器跳过它们用不上的工作** — `extract_anchors` 在单次 `&` 字节包含检查后返回空，于是无锚点文档
  跳过逐字符的引号状态机（`parse_large` 31.2µs → 26.3µs，扫描 1.5µs → 38ns，Rust `parse_*` 中位数
  11–18%）；`parse_stream` / `load_stream` 每事件发出的固定键（`line`、`column`、`type`、`value`、
  `style`、`anchor`、`tag`）经 `pyo3::intern!` 复用驻留对象（WSL：`parse_stream` −34%、
  `parse_stream_multidoc` −39%、`load_stream` −22%）；`on_document_end` 移动完成的文档而不再深拷贝
  （`parse_all_docs` −9.7%、多文档 `safe_loads` −9.5%、`YAML().safe_loads` −6.7%）；
  `direct_dump_into` 把每个文档写进复用的 `String`，`dump_iterable` 在文本以单个换行结尾时跳过
  `normalize_doc` 的再拷贝（`dump_stream_multi_doc` −27.2%、`dump_stream` −4.4%）；
  `unescape_double_quoted` 对不含反斜杠的引号字符串提前返回，`detect_chomping` 惰性拉行
  （`to_dict` 家族 −4~9%、`safe_load_scalar_types[strings/numbers]` −3~4%）；序列化器的缩进缓存现在
  也服务块标量表头写入。

</details>

### [v0.15.0] — 2026-08-19

<details markdown="1">
<summary>Node 元数据/样式 API · Schema 文件 IO · 深编辑 · cp314t 重开 numpy</summary>

#### 新增

- **Node 元数据 setter/getter** — 新增 `Node.comment` / `Node.anchor` / `Node.tag` 只读属性和
  `set_comment` / `set_anchor` / `set_tag`（及 `remove_*` 系列）。编辑别名或不存在路径会报错；内联标
  量值和序列项上的独立注释现在输出到独立的缩进行（修复 `child:\n  # c\n  val` 与 `- a\n# c\n- b` 既
  有的 round-trip 缺陷）。
- **Verbatim 标签** — `set_tag("!<tag:yaml.org,2002:str>")` 现在生成 verbatim 标签（空 handle），且
  从源码解析的 verbatim 标签在 round-trip 中保留：`Tag` 的 `Display` 对空 handle 标签以 `!<...>` 包
  裹输出，`parse_tag` 识别 `!<...>` 形式，流事件通过 `Display` 序列化标签。
- **Schema 文件 IO 与列表** — `load_schema(name, path)` 从文件读取 schema 定义并注册，
  `list_schemas()` 返回所有已注册的 schema 名称（内置 `failsafe`/`json`/`core`/`yaml1.1` + 自定
  义）。
- **Node style/format setter/getter** — 新增 `Node.scalar_style` / `Node.flow_style` /
  `Node.chomping` 只读属性和 `set_scalar_style` / `set_flow_style` / `set_chomping` 方法。
  ScalarStyle/Chomping 现在 derive `Copy`。非标量节点返回 `None` / no-op，别名和缺失路径报错。
- **Schema 结构化校验** — 在 schema 定义的 `validate` 段添加结构检查（路径限定标量类型、
  `sequence_of`/`mapping_of` 容器、`required`）。`validate_against_schema(data, schema_yaml)` 列出所
  有失败项并抛 `YamlValidateError`。
- **`Node.copy()`** — 将子树深度复制为与文档分离的独立 Python 值（dict/list/scalar），可用于通过
  `set_value()` 粘贴。
- **深度编辑 API** — `doc.set_many({path: value})` 在单次 splice 突发中设置多个路径（支持通配符
  `[*]` 和深度扫描 `..`）；`doc.sort_keys()` 原地排序映射键；`Node.move(new_path)` 移动子树；
  `Node.path` / `Node.find_first()` / `Node.value_eq()` 新增路径访问、首通配符查找、值比较。
- **0.14+ 新功能的属性测试** — `validate_node` / schema 解析 / style round-trip 的 Rust proptest，
  `set_many` 通配符 / metadata 编辑 / `sort_keys` 的 Python hypothesis 测试。`hypothesis` 移至
  `test` 组，确保 CI 运行属性测试。
- **序列化器修复** — 空 flow 容器（`key: {}` / `key: []`）上的独立注释不再产生无效 YAML（降级为行
  内）。

#### 变更

- **NumPy 在自由线程 (cp314t) wheel 上重新启用** — 从 cp314t 构建参数移除 `--no-default-features`；
  rust-numpy 0.29 支持自由线程 Python，`numpy.ndarray` 序列化现可在自由线程 wheel 上使用（运行时自动
  检测 NumPy 是否安装）。

#### 文档

- **修正全部语言（en/zh/ja/ko）文档中的过时引用** — `saphyr-parser` → `granit-parser`，YAML 合规率
  98.1% → 99.75%（405/406 套件用例），ABI3 支持 3.9–3.13 → 3.8–3.15（py3.9+ → py3.8+），并更新基准测
  试表为当前 CodSpeed CI 数据（解析快 21–43 倍、序列化快 55–177 倍于 PyYAML）。Rust 侧基准测试章节从
  Criterion 迁移到 divan（`benches/yaml_bench.rs` → `crates/pyrs-yaml/benches/yaml_bench.rs`）。

</details>

### [v0.14.1] — 2026-08-15

<details markdown="1">
<summary>引号与转义边界：单引号反斜杠、BOM、非字符、多字节换行</summary>

#### 修复

- **含反斜杠+控制字符/非字符的单引号标量** — 此类值改用双引号输出；单引号无法转义控制字符/非字符。
- **非字符与 BOM 引用** — `needs_quotes` / `needs_double_quoted` 现对 U+FFFE/U+FFFF/平面末尾非字符及
  U+FEFF（BOM）要求引用。
- **双引号转义宽度** — U+FFFF 以上的码点现以 8 位 `\Uxxxxxxxx` 形式转义（4 位 `\u` 仅限 BMP）。
- **折叠 plain 标量续行缩进** — 续行缩进改由值起始列推导，使嵌套序列/映射项续行缩进超过父块缩进。
- **多字节折叠边界** — `wrap_plain_scalar` 对折叠切片做 char boundary 向下取整，避免 4 字节 UTF-8 跨
  边界时 panic。
- **publish 测试依赖含 `hypothesis`** — `.ci/requirements-test.txt` 固定 `hypothesis>=6.113.0`，使发
  布工作流能运行属性测试。

#### Added

- **`scripts/fuzz_panics.py`** — 本地大规模 Hypothesis fuzz 脚本，含恶意策略覆盖 dump/parse/edit/幂
  等。

</details>

### [v0.14.0] — 2026-08-14

<details markdown="1">
<summary>YAML Schema 语言与可插拔解析 · 引号标量 · 空集合输出</summary>

#### Added

- **YAML Schema Language** — 定义自定义 schema，将正则模式映射到 YAML 类型。
  通过 `register_schema()` 注册。
- **内联 dict schema** — `schema` 参数可直接传入 `dict`。
- **Community Plugins** — 通过 `CustomType` 基类注册自定义节点类型。
  使用 `register_type()` 注册。
- **内置插件** — 默认注册 `!timestamp`（datetime）和 `!set`。

#### Changed

- **Schema 解析可插拔** — `SchemaResolver` trait + `Schema` 枚举 +
  全局 `SchemaRegistry`。内置 schema 保持零开销分发。
- **`node_to_pyobject` 和 `direct_dump` 检查 `CustomType`** —
  带标签的标量通过 `from_yaml()` 转换，Python 对象通过 `to_yaml()` 序列化。

#### 修复

- **带引号标量恒为字符串** — 隐式类型解析仅作用于纯标量（YAML 1.2）。`safe_load('"true"')` 返回字符
  串 `"true"`（而非 `True`）。序列化器保持文档（`to_yaml`）路径下的负数正确往返。
- **单引号/双引号单字符键可往返** — 值为单个 `'` 或 `"` 的映射键以引号标量输出，不再产生无法解析的
  YAML。
- **空集合输出 `{}`/`[]`** — 空映射/序列序列化后不再是解析为 `None` 的空文档。

#### 变更

- **`get()` 仅接受字面键** — `YamlDocument.get()` 不再将含 `.`/`[` 的键视为 JSONPath；所有键都按顶层
  映射键处理（与 `__getitem__`/`__setitem__` 一致）。路径访问请使用 `find()`/`node()`。

</details>

### [v0.13.0] — 2026-08-10

<details markdown="1">
<summary>MSRV 1.96 与 edition 2024 · 直接写入器与加载快路径 · granit 迁移</summary>

#### 变更

- **Rust MSRV 提升至 1.96，edition 升级为 2024** — 两个 crate 均声明 `rust-version = "1.96"` 和
  `edition = "2024"`；CI 将 `build`/`test-freethreaded` 任务固定在 Rust 1.96 以生成确定性 wheel；新
  增 `msrv-check` 任务在 MSRV 上运行 `cargo check`/`cargo test` 防止静默漂移（`rust-lint` 仍使用
  `stable`）。版本基线高于 PyO3 0.29 自身的基线（rustc 1.83），目的是获得 std API 的前瞻性支持（如
  `assert_matches!`，1.96 稳定），无需代码迁移。`TAG_REGISTRY`（标签处理器存储）重构为
  `std::sync::LazyLock`，移除了 `Mutex<Option<...>>` 间接层。

#### Performance

- **`safe_dump` / `from_dict` / `dump_file` / `dump_iterable`: direct writer** — Python→YAML 序列化
  无需中间 `CustomNode` AST。单次 `direct_dump` 替换旧的两次传递 `pyobject_to_node` + `to_yaml`。
  `safe_dump` 提速 7 倍（28ns→4ns），`from_dict` 提速 6 倍（35ns→6ns）。(#60)
- **`safe_load` / `safe_loads` / `to_dict`: fast-path skip anchor tracking** — 当输入不含 `&` 字符
  时，跳过 `collect_anchors` 和锚点解析，使用更简单的 `node_to_pyobject_simple` 路径。(#59)
- **`resolve_core_type`: first-byte dispatch whitelist** — 非数字/
  非布尔首字节立即返回 `Str`，避免常见情况下的 schema 解析开销。(#59)
- **迁移到 granit-parser** — 用 granit-parser 1.0.1 替换 saphyr-parser，借助原生 `Event::Comment` 输
  出消除了全文 `scan_yaml()` 预扫描。parse_small -18%、parse_large -21%、roundtrip_large -18%。

#### Fixed

- **紧跟“只有标签、没有正文”的值之后的注释，既保住归属又一轮即稳定** — 只渲染成标签的值
  （`k: !`、`k: !-`、`k: !!str`）会让扫描器停留在“值未完成”状态，因此紧随其后的注释行会被报成
  该**值**的前导注释：注释换了主人，文档要第二轮才稳定。有三条路径以这样到达——
  `crash-cf49fe85`（容器自己的注释在 pair 行的槽位已被占用时只能另起一行）、
  `crash-c5b367d3`（23 字节；merge 键的注释被重新安家到它贡献的那一对之前），以及前两者在任意
  tag 写法下的表现。写手现在于写出注释行之前先闭合挂起行，写出该值自己的 null 正文
  （`k: !- ~`），从而让注释留在 AST 指定的节点上；注释本可行内留在 pair 行时，输出保持原样不变。
  若两者确实冲突（容器注释必须另起一行、又要保住归属），则以往返契约的稳定为先，且该取舍已写在
  决策处而非默认假设。
- **映射自己的注释不再漂到“裸 tag 值”那一行后面** — 当块式映射 body 的最后一对，其值只
  渲染成一个孤立的 `!`（非特定标签、无正文）时，把容器的 inline 注释追加在那行之后，重读
  会变成该**值**的 leading 注释，于是容器在重读时失去它，文档要晚一轮才稳定（`~: ! # -` →
  `~:  # -\n  # -\n  ! `；libFuzzer `yaml_roundtrip`，`crash-cf49fe85`，最小化到 13 字节）。
  写手现在把注释放在读者会报告它的位置，因此一次发射即是不动点，而 AST 仍按解析结果把注释
  留在容器上。*具名* 标签（`!-`）会闭合自己的属性、注释留在行内也能正确重读，所以未被改动
  ——为该形状已存的两个 pin（`crash-11ced252`、`crash-22cb5f67`）仍断言其原文本。代价：指令数
  门禁三次拒绝后的结果——逐对做判定时 `serialize_small` +2.75%，判定提出循环但实参仍被急切求值
  时 +1.39%，直到罕见路径单独成循环、常规路径保留原形状后 +0.54%。
- **被折叠的重复 `<<` 不再把它定义的 anchor 变成孤儿** — `<<: &b` 是字面量、空值的合并键，
  按我们自己的规则它是普通键；它与下方真正的 `<<:` 折叠到了一起，而折叠只把被丢弃条目的
  **注释**重新安家，没有管它携带的 anchor。于是发射出的文本用了 `*b` 却全文再无 `&b` 定义
  ——那是我们自家解析器都会拒绝的文本（`found unknown anchor`，破坏了"从不发射不可解析
  输出"的契约，`crash-43eca7a3`，18 字节，用修复前的二进制最小化到 15：已修复的输入无法再
  被缩减）。接收器现在会留下被丢弃的节点，并在文档收尾时把它内联进每一个"名字已无定义"的
  别名处：正常共享的别名完全不被动到，且只有折叠真的删掉了带 anchor 的条目时才走这一次遍历，
  常规路径零开销。`<<: &b LF <<: LF : *b` 现在发射 `<<: ~ LF ~: &b ~`——一轮即稳定，值不变。
  一句实话：孤儿别名会被它指向的节点替换，因此值语义保住而"共享同一节点"的拼法不再保住；
  定义都没了，本就无可共享的身份。
- **只由换行组成的块标量值不再退化成空串** — `>+8\r\r#` 读作一个值为单个换行、chomping 为 `Keep`、显
  式缩进为 8 的折叠标量。写手保留了缩进指示符，发射出 `>+8\n\n`；它重读时值不变但变成 `Clip` 且无指
  示符，于是下一轮发射 `>\n\n`，值就成了 `""`——Clip 会剥掉尾部换行，而该值仅有的那一个换行无处安放。
  让*空* body 保持幂等的那两条规则（丢弃不可恢复的缩进指示符；写出能重读回同一值的 chomping）都以
  “空”为条件，而“全是换行”的 body 并不为空（libFuzzer `yaml_roundtrip`，`crash-2f6b1eff`，6 字节——
  已是最小：输入不再崩溃，`tmin` 无从缩小）。两个写手现在都以“没有内容行”为共同条件，形状一轮即达不
  动点，值也保住了。代价：首版对同一个值多扫了一遍，`serialize_block_scalars` 实测 +0.65%——在 runner
  上是 +2.11%，越过指令数门禁的 2% 容差，于是门禁在合并前拦下了这次改动。改为复用写手已经算出的首个
  内容行判据后降到 +0.15%，回到容差内。
- **合并键不再把 anchor 挪到别名的后面** — 展开 `<<:` 时合并对曾被前插到映射开头，于是
  在较早的自有键上定义 `&b`、又在被合并的映射里使用 `*b` 的文档，会先发射 `*b` 再发射
  `&b`：那是自家解析器都会拒绝的文本（`found unknown anchor`），破坏了引擎“从不发射不可
  解析输出”的契约（`crash-9b77aea4`，78 字节，最小化到 15）。展开现在插入在 `<<:` 原本占
  据的下标，也就是作者写下的顺序 —— 合并键在首位时仍是 0，所以文档里 `<<: *defaults` 的
  写法不受影响（Rust 测试 487 → 489、Python 测试 1781，全部无需改动即通过）。
- **`float_to_yaml_string` round-trip 修复** — Rust Display 丢失小数部分时
  补 `.0`（`42` → `42.0`），使 float 按 float 而非 int 正确往返。
- **回退 `count_nodes` 预分配** — 全 AST 遍历的开销大于其避免的重新分配
  （serialize_10mb 慢约 14%）；缓冲扩容交给 Vec。

#### Added

- **`max_depth` 支持流式与 frontmatter API** — `parse_stream(yaml, on_event, max_depth)`、
  `read_markdown(path, schema, max_depth)`、`read_markdown_str(content, schema, max_depth)`
  接受 `max_depth`（默认 1000）。流式解析现通过核心 `parse_stream_with_options`
  强制嵌套深度限制（此前流式事件没有深度限制）。
- **Pydantic 集成** — `dump_pydantic()` 将 Pydantic 模型序列化为 YAML 字符串
  （`model_dump(mode='json')` + `safe_dump`）；`parse_as()` 将 YAML 字符串解析为 Pydantic 模型实例。
  两者均使用延迟导入，无硬性 pydantic 依赖。(#61)

#### Internal

- **拆分 `py/mod.rs`** — 单体 1786 行模块拆分为 `document.rs`（YamlDocument）、`yaml_instance.rs`
  （YAML 类）、 `functions.rs`（模块级函数）、`stream_iterator.rs`、 `walk_helpers.rs`。`mod.rs` 缩
  减至 128 行。(#61)
- **`needs_quotes()` 守卫 + `double_quoted_scalar()` 构造器** — `'true'` / `'42'` / `'null'` 等字符
  串现以双引号标量输出，避免 core schema 重新解析时被误读（`pyobject_to_node` +
  `json_value_to_node`）。
- **CodSpeed 基准统一到 `codspeed-divan-compat`** — `exclude-allocations` 去除分配器噪声；跨库基准合
  并到 `tests/test_benchmark_crosslib.py`，引入共享 `tests/data/yaml_samples.py` 夹具和流式覆盖。

</details>

### [v0.12.1] — 2026-08-06

<details markdown="1">
<summary>`set(create_missing)` · `walk`/`scalars` · monorepo · 解析热路径</summary>

#### Added

- **`set(create_missing=True)`** - 编辑路径上缺失的中间映射键会创建为嵌套映射
  （例如，对 `a: 1` 设置 `a.b.c` 会创建 `b` 和 `c`）；索引段缺失仍报错，
  路径上的标量中间层仍会引发异常。
- **`doc.walk()` / `doc.scalars()`** - Rust 后端的深度优先 AST 遍历，返回 `Node` 对象，避免逐节点
  `to_dict()` 解析。`walk()` 返回所有节点；`scalars()` 仅返回标量/null 节点。
- **Rust 核心模块测试** - 39 个新测试，覆盖 `editing::navigate` （key_eq、navigate、navigate_mut、
  normalize_index、mapping_key_index）、 `editing::region`（行辅助函数、node_is_flow、
  extend_delete_over_comments、 nav_err）、`editing::dirty`（DirtyKind/DirtyUnit 构造函数）以及
  `editing::metadata`（with_metadata_from、needs_quoting）。
- **Python doc.walk() 边界测试** - 9 个新测试，覆盖空文档、空值、
  深度嵌套、流集合、混合类型。

#### Changed

- **Monorepo workspace** - 源码拆分为 `crates/pyrs-yaml-core/` （纯 Rust，无 PyO3）和
  `crates/pyrs-yaml/`（PyO3 绑定）。根 `Cargo.toml` 现在是 workspace。旧的 `src/` 目录和 `build.rs`
  已移除。
- **pyproject.toml** - 新增 `tool.maturin.manifest-path` 指向
  `crates/pyrs-yaml/Cargo.toml`。
- **解析热路径** - 单次注释/锚点提取、延迟重复键检测、`shift_insert` 合并预处理，以及单文档解析跳过
  `DocumentEnd` 深拷贝，大文档解析成本降低约 19%（CodSpeed: parse[large] +13.9%，parse[medium]
  +16.6%，roundtrip[large] +12.2%）。
- **`Arc<str>` 标量存储** - `CustomNode::Scalar` 和注释/事件文本通过 `Arc<str>` 共享分配；AST 节点
  缩减 8 字节，克隆变为引用计数递增而非深拷贝。

#### Fixed

- **`set(create_missing=True)` 嵌套链构建** - 创建的映射链
  不再将第一段重复为嵌套键层级。
- **`set(create_missing=True)` 资格检查** - 新创建的键现在
  可参与值写入（资格检查不再在合成对插入后运行）。
- **简单映射键前的独立注释** - 往返之前会丢弃附加到
  简单键节点的独立注释；现在保留（两个回归测试）。

</details>

### [0.11.7] - 2026-08-04

<details markdown="1">
<summary>release-guard 静态断言取代常红的 stub-build-check · numpy 追踪</summary>

#### Changed

- **stub-build-check 替换为 release-guard** — 故意失败以复现 v0.10.0 `--generate-stubs` 失败模式的总
  是失败的容器构建（`validate.yml`）被三个静态断言替换，当仓库正确时**通过**：`grep` 保护
  `publish.yml` 不含 `--generate-stubs`，`git ls-files` 断言提交的 `.pyi` 已追踪，`test -f` 检查
  `py.typed` 存在。任务现在在正确状态下给出绿色 CI，仅在回归时红色。

#### Added

- **Numpy free-threaded 跟踪** — ROADMAP.md 现在跟踪 `rust-numpy` free-threaded 支持状态
  （PyO3/rust-numpy#476），作为 Rust 绑定成熟后在 cp314t wheel 上重新启用 ndarray 序列化的依赖。

</details>

### [0.11.6] - 2026-08-04

<details markdown="1">
<summary>cp314t wheel 去 numpy · free-threaded CI 校验 · 安装文档</summary>

#### Changed

- **Free-threaded（cp314t）wheel 不再包含 numpy** — 使用 `--no-default-features` 构建，rust-numpy 完
  全排除（更小的二进制，无运行时探测）。free-threaded 构建上对 `numpy.ndarray` 调用 `safe_dump` 会
  引发 `YamlTypeError`；GIL 构建（Python 3.8-3.15）保留完整的 ndarray 序列化。

#### Added

- **Free-threaded CI 验证** — `test-freethreaded` 任务现在使用 `--no-default-features` 构建和测试，
  与分发的 free-threaded wheel 配置匹配。
- **安装文档** — `docs/{en,zh,ja,ko}` 注明 free-threaded
  wheel 不含 numpy（cp314t 上不可用 ndarray 序列化）。

</details>

### [0.11.5] - 2026-08-04

<details markdown="1">
<summary>解析健壮性 3/4/5：审计结论为空，关闭并钉住回归语料</summary>

#### Changed

- **解析器健壮性项目 3/4/5 通过 Phase 0 严格性审计关闭** — 70 探针语料库（缩进、块映射键、流上下文）
  与 PyYAML 预言机对比，显示**无可修复的接受但无效案例**（64/70 匹配；6 处分歧是有意为之的 YAML 1.2
  / yaml-test-suite 要求，PyYAML 是异常项，另有一个有意为之的重复键严格性）。合规率保持在 **99.75%
  （405/406）**。完整说明见 `ROADMAP.md` §v0.11.5 和 `tests/test_strictness_audit.py`。

#### Added

- `tests/test_strictness_audit.py` — 70 探针严格性回归语料库，固定当前拒绝/接受行为（两个方向），使
  未来解析器变更无法静默降低严格性或过度拒绝。

</details>

### [0.11.4] - 2026-08-04

<details markdown="1">
<summary>重复空键不再报错（2JQS）· 合规统计计入正确拒绝 · tab 解码</summary>

#### Fixed

- 重复的空/空映射键不再报错（`: a\n: b`、`~: a\n~: b`）— 与
  yaml-test-suite 2JQS 匹配；真实重复键仍会引发 `YamlDuplicateKeyError`
- 合规检测工具：正确拒绝的无效 YAML 现在计为通过（之前尽管行为合规
  却降低了通过率）
- 合规检测工具：`convert_special_chars` 通过正则表达式解码制表符 —
  任何 `—`/`‖` + `»` 序列均为一个制表符，修复制表符编码的套件用例

#### Changed

- YAML Test Suite 通过率阈值从 >75% 提升至 **≥95%**；当前通过率
  **99.75%**（405/406）
- 记录已知偏差：`ZYU8`（`%YAML 1.1 1.2`）按设计拒绝（YAML 1.2
  语法无效，与 PyYAML/libyaml 一致）

</details>

### [0.11.3] - 2026-08-03

<details markdown="1">
<summary>流式写入 · 行偏移缓存 · publish 预校验 · 合规报告</summary>

#### Added

- 流式写入：`YAML.dump_stream(file_obj, iterable)` / `YAML.dump_file(path, iterable)`，文档级恒定内
  存，自动 `---` 分隔符，以及 `explicit_start`/`explicit_end` 标志
- `YamlDocument` `with` 上下文管理器：快照/回滚事务作用域
- `compliance_report()`：公开 YAML Test Suite 通过率报告（版本一致）

#### Changed

- 编辑爆发行偏移缓存：拼接层内部 O(N+edit) 传递（公开 API 不变）
- `compute_compliance` 从测试移至 `pyrs_yaml.compliance`；版本不再硬编码

#### Fixed

- 变更日志镜像漂移防护：prek 钩子 + CI 任务断言根/镜像
  `[Unreleased]` 同步
- 发布存根预验证：CI 在 Release 前复现 v0.10.0 类 `--generate-stubs`
  容器失败

</details>

### [0.11.2] - 2026-08-03

<details markdown="1">
<summary>解析不再预计算拼接资格 · 线性游标布局检查</summary>

#### Added

- `YAML.load_stream(file_obj)` / `YAML.load_stream_file(path)`：
  O(锚点数 + 块) 内存的惰性事件迭代器

#### Performance

- **解析不再计算拼接资格** — O(文档) 布局检查现在在首次编辑时通过 `YamlDocument.splice_checked` 惰性
  运行，恢复 v0.11.0 回归： parse_comments -59%、parse_anchors -42%、parse/roundtrip/edit -10~35% 全
  部回到 v0.10.0 水平
- **线性游标布局检查** — 取代基于预计算行偏移的逐节点二分查找
  （单调源码顺序遍历）

#### Changed

- `parse_with_options` 返回 `CustomNode`（原为 `(CustomNode, bool)`）；
  拼接资格现在内置于 `YamlDocument` 并按需计算

</details>

### [0.11.0] - 2026-08-02

<details markdown="1">
<summary>外科手术式序列化：编辑写回不重排整篇文档</summary>

#### Added

- **精准序列化** — 字节级源码范围追踪；基于段的拼接 — 编辑仅重新生成
  触碰区域，未触碰文本按字节复制
- proptest 保真度属性测试（新开发依赖）
- 10MB 编辑-刷新基准测试（divan）

#### Changed

- `flush_source` 现在使用分段拼接；回退到全量序列化：流风格区域、非默认布局文档、合并键、CRLF/BOM 文
  档，以及 materialize 之后（单次爆发模型）
- 拼接编辑保留 `---`/`...`/指令标记行为未触碰字节
  （全量序列化之前会丢弃它们 — 设计上的行为差异）

</details>

### [0.10.0] - 2026-08-01

<details markdown="1">
<summary>就地编辑 API 与编辑基准</summary>

#### Added

- **就地编辑** — 编辑已解析的文档而不丢失格式元数据：
    - 路径 API：`doc.set(path, value)`、`doc.insert(path, index, value)`、
      `doc.append(path, value)`、`doc.delete(path)`、`doc.rename(path, new_key)`，使用 JSONPath 风格
      路径（`$.a.b[0]`）；根节点语法糖 `doc["key"] = value` 和 `del doc["key"]`
    - 节点 API：`doc.node()` / `doc.find(path)` 返回 `Node` 对象，支持 `set_value` / `append` /
      `insert` / `delete` / `rename`，以及树遍历（`parent`、`children`、`walk`、`filter`）
    - 完整元数据保留 — 被替换的标量保留注释/锚点/标签/引号；
      重命名的键保留位置和注释；删除时映射顺序保留
    - 原子编辑 — 失败的操作不会改动文档（及其修订号）
    - 惰性源文本重新同步 — `source()` / `to_yaml()` / `reparse()`
      仅在编辑成功后重新序列化
    - 过期节点检测 — 文档编辑后访问 `Node` 引发
      `YamlDocumentError`（并发出 `RuntimeWarning`）
    - 新异常：`YamlEditError`、`YamlPathError`
      （支持 en/zh-CN/ja-JP/ko-KR 国际化）
    - 别名感知编辑 — 设置别名自身路径会就地替换它；
      穿过别名编辑引发 `YamlEditError`
- **编辑基准测试** — `benches/yaml_bench.rs` 新增 6 个 divan 基准
  （小到大文档的 set/insert/delete）

#### Changed

- `YamlDocument.source()` 现在返回 `str` 并在就地编辑后惰性重新序列化

</details>

### [0.9.0] - 2026-08-01

<details markdown="1">
<summary>CPython 3.13/3.14/3.15 与 no-GIL · 标签处理器注册表 · pydantic · `.pyi`</summary>

#### Added

- **Python 3.13、3.14 和 3.15 支持** — PyO3 `abi3-py38` wheel 覆盖 Python 3.8-3.15（GIL 构建）；
  `abi3t` + `abi3t-py315` 提供 free-threaded 稳定 ABI
- **Free-threaded CPython（无 GIL）支持** — `#[pymodule(gil_used = false)]` 声明模块对 free-threaded
  Python 线程安全；`Py_GIL_DISABLED` cfg 标志门控 numpy（rust-numpy 尚不支持 free-threaded — 通过
  `--no-default-features` 为 free-threaded 构建禁用 numpy feature）
- **CI free-threaded 任务** — 新增 `test-freethreaded` 工作流任务，
  针对 Python 3.14t 验证编译和测试
- **`pyo3-build-config` 构建依赖** — 通过 `build.rs` 启用
  `#[cfg(Py_GIL_DISABLED)]`、`#[cfg(Py_3_15)]` 等编译器标志
- **`numpy` 改为可选** — 由 `numpy` feature 门控（默认启用）；
  在 `Py_GIL_DISABLED` 下自动排除
- **`allow_duplicate_keys`** — `YAML(allow_duplicate_keys=True)`、
  `parse(..., allow_duplicate_keys=True)`、`parse_file`、`safe_load`、`safe_loads`、
  `parse_all_docs` 均接受该标志；重复映射键默认引发 `YamlDuplicateKeyError`，允许时采用"最后值生效"
- **`SerializeOptions` 扩展** — `doc.to_yaml_with_options()` 新增 `width`（行包裹，0 = 关闭）、
  `indent_mapping`、`indent_sequence`、`indent_offset`，与现有的 `indent_size`/`explicit_start`/
  `explicit_end`/`sort_keys`/`max_depth` 并列（`src/py/mod.rs:432`）
- **标签处理器注册表** — `register_tag("!custom")` 装饰器和命令式形式
    - `clear_tag_handlers()`；携带已注册标签的标量节点通过处理器转换
  （`src/py/tag_registry.rs`）
- **标签处理器优先级链** — 同一标签的多个处理器按升序 `priority`
  执行；`YamlTagSkip` 让处理器传递给下一个，fallback 保留原值
- **Pydantic 集成** — `parse_as(Model, yaml, **yaml_kwargs)` 解析 YAML 并针对 Pydantic v2 模型验证；
  缺少 pydantic 时引发 `ImportError` 并附指导信息（`python/pyrs_yaml/pydantic.py`）
- **`.pyi` 类型存根** — 由 maturin 自动生成并提交，使 `register_tag`、`parse_as`、
  `to_yaml_with_options` 和新异常对类型检查器可见

#### Changed

- CI Python 矩阵扩展：ubuntu、windows、macos 上的 3.8-3.14
- 稳定 ABI：`abi3-py39` → `abi3-py38`（更广的 Python 3.8+ 支持），
  新增 `abi3t` + `abi3t-py315`（free-threaded 稳定 ABI）
- `pyproject.toml` classifiers 更新 3.13、3.14、3.15 条目
- **CI 优化：消除冗余 Rust 编译** — 单个 `rust-lint` 任务运行 `cargo clippy` + `cargo test` 一次；
  `build` 任务为每个 OS 生成一个 abi3 wheel，测试任务安装而非运行 `maturin develop`，将 Rust 编译从
  21 个矩阵任务中移除（减少约 86% 编译量）；所有任务添加 `Swatinem/rust-cache`
- **pydantic 测试依赖** — `pydantic>=2.10.6` 加入 `[dependency-groups] test` 和
  `.ci/requirements-test.txt` （通过 `uv sync` 在 ci.yml 中统一管理）

#### Fixed

- **Windows DLL 加载** — 移除 `src/py/tag_registry.rs` 中的 `#[cfg(test)]` 块，该块在 Windows 上破坏
  了 `import pyrs_yaml` （`250b8d0`）
- **Python 3.8 兼容性** — `pydantic.py` 中添加
  `from __future__ import annotations`（`63d2495`）
- **CI pydantic 跳过** — 使用 `pytest.importorskip("pydantic")`
  使测试在未安装 pydantic 时通过（`7be011d`）
- **CI Windows glob 展开** — `pip install dist/*.whl` 使用
  `shell: bash`（PowerShell 不展开 `*`）（`2f7778d`）
- **非字符串标签处理器返回值现在引发 `YamlTagError`** — 返回非 `str` 值的处理器（之前被静默忽略，保
  留原标量）现在报错 `Tag handler '!x' must return a string`（`src/py/mod.rs:resolve_tags`）
- **`to_yaml_with_options` 缩进连线** — `indent_mapping`/ `indent_sequence`/`indent_offset` 现在被序
  列化器尊重（之前为死字段）；省略时分别默认 `indent_size`/0（`src/serializer.rs`）
- **`width` 不再对极小值死循环** — `width < 续行缩进` 时回退为
  直接输出未包裹的剩余内容而非无限循环（`src/serializer.rs:write_plain_scalar`）
- **`remove_tag(name)`** — 新增函数用于注销标签处理器；
  补充 `register_tag`/`clear_tag_handlers`（`src/py/tag_registry.rs`）
- **`duplicate-key` 错误国际化** — `YamlDuplicateKeyError` 消息现通过 `format_i18n_error` 在所有 4
  个语言区域中传递（`src/i18n/locales/*.yml`）

</details>

### [0.8.0] - 2026-07-30

<details markdown="1">
<summary>`YAML()` 实例 API · Python `Node` API · `MergedView` · 生命周期告警</summary>

#### Added

- **`YAML()` 实例 API** — `YAML(typ="rt"|"safe"|"full", schema="core"|"yaml1.1", max_depth=1000)`，
  可复用配置；`.parse()`、`.safe_load()`、`.safe_loads()`、 `.parse_file()`、`.parse_all_docs()` 方
  法
- **Python `Node` API** — `Node` 类，具有 `find()`、`filter()`、`walk()`、`to_yaml()`、`parent`、
  `children`、`root_type`、`value`，用于 AST 导航；JSONPath 风格查询语言（`$.key.sub`、 `$.arr[0]`、
  `$..deep`）
- **`doc.version` 元数据** — `YamlDocument.version()` 返回 YAML
  规范版本（默认 "1.2"）
- **`MergedView`** — `doc.merged()` 返回解析合并键后的只读
  类字典视图
- **生命周期警告** — `Node.release()` 显式使节点失效；过期
  访问发出 `RuntimeWarning` + `YamlDocumentError`

#### Changed

- `parse()` / `safe_load()` 现在作为语法糖委托至
  `YAML().parse()` / `.safe_load()`
- `YamlDocument` 现在存储 `version` 字段用于文档元数据

</details>

### [0.7.1] - 2026-07-30

<details markdown="1">
<summary>ryaml 基准对比 · 合规阈值上调 · Divan 迁移</summary>

#### Added

- **ryaml 基准对比** — `tests/test_benchmark.py` 现在与 `ryaml`（Rust YAML 库）alongside PyYAML 和
  ruamel.yaml 进行基准测试；`benchmark_compare.py` 重写为特性对比报告
  （`tests/test_benchmark.py:25-28`、`.github/workflows/ci.yml:219`）
- **CI 合规阈值提升** — YAML Test Suite 合规阈值从 70% 提升至 75%（`test_compliance_report()`）；有
  效解析率阈值 95% （`tests/test_yaml_suite.py:251`）
- **CI 依赖整合** — 新增 `.ci/requirements-test.txt` 和 `.ci/requirements-test-lite.txt`，用于发布工
  作流和本地开发的统一测试依赖管理
- **基准测试现代化** — 从 `pytest-benchmark` 迁移至 `pytest-codspeed` 以实现更快的 C 扩展统计基准测
  试；所有 CI 任务现在使用 `-r .ci/requirements-test.txt`
- **Rust 基准测试迁移至 Divan** — 用 `codspeed-divan-compat` v5.0.1 替换
  `codspeed-criterion-compat`；16 个基准测试从 Criterion 组重写为 `#[divan::bench]` 属性
  （`Cargo.toml`、`benches/yaml_bench.rs`）

#### Changed

- CI 基准任务安装 `ryaml` 用于跨库对比
- `benchmark_compare.py` 现在委托计时至 `pytest-benchmark`，
  作为特性对比/报告工具

</details>

### [0.7.0] - 2026-07-29

<details markdown="1">
<summary>序列化器 `max_depth` 防护 · 热路径优化 · pytest-benchmark 迁移</summary>

#### Added

- **序列化器 `max_depth` 守卫** — `serialize_node_internal` 现在跟踪递归深度，超出限制时引发
  `YamlMaxDepthError`（默认 1000），与解析器保护一致（`src/serializer.rs:135-145`）
- **序列化器热路径优化** — 5 项针对块风格序列化的优化，约
  4.9% 往返加速：
    - 内联 `write_anchor_tag` 和 `write_inline_comment` None 检查
      （消除约 99% 节点的函数调用）
    - `write_indent` 热/冷路径分离（缓存级别 ≤64 直接索引）
    - `write_plain_scalar` 短 ASCII 字母数字字符串快速路径
      （≤8 字符）
    - `write_scalar_for_key` Plain 标量直接分派（避免分派链）
- **pytest-benchmark 迁移** — Python 基准测试从原始 `time.perf_counter()` 迁移至 `pytest-benchmark`
  以获得统计严谨性、结构化 JSON 输出和 CI 集成（`tests/test_benchmark.py` + 更新的
  `tests/test_performance.py`）

#### Changed

- `pytest-benchmark` 替换 Python 基准测试中的原始 `timeit`
- CI 基准任务现在运行 `pytest --benchmark-json` 而非独立脚本

#### Removed

- `write_inline_comment` 方法 — 在所有调用点内联
- 序列化器的 `Comment` 导入 — 不再需要

</details>

### [0.6.0] - 2026-07-27

<details markdown="1">
<summary>异步序列化 · JSON Schema 校验 · `to_json()` · 增量重解析</summary>

#### Added

- **异步序列化** — `safe_dumps_async`、`safe_dump_async`、 `safe_loads_async`、`safe_load_async`，通
  过 `asyncio.run_in_executor` （`python/pyrs_yaml/async_dump.py`）
- **JSON Schema 验证** — `YamlValidateError` 异常 + `YamlDocument.validate(schema)` 方法（接受 `str`
  或 `dict`）；委托至 Python `jsonschema` 模块
- **`YamlDocument.to_json()`** — 将文档序列化为 JSON 字符串
  （使用 Python `json.dumps`）
- **增量重新解析** — `YamlDocument` 现在存储源文本（`doc.source()`）；
  `doc.reparse(resolve_merges=True, schema="core")` 就地重新解析
- **29 个新测试** — 跨 `test_async.py`（8）、`test_validate.py`
  （14）、`test_reparse.py`（7）

#### Changed

- `YamlValidateError` 注册为新自定义异常（继承 `ValueError`）
- `rust_i18n::i18n!` 宏路径更新为 `"src/i18n/locales"`
- `validate_translations()` 测试路径更新以匹配新语言目录

#### Removed

- 删除冗余的 `src/i18n/en.ftl`、`src/i18n/zh-CN.ftl`（从未被
  rust-i18n 引用）
- 将 `locales/*.yml` 移至 `src/i18n/locales/`（与 i18n 模块共置）

#### 依赖变更

- 运行时依赖：`jsonschema>=4.25.1`
- 开发依赖：`pytest-asyncio>=0.23`（从运行时移至开发依赖，不再固定）

</details>

### [0.5.0] - 2026-07-27

<details markdown="1">
<summary>`Serializer::write_node` 修复 · `YAML_SCHEMA` 常量 · 开发文档</summary>

#### Fixed

- **`Serializer::write_node`** — `block_mapping`/`block_sequence` 中 `.unwrap()` on
  `values.iter().next().unwrap()` 替换为安全索引访问，消除边缘 AST 的潜在 panic
- **`YAML_SCHEMA` 常量** — 拼写错误 `yamorg2002` 修正为
  `yamlorg2002`（匹配 YAML 1.2 规范 URL）
- **开发文档** — `AGENTS.md` 更新，为 Python 命令添加强制
  `uv run` 前缀，Rust 命令直接使用 `cargo`

</details>

### [0.4.0] - 2026-07-27

<details markdown="1">
<summary>132 个补漏测试：i18n、多文档、字节输入、逐例套件、保真</summary>

#### Added

- **132 个新功能填补测试** — 全面覆盖之前未测试的 API
- **i18n 函数测试** — `set_language`、`get_language`、
  `list_languages`、`detect_language`、`negotiate_language`
- **`parse_all_docs` 专用测试套件** — 单文档、多文档、空、注释
- **`parse_file` 成功用例测试** — 基本解析、注释保留、文件未找到错误
- **`to_yaml_with_options` 测试** — `explicit_start`、`explicit_end`、
  `indent_size`、`sort_keys` 顺序保留
- **`to_dict()` 方法测试** — 标量根、嵌套、列表、布尔、空、
  锚点解析、空映射/序列
- **YamlDocument dunder 方法测试** — `__repr__`、`__str__`、
  `__contains__`、`__len__`、`__iter__`、`__getitem__`、`root_type()`
- **字节输入测试** — `parse(b"key: value")`、UTF-8 字节、无效 UTF-8 错误
- **Unicode 及特殊字符测试** — 中日韩、emoji、往返、CRLF 换行、重复键
- **`safe_load`/`safe_loads` 特性覆盖** — 锚点、合并键、块标量、
  流集合、特殊浮点数、类型解析
- **`from_dict` 边界用例** — 键中的特殊字符、嵌套列表、None 值、
  空字典/列表
- **`from_json` 往返** — 嵌套结构、数组、无效 JSON 错误
- **`dump_file` 测试** — 成功路径、无效路径错误
- **YAML Test Suite 单个用例测试** — 八进制、十六进制、科学计数法、NaN、无穷大、合并键、显式/隐式
  键、布尔/空变体、块标量截断（`|-`）、流集合
- **`resolve_merges` 参数测试** — 禁用时保留 `<<`，默认时解析
- **流集合往返** — 根级和嵌套流映射/序列
- **非标量节点上的锚点** — 映射锚点（`&defaults`）和序列锚点（`&items`）
- **序列索引测试** — 正索引、越界错误
- **合并键集成** — 解析和未解析合并键的往返
- **标签保留** — `!!seq` 和 `!!map` 标签测试覆盖
- **注释保留** — 复杂结构上的内联和独立注释测试

#### Changed

- 修复版本同步：`python/pyrs_yaml/__init__.py` 的 `__version__`
  从 0.2.0 更新至 0.4.0 以匹配 Cargo.toml/pyproject.toml
- 移除 `dist/` 中过时的 0.2.0 wheel 产物

</details>

### [0.3.0] - 2026-07-27

<details markdown="1">
<summary>NumPy ndarray 序列化（N-D）· 引号标量类型 · 负数往返</summary>

#### Added

- **NumPy ndarray 序列化** — `safe_dump()` / `safe_dumps()` / `from_dict()` / `dump_file()` 现在支持
  所有维度的 `numpy.ndarray`（0-D 至 N-D）
    - 支持的数据类型：`int8/16/32/64`、`uint8/16/32/64`、
      `float32/64`、`complex64/128`、`bool`
    - 多维数组序列化为嵌套 YAML 列表，缩进正确
    - 复数序列化为 `(re+imj)` 字符串格式
    - `0-D` 标量数组重塑为 1-D 并序列化为单元素列表
    - 通过 `numpy` Rust crate 的 `PyUntypedArray` + `PyArrayDyn`
      实现零拷贝 dtype 分派
    - 切片迭代期间释放 GIL 以获得最大性能
- **`quoted_scalar()`** — 新增 `CustomNode::quoted_scalar()`
  构造函数，用于需要单引号 YAML 风格的值
- **引号标量的类型解析** — `resolve_yaml_type` 现在应用于
  `SingleQuoted`/`DoubleQuoted` 标量，以正确往返引号负数
- **全面 NumPy 测试套件** — 42 个测试覆盖所有数据类型、
  维度（0-D 至 4-D）、负数、无穷大、NaN、空数组及边界用例

#### Fixed

- **负数往返** — YAML 1.2 块序列不能包含以 `-` 开头的纯标量；
  序列化时负数现在加引号，解析时正确还原为整数/浮点数
- **N-D 数组支持** — 用 `PyArrayDyn<T>` 替换 `PyArray1<T>`，
  支持任意维度数组而不仅限于 1-D
- **正确嵌套深度** — 多维数组现在产生恰好 N 层嵌套
  （shape[1..] 处理内部维度，根维度由 `plain_sequence` 包裹）

#### Changed

- 新增 `numpy` crate（v0.29）作为 ndarray 类型分派的依赖

</details>

### [0.1.0] - 2026-07-25

<details markdown="1">
<summary>首个版本：YAML 1.2 全元数据 AST、往返保真、PyYAML 兼容 API</summary>

#### Added

- 初始发布，通过 saphyr-parser 实现 YAML 1.2 合规
- 自定义 AST，完整元数据（注释、锚点、标签、chomping、标量风格）
- 注释、锚点、标签和格式的往返保留
- PyYAML 兼容 API（`safe_load`/`safe_dump`）
- `from_dict`/`from_json` 转换函数
- `read_markdown`/`read_markdown_str` 用于 YAML frontmatter 提取
- 块标量（`|`/`>`）带 chomping 指示符（`|-`/`|+`/`>-`/`>+`）
- 转义序列（`\n`、`\t`、`\uXXXX`、`\xXX`）
- YAML 1.2 类型解析（null、bool、int、float、infinity、NaN）
- 合并键解析（`<<: *alias`）
- 复杂键（序列/映射作为键）

</details>
