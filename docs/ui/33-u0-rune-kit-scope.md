# U0.2 Rune Kit 依赖适用性边界

状态：**UI-007 NOT_APPLICABLE（当前产品范围）**。

## 适用性结论

当前批准的 Siftivra 桌面产品不直接依赖 `rune-kit` 或 `rune-kit-core`。应用使用固定 Rune revision 的 `rune::El` builder，并在 `apps/desktop/src/ui_kit/` 中维护职责有限的 adapter。该 adapter 已覆盖当前产品使用的 Button、IconButton、TextInput、StatusNotice 和 FocusRing。

该选择已记录在 [U2 Rune UI adapter 决策](13-u2-adapter-decision.md) 和 [U2.1/U2.2 UI Kit 适配切片记录](09-u2-adapter-evidence.md)。当前产品没有已经批准的 Menu、Dialog、Tooltip 或多行编辑流程。直接引入 Rune Kit 会增加 Cargo manifest、两份 lock、feature、许可清单和重复 Rune 类型检查范围，但没有当前产品的可复现收益。

## 现有证据

- `cargo metadata --locked` 和 `cargo tree -d` 已确认桌面依赖没有 `rune-kit` 类型来源或重复 Rune 类型。
- 自建 adapter 的 Button/IconButton/TextInput 状态、可访问标签、disabled/loading 和 gallery tree 已通过软件回归。
- `docs/ui/08-rune-kit-inventory.md` 保留了 Rune Kit 源码能力、feature 和候选包装点，作为未来复评输入，不作为当前产品依赖验收。

## 重新打开条件

如果产品批准菜单、对话框、Tooltip 或多行编辑流程，或者当前 adapter 出现可复现的语义树、焦点或性能缺陷，并且同一 Rune revision 的 Rune Kit 能在相同 fixture 修复该缺陷，则重新将 UI-007 置为 `NOT_RUN`，执行独立依赖、许可证、lock、gallery 和回滚审查。

该 `NOT_APPLICABLE` 只针对当前产品范围。它不证明 Rune Kit 的真实组件运行、原生辅助技术、字体、IME、Retina 或发布平台能力；这些边界继续由 U2/U5/U6 的适用用例管理。
