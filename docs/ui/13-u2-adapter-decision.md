# U2 Rune UI adapter 决策记录

日期：2026-12-23（Asia/Hong_Kong）
状态：**当前版本保留 `rune::El` adapter；`rune-kit` 延后复评**。

## 1. 决策

Siftivra 当前使用固定 Rune revision 的 `rune::El` builder 和 `ThemeTokens` adapter。当前 U2 切片不加入 `rune-kit` 或 `rune-kit-core` 应用依赖。

当前 adapter 已覆盖产品实际需要的 Button、IconButton、TextInput、StatusNotice 和 FocusRing，并已迁移到 Feed/History/搜索/阅读操作。它不依赖 `State`、HTTP、SQLite、crawler 或业务 reducer。

## 2. 决策依据

- 当前产品没有已经批准的 Menu、Dialog 或 Tooltip 工作流。新增这些组件会扩大交互范围。
- `rune-kit` facade 的默认 feature 包含与当前产品无关的 studio/syntax 能力。接入需要变更 Cargo manifest、两份 lock、feature、依赖许可和重复 Rune 类型检查。
- 固定 Rune `El` API 已提供 role、label、focus、selected、disabled、scroll 和 text input 能力。当前 U2 gallery 和状态测试已经使用这些能力取得离线证据。
- 本轮没有发现引入 Rune Kit 能够改善已验收交互或减少代码风险的可复现结果。因此，加入依赖不能作为当前阶段的必要动作。

## 3. 复评条件

只有出现以下情况之一时，才重新评估 `rune-kit`：

1. 产品批准了真实的菜单、对话框、tooltip 或可编辑多行内容流程。
2. 当前 adapter 无法实现一个已批准的交互状态，并且 Rune Kit 在同一 revision 提供可运行、可测试的能力。
3. 性能、语义树或焦点回归显示自有 adapter 产生了可复现缺陷，而 Kit adapter 可以在相同 fixture 下修复该缺陷。

复评必须在独立临时副本完成，并记录 feature、许可、lock SHA、`cargo tree -d`、gallery PNG/tree 和回滚方式。没有这些证据时，不修改生产依赖。

## 4. 边界

该决策不表示 Rune Kit 源码能力已经通过，也不表示 U2 已完成。Rune Kit 真实运行、hover/pressed/native focus、人工 golden、字体/IME/Retina 和平台验收继续保持独立的 `NOT_RUN` 或 `DEFERRED` 状态。
