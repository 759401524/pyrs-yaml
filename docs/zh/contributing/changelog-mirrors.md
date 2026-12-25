---
title: 更新日志镜像
lang: zh-CN
description: pyrs-yaml 更新日志镜像的维护指南，确保多语言版本间的结构一致性。
tags:
  - docs
status: new
---

## 更新日志镜像

更新日志有一个特殊结构：根目录 `CHANGELOG.md` 是规范英文源，`docs/{en,ja,ko,zh}/changelog.md`
镜像它。五份镜像**完整翻译所有已发布条目**（含 `docs/en/changelog.md`）；`[Unreleased]` 是先写
后译的工作区。

### Structural Parity

检查脚本 `scripts/check_changelog_mirrors.py` 检查**结构一致性**（相同的版本标题、存在 `[Unreleased]` 部分）而非逐字文本相等。这允许翻译差异，同时捕获遗漏的镜像。

### Workflow

1. 先在根目录 `CHANGELOG.md`（英文，规范版本）中编写条目
2. 将相同的 `[Unreleased]` 条目翻译到 `docs/{en,zh,ja,ko}/changelog.md`（保持版本标题如 `## [Unreleased]` 和 `### Added` 的翻译）
3. 验证：

```bash title="检查镜像一致性"
uv run python scripts/check_changelog_mirrors.py
```

### Rules

| Rule | 描述 |
|------|-------------|
| **根目录为规范版本** | `CHANGELOG.md` 是主要的英文源 |
| **已发布条目全量翻译** | 五份镜像均完整翻译所有已发布条目，含 `docs/en/changelog.md` |
| **Unreleased 是先写后译的工作区** | 先在根目录撰写，提交或发版前翻译到全部五份镜像 |
| **从不部分更新** | 提交前必须同时更新全部 5 份镜像 |
| **标题保留** | 版本标题（`## [Unreleased]`、`### Added` 等）必须在每种语言中存在 |
