# Siftivra 产品设计 V2.0：LatestNews 的下一代 Rune 客户端

状态：本设计明确产品目标与取舍，不是当前实现或发布声明。代码核查基线 `44bd9290c298afc1d508d7a7bb28410a3b1aa964`。S1 已通过，S2 整体尚未通过；P1–P3 的既有局部证据见 [开发计划](development-plan.md)、[验收标准](acceptance-criteria.md) 与 [阅读状态恢复 ADR](04-reading-state-durable-outbox-adr.md)。

## 产品定位与用户价值

Discover what matters. Siftivra 是 LatestNews 的下一代独立 Rust + Rune 智能信息发现、聚合与阅读客户端。以技术从业者、研究者、高信息密度资讯用户为首要人群。核心任务是快速获取有价值的信息，识别同一文章与相关事件，理解来源和时间，保留阅读进度、收藏及关注。衡量任务完成时间、有效结果密度、来源可追溯性与数据可靠性，不以功能数量或刷新频率定义价值。

LatestNews 当前为 React / Electron / TypeScript 客户端及 Node/Nitro 服务端，已有 Web/PWA、来源、Feed、洞察、历史索引、事件注册与 SyncHub。Siftivra 保留既有应用和服务，逐步替换桌面客户端实现，不复制整套服务端。Sip 是外部技术参考，而不是竞争功能清单；其本地存储、筛选和知识管理已经成熟，Rust 或 Local-first 本身不是独有优势。Rune 固定 revision 与现有视觉原型不变，不引入 GPUI、NSH 或 React 正式运行时。

## 功能边界与优先级

- **P0 继承**：来源发现/选择、栏目与时间/搜索筛选、统一 Feed、规范 URL 去重并保留全部来源归属、刷新位置、来源和发布时间、安全外链、合法空/加载/部分失败/陈旧缓存/错误/离线状态；History、已登记事件详情及分页、收藏/以后读/已读/隐藏语义、缓存和阅读状态恢复、独立设置及数据导出。依据 [功能继承矩阵](latestnews-product-parity.md) 逐项对照旧产品；不同状态不能因名称相近而视为兼容。
- **P1 核心增强**：优先使用 LatestNews 既有 /insights、/health/sources、/health/deployment，展示热榜、主题事件、关键词趋势、来源活跃度/更新频率及来源诊断；区分候选、已登记、冲突和不可用。复用已登记事件详情，不在客户端擅自注册、合并或改写事件。按原 S6 顺序推进，在 S2 及平台门禁满足后实施。设置、导出、升级和具有明确授权的新同步适配属于独立切片。
- **P2 候选增强**：主题关注、跨来源证据对照、解释排序、少量独立采集、授权正文提取/剪藏。先研究基线，使用同一合法样本检验增益；没有实证价值则不进入产品。参考 [Sip 独立实现研究](information-pipeline-plan.md)。远端来源目录和本地 Source Registry 分开管理。已有 synthetic crawler 与 UI 联调不是实际来源许可。
- **不在默认范围**：电子书、英语学习、音视频精听或创作、全媒体知识管理、泛社交连接器全集、自动事件注册、生产多端双写、全文再发布、替代 LatestNews 服务器、自建账号系统。移动端及 Web 是否正式发布取决于逐平台验证，不承诺所有平台一致。

## 工作区、主要流程与反馈

- Feed：左栏来源/栏目与工作区导航、中央虚拟化资讯列表、右侧详情；窄窗口堆叠/导航。刷新保持滚动锚点与当前选择，新项提示由用户决定是否跳转；不要刷新整个阅读视图。
- Discover：远端来源目录与本地来源策略分区；真实权限与合成状态明确标识。默认 fixture；不因打开页面自行启动第三方抓取。
- History：检索 term/source/since/limit，展示实际 searchMode 与错误；已登记事件进入详情并按现有游标继续。候选事件不提供已登记详情链接。动态分页不能承诺固定快照。
- Reading list / Hidden：显示当前 scope 的状态，用户操作明确区分 SessionOnly、Saving、DurablyQueued、Applied、Unknown、Rejected；旧操作结果不得回滚较新操作。跨端身份映射未核准前不导入真实数据或双写。
- Insights（规划）：显示筛选范围、观察/生成时刻、来源统计、覆盖缺口及部分结果。结果以服务端契约为准；旧快照不能伪装新结果。事件身份与文章身份分别呈现。
- Settings / Diagnostics（逐步继承）：endpoint、来源状态、缓存与同步设置按能力启用，不展示无操作的控制项。禁止凭据/数据跨 endpoint 泄露，不调用维护接口。

保留 [UI 规范](ui/development-and-acceptance-v1.md)、[当前侧栏主题与阅读布局](ui/53-sidebar-theme-and-reader-layout.md) 和 `design-prototype/latestnews-reference` 原型。禁止冒用合成文章为真实新闻。移动端采用单栏详情栈、触摸目标至少 44pt/48dp、安全区、返回手势、动态字体；Web 共享业务但浏览器适配独立。中文和混排、语义名称、焦点、键盘、辅助技术为一等场景。现有视觉/原生验收规则不因本次设计调整而降低。

## 本地数据、退出与迁移

保持独立 profile，不读取或写入 LatestNews data directory；默认 SessionOnly，显式启用持久化。不自动迁移旧用户真实数据、不删除旧客户端。范围校验、数据导出/恢复、版本拒绝与回滚通过后，经用户批准才可导入真实账户数据。已有 Outbox 是本机恢复协议，不是云同步；账户/Keychain/正式产品加密和完整跨平台恢复仍待独立验收。数据仅存有权访问的必要元数据；清理缓存不影响用户状态。发布须通过平台验收、许可、签名、安装、升级/回滚。

当前代码状态与目标矩阵见 [LatestNews 产品继承矩阵](latestnews-product-parity.md)。原始设计的历史证据保留于 [固定基线产品文档](https://github.com/bruceblink/Siftivra/blob/44bd9290c298afc1d508d7a7bb28410a3b1aa964/docs/product-design.md) 和各专项验收记录；禁止把历史代码基线、提案或 test 数量写成当前全面通过。
