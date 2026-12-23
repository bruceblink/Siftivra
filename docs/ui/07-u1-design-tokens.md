# U1.1 Siftivra Design Tokens V1.0

日期：2026-12-23（Asia/Hong_Kong）
状态：**U1.1 已批准，作为 U2.1 的输入规范**。

本文件记录 `design-prototype/siftivra-v1` 当前使用的视觉 token 和状态映射。用户已批准该原型的视觉方向。它仍不是 Rune 的已批准 golden；U2.1 需要依据这些 token 实现语义主题 adapter，并重新取得 Rune 输出证据。

## 1. 范围和命名

Token 名称使用 `group.role.state` 形式。`surface` 表示背景表面，`content` 表示文字或图标，`accent` 表示主要操作和选中状态，`status` 表示反馈状态。

原型默认使用深色主题。浅色主题只覆盖已实现的表面和文字 token。未列出的系统主题、字体回退、原生焦点和辅助技术行为保持 `NOT_RUN`。

## 2. 颜色 token

### 2.1 深色主题

| Token | 值 | 用途 |
| --- | --- | --- |
| `surface.canvas` | `#101113` | 页面底色 |
| `surface.sidebar` | `#1A1B1F` | 左侧工作区 |
| `surface.default` | `#1B1D20` | Hero、列表和详情表面 |
| `surface.soft` | `#131416` | 输入框、统计行和次要操作 |
| `surface.hover` | `#24272B` | 导航和列表行 hover |
| `border.default` | `#2A2D31` | 常规分隔线和边框 |
| `border.strong` | `#3A3E44` | 元数据分隔符和强调边界 |
| `content.primary` | `#F1F2F4` | 主要文字 |
| `content.secondary` | `#A0A4AA` | 来源、描述和元数据 |
| `content.quiet` | `#72777F` | 辅助标签和次要提示 |
| `accent.primary` | `#4595F6` | 主要按钮和选中行 |
| `accent.soft` | `#203A5D` | 状态提示和次要选中背景 |
| `accent.on` | `#FFFFFF` | 蓝色表面上的文字和图标 |
| `accent.text` | `#D8E8FF` | 深色主题中的蓝色辅助文字 |
| `status.danger` | `#FFAAA8` | 错误文字 |
| `status.dangerSurface` | `#422326` | 错误提示背景 |
| `status.success` | `#60D394` | opt-in 开启指示点 |

### 2.2 浅色主题

| Token | 值 | 用途 |
| --- | --- | --- |
| `surface.canvas` | `#F5F6F8` | 页面底色 |
| `surface.sidebar` | `#EBECEF` | 左侧工作区 |
| `surface.default` | `#FFFFFF` | Hero、列表和详情表面 |
| `surface.soft` | `#F2F3F5` | 输入框、统计行和次要操作 |
| `surface.hover` | `#E7EBF1` | 导航和列表行 hover |
| `border.default` | `#D9DCE2` | 常规分隔线和边框 |
| `border.strong` | `#B9BEC7` | 元数据分隔符和强调边界 |
| `content.primary` | `#1B1D20` | 主要文字 |
| `content.secondary` | `#60666E` | 来源、描述和元数据 |
| `content.quiet` | `#7E838A` | 辅助标签和次要提示 |
| `accent.primary` | `#4595F6` | 主要按钮和选中行 |
| `accent.soft` | `#DCECFF` | 状态提示和次要选中背景 |
| `accent.on` | `#FFFFFF` | 蓝色表面上的文字和图标 |
| `accent.text` | `#214B83` | 浅色主题中的蓝色辅助文字 |
| `status.danger` | `#A52F31` | 错误文字 |
| `status.dangerSurface` | `#FFE5E4` | 错误提示背景 |
| `status.success` | `#238A50` | opt-in 开启指示点的候选值，尚未单独截图核验 |

`accent.primary` 用于选中行和主要按钮。选中状态同时使用文字、背景和焦点边界，不依赖颜色单独传达状态。对比度、透明叠层和抗锯齿结果需要在 U2 的真实 Rune 输出中重新计算。

## 3. 字体和文字层级

原型使用系统优先字体栈：`Inter`、`ui-sans-serif`、`-apple-system`、`BlinkMacSystemFont`、`Segoe UI`、`PingFang SC`。原型没有打包字体文件，也没有把系统字体回退写成已验证能力。

| Token | 字号/行高 | 字重 | 用途 |
| --- | --- | --- | --- |
| `type.utility` | `11px / 16px` | 700–800 | 侧栏标签、窗口标题 |
| `type.meta` | `12px / 17px` | 400–600 | 来源、时间、状态和统计 |
| `type.body` | `14px / 20px` | 400–650 | 导航、按钮和一般说明 |
| `type.bodyLarge` | `15px / 22px` | 400 | Hero 描述和详情摘要 |
| `type.rowTitle` | `16px / 22px` | 700–750 | Feed 行标题 |
| `type.panelTitle` | `16px / 23px` | 700–750 | 详情和统计卡标题 |
| `type.hero` | `24–31px / 1.2` | 700 | 工作区标题 |
| `type.detailTitle` | `20–22px / 1.25` | 700 | 文章详情标题 |

文字不使用全大写表达长句。小写正文保持可读行长，详情摘要不超过约 65 个字符的单行宽度目标；原型内容不足时不伪造正文。

## 4. 几何和布局 token

| Token | 值 | 用途 |
| --- | --- | --- |
| `space.1` | `4px` | 小图标间距 |
| `space.2` | `8px` | 控件内部间距 |
| `space.3` | `12px` | 行间和标签间距 |
| `space.4` | `16px` | 面板内边距 |
| `space.5` | `20px` | 栏间距 |
| `space.6` | `24px` | 主面板内边距 |
| `space.7` | `32px` | 页面边距和大组间距 |
| `space.8` | `48px` | 后续扩展间距 |
| `radius.control` | `8–11px` | 输入框、图标按钮和筛选控件 |
| `radius.panel` | `16px` | Hero、列表、详情和统计表面 |
| `radius.window` | `18px` | 原型窗口外框 |
| `size.iconButton` | `36×36px` | 顶部主题按钮 |
| `size.rowAction` | `32×32px` | Feed 行操作 |
| `size.sidebar` | `258px` | 宽屏工作区侧栏 |
| `size.inspector` | `322px` | 宽屏详情栏 |
| `size.toolbar` | `44px` | 顶部工具区的目标高度 |

原型使用以下响应式断点：

| 断点 | 布局行为 |
| --- | --- |
| `>1180px` | 左侧 258px、主区和 322px 详情栏并列 |
| `621–1180px` | 左侧缩为 220px，详情栏缩为 280px |
| `≤1020px` | 隐藏侧栏，显示横向移动导航，详情栏移到列表下方 |
| `≤620px` | 主区边距减小，搜索框独占一行，操作按钮换行 |

这些断点是原型实现值，不代表 Rune 原生窗口的最小尺寸或平台发布支持。原生窗口最小尺寸和 Retina 证据继续由 U0/U5 单独验收。

## 5. 组件和状态映射

| 组件 | 默认 | hover/focus | selected/active | loading/error/disabled |
| --- | --- | --- | --- | --- |
| `WindowChrome` | 深色标题栏和交通灯装饰 | 不提供交互 | 仅视觉层级 | 不模拟真实窗口行为 |
| `NavigationItem` | 透明背景、`content.secondary` | `surface.hover` | `accent.primary` + 白字 | 无禁用状态；权限语义不在原型 |
| `SearchField` | `surface.soft` + `border.default` | 边框保持 | `focus-visible` 使用 2px `accent.primary` 外环 | 空值由过滤结果解释 |
| `ScopeButton` | `surface.soft` | 文字变为 `content.primary` | `accent.primary` + `accent.on` | 不触发网络 |
| `PrimaryButton` | `accent.primary` + `accent.on` | 提高亮度 | 保持主要色 | loading 通过外部状态提示表达 |
| `QuietButton` | `surface.soft` | `accent.soft` 和 `accent.text` | `.selected` 使用相同样式 | 未实现 disabled 视觉 |
| `ArticleRow` | 单一表面、细分隔线 | `surface.hover` | `accent.primary`、白字和操作按钮 | 隐藏项进入 Hidden 工作区；错误保留现有行 |
| `DetailPanel` | `surface.default` | 交互控件使用通用 focus ring | 显示当前文章状态 | 无文章时显示空状态 |
| `StatusNotice` | `accent.soft` | 不适用 | 不适用 | error 使用 `status.dangerSurface` 与 `status.danger` |
| `RemoteOptIn` | 关闭、只读本地 fixture | 按钮提供焦点 | 开启后显示本地 success 指示点 | 不创建网络任务 |

当前原型没有 `disabled`、`pressed`、菜单、对话框、tooltip 和真实 IME 编辑组件。这些状态属于 U2 组件 gallery 的范围，不得从当前原型截图推断为已实现。

## 6. 可访问性和交互语义

- 搜索框有可见 placeholder 和 `aria-label="Search title or source"`。
- 来源和分类筛选使用可标识的 `aria-label`。
- Feed 行操作使用包含文章标题的可访问名称，例如 `Save <title>`、`Mark <title> read` 和 `Hide <title>`。
- 状态提示使用 `role="status"`。错误和加载状态保留当前列表，不用空白表面替代。
- `focus-visible` 使用 2px `accent.primary` 外环，并保留 2px 外偏移。
- `ArrowUp`、`ArrowDown`、`Enter` 和 `Escape` 的行为只在浏览器原型中验证。原生 Rune 焦点、VoiceOver、IME 和系统字体回退保持 `NOT_RUN`。
- 交通灯和窗口栏是装饰，使用 `aria-hidden`，不伪造关闭、缩小或放大命令。

## 7. 批准记录和复核边界

本规范绑定当前原型提交 `18b3aba` 和浏览器基线证据 [U1.1 Siftivra 高保真原型记录](06-u1-prototype.md)。

批准记录：

- 日期：2026-12-23
- 决策：用户明确批准当前 Siftivra 原型视觉方向，并授权进入 U2 UI Kit。
- 批准范围：原型布局、颜色方向、文字层级、响应式行为和已记录的浏览器交互。
- 不包含：Rune 原生 golden、原生字体/IME/焦点/Retina、VoiceOver、真实来源请求和生产发布验收。

U2.1 需要把 token 映射到语义主题 adapter，并重新取得真实 Rune 输出、对比度、焦点和组件状态证据。批准后仍需满足以下边界：

1. 不把原型颜色或浏览器截图写成 Rune 原生通过。
2. 不把原生硬件未执行项写成 PASS。
3. U2 组件实现必须保留当前原型的交互语义和显式 remote opt-in 边界。

UI-008 已在验收矩阵中标记为 `PASS`。U2 的组件、主题、焦点和原生输出仍需独立验收。
