# U2 参考样式打磨记录

状态：**已绑定 `d11cc94`，远端 `origin/main` 已同步**。本记录对应用户提供的 `下载.svg` 目标样式和 `feed_item_row` 重构示意图。它记录视觉方向、功能约束和软件证据边界，不改变 LatestNews 接口、爬虫策略或存储范围。

## 1. 设计依据

本轮设计采用以下输入：

- 用户提供的 Siftivra 三栏桌面 SVG。它定义深色背景、文本层级、侧栏、资讯列表和文章详情的相对关系。
- 用户提供的 `feed_item_row` 重构图。它要求资讯行以元数据开头，再显示标题，选中行使用灰色表面并显示书签操作。
- `rune-components` 的语义主题方向。颜色、焦点、文字、表面、边框和尺寸使用语义令牌，组件不直接选择产品颜色。
- `roamsend` 的桌面壳层方向。侧栏保持固定宽度，内容区域使用可收缩列，窄窗口时导航和操作行按断点堆叠。

两个 ChatGPT 会话链接在当前环境返回登录后的空 HTML，无法读取会话正文。会话内容不作为本记录的直接证据。后续如能提供可读导出，再补充逐条映射。

## 2. 视觉令牌

深色默认外观使用以下语义关系：

| 角色 | 用途 |
| --- | --- |
| `bg` | 应用背景和内容画布 |
| `card` / `surface` | 侧栏、详情辅助卡片和控件表面 |
| `selected` | 当前工作区、来源和资讯行的选中表面 |
| `text` | 标题、正文和主要操作文字 |
| `text_secondary` | 元数据、说明和状态文字 |
| `separator` | 列边界和资讯行分隔线 |
| `focus` | 键盘焦点和选中资讯行的左侧提示条 |
| `accent` | 来源标签、主要链接和显式操作 |

目标样式保持低饱和深色表面。主要状态通过表面、文字层级和焦点提示表达。蓝色大面积卡片不再作为普通资讯行的默认状态。

## 3. 三栏布局

- 应用级窗口 chrome 固定为 `33px`。内容从 chrome 下方开始，交通灯区域不会覆盖品牌、搜索框或导航。
- 左栏包含 Siftivra 品牌、搜索框、工作区导航、来源列表、远程 opt-in 状态和设置入口。
- 中栏包含 Today 标题、副标题、筛选标签和资讯行列表。
- 右栏包含 Article 标题、来源、发布时间、阅读状态、阅读操作和外链操作。详情顶部保留 `detail-bookmark` 和 `detail-open-article`，方便在文章预览中完成保存和打开。
- 详情内容使用 `article-preview`，并以 `Design principles` 和分隔线表达文章正文的阅读层级。
- Feed 工作区不重复显示 `TODAY` eyebrow 和 `Today` 标题。Feed 使用 `Today` 标题与副标题。其他工作区可以保留工作区 eyebrow。
- 三栏使用已有最小窗口 `960×640` 和默认窗口 `1920×1080`。内容列允许收缩，不能让文字或操作越过父容器。

Feed toolbar 只保留 Today 标题、副标题、筛选标签和刷新动作。来源、过滤状态和远程 opt-in 说明继续保留在其既有区域，并在窄窗口按断点堆叠。

## 4. `feed_item_row` 规则

- 每行保留稳定 key `item-{article_id}`、`article` role、完整可访问标签、固定行高和键盘选择行为。
- 元数据显示在标题上方，内容包括来源、发布时间和阅读状态。
- 标题显示在元数据下方，并允许长文本换行。
- 选中行使用 `selected` 表面，并显示 `focus` 色的左侧提示条。
- 选中行右侧显示 Save/书签操作。保存状态继续使用现有阅读状态机。
- 未选中行使用扁平背景，并显示 `separator` 分隔线。
- Read 和 Hide 不再出现在每个资讯行中。详情栏继续提供 Save、Read 和 Hide 三个完整操作。
- 点击行仍然只改变当前选中项。打开外链仍由详情栏或键盘 Enter 触发。

## 5. 响应式规则

- Feed 宽度小于现有 toolbar 断点时，Scope、Filters、标题区、刷新动作和状态标签纵向堆叠。
- 资讯行继续使用固定行高和稳定虚拟列表锚点。长标题、来源和状态通过换行或有界显示处理。
- 侧栏宽度保持固定。窄高度时侧栏自身可滚动，避免远程 opt-in 控件覆盖设置入口。
- 最小窗口约束和已有四工作区、Dark/Light、键盘选择与清除行为保持不变。

## 6. 当前软件证据

`d11cc94` 候选已完成以下检查：

- `cargo fmt --all -- --check`
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`，desktop `172/172`
- `cargo test --workspace --locked -- --test-threads=1`，workspace PASS
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q`，`31/31`
- `PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py`
- `git diff --check`

候选截图：

- `/tmp/siftivra-reference-overhaul/feed-1920x1080-v2.png`
- `/tmp/siftivra-reference-overhaul/selected-1920x1080-v2.png`
- `/tmp/siftivra-reference-overhaul/feed-960x640-v2.png`

这些截图和 headless 结果证明软件渲染树与结构变化。真实窗口、字体回退、IME、VoiceOver、Retina、GPU、发布签名和真实服务请求仍按独立验收记录处理。
