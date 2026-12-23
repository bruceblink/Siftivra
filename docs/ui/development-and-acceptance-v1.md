# Siftivra UI 重构开发与测试验收规范 V1.0

日期：2026-12-23（Asia/Hong_Kong）
状态：产品视觉方向已获用户同意；U0.1 离线基线采集已完成，详见 [U0.1 UI 离线基线证据](00-baseline.md)。UI-001 至 UI-004 为 PASS。UI-005 已在 app SHA `bce2526` 取得软件 PASS，证据见 [UI-005 Rune A/B 当前应用软件证据](35-u0-rune-ab-current.md)；该结果只覆盖软件 A/B，U0.2 与 U0 整体仍未完成。U0.2 的软件子范围已取得独立证据；原生字体、IME、焦点和 Retina 项保持 `NOT_RUN/DEFERRED`，按当前软件优先范围不阻塞软件开发。U0.3 软件 CI/结构门禁配置已完成，本地检查见 [U0.3 软件 CI 与结构门禁记录](05-u03-ci-evidence.md)，远端 Actions 运行未轮询。U1.1 独立高保真原型已实现并通过构建、Sites 和真实浏览器软件检查，证据见 [U1.1 Siftivra 高保真原型记录](06-u1-prototype.md)；用户已于 2026-12-23 批准视觉方向，UI-008 为 PASS。U2.1 语义 token、U2.2 最小 adapter、U2.3 离线 gallery、显式 Dark/Light 软件切换、pressed/loading 状态和 synthetic gallery callback 边界已取得证据，分别见 [U2.1/U2.2 UI Kit 适配切片记录](09-u2-adapter-evidence.md)、[U2.3 离线组件 Gallery 记录](10-u2-gallery.md)、[U2.1 桌面主题切换证据](11-u2-theme-evidence.md) 和 [U2.2 组件状态增强记录](12-u2-component-states.md)；Rune Kit 决策、token 对比度审计和修正见 [U2 Rune UI adapter 决策](13-u2-adapter-decision.md) 与 [U2 语义 token 对比度审计](14-u2-contrast-audit.md)。UI-009 候选 token 对比度子项已通过；System/native theme、Rune Kit 真实依赖、真实 hover/press/native focus、组件交互 golden 和原生状态仍未完成。U2 整体尚未完成。本文是独立研发计划；除已记录的证据外，不代表后续代码已开发或其他门禁已通过。

## 1. 目标、证据与范围

目标：以 Rune 实现原生、高信息密度、低视觉干扰的资讯聚合、筛选与阅读工作台。借鉴 Reeder 的阅读体验、Readwise Reader 的信息组织和 Linear 的组件一致性；形成独立视觉语言，不复制第三方界面。现有 LatestNews 参考原型保留为业务交互对照，新原型获批后取代其视觉参数，而不是删除历史证据。

固定源码基线（本轮重新核对 Siftivra main）：
- Siftivra：1a22baacb6f0084a1709b714fdf59bf49ab3a087。
- 当前 Rune 依赖：32ca207562f0f043d00773373f914f389ac7dc34。
- 上一轮已核实的 Rune dev 候选：080b6271e3f0d3e15b2d7c0a718265217a6a8084。仅作 A/B 对照；不宣称该 SHA 在以后仍是最新。
- Rust toolchain：1.100.1；根 Workspace 与 apps/desktop 独立，分别使用各自 Cargo.lock。
- S2 仍未完成。U0–U6 不替代 S2；UI 发布门禁不追溯阻塞既有软件层 S2。U0–U2 期间，未获批准不大规模重写业务界面。

本轮源码证据：
- apps/desktop/src/ui_layout.rs：view 使用 tok::theme(true)；组件反复调用 tok::accent(0, true)；固定 244px sidebar、286px inspector；compact 使用 700px Feed 和 520/660px inspector 最小高度；visible_items_for_view 每次构建 Arc<Vec<FeedItem>>，复制全部过滤结果；虚拟行使用稳定 ID。
- apps/desktop/src/state.rs：FEED_ROW_HEIGHT=88.0；FEED_OVERSCAN_ROWS=2；虚拟列表、滚动锚点与状态相关。不可通过取消虚拟化实现可变高度。
- apps/desktop/src/reading_ui.rs：条目内边距、圆角、边框和 Unicode 操作图标；三个按钮常驻；标题未显式指定字体层级；阅读状态语义由现有 State 处理。
- apps/desktop/src/ui.rs：本地标题/来源过滤，Up/Down 更新选择并滚动，Enter 安全外链，Escape 清除选择。
- apps/desktop/src/ui_components.rs：多个固定尺寸和 accent；ReadingList/Hidden 刷新按钮为可聚焦的 no-op；应移除或真实禁用，而非伪造可用状态。
- apps/desktop/src/ui_layout_tests.rs、window_tests.rs：已有响应式阈值、窗口尺寸、状态 notice 分类测试。
- .github/workflows/core.yml：Ubuntu 根工作区 fmt、clippy、locked test。
- .github/workflows/rune-probe.yml：macOS 15 检查、测试、单张 refreshed PNG、非空检查及 artifact；缺少严格 lock 存在检查、桌面 clippy、tree、截图矩阵和 diff 审阅。GitHub main 分支接口返回 protected=false；尚未完整核对 ruleset，不能据此断言无任何其他门禁。
- design-prototype/latestnews-reference：Vite/React 离线合成数据参考，README 记录浅/深主题、键盘导航、过滤及状态；不证明 Rune 实机功能。
- Rune 固定依赖版本的 crates/rune-kit/src/lib.rs 为 rune-kit-core 的兼容重导出；Cargo.toml 显示语义 Kit、可选择 markdown/menu/shell-layout 等特性；Rune 本体默认包含 text-full、embedded fonts、headless、icons、virtual-list、a11y 等。源码声明存在不等于实际产品验收通过。
- docs/ui-prototype-alignment-2026-12-22.md 记载 macOS 118/118 测试通过和 headless 几何检查；其原生截图链接位于 /tmp。该记录是仓库历史证据，不是本次独立实测。

U0.1 实际状态：已在隔离 macOS 环境完成离线采集与重复性检查，固定环境、采集清单、16 个截图、tree、哈希和结果记录见 [U0.1 UI 离线基线证据](00-baseline.md)。UI-001、UI-002、UI-003、UI-004 均为 PASS。该结果只覆盖 U0.1。

不在本次范围：新的采集协议、AI 摘要、真实全文获取、账户登录、Keychain 生命周期、应用锁、本地数据加密、同步、服务端接口修改、旧客户端迁移。阅读区先展示当前契约已有字段；正文仅在合法数据源及契约允许时引入，另行评审。保留默认 SessionOnly、显式 SQLite 路径、远端显式 opt-in、请求隔离和现有 safe_external_url。

## 2. 架构和代码边界

先在 apps/desktop 内实现，不新增独立发布仓库，不把根 Workspace 与 desktop Workspace 合并。
建议结构（待 PR 创建）：

- apps/desktop/src/design_system/：color.rs、typography.rs、spacing.rs、geometry.rs、motion.rs、theme.rs。只定义语义 token、字体及布局参数。
- apps/desktop/src/ui_kit/：primitives（Button、IconButton、TextInput、FocusRing）、components（NavigationItem、ArticleRow、SourceRow、StatusNotice、Menu、Dialog）、patterns（FilterBar、ReadingToolbar、Inspector）、layouts（Workbench、SplitPane、ScrollRegion）。通过 adapter 封装 Rune Kit 依赖和平台差异。
- apps/desktop/src/views/：feed.rs、history.rs、reading_list.rs、hidden.rs、article_detail.rs、connection_settings.rs。view 仅呈现只读视图模型、派发现有命令。
- apps/desktop/src/ui.rs：保留现有过滤、键盘和安全链接逻辑；逐步拆分为 presenter/command adapter，不复制业务规则。
- apps/desktop/src/ui_layout.rs、ui_components.rs、reading_ui.rs：迁移时以 facade 保留旧入口和稳定 key，分切片逐步替换；旧实现直至新的同等功能与状态通过验收再删除。
- apps/desktop/tests/visual/：测试场景、图像校验、tree 检查与交互脚本（建议路径，当前不存在或未核实）。
- design-prototype/siftivra-v1/：新原型独立于 latestnews-reference；静态合成数据，不能替代生产客户端，也不要求浏览器作为运行时依赖。
- docs/ui/：阶段记录、视觉规范、设计决策、验收矩阵、平台证据报告。
- tests/fixtures/ui/：确定性数据、时钟、状态注入、语言样本、性能输入种子、基线索引（所有路径均为拟建）。

依赖方向：宿主 → views → ui_kit → design_system/Rune adapter；views → 现有 State/只读 projection。业务 reducer、contract、API、crawler、storage 不导入 UI Kit/Rune。UI 层不直接访问 SQLite/HTTP、不得绕开 persistence worker、请求 cancel/fence 或 reducer。主题/临时焦点/面板状态是 UI 状态，不用业务 ReadingStatus 表存储；未来若持久化偏好，独立评审。

组件复用决策：逐一在 rune-kit-core/rune-kit 上检查 API、语义、主题、键盘、触摸、可访问性和截图；可复用则包装，无法配置才做自有组件。依赖 Rune Kit 必须与现有 rune 同源同 rev，先 cargo metadata/tree 检查是否出现重复 Rune 类型；按需启用特性，不默认引入 studio/syntax 等无关功能。升级 Rune、引入组件、调整业务 UI 分独立 PR。

## 3. 视觉规范候选与交互契约

色彩（浅色/深色，以 8 项已同意候选值为基础）：
- canvas：#F7F8FA / #15171B
- surface：#FFFFFF / #1B1D22
- sidebar：#F0F2F5 / #191B20
- text_primary：#20232B / #EEEFF3
- text_secondary：#626978 / #A0A5B1
- separator：#E2E5EA / #30333B（装饰分隔线，不承担唯一交互边界）
- accent_fill：#5367C8 / #A1AFF2
- surface_selected：#E9EDF9 / #292E3D
- text_on_accent：#FFFFFF / #15171B
- accent_text：#4558B4 / #A1AFF2（本轮细化）
- focus_ring、surface_hover、surface_pressed、text_disabled、danger、success、warning、offline：U1 补齐并逐一计算合法前景/背景配对。状态不得只靠颜色表达。

对比度实算：浅色 accent_fill 在 surface_selected 上作为文字约 4.33:1，故独立 accent_text 后约 5.43:1；浅色 secondary/selected 约 4.71:1；深色 secondary/selected 约 5.48:1；白字/浅色 accent_fill 约 5.07:1。对比度采用 sRGB 相对亮度计算，不代表截图实测；透明、叠层、抗锯齿及实际背景仍须验证。普通文本 ≥4.5:1；重要图形/焦点/控件边界 ≥3:1，避免依赖低对比 separator 表示唯一可交互边界。

字体：元数据 12/18，普通 UI 13–14/20，列表标题 14–15/20–22 medium，工作区标题 22/28 semibold，文章标题 28–32/36–40 semibold，正文 16–18/26–30。格式“字号/行高”均为 logical px。现代原生系统字体优先；U0 比较系统字体和 Rune 默认 Inter。简中、繁中、日文、英文、数字、emoji、组合字符等回退验证。Headless 固定合法可再分发字体文件和 SHA-256（可候选 Inter + Noto Sans CJK，检查许可证及体积后决定）。系统字体不得未经许可打包。

间距 4、8、12、16、20、24、32、48；通常组件圆角 6、浮层 10；常规控件高度 32、工具栏 44–48、导航项 32–36。桌面普通图标 16，重要图标 20，统一图标集和笔画；仅允许有许可证的图标资源。语义图标必须有可访问名称，触屏独立布局的操作目标建议不小于 44×44 logical px。鼠标悬停显示次要动作，同时提供键盘焦点和触摸入口。动效候选 120–180ms，支持减少动态效果；无动效不影响操作状态。

列表：单个内容表面，细分隔线，标题优先，来源与相对时间置为元数据；绝对时间可在详情查看。状态由文本或图标表达，不重复拼接 Source/Time/Status 标签。选中用低饱和背景和非颜色单一线索。主操作常驻或随焦点可见，次要操作溢出菜单；键盘顺序稳定。长标题可在列表受控折行或省略，但完整标题必须在详情和可访问名称中可读。禁止无意裁剪。

布局候选：
- 初始窗口 1440×900（若有效工作区更小则约束到可见区域；U3 正式改动），最小原生桌面 960×640 不变。保留 1920×1080 测试。
- 可用宽 ≥1200：侧栏 224px（216–256）、列表 360px（320–420，可调）、详情剩余宽度；最小详情约 480px。三栏可分别滚动，列表滚动位置与选中项稳定。
- 960≤宽<1200：左侧可折叠窄 rail 或 drawer、两栏列表与详情；窄高度采用可滚动内容，不把两个独立滚动区域硬套入父滚动区。
- 720×480 为历史 headless 边界压力测试，不是原生窗口支持承诺；必要时列表/详情互斥切换并支持返回。
- 移动 390×844：后续独立导航（列表→详情，保留返回位置），安全区与触控。仅 U5 平台开发后纳入对应发布门禁。
- 阅读正文不超过约 720px；当前只有标题/来源/摘要等字段时展示详情，不假造正文。
- Feed、History、ReadingList、Hidden 四个现有工作区必须全量保留。Discover/Settings 作为现有来源发现和连接控制的视图重组，不新增爬虫能力。远程连接入口移到明确的配置/连接区域，仍显式确认，不后台自动连接。
- 所有状态（未选中、选中、空、加载、错误、部分失败、离线、缓存 stale、持久化不可用）必须有明确可见反馈。
- 默认 refresh 不自动选择首条，Down 选首条，Up 从末条，Escape 清除选择；Enter 对选中安全 URL 显式打开，禁止输入框编辑/IME 提交误触；焦点编辑优先于全局键盘路由。
- Save/Read/Hide 与反向动作保持 ReadingStatus 现有互斥语义；UI 不把保存和已读擅自改为独立状态位。

## 4. 分阶段拆分与验收（建议 15 个独立小 PR）

每个 PR 包含一个可测试变化、风险、回滚点、变更范围和证据清单。以下编号是任务编号，不是 GitHub 已创建 PR 编号。各 U 阶段有独立验收记录，允许本地实验并行，但不能跳过阶段门禁。

### U0：技术可行性与证据基础（U0.1–U0.3，建议 3–5 个有效开发日）
U0.1 固定基线与重现工具（已完成；证据见 [U0.1 UI 离线基线证据](00-baseline.md)）：
- 从固定 Siftivra SHA 检查两份锁文件、工具链和 licenses；建立临时 HOME、临时 SQLite、固定 fixture、冻结时钟、固定随机种子。默认禁止真实网络、清理生产相关环境变量，不读真实配置。
- 采集 refreshed、history-fixture、真实可用的离线场景，以及 1920x1080、1280x820、960x640、720x480；至少采集未选择/选择，并保存 PNG、tree、stdout、stderr 和 SHA-256。保留历史视觉基线，不设置已有截图为新视觉金标准。
- 验证两次同环境运行的稳定性及图像解析、颜色分布、尺寸；故意空白、错尺寸、缺 key 的证据必须被拒。
- U0.1 结果：UI-001 至 UI-004 均为 PASS。
U0.2 独立 Rune 能力实验（软件子范围已完成，原生项延期）：
- 固定版本 `32ca207` 与直接父提交候选 `974f808` 在独立临时目录构建成功。同一 `refreshed/960x640` headless 场景的 PNG 与 tree 相同；生产 `Cargo.toml` 和 `Cargo.lock` 未改变。证据见 [Rune A/B 记录](04-rune-ab-capability.md)。
- `VirtualFeedWindow` 对 3000/10000 行、边界偏移、锚点往返、追加、过滤和删除的有界几何模型通过 2 个测试；Rune UI 的真实回收、动态行高、性能和原生滚动仍未执行。证据见 [虚拟列表能力实验](02-virtual-list-capability.md)。
- UI-005 在 app SHA `bce2526` 获得软件 PASS，当前 A/B 证据见 [UI-005 Rune A/B 当前应用软件证据](35-u0-rune-ab-current.md)。该记录绑定固定 Rune revision `32ca207`、候选父提交 `974f808`、`refreshed/960x640` 的 PNG/tree 哈希、`warnings=[]`、viewport `[960,640]` 和 PNG/tree bytes equal；native window、native focus、font fallback/glyph coverage、IME、Retina、performance 与 golden approval remain unverified。UI-006 在 app SHA `c0d1825` 获得软件 PASS：core `virtual_feed_u02` 为 `2/2`，desktop `feed_` 回归为 `25/25`，10k 有界渲染回归为 `1/1`。Rune 原生挂载、动态行高、真实 `scroll_into_view`、性能、字体、IME、Retina、VoiceOver 和 golden 均未执行；UI-005 仅表示软件 PASS，UI-007 对当前产品范围为 `NOT_APPLICABLE`，U0.2 与 U0 整体未完成。
- 固定 Rune 依赖身份、默认 feature、源码 API 和一次 headless 结构 probe 已记录在 [Rune 能力核对](01-rune-capability.md)。
- 原生字体、CJK/emoji fallback、IME、native focus、Retina 和生命周期检查已完成受控启动尝试，但因当前未打包二进制无法绑定原生窗口，全部保持 `NOT_RUN/DEFERRED`；证据见 [原生窗口、文字与缩放能力记录](03-native-text-capability.md)。这些硬件证据按当前软件优先范围不阻塞下一软件切片。
- U0.2 整体仍未完成。下一步执行 U0.3 软件 CI/结构门禁；不得将本轮软件证据写成 U0 或 U1 阶段通过，也不得跳过 U1 原型批准。
U0.3 基础 CI 加固：
- 保留现有 core 和 rune-probe；强制桌面 lock 已提交，新增 clippy、tree、矩阵和结构断言。开发中的视觉阈值可报告，不宣称金标准门禁已启用。
- 出具能力矩阵和最小复现证据，分类为应用层/组件层/当前 rev/框架缺陷/环境问题/未知。缺失关键原生环境或字体能力时，对应原生用例保持 `NOT_RUN/DEFERRED`；这不阻塞软件 CI，但会保持平台/原生发布门禁未完成。
- U0.3 软件配置切片已完成：工作流触发、锁文件、locked metadata、tree 关键结构和 evidence artifact 均为 fail-closed；本地检查结果见 [U0.3 软件 CI 与结构门禁记录](05-u03-ci-evidence.md)。远端 Actions 结果未在本轮轮询。

### U1：高保真产品设计（U1.1，建议 3–5 日）
- 在独立原型更新 Feed、History、ReadingList、Hidden、详情、搜索、连接设置。使用相同离线 fixture 和现有交互说明；明确未实现能力，不造虚假数据。
- 1440×900 主设计、1280×800、960×640、两主题、长标题、空和错误、触屏导航草案。产生组件状态页及图标清单。
- 人工批准产品界面截图与关键交互（用户是最终视觉批准人）；批准之前不得将概念图当 Rune 真实截图或者冻结 golden。
- 输出 Design Tokens V1.0、可检查的视觉规范、批准记录；明确每个原型元素映射到实际 Rune 组件、数据或现有命令。
- 视觉批准未通过退回 U1，不进入 U2 全面实现。允许 U0 技术预研，不提前确认架构或截图。

U1.1 当前状态：独立原型已在 `design-prototype/siftivra-v1/` 实现，使用合成数据和离线交互。构建、Sites 检查以及 1440×1024、1280×800、960×640、640×480 真实浏览器检查已记录在 [U1.1 Siftivra 高保真原型记录](06-u1-prototype.md)。用户已于 2026-12-23 批准该视觉方向，批准范围包括原型布局、颜色方向、文字层级、响应式行为和已记录的浏览器交互。该批准不包含 Rune 原生 golden、硬件能力或生产发布验收。

U1.1 批准记录：原型提交 `18b3aba`；浏览器基线证据见 [U1.1 Siftivra 高保真原型记录](06-u1-prototype.md)；Design Tokens V1.0 见 [U1.1 Siftivra Design Tokens V1.0](07-u1-design-tokens.md)。U2.1 语义 token、U2.2 最小 adapter、U2.3 离线 gallery、Dark/Light 软件切换、pressed/loading 状态和 synthetic gallery callback 边界已取得证据，分别见 [U2.1/U2.2 UI Kit 适配切片记录](09-u2-adapter-evidence.md)、[U2.3 离线组件 Gallery 记录](10-u2-gallery.md)、[U2.1 桌面主题切换证据](11-u2-theme-evidence.md) 和 [U2.2 组件状态增强记录](12-u2-component-states.md)。Rune Kit 决策和对比度审计见 [U2 Rune UI adapter 决策](13-u2-adapter-decision.md) 与 [U2 语义 token 对比度审计](14-u2-contrast-audit.md)；UI-009 候选 token 对比度已通过，U2 尚未通过。

### U2：Design System 与 UI Kit（U2.1–U2.3，建议 5–8 日）
- U2.1：语义 token、主题状态 System/Light/Dark、字号/间距、几何、图标；系统通知是否支持由 U0 证据决定，暂无能力则先提供显式主题选择；持久化偏好独立处理。主题切换不中断请求或改变阅读状态。
- U2.2：基于 Rune Kit 实测结果包装 Button、IconButton、TextInput、Tooltip、Menu、Dialog、FocusRing、StatusNotice。验证 default/hover/pressed/disabled/focus/selected/loading/error。禁用不得触发命令，焦点可见、不靠 hover 才能发现关键操作。只给 adapter 提供底层颜色。
- U2.3：新增组件 gallery/离线视觉 scene，组件截图、语义树、键盘测试；以批准原型和实测 Rune 输出批准首批 golden，记录字体 SHA、renderer、DPI、工具链、fixture。校准 diff 阈值与负样本。
- U2 门禁：组件必需状态全部通过，色值规则全覆盖，原生关键组件截图人工确认。业务逻辑未改，root 和 desktop 现有测试通过。

U2 当前状态：U2.1–U2.3 的语义 token、Rune adapter、离线 gallery、主题切换、控件状态和回调边界已完成。UI-010 至 UI-013 的软件回归已完成。UI-015 当前软件视觉基线为三栏参考布局提交 `2ecd9bc`，详细规则见 [U2 参考布局详细设计规范](44-u2-reference-layout-spec.md)，旧 `b37b056` 的 14 个产品 captures 保留为历史 golden。当前基线通过 `1920×1080`/`960×640` headless tree、`1280×820` 和 `720×480` 响应式边界、desktop `166/166`、workspace tests、workspace strict Clippy、visual `31/31`、16 个 headless captures 和 `0` traffic-light overlap 验收。`650ecb5` 将 Article detail 与 reading action 拆到 `ui_detail_components.rs`，`98f819a` 将响应式几何计算拆到 `ui_geometry.rs`，`c84e220` 将侧栏职责拆到 `ui_sidebar.rs`，`c5c76d0` 和 `9b9f935` 让窄 Feed 宽度下 toolbar 与 hero 内容自动堆叠，四次拆分和响应式修复均不改变三栏视觉基线。Headless manifest SHA-256 为 `b720c773f773393d3d936b1c8a3e4d039fd32d0fe39454f66eca4e9bbcfac6ba`。System/native theme 监听、真实 hover/native focus、IME、VoiceOver、Retina、真实窗口和发布验收仍未完成，以上软件证据不代表 U2 整体或发布通过。

### U3：资讯工作台（U3.1–U3.3，建议 6–10 日）
- U3.1：Workbench、Sidebar、Toolbar 及可用空间布局；保留 Feed、History、ReadingList、Hidden、source key；整改 no-op Refresh；不修改真实来源授权语义。
- U3.2：ArticleRow、Feed 列表、选中/未选中、source/time、图标和状态；稳定 ID/锚点/虚拟化；根据 U0 选择固定或可变高度方案。必要时只读 view model 缓存以减少全部 FeedItem 克隆，先测量再优化。
- U3.3：详情、统计、连接状态、响应式、键盘。默认选中和刷新行为保持；布局尺寸测试修订必须说明为何从 1920×1080 调为 1440×900。清理无意义品牌提示、重复标题和大面积卡片，不删除必要错误/来源/操作信息。
- U3 门禁：四个工作区、双主题、缩放和过滤正常，所有现有功能回归，窗口尺寸和 breakpoint 边界均通过，当前选中和滚动稳定，用户确认真实 Rune 关键截图。

U3.1 当前状态：软件切片已通过，提交 `68ac4bb`。Feed 使用 `Refresh local fixture` 并保留现有本地刷新语义；History 使用显式 `Search history`；ReadingList 和 Hidden 使用 `Refresh unavailable`，设置 `disabled=true`、`focusable=false`，且不绑定 no-op 回调。`refreshed`、`reading-list` 和 `hidden` 三个离线场景的结构树检查通过，四个 workspace 入口保持可用；desktop 测试为 `130/130`，结构树 `warnings=[]`。详细命令、树和 PNG 摘要见 [U3.1 Refresh 控件语义](15-u3-refresh-semantics.md)，机器可读矩阵中的 UI-022 已为 `PASS`。

该状态只覆盖软件结构和确定性测试。真实 macOS 窗口鼠标/键盘交互和真实远程请求仍未执行。

U3.2 当前状态：提交 `40670df` 已稳定 ArticleRow 的软件语义。行继续使用 `item-{article_id}` 作为虚拟列表 key 和滚动锚点，增加 `article` role，并将标题、来源、发布时间、阅读状态和选中状态纳入 accessible label；固定 `FEED_ROW_HEIGHT`、筛选、阅读状态和安全外链行为保持不变。ArticleRow 定向测试为 `2/2`，证据见 [U3.2 ArticleRow 语义与稳定锚点记录](16-u3-article-row.md)。该定向证据只说明 ArticleRow 语义本身；UI-016、UI-017 和 UI-019 的完整软件验收见后续 U3.3、U3.4 和 U3.7 记录。

U3.3 当前状态：提交 `3a6d78c` 已增加 `responsive_geometry`，保持 `1920×1080` 初始窗口、`960×640` 原生最小窗口和 `1200×820` 紧凑阈值，并覆盖四个 workspace 的软件几何与键盘选择/清除边界。该切片记录 desktop 测试为 `135/135`，证据见 [U3.3 响应式与键盘软件证据](16-u3-responsive-keyboard.md)。随后在提交 `3f9e04c` 上完成五尺寸、双主题、四 workspace 的 headless PNG/tree 几何矩阵 `40/40`，并验证四工作区导航 key、selected 语义及关键动作的 role、focusable、disabled 和显式 opt-in 标签；UI-016/UI-020 软件验收已通过，证据 manifest SHA-256 为 `60c73198eb6e1b06ad0989dcf031f6ffaae364fdcbb48763a3b88948d32b25ca`，该结果仍不等价于真实窗口或原生验收。

U3.4 当前状态：提交 `95c7c7ee3e07c661d81d41a29665002008d06036` 已补齐 UI-017 键盘选择的软件边界。桌面测试为 `141/141`，覆盖默认/Up/Down 边界、Escape、空结果、安全/不安全 Enter，以及 `feed-items` scope 下的 `item-1`/`item-2` 滚动目标；证据见 [U3 键盘选择矩阵软件证据](17-u3-keyboard-matrix.md) 与 [U3 键盘滚动锚点软件证据](18-u3-keyboard-scroll-anchor.md)。UI-017 已在机器矩阵中标记为 `PASS`。

U3.6 当前状态：UI-018 已完成软件验收，提交 `c6a51ac`。`State::saved_count` 只统计当前 `ReadingScope`，桌面回归覆盖 `Saved/Read/Hidden/Unread` 互斥状态、ReadingList/Hidden/Feed 过滤以及同一文章 ID 的多作用域隔离；定向 `reading_tests` 为 `4/4`，整合后的 desktop 全量为 `155/155`。证据见 [U3 阅读状态和作用域软件证据](26-u3-reading-state-scope.md)。该状态只表示软件 PASS，不代表 U3 整体或原生发布验收通过。

U3.7 当前状态：UI-019 已完成软件验收，提交 `6711dc9`。`feed_scroll_anchor_id` 在筛选、来源作用域变化、刷新、插入、删除和重排后优先保持存活文章；找不到文章时按旧行索引确定性回退，`VirtualFeedWindow` 对 `10,000` 行保持有界渲染。定向测试为 `3/3`，整合后的 desktop 全量为 `155/155`，证据见 [U3 过滤与滚动锚点软件证据](27-u3-filter-scroll-anchor.md)。该状态只表示软件 PASS；真实原生滚动和发布矩阵仍未执行。

U3.5 当前状态：提交 2eb7692 已补齐 UI-021 的软件混合语言场景。Dark/Light、1920×1080/960×640 共 4/4 headless captures 通过，ArticleRow/detail labels 保留英文、中文、日文、emoji、长标题和长来源；源侧栏与摘要显示使用有界文本，完整内容仍保留在 accessible label。证据见 [U3 混合语言与长文本 headless 软件证据](20-u3-mixed-language-headless.md)，UI-021 已在机器矩阵中标记为 PASS。

U3 当前边界：UI-016、UI-017、UI-018、UI-019、UI-020 和 UI-021 已通过软件验收；字体 fallback、字形存在、中文 IME、真实原生窗口交互、真实窗口截图、VoiceOver/IME/Retina 和真实远程请求仍未执行。以上软件切片不改变原生发布门禁，U3 整体不能标记为通过。

U3 headless 软件候选证据：在 clean HEAD `3f9e04c` 上，四个 workspace、Dark/Light 和 `1920×1080`、`1200×820`、`1199×820`、`1200×819`、`960×640` 共 `40/40` captures 通过；PNG 解码、结构树关键 key、`warnings=[]`、wide/compact Feed 与详情几何、四工作区导航和关键动作语义检查均通过。证据见 [U3 headless 工作区矩阵证据](17-u3-headless-matrix.md)，manifest SHA-256 为 `60c73198eb6e1b06ad0989dcf031f6ffaae364fdcbb48763a3b88948d32b25ca`。UI-016/UI-020 已在机器矩阵中标记为 `PASS`；该结果不能替代真实窗口或原生验收。

U4.1 当前状态：提交 `2aa7cb4` 增加 ArticleDetail ReadingToolbar，提交 `f00e33c` 的 4/4 headless captures 验证 Save/Read/Hide、详情 link 和 selected ArticleRow。UI-023 已在机器矩阵中标记为软件 `PASS`，证据见 [U4.1 ArticleDetail 与 ReadingToolbar headless 软件证据](22-u4-detail-headless.md)。真实外链、真实窗口和原生焦点仍未执行。

U4.2 当前状态：离线默认、本地刷新、Loading、Error、Partial/Error、Stale、旧 Feed 保留和合法空结果的软件边界已完成，证据见 [U4 状态区分软件证据](21-u4-state-visibility.md)。desktop 已增加 `FeedStatus::Stale` 和 `stale-fixture`，UI-025 已完成软件合成场景验收，状态提示为 `Stale cache · refresh recommended`，并保留旧 Feed。真实 stale 服务时钟、缓存响应头、乱序响应、取消、持久化和原生验收仍未完成。

U4.2 增量状态：UI-024 已完成软件验收，提交 `4a7afbe`。远程显式授权测试为 `155/155` 全量回归，其中 `remote_transport_tests` 定向为 `6/6`，覆盖默认离线、显式开始、请求计数、取消、fencing、workspace 切换和非法 endpoint，证据见 [U4 显式远程授权软件证据](23-u4-remote-optin.md)。History 定向测试为 `18/18`，覆盖旧结果、workspace 取消、无 `eventId`、错误页和合法空页 cursor，证据见 [U4 History 取消、乱序和事件分页软件证据](23-u4-history-boundaries.md) 与 [U4 History 矩阵软件证据](24-u4-history-matrix.md)。UI-024、UI-026/UI-028 已完成软件验收并在机器矩阵中标记为 `PASS`；UI-027 已绑定候选 `a377881d34108219d86beb27827c3ecaf85e31fa`、桌面测试 `146/146` 和 [U4 持久化和失败恢复软件矩阵证据](25-u4-persistence-matrix.md)，完成软件验收并标记为 `PASS`。这些证据只覆盖本地软件边界，真实服务、TLS/DNS、生产网络、真实 profile、断电、kernel panic、跨设备恢复、原生状态和 U4 整体门禁仍未完成。

### U4：详情阅读、搜索与信息发现（U4.1–U4.2，建议 4–7 日）
- U4.1：ArticleDetail/ReadingToolbar、来源与绝对时间、外链和 Save/Read/Hide；全文无契约则只展示已有内容；Markdown 仅在实际可获得且可信/可安全渲染的数据存在时启用。禁止未经用户动作自动打开链接。
- U4.2：本地 filter 与 History 远端查询在 UI 中明确区分；加载、错误、合法空、部分失败、取消、重试、陈旧缓存明确呈现；保留事件分页、稳定 scope、拒绝过期结果，远程 Discover/Connect 显式且可取消。
- U4 门禁：已有 contract/worker/persistence/keyboard 测试不退化；本地 HTTP mock 演练超时、乱序和错误；禁止自动访问公开服务。无 eventId 的历史线上场景不得假造 event GET。

### U5：平台与可访问性（U5.1–U5.2，建议桌面 5–10 日，移动另估）
- U5.1：macOS 优先，真实窗口、Retina、系统主题、中文 IME、焦点、VoiceOver、关闭/重开、睡眠恢复、外链、进程回收。用户过去不要求手工拖动：原有软件 S2 仍不阻塞，但新发布平台验收必须提供真实 resize 或经单独批准的降级记录。
- U5.2：Windows DPI/IME/UI Automation 和 Linux Wayland/X11/字体/AT-SPI 分别验证；iOS、Android、Web 为后续各平台独立交付，不因为编译成功就写为已支持。移动端测试 safe area、返回、触摸、动态字体、生命周期、辅助技术；Web 验证 HTTPS/CORS/存储配额/DOM 无障碍。单平台失败只阻断该平台；不要求所有平台同时发布。
- U5 门禁：拟发布平台的原生矩阵通过；未执行的设备/辅助技术/硬件证据单列，不以 Headless 代替。

### U6：产品质量与发布门禁（U6.1，建议 3–5 日）
- 对照已批准原型和当前已批准原生 golden；执行完整离线矩阵、差分、回归、性能、稳定性、许可、安装升级卸载、数据导出/恢复和回滚演练。
- 复查版本/lock/依赖来源与字体图标许可；完整 artifact 存档。性能/真实硬件未通过则不发布该平台，不改写 S2 既有验收事实。
- U6 门禁：无 P0/P1 未关闭，全部适用发布门禁 PASS，用户批准视觉和发行。未经授权不得发布。

合计 15 个建议 PR；桌面工作量粗估 29–50 个有效开发日，不包括环境等待、上游问题修复和移动/Web 研发。以实际通过门禁为准，不承诺完成日期。

## 5. 测试分层及用例映射

T0 静态：根和桌面 fmt/clippy/check/locked test，Cargo.lock 必须存在；依赖方向及 token 使用 lint（允许 design_system/adapter 的白名单）；全量 preserve 行为测试。
T1 单元：颜色对比度、主题映射、字号、布局阈值（1199/1200/1201，819/820/821 以及新阈值）、命令可用性、图标名称、视图投影、过滤、计数、稳定键。测试不只断言常量，还断言行为。
T2 组件：按键/焦点、hover/pressed/disabled/loading/error、菜单关闭及焦点回归、文本/IME 编辑、语义 key、控件对比；截图以真实 Rune 输出为证。
T3 交互/业务回归：四工作区、Up/Down/Enter/Escape、选择清除、保存/已读/隐藏/恢复、筛选、来源切换、刷新、滚动恢复、显式网络授权、失败/重试、过期结果、重启持久化恢复；使用既有测试 + 新 UI 驱动测试。
T4 Headless 几何与像素：PNG 解码、尺寸/缩放、内容非空非纯色、tree 关键控件键、可见可达、无非预期重叠/截断/溢出、滚动区有效、字体无缺字；区分合理裁剪（滚动 viewport/虚拟行）与错误裁剪；不能只看 warnings 为空。若本版 tree 不提供文字边界，追加专用布局断言或 screenshot 检查，不假定 schema。
T5 原生：真实窗口和设备、系统字体、缩放、输入法、无障碍辅助技术；记录截图/视频/手工步骤。禁止用截图树推断 VoiceOver 可用。
T6 性能/稳定性：release 端到端（input→present，不把 Headless CPU timing 当显示帧耗时）；同机同版本同 fixture 对比；根业务数据完整性、更新频率与资源回收。

详细用例见 [机器可读验收用例矩阵](acceptance-matrix-v1.json)。U0.1 已将 UI-001 至 UI-004 记录为 PASS；其余未执行用例仍按矩阵记录为 NOT_RUN 或其他实际状态。历史源码报告不等价于本轮独立执行。

### 5.1 截图矩阵与执行策略
PR 快速层：refreshed 未选中/选中、history-fixture、ReadingList/Hidden 正常或空、错误/部分/长标题；1440×900 和 960×640，两个主题；按变更选择相关场景，固定 smoke 必须运行。
夜间/合并候选层：1920×1080、1440×900、1280×820、1280×800、1199/1200/1201×820、960×640、720×480 headless 压力；主题 light/dark、缩放 1x/2x（仅接口支持时；否则单列实机）、中/英/日混合；正常/选中/空/加载/错误/部分/离线/长标题/高密度。全组合并非每次必要：核心场景×全主尺寸×双主题强制；边界、输入法等正交专用用例；记录覆盖缺口。
发布层：实际目标平台和设备；移动 390×844 等在对应宿主实现后执行。

### 5.2 可重复执行命令（U0.1 已执行；以下保留为复验入口）
```bash
git rev-parse HEAD
rustc -Vv
cargo -V
test -s Cargo.lock
test -s apps/desktop/Cargo.lock
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
mkdir -p evidence
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene refreshed --size 960x640 --chrome \
  --snap evidence/refreshed-960x640.png \
  --tree evidence/refreshed-960x640.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene history-fixture --size 960x640 --chrome \
  --snap evidence/history-fixture-960x640.png \
  --tree evidence/history-fixture-960x640.json
```
U0.1 实际执行记录和证据索引见 [U0.1 UI 离线基线证据](00-baseline.md)。本轮已确认 UI-001 至 UI-004 为 PASS。U0.2 软件证据见 [Rune 能力核对](01-rune-capability.md)、[虚拟列表能力实验](02-virtual-list-capability.md) 和 [Rune A/B 记录](04-rune-ab-capability.md)；原生字体、输入法、焦点和缩放证据见 [原生窗口、文字与缩放能力记录](03-native-text-capability.md)，状态保持 `NOT_RUN/DEFERRED`。U0.3 软件 CI 配置和本地检查见 [U0.3 软件 CI 与结构门禁记录](05-u03-ci-evidence.md)；远端 Actions 运行未轮询。U1.1 原型软件检查见 [U1.1 Siftivra 高保真原型记录](06-u1-prototype.md)，用户已批准视觉方向。U2.1/U2.2 适配、U2.3 gallery 和 Dark/Light 软件切换证据见 [U2.1/U2.2 UI Kit 适配切片记录](09-u2-adapter-evidence.md)、[U2.3 离线组件 Gallery 记录](10-u2-gallery.md) 和 [U2.1 桌面主题切换证据](11-u2-theme-evidence.md)；下一步需要补齐真实 Kit/组件状态和批准边界。硬件原生证据不阻塞当前软件切片。theme/scale/fixture/interaction CLI 参数待核实后实现，不杜撰当前参数；debug headless 与 release 性能单独运行，未来 release 是否启用 devtools 需明确。

### 5.3 视觉差分门禁
- 命名：<app-sha>/<rune-sha>/<platform-renderer-font-id>/<scene>/<theme>/<logical-size>@<scale>/{actual.png,tree.json,metadata.json,diff.png,log.txt}。
- U0 重复同输入同平台至少 5 次，计算像素噪声和几何稳定性；锁定字体、时间、动画完成、颜色空间、分辨率、输入、renderer、fixture。不同平台/renderer 不共享像素 golden。
- U2 之后只使用人工批准的 Rune golden；可根据校准制定像素变化区域和颜色容差，不设未经验证的“1% 就自动通过”。禁止自动覆盖 golden；所有变更输出 before/after/diff、变化原因。
- 负样本验证：删除关键按钮、截掉标题、遮盖面板、错色、纯色 PNG、过大偏移时必须使相应 gate 失败；同场景允许的抗锯齿差异不应引发无因失败。
- 审阅者检查真实完整截图（不是缩略图）及局部细节、必要时与原型叠加；视觉审阅人不能仅凭测试数字确认美观。

### 5.4 性能预算（沿用现有 docs/acceptance-criteria.md，以下均为目标）
- macOS 同机 60Hz p95 frame interval ≤16.67ms、掉帧率 ≤1%；需要 120Hz 设备才测 8.33ms，未测标 NOT_RUN。
- 关键交互 p95 不劣于基线 10%，本地可见反馈候选绝对 p95 ≤50ms；统计噪声后再冻结，至少一个核心指标（首条可见或内存）可复现降低 ≥20% 作为现有发布对照目标。
- 30 来源、3000/10000 合成行；1/10/60Hz 更新为合成压力，并非线上轮询；正常生产频率仍不快于 120s。固定种子、同机、交替运行，冷暖≥10 对，交互每场景≥7 对；记录 p50/p95/p99/max、失败、原始 samples、CPU/GPU、内存、首条可见、输入到呈现、恢复、功耗（设备支持时）。
- 30 分钟持续运行，发布前 2 小时、重复关闭/重开；检查队列、任务、内存趋势、worker/进程回收；UI 线程不得执行阻塞式 HTTP 或数据库写入。
- 性能门禁不得用单次测试或删除慢样本替代；无法取得可比环境则不写性能已达标。

## 6. CI、证据与合并政策

保留 Core quality 和 Rune macOS capability probe，逐步接入如下拟建检查标识：
- core-quality：保留根 workspace 现有测试；UI PR 也须显式有可核验证据。
- desktop-quality：锁存在、fmt/check/clippy/test；当前 desktop Rust 版本固定。
- ui-structural：PNG decode、tree、布局/语义测试，固定 smoke。
- ui-visual：批准 golden 后做差分，上传 actual/diff/tree、manifest、日志；无 baseline 是 NOT_RUN/BLOCKED，不是通过。
- ui-review：人工视觉签核绑定 PR head SHA、scene 和 evidence SHA；候选截图变化后重新批准。
- ui-native：目标平台 release candidate 的实机记录；不同于 CI headless。
- ui-performance：后续发布候选压力和端到端性能证据。
- ui-gate：单一汇总门禁（阶段适用检查表）。path-filter 不得造成 required job 永久 pending 或空绿；可使用不带 path filter 的汇总 workflow，变更分类后明确 required/not applicable，默认 fail-closed。不得通过 job continue-on-error 或删除失败测试绕过门禁。
- CI 触发：PR、main 相关 push；全矩阵夜间或预发布；实际原生设备任务可手动调度。采用 read-only 最小权限、无生产密钥、不执行未经验证的外部请求；缓存按 OS/arch/toolchain/Rune SHA/lock hash 分离；超时和 artifact 保留策略记录。
- 在获得仓库修改授权后，先核对 ruleset，再建议配置 required checks。当前仅建议，未更改保护设置或创建工作流。

每一验收记录需含：test ID、适用阶段、app/Rune SHA、两份 lock SHA-256、Rust/OS/GPU/backend/DPI、theme、字体 hash、fixture hash/种子、命令和退出码、raw output/artifact SHA、状态 PASS/FAIL/NOT_RUN/BLOCKED/NOT_APPLICABLE、审阅者和缺陷链接。NOT_APPLICABLE 必须有适用性理由；NOT_RUN/BLOCKED 不计 pass。防止先有旧证据后改变 SHA：每次 rebase/新 push 需复跑相关必需检查及重新绑定批准。
P0：崩溃、数据丢失、跨 scope 泄漏、未批准线上访问、危险外链；立即阻断。
P1：主要阅读/搜索/状态功能不可用、关键文字不可读、严重卡顿、关键无障碍路径失败、核心截图缺失/结构错误；阻断阶段。
P2：局部非阻断视觉/交互不一致；仅经记录且批准才可延后；不得把未执行测试降为 P2。
P3：轻微优化候选。
PR 流程：小切片→本地 locked checks→PR 审阅及 CI→独立产品视觉审阅（涉及视觉）→适用 gate 全通过→按仓库允许策略合并→主线复验→阶段验收记录。本次仅提交设计文档 PR。后续实施必须独立创建 PR，并遵守仓库的测试、审查和 rebase 合并规范。

## 7. Rune 退出与回滚

失败先分类：环境缺失≠框架失败；同一 fixture 的最小复现如果在当前和候选仍失败，记录 API/renderer/平台；若候选修复，则隔离依赖升级 PR；Rune Kit 不足优先适配；应用层修复优先。连续两轮关键性能/原生能力目标不可达且合理修复成本超预算，按现有 architecture.md 启动退出 ADR。单平台阻塞不等于全盘迁移；保留最近可用 SHA、lock 和原有 core/contract/storage。
回滚：每个 UI 切片可独立 revert；旧视图过渡期仅使用开发开关（如确有必要），发布后按验收移除；不更改 SQLite schema，不双写阅读数据，不清除生产 profile。真实数据迁移须独立授权、备份和恢复验收。

## 8. 第一批开发任务记录（U0.1 已完成）

U0.1 已完成固定基线和离线采集，不在该切片中升级 Rune、重构业务或请求真实来源。结果见 [U0.1 UI 离线基线证据](00-baseline.md)：UI-001 至 UI-004 均为 PASS，证据目录和 manifest 状态已记录。
U0.2 的软件子范围已完成独立记录，但原生硬件项延期，U0.2 整体仍未完成。U0.3 软件 CI/结构门禁配置已完成。U1.1 原型已完成并获用户视觉批准。U2.1/U2.2/U2.3 的软件切片、主题切换、组件状态和候选 token 对比度证据已完成，真实 Kit/native/golden 验收未完成，不能将 U2 标记为通过，也不能直接从 U0 跳到 U3。

## 9. 固定源码链接

- https://github.com/bruceblink/Siftivra/commit/1a22baacb6f0084a1709b714fdf59bf49ab3a087
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/docs/development-plan.md
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/docs/acceptance-criteria.md
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/docs/architecture.md
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/docs/ui-prototype-alignment-2026-12-22.md
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/apps/desktop/src/ui_layout.rs
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/apps/desktop/src/state.rs
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/apps/desktop/src/reading_ui.rs
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/apps/desktop/src/ui.rs
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/apps/desktop/src/ui_components.rs
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/.github/workflows/rune-probe.yml
- https://github.com/bruceblink/Siftivra/blob/1a22baacb6f0084a1709b714fdf59bf49ab3a087/.github/workflows/core.yml
- https://github.com/bruceblink/Siftivra/tree/1a22baacb6f0084a1709b714fdf59bf49ab3a087/design-prototype/latestnews-reference
- https://github.com/anomalyco/rune/blob/32ca207562f0f043d00773373f914f389ac7dc34/crates/rune-kit/src/lib.rs
- https://github.com/anomalyco/rune/blob/32ca207562f0f043d00773373f914f389ac7dc34/crates/rune-kit/Cargo.toml
- https://github.com/anomalyco/rune/blob/32ca207562f0f043d00773373f914f389ac7dc34/crates/rune/Cargo.toml
- https://github.com/anomalyco/rune/commit/080b6271e3f0d3e15b2d7c0a718265217a6a8084
