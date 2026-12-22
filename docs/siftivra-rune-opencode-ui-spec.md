# Siftivra Rune OpenCode 风格 UI 重构规格

状态：设计规格，待实现。本文只定义 Siftivra 的 UI 方向，不复制 OpenCode 或 Rune 上游代码、测试、素材和受许可的布局实现。

## 术语和命名

| 术语 | 英文 | 职责 | 排除范围 |
| --- | --- | --- | --- |
| 工作区外壳 | workspace shell | 组织导航、来源范围、主内容和详情检查器 | 不执行网络、解析或 SQLite 操作 |
| 来源范围栏 | source rail | 选择来源、显示来源状态和切换工作区 | 不批准来源，不启动 crawler |
| Feed 时间线 | feed timeline | 按稳定顺序显示已验证的资讯条目 | 不显示未验证的正文或推断标签 |
| 详情检查器 | detail inspector | 显示选中条目的元数据和阅读操作 | 不自动打开外链 |
| 命令条 | command strip | 提供搜索、范围、刷新和状态入口 | 不替代业务状态机 |

## 参考边界

公开的 [OpenCode Rune 项目](https://github.com/anomalyco/opencode-rune) 将桌面客户端用 Rust 和 Rune 实现，并提供 PNG、元素树和脚本输入的 headless 检查。它的公开 README 还展示了会话视图、虚拟化代码和差异面板等工作台方向。Siftivra 只借鉴这些交互原则：清晰的工作区层级、渐进显示上下文、稳定的键盘操作和可检查的视图树。

[OpenCode 项目标注 MIT 许可证](https://github.com/anomalyco/OpenCode)。Siftivra 继续使用 AGPL-3.0-only；本规格不把 OpenCode 的许可证扩展到 Siftivra，也不把设计参考视为源码授权。实现应使用 Siftivra 自己的 Rune 代码和数据模型。

## 当前 UI 问题

当前界面已经具备侧栏、Feed、详情和响应式分支，但视觉层级存在以下问题：

- hero 区域高度过大，首屏内容被状态文案和装饰性容器占用。
- 大量圆角卡片、蓝色填充和黑色胶囊同时出现，主次关系不清。
- 来源列表、LatestNews 状态和 crawler 状态都使用独立大卡片，垂直空间重复消耗。
- Feed 行、状态区和详情区的边框层级相近，选中条目与普通条目的区别主要依赖颜色。
- 未选中条目时右栏只显示操作提示，缺少对当前任务的上下文说明。

重构的目标是减少装饰容器，增加信息密度和选中层级。视觉效果不依赖更大的字号或更多颜色。

## 目标视觉语言

### 1. 结构先于装饰

页面使用三条主轴：左侧来源范围、中央 Feed 时间线、右侧详情检查器。每个区域只保留一个主要背景层和一个分隔线。hero 改为紧凑的标题行与状态条。

### 2. 中性深色表面

建议使用以下 token。具体色值可以在实现阶段按 Rune 主题能力微调，但 token 名称保持稳定。

| Token | 用途 | 建议值 |
| --- | --- | --- |
| `surface.canvas` | 主画布 | `#101113` |
| `surface.rail` | 左侧栏 | `#17191d` |
| `surface.panel` | Feed/详情面板 | `#1b1d21` |
| `surface.subtle` | 输入、次级状态 | `#22252a` |
| `line.muted` | 分隔线 | `#30343a` |
| `text.primary` | 标题和正文 | `#f0f2f4` |
| `text.secondary` | 来源、时间和帮助文字 | `#a7adb5` |
| `accent.primary` | 选中、主操作 | `#4d8dff` |
| `state.warning` | 限流、部分结果 | `#d9a441` |
| `state.error` | 失败 | `#e06c75` |
| `state.success` | 完成 | `#65b891` |

蓝色只用于当前选中和一个主要操作。状态颜色必须同时配合文本和语义标签。

### 3. 低圆角、稳定间距

使用 4、8、12、16、24 的间距阶梯。面板圆角为 6 或 8，按钮圆角为 6，状态标签可以使用 12。避免为每一行文章创建独立的大卡片；文章行使用分隔线和选中背景。

### 4. 密度优先

Feed 行默认显示标题、来源、时间和阅读状态。操作图标在选中行或聚焦行出现，未选中行不显示三个同等权重的按钮。详情检查器显示完整元数据和一个主要外链操作。

## 信息架构

### 桌面三栏

```text
┌──────────────┬────────────────────────────────────┬──────────────────────┐
│ Source rail  │ Feed timeline                     │ Detail inspector     │
│              │ command strip                     │ selected article     │
│ workspace    │ status strip                      │ metadata             │
│ source scope │ dense article rows                │ reading actions      │
└──────────────┴────────────────────────────────────┴──────────────────────┘
```

#### 来源范围栏

- 顶部只保留品牌、当前工作区和搜索入口。
- 工作区导航使用紧凑行：Feed、History、Reading list、Hidden。
- 来源范围使用列表而不是大按钮组。当前来源以选中背景和 `itemSelected` 语义表示。
- crawler 状态显示为一行摘要，例如 `3 reviewed · approval required`。详细来源状态放到来源检查器或后续设置页。
- LatestNews 远端状态与来源审核状态分开显示，避免用户把“已审核”理解为“已连接”。

#### Feed 时间线

- 顶部命令条包含工作区标题、来源范围、标题/来源搜索和刷新。
- 状态条只占一行，显示 Loading、Partial、Error、Offline 或 Refreshed 和时间。
- 文章行使用稳定 key。选中行有左侧 accent 线和轻微背景，不使用整行高饱和蓝色。
- 没有选中项时，主区域仍显示列表；右栏显示 `Select an article to inspect` 和键盘提示。
- 空结果使用明确的原因和下一步操作，不用空白大卡片。

#### 详情检查器

- 顶部显示来源、文章标题和当前阅读状态。
- 元数据按小组显示：来源与时间、文章 ID、状态、来源分布。
- 主要操作为 `Open article`，其次为 Save、Read、Hide。
- 外链操作始终显式，不因选择行或刷新自动打开。
- 详情内容允许换行；长 URL 和来源名称不推动主布局超出宽度。

### 工作区映射

| 工作区 | 中央主内容 | 右侧检查器 |
| --- | --- | --- |
| Feed | 统一时间线和来源筛选 | 文章详情、阅读操作 |
| History archive | 查询命令条、结果时间线、分页状态 | 文章详情、事件入口 |
| Reading list | 已保存/已读条目 | 阅读状态和外链 |
| Hidden | 隐藏条目 | 取消隐藏、来源和时间 |

工作区切换只改变视图状态。网络任务、持久化 worker 和 crawler 权限仍由现有 State/worker 边界控制。

## 交互规则

- `Up/Down` 在当前可见列表移动选中项，并保持详情检查器同步。
- `Enter` 打开选中项详情中的安全外链；无选中项时不执行外链操作。
- `Escape` 清除选中项或关闭紧凑视图的详情层。
- `Cmd/Ctrl+K` 预留为命令条入口，第一期只实现搜索和来源范围命令。
- 刷新保留当前搜索、来源范围和滚动锚点。新条目到达时显示 `New items`，用户主动选择后再回到顶部。
- Loading、Partial、Error 和 Offline 使用同一状态条位置，避免布局跳动。
- 所有可交互元素有稳定 key、role、label 和 focusable 状态。选中状态同时使用焦点、文本和背景/边线。

## 响应式规则

当前软件最小窗口为 `960x640`，默认窗口为 `1920x1080`。设计目标使用以下逻辑断点：

| 视口 | 布局 | 行为 |
| --- | --- | --- |
| `>= 1280` 宽 | 三栏 | 详情检查器固定显示，来源栏 208–232px |
| `960–1279` 宽 | 两栏 | 来源栏保留，详情检查器折叠为选中项层或底部区域 |
| `< 960` 宽的 headless 检查 | 单主栏 | 仅用于软件渲染检查；Feed 与详情纵向排列，来源栏可滚动 |
| 高度 `< 640` | 纵向滚动 | 侧栏、命令条和 Feed 不互相挤压，状态条仍可见 |

详情层在紧凑布局中必须能通过键盘进入和退出。不能把右栏简单缩小到不可读宽度。

## 组件拆分建议

1. `ui_tokens.rs`：颜色、间距、圆角、文字层级和状态样式。
2. `ui_shell.rs`：来源范围栏、命令条、主栏和详情检查器的区域布局。
3. `ui_components.rs`：按钮、状态条、来源行、文章行、metadata row。
4. `reading_ui.rs`：文章行和阅读操作，保持纯视图事件调用。
5. `ui_layout.rs`：响应式断点、滚动和区域可见性决策。

每个文件小于 600 行，单个函数小于 120 行。UI 组件不执行网络、解析或文件 IO。

## 可访问性和验收

### 必须验证

- 侧栏、命令条、文章行、详情操作均有稳定 key、role、label 和 focusable 语义。
- 选中项可以只用键盘识别；颜色不是唯一状态信息。
- Loading、Partial、Error、Empty 和 Offline 文案位于稳定的 `role=status` 区域。
- 中英文混排、长标题、长来源、长 URL 在三栏和紧凑视口中换行或截断，不产生横向溢出。
- 真实数据源未批准时，UI 继续显示 `reviewed · approval required`，不创建网络任务。

### Headless 向量

每次 UI 重构至少检查：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-1920.png --size 1920x1080 --chrome --tree /tmp/siftivra-ui-1920.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-1280.png --size 1280x820 --chrome --tree /tmp/siftivra-ui-1280.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-960.png --size 960x640 --chrome --tree /tmp/siftivra-ui-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-720.png --size 720x480 --chrome --tree /tmp/siftivra-ui-720.json
```

每个元素树的 `warnings` 必须为空，交通灯重叠必须为 `0`。至少检查 `workspace-sidebar`、`feed-rows`、`crawler-status`、`status-notice`、`detail-panel` 和主要操作 key。软件 headless 结果不能替代原生拖动尺寸操作；当前用户已将原生拖动设为非阻塞边界。

## 实施顺序

1. 先新增 token 和组件层测试，不改变数据状态和 crawler 行为。
2. 重构工作区外壳，收缩 hero，建立命令条、状态条和详情检查器层级。
3. 重构文章行和来源范围行，减少大卡片和重复状态卡。
4. 将 Reading/History/Hidden 工作区迁移到相同的 shell 和详情检查器。
5. 运行四档 headless 检查，再做一次真实窗口可见性检查。
6. 通过软件验收后，再评估真实来源 opt-in 的 UI 入口；未获批准时保持只读审核状态。

## 未决设计决策

- 详情检查器在 `960–1279` 宽度默认使用底部堆叠还是覆盖层；建议第一期使用底部堆叠，保证键盘顺序稳定。
- `Cmd/Ctrl+K` 命令条第一期是否显示命令菜单；建议先只实现搜索焦点，避免虚构未实现操作。
- 文章行是否在聚焦时显示完整操作按钮；建议只显示 Save、Read、Hide 三个稳定操作，不加入图标化的未实现功能。
- 是否引入新字体或图标包；建议第一期继续使用 Rune 现有文字和 glyph，避免增加许可和打包风险。
