# U2 参考布局详细设计规范

状态：**UI-015 软件视觉基线已批准**。本规范以用户提供的 Siftivra 三栏原型图为设计依据，说明当前 Rune 桌面候选的布局、状态、交互和软件验收规则。当前代码基线为 `9b9f935`。

## 1. 术语和范围

| 术语 | 英文标识 | 职责 |
| --- | --- | --- |
| 侧栏 | Sidebar | 显示品牌、搜索、工作区、来源和远程显式 opt-in 控件 |
| Feed 列表 | Feed timeline | 显示当前工作区的文章行、筛选状态和本地操作 |
| 详情栏 | Article detail rail | 显示选中文章、阅读状态、来源统计和安全打开动作 |
| 工作区 | Workspace | `Feed`、`History`、`ReadingList` 和 `Hidden` |
| 视觉候选 | Visual candidate | 已生成软件截图和结构树、等待视觉基线签核的版本 |

本规范描述软件 UI 行为和几何规则。它不定义真实来源授权、原生字体回退、系统辅助技术或发行安装流程。

## 2. 原型结构

桌面宽布局使用三个横向区域。侧栏保持固定宽度，Feed 列表使用有限宽度，Article 详情栏占用剩余空间。区域之间使用分隔线和深色表面表达层次。

- 侧栏从上到下放置品牌、唯一 `global-search`、`WORKSPACE` 导航、`SOURCES` 选择、LatestNews 状态卡、`REMOTE OPT-IN` 控件和 `Settings` 标签。
- Feed 区域使用 `Today`、副标题、刷新动作、`All`/`Unread`/`Latest` 视觉标签、范围信息、筛选提示和文章列表。
- 详情区使用 `Article` 标题。没有选中文章时显示选择提示。选中文章后显示来源、标题、时间、文章 ID、阅读状态、Save/Read/Hide 和 `Open article`。
- 侧栏与详情区保留必要的状态信息。状态文本使用有界字符串，避免长来源或错误摘要撑破布局。

## 3. 几何规则

| 项目 | 当前值或规则 | 代码依据 |
| --- | --- | --- |
| 默认窗口 | `1920×1080` | `WINDOW_INITIAL_SIZE` |
| 最小窗口 | `960×640` | `WINDOW_MIN_SIZE` |
| 标题栏安全区 | `46px` | `window-chrome-inset` |
| 侧栏宽度 | `236px` | `SIDEBAR_WIDTH` |
| 主区外边距 | `0px` | `MAIN_PADDING` |
| 宽布局 Feed 占比 | 主区宽度的 `42%`，上限 `720px`，下限 `320px` | `WIDE_FEED_RATIO`、`WIDE_FEED_MAX_WIDTH`、`MIN_FEED_WIDTH` |
| 详情栏下限 | `520px` | `DETAIL_RAIL_MIN_WIDTH` |
| 工作区间距 | `0px` | `WORKSPACE_GAP` |
| 文章行高度 | `88px` | `FEED_ROW_HEIGHT` |
| 虚拟列表预取 | `2` 行 | `FEED_OVERSCAN_ROWS` |
| 工作区导航高度 | `38px` | `workspace_nav_button` |
| 来源按钮高度 | `34px` | `source_button` |
| 筛选标签高度 | `28px` | `pill` |
| 详情内容内边距 | `28px` | `detail_panel` |
| 窄 Feed 堆叠阈值 | Feed 宽度 `< 560px` 时，toolbar 和 hero 内容纵向堆叠 | `TOOLBAR_STACK_WIDTH`、`toolbar_stacks` |

在 `1920×1080` 下，主区可用宽度约为 `1684px`，Feed 宽度约为 `707px`，详情栏使用剩余宽度。Feed 宽度小于 `560px` 时，toolbar 的 Scope/Filters 行和 hero 的标题、刷新动作、状态标签改为纵向堆叠。宽度小于 `1200px` 时进入紧凑宽度布局，Feed 和详情栏改为纵向排列。高度小于 `820px` 时侧栏启用纵向滚动。

紧凑宽度使用以下最小内容高度，确保文章列表和详情内容可滚动查看：Feed `760px`，普通详情栏 `520px`，History 详情栏 `660px`。窗口不会通过负宽度或负高度压缩控件。

## 4. 视觉 token

当前候选使用 `ThemeTokens` 和 `ui_kit` 的语义值。组件不得自行选择颜色。

| 类别 | 当前值 |
| --- | --- |
| 间距 | `4 / 8 / 12 / 16 / 24 / 32px` |
| 圆角 | 控件 `8px`、表面 `10px`、面板 `16px`、标签 `999px` |
| 正文 | `13px`，行高 `20px` |
| 标签 | `12px` |
| 标题 | `22px` |
| 文章标题 token | `28px` |
| 语义表面 | `bg`、`card`、`surface`、`sidebar` |
| 语义文字 | `text`、`text_secondary` |
| 语义状态 | `accent`、`selected`、`focus`、`danger`、`success`、`warning`、`offline` |

深色外观使用低饱和蓝色作为选中和主操作颜色。选中状态同时使用 `a11y_selected`、可访问标签和可见表面。错误、部分结果、加载和离线状态不能只依赖颜色表达。

## 5. 组件状态和数据边界

### 侧栏

- 工作区按钮使用稳定 key `workspace-feed`、`workspace-history`、`workspace-reading-list` 和 `workspace-hidden`。
- 来源按钮使用 `source-{source_id}`。显示名称有界截断，完整来源名保留在可访问标签中。
- `global-search` 只出现一次，过滤文章标题和来源 ID。
- Remote opt-in 只在侧栏显示。它包含远程地址输入框、`Discover sources` 和 `Connect service`。这些动作明确标注 opt-in，默认启动不创建远程 worker。

### Feed 文章行

- 每行使用 `item-{article_id}` 作为稳定 key，并使用 `article` role。
- 行内显示标题、来源、时间和阅读状态。
- 选中行使用 `selected` 表面和 `focus_selected` 语义。未选中行使用普通背景。
- Save、Read、Hide 互斥更新当前文章的阅读状态。行内动作不会自动打开外链。

### Article 详情

- 空状态显示 `Select an article` 和键盘提示。
- 选中状态显示来源、标题、`Selected · ready to open`、发布时间、文章 ID 和状态。
- `Open article` 只在安全的 HTTP(S) URL 存在时生成。键盘 Enter 也只打开当前选中的安全 URL。
- History 工作区根据事件 ID 显示事件加载动作或 `No registered event detail`。

### 状态提示

- `RemoteLoading`、来源加载和 History 加载显示 Loading。
- `RemoteError`、来源错误和 History 错误显示 Error。
- `RemoteDegraded` 显示 Partial，并保留旧 Feed。
- 合法空结果可以替换 Feed 为空。
- `FeedStatus::Stale` 保留缓存文章并显示 `Stale cache · refresh recommended`。软件实现不把陈旧结果标记为 `RemoteRefreshed`。

## 6. 键盘和无障碍语义

- `Up` 和 `Down` 在可见文章中移动选中项，并按文章 ID 恢复滚动锚点。
- `Escape` 清除选中项。
- `Enter` 只触发当前选中的安全外链。
- 文本输入获得焦点时，`Up`、`Down`、`Enter` 和 `Escape` 不会路由到文章选择或外链动作。
- 关键按钮提供稳定 key、role、label、focusable 和 disabled 状态。禁用的 Refresh 不可聚焦，也不绑定空回调。
- 状态提示使用 `role=status`。文章行的可访问标签包含标题、来源、时间、阅读状态和选中状态。
- 选中状态同时使用视觉表面和语义属性，不能只通过颜色传达。

## 7. 软件验收映射

| 验收项 | 证据 |
| --- | --- |
| 参考布局实现 | 提交 `2ecd9bc`，候选记录 [43-u2-reference-layout-candidate.md](43-u2-reference-layout-candidate.md) |
| 默认宽布局 | `1920×1080` PNG/tree，PNG SHA-256 `6ebd9cad310856b894399f070fb7ec3306bf525b46098f46637593a5751ea43` |
| 紧凑布局 | `960×640` PNG/tree，PNG SHA-256 `02b90c41cddbe894655bf9c22ce0964a97955b15110f4f22bf5fc30e5d74d019` |
| 结构树 | 两档 `warnings=[]`，viewport 与命令尺寸一致 |
| 标题栏安全区 | 两档 Rune `--chrome` 输出均为 `0 overlapping elements` |
| 窄 Feed 响应式回归 | `1280×820` 工具栏和 History hero 无 Rune warnings，`toolbar_stacks` 几何回归通过 |
| 桌面功能回归 | `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`，`166/166` |
| 工作区回归 | `cargo test --workspace --locked -- --test-threads=1`，全部通过 |
| Headless 矩阵 | Feed、selected、History 在四种尺寸共 16 个 captures 通过，warnings `[]`，重复 Feed capture changed pixels `0` |
| 质量检查 | `cargo fmt --all -- --check`、workspace strict Clippy、Python visual `31/31`、token audit、`git diff --check` 均通过 |

本规范绑定当前软件候选。用户已批准三栏候选作为 UI-015 软件视觉基线。真实窗口、字体回退、IME、VoiceOver、Retina、GPU 和发行签核继续按各自验收用例记录。
