# Siftivra Rune UI 审计

日期：2026-12-22

## 审计范围

本审计检查当前 Rune 桌面 Feed 工作区的视觉层级、空间使用、响应式分支和交互入口。检查对象包括：

- `apps/desktop/src/ui_layout.rs`
- `apps/desktop/src/ui_components.rs`
- `apps/desktop/src/reading_ui.rs`
- `apps/desktop/src/main.rs`
- 当前 `refreshed` 场景的 headless PNG 和元素树

审计参考公开的 [OpenCode Rune](https://github.com/anomalyco/opencode-rune) 工作区原则：渐进式展开、明确的活动表面、上下文面板和可检查的 headless UI。Siftivra 只借鉴交互原则和空间关系，不复制 OpenCode 的源码、测试、素材或品牌。Siftivra 的代码和发布许可继续使用 AGPLv3。

## 当前证据

在 macOS arm64、Rust stable `1.100.1` 上，现有 headless 检查结果为：

| 视口 | tree warnings | 交通灯重叠 | 主要观察 |
| --- | --- | --- | --- |
| `1920x1080` | `[]` | `0` | 三栏可渲染，中央区域下方存在大块空白；未选文章时右侧详情为空 |
| `960x640` | `[]` | `0` | 详情栏退化到 Feed 下方，状态 pill 变成整行大条 |
| `720x480` | `[]` | `0` | 响应式分支可渲染，但当前内容优先级没有重新排序 |

这些结果证明布局没有 headless 警告。它们不证明当前视觉层级已经达到产品目标。

## 主要问题

### P0：必须先修复

1. **页面层级过平**

   Hero、scope/filter 工具栏、Feed 行、详情卡、阅读统计和来源统计都使用相同的卡片、边框和圆角。用户无法快速区分“当前工作区上下文”“筛选操作”“内容列表”和“检查面板”。`1920x1080` 中心区域因此显得空而重。

   **修复方向**：把页面改成一个明确的工作区表面：顶部只保留工作区标题、当前来源上下文和刷新动作；中央只保留 Feed 时间线；右侧只保留选中文章检查器。状态、来源分布和阅读统计改为检查器内的次级区块，按需显示。

2. **远端连接控件占据默认 Feed 工作流**

   `Remote base URL`、`Discover sources` 和 `Connect service` 在默认 Feed 工具栏中持续出现。默认场景是离线 fixture，这些控件却与本地 Feed 的刷新动作处于同一层级，造成产品任务混淆。

   **修复方向**：保留明确的远端 opt-in 行为，但放入“连接”抽屉或设置面板。Feed 主视图只显示连接状态摘要和一个次级入口。`Refresh` 继续表示当前工作区刷新，不与远端连接动作混用。

3. **右侧详情在未选择文章时浪费空间**

   右侧固定显示 `Article detail`、`Reading state` 和 `Source distribution` 三个面板。未选择文章时只有提示文字，仍保留完整宽度。空状态不能帮助用户继续操作，也不能解释选中文章后会出现什么内容。

   **修复方向**：使用一个紧凑的 inspector 空状态，显示“选择文章查看来源、时间和阅读操作”，并把统计内容隐藏到折叠区或工作区摘要。选中文章后，inspector 才展开元数据和动作。

4. **来源状态重复且互相不一致**

   侧栏显示 `All sources`、`Hacker News`、`Rust Blog`；下方又显示 `LatestNews` 和 `Crawler sources` 卡片。Crawler 状态列出三个来源，但默认 Feed 来源按钮只列出两个来源。这个差异会让用户误以为 GitHub 已经可以在 Feed 中选择。

   **修复方向**：建立一个来源上下文组件。它区分“已加入当前 Feed 的来源”和“已审核、等待批准的来源”，在同一处显示状态。未 opt-in 来源不进入 Feed 选择列表，只在来源目录中显示。

5. **蓝色选中态使用范围过大**

   active workspace、All sources、Unified Feed、Read-only mode 在不同区域重复使用同一高饱和蓝色。紧凑视口下三条状态 pill 变成整行蓝色带，视觉重量超过内容。

   **修复方向**：把蓝色限制为当前工作区、主要动作和选中行。状态使用中性背景加左侧状态标记；选择器使用细边框或低饱和 tint。建立统一的 spacing、radius、text hierarchy token，避免每个组件独立决定视觉权重。

### P1：完成 P0 后修复

1. **中央 Feed 在宽视口利用率低**

   文章行只有标题、来源/时间/状态和三个 glyph 按钮。宽视口没有摘要、来源徽标或阅读提示，导致大面积横向空白。文章行应保持紧凑，但应给标题列一个明确的最大宽度和可选摘要/标签区域。

2. **顶部搜索缺少工作区上下文**

   搜索框独立放在最上方，右侧只显示 `Siftivra / LatestNews reference`。它没有显示当前工作区、来源范围或搜索结果状态。建议采用会话式标题栏：左侧显示当前工作区和来源上下文，中间是搜索/过滤输入，右侧是刷新和连接状态。

3. **紧凑布局只改变方向，没有改变优先级**

   `compact_width` 将详情栏堆到 Feed 下方，`compact_height` 让侧栏滚动。这解决了溢出，但没有给用户提供“Feed / Details / Sources”的明确切换。`720x480` 中状态信息变成多个整行大条，内容列表被推到视口外。

   建议在紧凑宽度下使用可见的三项上下文切换：Feed、Details、Sources。默认显示 Feed；选中文章时 Details 可用；来源列表通过抽屉打开。滚动仍然保留，操作顺序不改变。

4. **操作 glyph 缺少统一的动作层级**

   Save、Read、Hide 使用 `☆`、`✓`、`×`，详情按钮使用 `↗`。这些字符在不同字体下形状和宽度不稳定。建议使用统一 icon token 或短文本按钮，并保留可访问性 label。按钮状态不能只依赖颜色。

5. **状态文本和数据文本混在同一行**

   Feed 行把 source、time 和 reading status 拼成一条长文本。长来源名或中英混排时，信息扫描速度低。建议拆成标题、metadata row 和 reading actions 三层，并为来源、时间、状态使用固定的次级文字样式。

### P2：后续优化

- 增加空 Feed、来源不可用、部分成功和离线状态的视觉图标与短说明。
- 为中文和英文混排设置相同的行高、截断和换行规则。
- 将 `Remote opt-in only`、`approval required` 等工程状态转为用户可理解的来源健康文案；详细诊断保留在来源检查器。
- 统一侧栏图标、工作区图标和文章动作图标，避免混用 Unicode 字符和不同大小的 glyph。
- 为键盘焦点增加独立于选中蓝色的可见轮廓。

## 目标 OpenCode Rune 风格映射

| OpenCode Rune 交互原则 | Siftivra 对应结构 |
| --- | --- |
| 活动会话表面 | 当前 Feed/History 工作区，显示工作区标题、来源范围和刷新状态 |
| 左侧导航和上下文列表 | 工作区导航 + 来源上下文抽屉；未批准来源不混入可选 Feed 来源 |
| 中央时间线/会话内容 | 虚拟化 Feed 列表；标题优先，来源与时间为次级信息 |
| 右侧检查器或详情区域 | 选中文章的来源、时间、阅读状态、事件和安全打开动作 |
| 底部或顶部命令输入 | 搜索与筛选命令条；远端连接放入明确的 opt-in 抽屉 |
| 渐进式展开 | 默认只显示 Feed；文章详情、来源健康和远端诊断按选择展开 |
| headless tree 验收 | 固定 key、role、label 和响应式视口检查，继续使用 Rune `--snap/--tree` |

## 建议实现顺序

1. 在 `ui_components.rs` 建立颜色、间距、圆角、文字层级和按钮状态 token。
2. 将 `hero_panel` 与 `toolbar` 合并为紧凑的 `workspace_header`，默认隐藏远端连接字段。
3. 将 `right_rail` 改为单一 inspector，未选择文章时使用紧凑空状态；统计内容变为次级折叠区。
4. 把来源状态合并为 `source_context`，清楚区分 Feed 来源、审核来源和已 opt-in 来源。
5. 为 `compact_width` 增加 Feed/Details/Sources 的可见切换和稳定 key，保留现有最小尺寸与滚动边界。
6. 运行现有 118 个 desktop tests，并新增 headless tree 断言：默认 Feed、选中文章、空状态、紧凑视口、来源抽屉和远端 opt-in 状态。

## 保留的业务行为

- 默认启动保持离线 fixture，不启动真实网络任务。
- 真实服务连接继续显式 opt-in；审核状态不能直接创建网络任务。
- Feed 刷新保持滚动锚点、旧结果 fencing、partial/error 旧 Feed 保留和阅读状态操作。
- 安全打开文章继续只从详情动作或键盘 Enter 触发。
- 现有最小窗口 `960x640`、默认窗口 `1920x1080` 和响应式 headless 证据继续保留。

## 当前未执行项

- 未做真实 OpenCode Rune 窗口交互或复制其源码。
- 未执行原生拖动到最小尺寸、屏幕阅读器和跨平台字体验收。
- 未执行真实来源请求、权限批准和 source UI opt-in。
