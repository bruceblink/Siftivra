# U2.1/U2.2 UI Kit 适配切片记录

日期：2026-12-23（Asia/Hong_Kong）
状态：**U2.1 完成；U2.2 最小 adapter 完成；U2 整体未完成**。

本记录绑定两个独立提交：`692e2d1`（语义 Design Tokens）和 `6974ccf`（Rune `El` UI Kit adapter）。它只覆盖软件代码、单元测试和现有桌面行为回归，不把源码能力或 headless 输出写成 Rune Kit 组件、原生窗口或发布验收通过。

## 1. U2.1 语义 token

- 新增 `apps/desktop/src/design_system.rs`，集中定义 `ThemeTokens`、`Spacing`、`Radius` 和 `Typography`。
- 语义字段覆盖 canvas、surface、sidebar、text、secondary、separator、accent、selected、focus、danger、success、warning 和 offline。
- `ThemeTokens::for_appearance(false)` 可以解析浅色 token；当前桌面 view 仍显式使用深色，浅色切换控件未接入。
- token 不变量测试覆盖主题差异、间距/圆角顺序、状态颜色不透明和焦点颜色边界。

## 2. U2.2 最小 adapter

`apps/desktop/src/ui_kit/mod.rs` 使用固定 Rune revision 的 `rune::El` builder，未新增 `rune-kit` 依赖或修改 Cargo.lock。提供以下职责单一的 adapter：

| Adapter | 当前用途 |
| --- | --- |
| `button` | 统一 key、role、label、focus、selected、disabled 和按钮表面 |
| `icon_button` | 统一 icon-only 控件的可访问 label、焦点和选中状态 |
| `text_field` | 统一单行输入框的 label、placeholder、焦点和 `TextEdit` 绑定 |
| `status_notice` | 统一 `role=status`、状态语气和可换行消息 |
| `focus_ring` | 为自定义表面提供统一焦点/选中边框 |

真实调用点已迁移：Feed/History 刷新按钮、History query、remote base URL、全局搜索、状态提示和阅读操作按钮。adapter 不依赖 `State`、HTTP、SQLite、crawler 或业务 reducer；命令回调仍由 view 层提供。

## 3. 本地验证

| 检查 | 结果 |
| --- | --- |
| Desktop fmt/check/strict Clippy | PASS |
| Desktop tests | `124/124` PASS |
| UI Kit adapter tests | `3/3` PASS |
| Workspace strict Clippy/tests | PASS（沿用 U2.1 复验） |
| `git diff --check` | PASS |

主会话在 adapter 代码提交后重新执行了 desktop 串行测试；之前一次整组 loopback fixture 波动未复现，不能作为当前失败证据。

## 4. 未完成项和下一步

- 当前没有引入 `rune-kit`/`rune-kit-core` 应用依赖。真实 Kit 组件的 feature、许可、依赖和运行行为仍按 [`08-rune-kit-inventory.md`](08-rune-kit-inventory.md) 保持 `NOT_RUN`。
- light/dark UI 切换、hover/pressed/disabled/loading 的真实渲染状态、组件 gallery、语义树和截图仍未完成。
- 真实 IME、native focus、VoiceOver、字体回退、Retina 和原生窗口证据不由本切片覆盖。
- 下一项为 U2.3 离线组件 gallery 和结构/语义证据；完成后才能评估 U2 阶段验收。
