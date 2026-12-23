# U2.2 Rune Kit 能力清单

日期：2026-12-23（Asia/Hong_Kong）
状态：**源码和依赖身份已核对；组件运行验收未完成**。

本清单用于 U2.2 的适配决策。它只记录固定 Rune revision 的源码能力和当前 Siftivra 的映射，不把源码存在、文档示例或上游测试写成 Siftivra 的组件通过。U2.2 仍需在 Siftivra 的离线 gallery 中运行、截图、检查语义树并验证交互状态。

## 1. 固定环境和依赖边界

| 项目 | 结果 |
| --- | --- |
| Rune revision | `32ca207562f0f043d00773373f914f389ac7dc34` |
| Rust | `1.100.1`, `aarch64-apple-darwin` |
| Siftivra desktop manifest | 只声明 `rune` git 依赖；当前没有 `rune-kit` 或 `rune-kit-core` 应用依赖 |
| `cargo metadata --locked` | PASS；desktop lock 的 Rune source 指向固定 revision |
| `cargo tree -d` Rune 过滤 | 空；当前没有重复 Rune 类型来源 |
| Rune Kit facade | `crates/rune-kit` 重新导出 `rune-kit-core`；facade 默认 feature 为 `syntax, studio` |
| Rune Kit core 基础依赖 | `rune` 启用 `css-grid`, `full-runtime`, `icons`, `text-full`, `virtual-list` |
| 当前产品许可边界 | Siftivra 使用 AGPL-3.0-only；本清单不复制 Rune Kit 源码、测试或素材 |

源码依据：固定 checkout 的 `crates/rune-kit/src/lib.rs`、`crates/rune-kit/Cargo.toml`、`crates/rune-kit-core/src/lib.rs` 和 `crates/rune-kit-core/Cargo.toml`。当前应用仍直接使用 `rune::{El, row, col, text_input, tok}`，没有引入 Kit 类型，因此以下“可包装”项目需要单独依赖变更和锁文件审查。

## 2. 逐组件决策

| 产品组件 | Rune Kit 能力 | 当前 Siftivra 映射 | 决策 | 当前证据和未完成项 |
| --- | --- | --- | --- | --- |
| Button | `rune_kit_core::Button`、`ButtonVariant`、`ButtonSkin`；builder 提供 `control_size`, `disabled`, `aria_disabled`, `help`, `shortcut`, `on_press`, `state` | `ui_components.rs` 中的 `el()/row().role("button")`、`fill`, `radius`, `on_press` | **包装** | API 和可访问状态在源码存在；U2.2 需验证默认/hover/pressed/disabled/focus/loading/error 及与现有 State 命令的映射 |
| IconButton | `IconButton::new`, `from_el`, `from_el_with`；支持 variant、label、focus、disabled 和 tooltip | reading action 中的 Unicode `★/✓/×` 按钮 | **包装** | 适合替换手写 icon action；必须先确认图标资源和 accessible label，不把 Unicode glyph 直接当作最终图标方案 |
| TextInput | `TextInput::new(&TextEdit)`、label/description、placeholder、read-only、invalid、clear/copy、`on_edit`、`on_key_preview` | `ui_layout.rs` 直接调用 Rune `text_input` 绑定 `filter_text`, `history_query`, `remote_base_url` | **包装** | 状态模型可复用现有 `TextEdit`；需验证 IME/focus、错误文本、Escape/Enter 与全局键盘路由不冲突 |
| TextArea | `TextArea` 从同一 text input 模块导出，支持多行编辑 | 当前没有正文编辑场景 | **不接入当前产品** | API 存在，但阅读区只读；除非未来出现合法正文编辑需求，不引入无用组件 |
| Field | `Field` 可包裹输入控件，提供可见 label/description 布局 | 当前输入框主要使用 placeholder 和 accessibility label | **包装候选** | 可用于 History/search 设置页；需在 gallery 验证长 label、错误和窄宽换行 |
| FocusRing | `Kit`/`FocusRingMetrics` 和 headless focus primitives；Kit sortable tests 使用 inset focus ring | 当前使用 Rune `focusable`, `focus_selected`，没有统一 focus-ring adapter | **包装** | 需要把 focus ring 颜色和宽度纳入 Siftivra token；真实 native focus/VoiceOver 仍按 U5 验收，不由源码清单替代 |
| StatusNotice | 没有名为 `StatusNotice` 的单一组件；`Callout` 提供 Info/Warning/Danger/Success/Neutral，带 role、title、description、actions；`Toast` 也可用 | `ui_layout.rs` 的 `status_notice` 和 crawler status 区 | **包装** | 优先用 `Callout` 表达持久状态，Toast 只用于短反馈；需验证 stale/error/partial/offline 文案和语义树 |
| Menu | `Menu`, `MenuItem`, `MenuEntry`, `MenuState`；需要 `menu` feature；支持 submenu、keyboard、focus return、context menu | 当前没有菜单组件，操作按钮常驻 | **延后包装** | feature 会扩大依赖；U2.2 仅在需要隐藏次要操作时引入，并验证 Escape、焦点回归和禁用项 |
| Dialog | `Dialog` 支持 modal、focus return、body scroll、footer、close label、movable/resizable | 当前没有 modal dialog | **延后包装** | API 能力完整，但不为当前 Feed 伪造设置弹窗；需在有真实确认流程时单独验收 |
| Tooltip | `Tooltip`/`TooltipStyle` 通过 overlay API 提供 hover/help 和可访问描述 | 当前部分按钮使用 label，未统一 tooltip | **包装候选** | 主要用于 icon-only actions；必须保证键盘焦点也能取得说明，不能只依赖 hover |
| ScrollRegion | Rune core `El::scroll`, `ScrollSpec`、`scroll_into_view`；Kit `ScrollOverflow` 用于横向溢出，Dialog/Kit list 也使用 scroll | Feed 使用 Rune virtual viewport；详情和侧栏使用现有 `scroll` | **直接使用 Rune + 适配** | 不引入第二套滚动状态；保留现有 `feed-items` key、anchor 和 `Tx::scroll_into_view`，先做组件 gallery 语义检查 |
| List/ListRow | `List`, `ListItem`, `ListRow` 提供 label/description/selected/leading/trailing/accessibility；`List` 支持搜索、keyboard listbox 语义 | Feed row 是 `ui_components::article_row`，含稳定 `item-{id}` key 和阅读操作 | **包装** | `ListRow` 适合静态设置/来源列表；Feed 仍需专用 virtual-row adapter，不能把 3000/10000 行改为 eager `List` |
| Virtual list | `El::virtual_rows`；Kit sortable feature 的 `SortableList::virtual_rows`, `virtual_row_heights`, `virtual_rows_version`, `reveal_selected`; 源码有 mounted-row measurement、stable id 和 `scroll_into_view` 测试 | `ui_layout.rs` 自建 `virtual_rows`，core `VirtualFeedWindow` 管理边界和 anchor | **保留现有路径，包装候选** | Rune Kit 的 sortable 模块需要 `sortable` feature；先比较它与当前 UI 的状态/回调边界，再决定是否复用。不得因视觉重构取消虚拟化 |

## 3. 适配规则

1. Siftivra 先添加同一 Rune revision 的 `rune-kit` 依赖，并显式关闭未使用的默认 `studio/syntax` feature；依赖变更必须单独更新两份 lock 和 `cargo tree -d` 证据。
2. `design_system` 只提供语义 token。Kit 组件通过 adapter 读取 token，业务 view 不直接依赖 Kit 的具体颜色和状态实现。
3. 组件 builder 的 `on_press`, `on_edit`, focus return 和取消行为必须映射到现有 State/reducer；不在 UI Kit 复制阅读状态、远端 opt-in 或 crawler 规则。
4. icon-only 控件必须有可访问名称。`label`、`description`、`role` 和 selected/disabled 状态要在语义树中可见。
5. virtual list 保留稳定文章 ID、过滤后的范围和 `scroll_into_view`。动态高度若实测可用，必须记录 measurement cache、插入/删除锚点和性能；否则继续使用固定高度保底。

## 4. U2.2/U2.3 必须补的证据

以下项目仍为 `NOT_RUN`：

- Siftivra 对 `rune-kit` 的实际依赖接入、feature 选择和许可证清单。
- Button/IconButton/TextInput/Field/Callout/Tooltip 的 gallery 截图、语义树和键盘交互。
- Menu/Dialog 的 Escape、焦点回归、禁用项和外部点击行为。
- Feed virtual rows 与 Kit sortable virtual rows 的同场景比较，包含稳定 key、动态高度、插入/删除和 `scroll_into_view`。
- Light/Dark token 对比度、focus ring、reduced motion 和 error/offline 状态。
- 原生字体、IME、Retina、VoiceOver 和真实窗口证据；这些属于 U5 平台验收，不由本清单提前通过。

本清单只完成源码和依赖核对。U2.2 不能凭此文档单独通过，U2.3 仍需基于批准的 U1.1 原型建立实际 Rune gallery 和人工视觉检查。
