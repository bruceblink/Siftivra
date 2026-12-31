# Siftivra 开发历史与验收记录

本文保留历次开发、验收和决策的历史记录。下列日期、阶段状态和执行顺序属于各自记录时的版本。当前产品范围与阶段顺序统一见 [唯一开发基准](09-topic-and-event-tracking.md)。

原统一计划中的历史原生测试、截图清单摘要和 CI 运行编号可在 [固定提交的原统一计划](https://github.com/bruceblink/Siftivra/blob/875c7e94bc150bbc1e778be92a6ed0cedc05ac3a/docs/01-development-and-design-plan.md) 中查询。该记录只证明对应候选和环境的结果。

## 2026-12-24 产品继承路线修订（当时执行入口）

基线 `44bd9290c298afc1d508d7a7bb28410a3b1aa964`，保留 S0–S6 与 U0–U6 编号、S2 软件/原生分层、已批准 ADR 和现阶段门禁。本文其余较早 SHA、计数及执行顺序属于历史证据；当前裁决以既有专项验收记录与本节为准。具体 [产品设计](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/01-development-and-design-plan.md)、[总体架构](architecture.md)、[继承矩阵](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/latestnews-product-parity.md)、[验收标准](acceptance-criteria.md)。

- S0/S1 已验收；不重做。S2 整体未通过；P0 已批准，P1 存储适配软件 PASS，P2 阅读 Worker 软件和指定 macOS 原生保存/退出重开有证据，P3 macOS 本地跨进程软件 PASS。P2/P3 记录的 129/129 storage、325/325 desktop、53/53 visual 和 5/5 子进程为各自候选结果；不是当前重新运行。现有独立 Outbox 已接入产品 Worker，正式 account/login、Keychain 与本机加密不属于当前 S2 门槛。
- **S2 剩余**：复核尚未通过的契约/真实兼容范围、scope/动态 event cursor、版本导入导出/恢复、时钟倒退与软件故障边界、Worker 生命周期、未确认写入；逐项 PASS 或保留 FAIL/NOT_RUN，按原门禁裁决。以 mock/loopback 保持当前合成联调；真实请求需明确授权。有 P1–P3 既有证据，不重复已通过的同版实验，不以报告代替执行。P2/P3 当前已记录的局部原生证据不提升全平台阶段。
- **S3**：同设备 LatestNews Electron 对照，macOS 优先、Windows/Linux 独立构建/原生验收；保留既有性能候选预算，不把编译/离屏测试当作真机。失败按回退规则裁决。
- **S4**：iOS/Android Rune host 分别探索与真机门禁；先实现核心阅读与本地恢复，不承诺与桌面同功能。保留旧 PWA。
- **S5**：Web/WASM 适配探索，CORS/权限不允许则暂停，不变更原服务器。单平台未通过保留未验证状态，不声称发布，更不绕过对应门禁。
- **S6-A 产品功能等价**：先建立 LP-01–06/08 的承诺平台能力矩阵，补齐 LatestNews 阅读/收藏/以后读/已读/隐藏、历史、设置、导出等缺口；按已有服务端契约完成 Insights → 已登记事件的闭环及健康诊断，contract fixture → API worker → reducer → Rune 单独 PR。不得自行注册事件、创建新服务。S6-B：有权使用的来源、研究主题/解释排序/剪藏等候选按 R0–R6 独立 ADR 和对照实验，证明实际收益才继续。S6-C：同步或旧数据迁移、加密/Keychain、升级、发布/回滚按独立 ADR 和用户批准；不默认切换或停用旧客户端。适用软件、平台、UI、许可、发布门禁全部通过后方可申请正式替代。

无新增运行时实现授权；不改变当前任务顺序，不提前执行 S6 或真实网络。文档 PR 仅检查链接、一致性与范围，不当成运行时 PASS。运行时代码 PR 继续既有 CI、严格审查及变基合并规则。


当前仍处于 S2。S1 阶段验收已通过，原项目继续运行。S2 整体验收尚未通过。

阅读状态跨进程恢复研究与 S2-P1–P3 子切片见 [独立 Outbox ADR](04-reading-state-durable-outbox-adr.md)。独立研究的 480/480 场景和仓库研究回放的 48/48 场景没有验证产品代码。维护者已于 2026-12-24 批准 S2-P0 默认值。S2-P1 本地存储适配已在候选提交 `c513481640263dbf1a500725f86dbc8dd4afd855` 通过软件验收，详见 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md)。S2-P2 Rune Worker 的本地软件验收结果见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。本次新增的专用 crawler worker 只服务合成来源采集，不实现 Outbox。S2-P3 的 macOS 本地软件验收见 [跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。P2 的 macOS 原生保存、Cmd+Q 和重开已复核。完整平台矩阵、实际 Force Quit 和发布验收仍待执行。S2 整体验收仍未通过。

以下验收计数记录于 `707f31b`（当时的运行时代码基线，远端 `origin/main` 已同步），属于该候选的历史结果。该基线的软件计数为 API `77/77`、contract `61/61`、core `45/45`、storage `61/61`、crawler `81/81`、crawler-transport `12/12`、desktop `169/169`。`b040577` 已完成 SourceBatch builder→FixtureTransport→request-aware decoder 本地闭环；`25a5fad` 已完成 SourceItems `latest=true` GET 本地闭环；`a898223` 已完成 SourceBatch/SourceItems raw `limit=101` clamp round-trip；`c54754e` 已完成 SourceItems degraded/error round-trip，保留结构化诊断并拒绝错误的 limit echo；`650ecb5` 将 Article detail 及 reading action 从 `ui_components.rs` 拆到 `ui_detail_components.rs`；`98f819a` 将响应式几何类型、阈值和计算移到 `ui_geometry.rs`；`c84e220` 将侧栏、来源列表、工作区导航、全局搜索和远程 opt-in 控件移到 `ui_sidebar.rs`；`c5c76d0` 和 `9b9f935` 让窄 Feed 宽度下的 toolbar 与 hero 内容自动堆叠；`8b2c156` 新增 `crawler-opt-in-fixture`，把合成 SourceRegistry approved+explicit opt-in 边界接入 Rune Feed；`707f31b` 让 synthetic fixture 的 approved/explicit opt-in 状态在侧栏正文可见。默认来源目录仍保持 Reviewed/approval required。这些结果只使用本地合成 fixture、headless 软件检查或本地质量门禁，不代表真实服务、release/native 验收或 S2 整体完成。当前 UI-015 软件基线为三栏参考布局代码 `2ecd9bc`，旧 `b37b056` 与 manifest SHA `f481d4ffbe2dac8234de8dccf3626e48c98b5842449a6f6fcd52efd94118e36e` 保留为历史 golden 证据；新基线不包含真实窗口、字体回退、IME、VoiceOver、Retina、GPU 或发布签核。UI-038 当前候选仍保持 `NOT_RUN`，因为缺少 release SHA、仓库 baseline 和原生检查。

最新真实服务复核指针已追加到 [`docs/remote-multi-source-selector-since-limit1-audit-2026-12-22.md`](remote-multi-source-selector-since-limit1-audit-2026-12-22.md)。该报告覆盖两个显式来源与 selector、since、latest=false、limit=1 的低负载请求。

最新真实服务 since 归一化报告为 [`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md)。raw `since=2023-11-14T00:00:00+08:00` 已由 builder 归一化为 wire/echo `1699891200000` UTC 毫秒，SourceBatch HTTP200、request-aware decode PASS。前序日期-only 报告见 [`docs/remote-since-date-normalization-audit-2026-12-22.md`](remote-since-date-normalization-audit-2026-12-22.md)，秒级报告见 [`docs/remote-since-seconds-normalization-audit-2026-12-22.md`](remote-since-seconds-normalization-audit-2026-12-22.md)。

最新完整 TS/Rust 差分套件报告为 [`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md)。固定 LatestNews revision 的完整 Vitest 套件已通过 `147` 个文件、`1288` 个测试；此前“完整上游测试未执行”的证据缺口已关闭。

## 当前质量门禁恢复（2026-12-23）

同步 `efebfc3` 后，格式、workspace、desktop 和 Python 软件门禁已在当前响应式候选 `9b9f935` 上通过。合成 crawler opt-in UI fixture 已在 `8b2c156` 接入，可见状态文案在 `707f31b` 完成。证据见 [U2 桌面质量门禁恢复候选](ui/48-u2-desktop-gate-recovery.md)、[U2 侧栏职责拆分记录](ui/49-u2-sidebar-component-split.md)、[U2 响应式 UI 打磨记录](ui/50-u2-responsive-ui-polish.md) 和 [U2 合成 crawler opt-in UI fixture](ui/51-u2-crawler-optin-fixture.md)。本地结果包括 desktop `169/169`、visual `31/31`、workspace tests、strict Clippy、Rust fmt、token audit、16 个 headless captures 和 `crawler-opt-in-fixture` 直接 headless 检查。GitHub macOS capability probe、完整 UI baseline workflow、真实窗口和原生检查仍需独立执行，不能据此提升 S2 或 U2 状态。

## SourceRegistry 到 Rune UI 的合成 opt-in 边界（2026-12-23）

提交 `d11cc94` 已绑定参考样式整体重构，远端 `origin/main` 已同步。详细规则见 [U2 参考样式打磨记录](ui/52-u2-reference-style-polish.md)。该提交包含 `33px` 应用级 chrome、简化 Feed toolbar、`detail-bookmark`、`detail-open-article`、`article-preview` 和 `Design principles` 文章预览，以及扁平化资讯行。desktop `172/172`、workspace、strict Clippy、Rust fmt、visual `31/31` 和 token audit 已通过。该证据仍不能替代真实窗口和原生验收。

Discover 软件切片已在 `bb9b580` 完成，视觉回归修正绑定 `d2f6d61` 和 `13a333d`。该切片新增 SVG 对齐的 Discover 工作区，复用六条离线 crawler fixture 文章，保留来源筛选、搜索、选择、详情和阅读状态行为，不创建真实网络任务。该历史候选的软件证据为 desktop `175/175`、visual `32/32`、workspace tests、strict Clippy、Rust fmt、token audit 和 U3 headless `50` captures。U3 manifest SHA-256 为 `5f8dfbfbf63d12c09cfa0160d823fd97094bcaeec3ad1a623adda01e2c1ecd9a`，其 provenance.app_commit 是 `13a333d`，输出位于 `/tmp/siftivra-u3-discover-1798036808`。真实窗口、真实远端请求、逐端点授权和原生平台验收仍未执行。

最新 UI 参考样式对齐已在 `1a95f06` 完成。应用级 chrome 调整为 `64px`，侧栏按窗口宽度的 `20.8%` 计算，字号层级覆盖品牌、导航、Today 标题、Feed 行元数据/标题/副标题和 Article 详情。Feed 行新增按来源族映射的副标题，Article 预览新增两段正文和章节层级。该提交既有记录的 desktop 测试为 `176/176`，visual Python 测试为 `32/32`，workspace、strict Clippy、Rust fmt、token audit 均通过。`/tmp/siftivra-latest-reference-1798037657/` 目前包含 `refreshed-1920x1080.png` 和 `selected-1920x1080.png` 及对应结构树，均为 `1920×1080` headless 证据；目录没有 manifest，无法将这组图像绑定至候选 SHA。完整 U5/U6 原生窗口矩阵、字体回退、IME、VoiceOver、真实远端请求和发布验收仍未执行。

## 2026-12-23 本地验收进展

S2 测试候选 `07810c7222c142c6c82dc4dae9482014f2a06e44` 在 Rust `1.100.1`、macOS `27.2.1` ARM64 上通过根工作区 fmt、strict Clippy、build、串行 tests，以及 desktop fmt、check、strict Clippy、build、串行 tests。API 为 `78/78`，其中 `source_roundtrip` `9/9`；desktop 为 `176/176`，其中 `remote_feed_tests` `9/9`。visual `32/32` 和 token audit 通过。loopback HTTP 回归收到两次 `503` 后，通过第三次显式刷新恢复；三次实际 POST body 相同，sources、limit 和 `latest`/selector 缺省值符合请求。两次失败期间保留旧 Feed 与诊断，成功后才替换 Feed 并清除错误。另一项多显式来源、selector 和带时区 `since` 回归拒绝错误 echo。该记录只覆盖本地 fixture，不代表真实服务兼容或 S2 整体验收。

UI 窗口控件修复候选为 `d144cce45f8af971640a43e6a4c3139abeffb3ef`，PR `#6` 已开且未合并。该候选移除应用自绘的三点，并复核 macOS 原生控件仍在辅助功能树中可见。macOS 真实窗口的浅色和深色模式各核验一次；浅色/深色与 `1920×1080`/`960×640` 组合的 headless 检查为 `4/4`。这些结果记录该候选的窗口行为，不提升 U5/U6 阶段验收状态。

该候选的完整 U3 `50` 张 headless 采集在第 `15` 张中止。`Discover` 深色 `960×640` 场景中的 `rust-blog-inside-rust` 来源文字超出父节点测量范围 `6.4pt`。失败 manifest SHA-256 为 `e3bbaf0319377b12069df8d3360e58286eca2b74bc2b8cb963c3ac8d6a8c91e3`，中止前完成 `14` 张。该问题也在 UI 修复前 `1a95f06` 的隔离可执行文件中复现。后续来源筛选切片将处理文字溢出；当前 U3 整组采集没有通过记录。

提交 `8b2c156` 新增 `crawler-opt-in-fixture` 场景，`707f31b` 让 synthetic approved/explicit opt-in 文案显示在侧栏卡片正文。场景在内存中依次执行 `Candidate → Reviewed → Approved → opt_in → endpoint_for_schedule`，然后加载已有的全来源合成 fixture 进入 Feed。场景不创建 transport、不打开网络，也不改变默认 `refreshed` 场景的 `Reviewed · approval required · metadata-only` 状态。

本地桌面回归为 `169/169`。直接 headless 检查使用 `1280×820`，viewport 正确、`warnings=[]`、`remote-status` 存在，标签包含 `Synthetic fixture`、`approved` 和 `explicit opt-in`。该场景验证 SourceRegistry 到 Rune UI 的软件桥接，真实 rights approval、真实来源请求和生产配额仍待独立验收。详细记录见 [U2 合成 crawler opt-in UI fixture](ui/51-u2-crawler-optin-fixture.md)。

2026-12-24 栏头和状态诊断切片已在 `5d813bb77f6aedf1104f47c0e939e1d142247937` 完成并推送。三栏栏头高度与顶边一致，宽窗侧栏收窄，长状态诊断在面板内换行。desktop 测试 `189/189`、视觉 Python 测试 `53/53`、U3 `50/50`、混合语言 `4/4` 和 U4 detail `4/4` 均通过。macOS 宽窗实机使用本地 mock 检查 Feed 保留、收藏状态和主题切换。详情见 [栏头对齐与状态诊断换行验收](ui/53-sidebar-theme-and-reader-layout.md)。S2、U5、U6 仍未完成。

## UI 产品级重构序列（2026-12-23）

用户已同意保留 Rune、建立 Siftivra UI Kit 和 Design Tokens，并新增独立 U0–U6 UI 研发序列。唯一详细规范见 [UI 重构开发与测试验收规范 V1.0](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/ui/development-and-acceptance-v1.md)，配套 [40 项机器可读验收用例矩阵](ui/acceptance-matrix-v1.json)。

- U0 技术能力验证 → U1 高保真设计批准 → U2 Design System / UI Kit → U3 资讯工作台 → U4 阅读、搜索与信息发现 → U5 平台与可访问性 → U6 产品级发布验收。每个切片独立 PR；先取得可核验证据再进入下一门禁。
- U2 软件增量已完成五个独立切片：UI-010 在 `6c5f95c` 通过主题切换回归（`theme_tests` `1/1`，desktop `161/161`）；UI-011 在 `b9652bc` 通过源码 token audit（34 个非注册表 Rust 文件、直接 Python 回归和负样本）；UI-012 在 `9ba80ed` 通过 Button/IconButton 状态回归（`ui_kit` `6/6`、离线 tree validator PASS，desktop `161/161`）；UI-013 在 `863c640` 通过输入框键盘和 Unicode 边界回归（3 个定向测试，desktop `161/161`）；UI-015 在 `b37b056` 的 14 个产品 headless captures 获得用户软件视觉基线批准。`ui-gallery` 窄窗口溢出已由 `5816c07` 修复，证据见 [U2 gallery 响应式证据](ui/32-u2-gallery-responsive.md)。UI-014 对当前批准产品范围 `NOT_APPLICABLE`；如果未来新增菜单或对话框路径，再重新打开该用例。上述结果只表示软件 PASS；System/native theme 监听、native focus、IME、VoiceOver、Retina、真实窗口和发布验收仍未完成，U2 整体未完成。
- 新的三栏参考布局记录见 [U2 参考布局候选记录](ui/43-u2-reference-layout-candidate.md)，详细规则见 [U2 参考布局详细设计规范](ui/44-u2-reference-layout-spec.md)，代码绑定提交 `2ecd9bc`。用户已批准该布局作为新的 UI-015 软件视觉基线，旧 golden 保留历史追溯，软件证据覆盖 `1920×1080`/`960×640` headless PNG/tree、desktop `166/166` 和严格 Clippy。`c5c76d0`、`9b9f935` 又补齐了 `1280×820`、`960×640` 和 `720×480` 的窄 Feed 响应式堆叠规则，16 个 headless captures 全部通过，manifest SHA-256 为 `b720c773f773393d3d936b1c8a3e4d039fd32d0fe39454f66eca4e9bbcfac6ba`。
- U0.1 离线基线采集已完成：结果见 [U0.1 UI 离线基线证据](ui/00-baseline.md)，UI-001 至 UI-004 均为 PASS；该切片未升级 Rune、重构业务或新增真实来源请求。U0.2 的软件子范围已经取得独立证据：Rune 固定版本与候选父提交的离线 A/B、核心虚拟列表边界和现有 headless 结构分别记录在 [Rune 能力核对](ui/01-rune-capability.md)、[虚拟列表能力实验](ui/02-virtual-list-capability.md) 和 [Rune A/B 记录](ui/04-rune-ab-capability.md)。原生字体、IME、焦点和 Retina 证据仍为 `NOT_RUN/DEFERRED`，按当前软件优先范围不阻塞后续软件切片。U0.3 软件 CI/结构门禁配置已完成，本地证据见 [U0.3 软件 CI 与结构门禁记录](ui/05-u03-ci-evidence.md)；远端 Actions 运行未轮询。U1.1 独立原型已实现并通过构建、Sites 和真实浏览器软件检查，证据见 [U1.1 Siftivra 高保真原型记录](ui/06-u1-prototype.md)；用户已于 2026-12-23 批准原型视觉方向，UI-008 为 PASS。U2.1 语义 token、U2.2 最小 adapter、U2.3 离线 gallery、显式 Dark/Light 软件切换、组件 pressed/loading 状态和 synthetic gallery callback 边界已取得证据，分别见 [U2.1/U2.2 UI Kit 适配切片记录](ui/09-u2-adapter-evidence.md)、[U2.3 离线组件 Gallery 记录](ui/10-u2-gallery.md)、[U2.1 桌面主题切换证据](ui/11-u2-theme-evidence.md) 和 [U2.2 组件状态增强记录](ui/12-u2-component-states.md)。`rune-kit` adapter 决策、token 对比度审计和修正见 [U2 Rune UI adapter 决策](ui/13-u2-adapter-decision.md) 与 [U2 语义 token 对比度审计](ui/14-u2-contrast-audit.md)，相关提交为 `4fd0684`、`f46c2de`、`bac24a5`。UI-009 候选 token 对比度子项已通过；Rune Kit 真实依赖、真实 hover/press/native focus、组件交互 golden、系统主题监听和原生状态仍未验收。U2 整体未完成。
- U0.2 软件切片事实：UI-005 在 app SHA `bce2526` 获得软件 PASS，当前 A/B 证据见 [UI-005 Rune A/B 当前应用软件证据](ui/35-u0-rune-ab-current.md)；UI-006 在 app SHA `c0d1825` 获得软件 PASS，core `virtual_feed_u02` 为 `2/2`，desktop `feed_` 回归为 `25/25`，10k 有界渲染回归为 `1/1`。Rune 原生挂载、动态行高、真实 `scroll_into_view`、性能、字体、IME、Retina、VoiceOver 和 golden 均未执行；UI-005 仅表示软件 PASS，UI-007 对当前产品范围为 `NOT_APPLICABLE`，U0.2 与 U0 整体未完成。
- U3.1 Refresh 控件语义已完成软件验收：`68ac4bb` 实现 Feed 的本地刷新，并将 ReadingList/Hidden 的不可用 Refresh 明确标记为 disabled、不可聚焦且不绑定空回调；History 保留显式远程查询。四个 workspace 场景、结构树角色/标签/焦点属性和 desktop `130/130` 测试结果见 [U3.1 Refresh 控件语义](ui/15-u3-refresh-semantics.md)，矩阵 UI-022 已记录为 PASS。该切片未执行真实原生窗口交互或真实远程请求。
- U3.2 ArticleRow 语义已实现：`40670df` 保留 `item-{article_id}` 稳定 key 和固定行高，并将标题、来源、发布时间、阅读状态和选中状态纳入可访问标签；定向测试为 `2/2`，证据见 [U3.2 ArticleRow 语义与稳定锚点记录](ui/16-u3-article-row.md)。U3.3 响应式与键盘软件边界已实现：`3a6d78c` 增加响应式几何辅助、四 workspace 及 Dark/Light 边界和选择/清除键盘回归，desktop 测试记录为 `135/135`，证据见 [U3.3 响应式与键盘软件证据](ui/16-u3-responsive-keyboard.md)。workspace clippy 和 workspace 全量测试由主会话在整合后复核。
- U3.2/U3.3 的后续软件回归已分别记录键盘完整边界和混合语言/长文本边界，证据见 [U3 键盘选择矩阵软件证据](ui/17-u3-keyboard-matrix.md) 与 [U3.3 混合语言与长文本软件回归](ui/17-u3-mixed-language.md)。这些记录只证明状态机和字符串边界，不证明原生焦点、字体回退、IME 或像素结果。
- U3 headless 软件矩阵最终在 clean HEAD `3f9e04c` 执行 `40/40`：Feed、History、ReadingList、Hidden，Dark/Light，`1920×1080`、`1200×820`、`1199×820`、`1200×819`、`960×640`，所有结构树 `warnings=[]`，PNG/tree 几何、四工作区导航和关键动作语义检查通过。manifest SHA-256 为 `60c73198eb6e1b06ad0989dcf031f6ffaae364fdcbb48763a3b88948d32b25ca`，证据见 [U3 headless 工作区矩阵证据](ui/17-u3-headless-matrix.md)。UI-016 和 UI-020 已写入机器矩阵并标记为软件 `PASS`；真实窗口和原生门禁仍未完成。
- UI-017 键盘选择软件验收已在 `95c7c7ee3e07c661d81d41a29665002008d06036` 完成：桌面测试 `141/141`，覆盖边界、空结果、安全 Enter 和 `feed-items` 滚动锚点，证据见 [U3 键盘选择矩阵软件证据](ui/17-u3-keyboard-matrix.md) 与 [U3 键盘滚动锚点软件证据](ui/18-u3-keyboard-scroll-anchor.md)，机器矩阵已标记为 `PASS`。
- UI-021 混合语言软件验收已在 2eb7692 完成：mixed-language scene 通过 Dark/Light、1920×1080/960×640 共 4/4 headless captures，ArticleRow/detail labels 保留英文、中文、日文、emoji 和长文本，源侧栏与摘要使用有界显示文本；证据见 [U3 混合语言与长文本 headless 软件证据](ui/20-u3-mixed-language-headless.md)，机器矩阵已标记为 PASS。
- UI-018/UI-019 软件验收已分别在 `c6a51ac` 和 `6711dc9` 完成：阅读状态作用域、过滤与滚动锚点回归均绑定 desktop `155/155`，证据见 [U3 阅读状态和作用域软件证据](ui/26-u3-reading-state-scope.md) 和 [U3 过滤与滚动锚点软件证据](ui/27-u3-filter-scroll-anchor.md)。
- 上述切片只提供软件层证据；字体 fallback、字形存在、中文 IME、真实原生窗口交互和真实窗口截图仍未执行。UI-016、UI-017、UI-018、UI-019、UI-020 与 UI-021 仅表示软件验收通过，U3 整体仍未完成。
- U4.1 ArticleDetail 与 ReadingToolbar 软件验收已在 `f00e33c` 完成：Save/Read/Hide 状态工具栏、safe detail link 和 4/4 headless captures 已通过，证据见 [U4.1 ArticleDetail 与 ReadingToolbar headless 软件证据](ui/22-u4-detail-headless.md)，UI-023 已标记软件 `PASS`。
- U4.1 仍不包含真实窗口点击、真实外链打开、VoiceOver、IME 或原生焦点；U4 整体仍未完成。
- U4.2 状态区分软件切片已补充：桌面测试 `165/165` 覆盖离线默认、本地刷新、Loading、Partial/Error、Stale、旧 Feed 保留和合法空结果，证据见 [U4 状态区分软件证据](ui/21-u4-state-visibility.md)。UI-025 已完成软件验收，`stale-fixture` 保留缓存文章并显示 `Stale cache · refresh recommended`，不把 stale 标记为 `RemoteRefreshed`。真实服务 freshness 时钟、缓存响应头、乱序响应、取消、持久化和原生状态边界仍未完成，U4 整体仍未通过。
- U4.2 显式远程授权软件验收已完成：提交 `4a7afbe` 的桌面全量回归为 `155/155`，`remote_transport_tests` 定向为 `6/6`，覆盖默认离线、显式 Discover/Connect、请求计数、取消和 fencing、workspace 切换以及非法 endpoint 在 transport 前失败；证据见 [U4 显式远程授权软件证据](ui/23-u4-remote-optin.md)。测试只连接本地临时 fixture，不代表真实服务、TLS、DNS、生产配额、真实窗口或原生辅助技术验收；U4 整体仍未完成。
- History 取消、乱序和事件分页软件证据已补充：定向 `history_tests` 为 `18/18`，覆盖旧结果 fencing、workspace 取消、无 `eventId`、错误页和合法空页 cursor 推进，证据见 [U4 History 取消、乱序和事件分页软件证据](ui/23-u4-history-boundaries.md) 与 [U4 History 矩阵软件证据](ui/24-u4-history-matrix.md)。UI-026/UI-028 已绑定当前软件候选并标记为 `PASS`；UI-027 现已绑定 `a377881d34108219d86beb27827c3ecaf85e31fa`、桌面测试 `146/146` 和 [U4 持久化和失败恢复软件矩阵证据](ui/25-u4-persistence-matrix.md)，标记为软件 `PASS`。真实服务、TLS/DNS、生产网络、真实 profile、断电、kernel panic、跨设备恢复、原生状态和 U4 整体门禁仍未完成。
- 既有 UI 第一阶段软件验收记录仍有效；本序列升级的是产品视觉、交互和发行质量。保留 S2 当前未完成状态及现有 crawler 授权/联调顺序；不追溯阻塞已有软件层 S2 门槛，不修改 LatestNews 契约、存储或上游。U0.1 的状态只覆盖已记录的离线证据；其余未执行用例按矩阵记录，不能将 U0.1 视为 U0 或 UI 发布完成。
- U6 发布准备的软件边界见 [UI-039 发布、回滚与许可软件边界](ui/37-u6-release-license-boundary.md)。当前仓库只有质量、Rune 探针和离线 UI 证据工作流，没有已追踪的发行包、签名或安装回滚脚本；因此 UI-039 继续保持 `NOT_RUN`，不能用 Cargo metadata、编译结果或 headless 截图替代发行验收。
- UI-038 的软件复核工具见 [U6 UI-038 视觉 manifest 软件复核工具](ui/38-u6-visual-manifest-validator.md)。当前候选 `a898223` 的 14 个 product captures 已通过结构检查，与原临时基线的像素差分为 `0`；该证据仍未取得人工视觉批准、仓库内 baseline 纳入、release SHA 或原生窗口检查，因此 UI-038 继续保持 `NOT_RUN`。
- UI-037 的软件稳定性边界见 [U6 UI-037 稳定性与退出回收软件边界](ui/39-u6-stability-software-boundary.md)。远程取消/fencing、History/Reading worker 停止、代际切换和重开回归已通过；30 分钟/2 小时 release 长测、进程残留观察、睡眠恢复和原生生命周期仍未执行，因此 UI-037 继续保持 `NOT_RUN`。
- UI-036 的性能软件边界见 [U6 UI-036 性能软件边界](ui/40-u6-performance-software-boundary.md)。虚拟列表和响应式布局的合成回归已通过，但没有 release `input → present`、真实帧时间、资源采样或可比基线，因此 UI-036 继续保持 `NOT_RUN`。
- UI-036 软件探针见 [U6 UI-036 软件性能探针](ui/41-u6-performance-probe.md)。探针固定 3000/10000 行并输出 128 次原始几何样本；它不启动 Rune、不测显示帧，因此只作为软件准备证据，UI-036 继续保持 `NOT_RUN`。
- UI-039 release 构建预检见 [U6 UI-039 release 构建软件预检](ui/42-u6-release-build-preflight.md)。当前 macOS arm64 release binary 已在锁定 Rust、Rune 和 Cargo.lock 下构建成功，并完成依赖许可证元数据检查；安装、签名、notarization、回滚和发行批准仍未执行，因此 UI-039 继续保持 `NOT_RUN`。

## 当前主线顺序（2026-12-22）

用户已确定按以下顺序推进：

1. **先完成桌面 UI**：`3fc516a` 已补齐工作区选中状态、加载/错误/部分状态提示、长文本换行和响应式 headless 验收；`2651ee3` 进一步为状态提示增加 `role=status` 和完整可访问性 label。UI 第一阶段已完成；后续 UI 只继续补产品界面缺口，不接入新的爬虫数据。
2. **再实现数据源爬虫**：通用 RSS/Atom、Hacker News 官方 API、GitHub 官方 Atom/API 的有界解析器已完成。当前工作树还完成了 policy-only HTTP adapter、最小内存 Source Registry 和独立的 `siftivra-crawler-transport`，用于统一端点、重定向、响应上限、条件请求头、状态分类、rights 状态、显式 endpoint opt-in 和有界 GET。后续只对已完成权限审核的一手来源增加独立 source policy；每个 adapter 都要有权限记录、边界、限速、fixture 和错误回归。
3. **最后做爬虫与 UI 联调**：本地 crawler fixture 已通过 contract/core 和 Feed reducer 进入 Rune UI；真实来源仍需明确 opt-in 的低频只读服务复核，不能把 LatestNews `remote_node` 适配误称为爬虫。

当前 UI 第一阶段已收口，主线进入爬虫开发。单源合成 RSS 已通过独立后台 worker 进入 Feed。该软件切片没有批准任何真实来源，也没有改变默认离线场景。P2 未授权来源不开发；用户 RSS/Atom/OPML 使用预览、确认和显式订阅流程。

### 2026-12-23 代码与计划复审后的优化顺序

1. **开发计划与设计文档收口**：当前基线绑定 `707f31b`。桌面组件拆分、UI-015 三栏视觉基线、UI-025 stale 语义、响应式堆叠规则、合成 opt-in UI 边界和 `169/169` 软件证据必须在计划与设计文档中使用同一提交和计数。
2. **已授权来源低频 opt-in**：合成 `crawler-opt-in-fixture` 已完成软件桥接。真实来源仍只有在逐端点 rights 状态为 `approved`、策略未过期且用户显式 opt-in 后，才执行低频 transport 复核。默认启动继续使用离线 fixture。每个来源先完成权限记录、请求边界、错误回归和数据映射，再进入 UI 联调。
3. **真实服务软件矩阵**：继续补齐 `latest`、selector、`since`、`limit`、partial/error、request echo 和连续失败恢复的低频只读向量。记录请求、响应摘要、解码结果和未覆盖组合，不保存响应正文、Cookie 或 token。
4. **UI 细节补齐**：在已批准三栏基线内继续完善空状态、加载/错误/部分/stale 提示、长文本、来源筛选和阅读操作。每个切片先绑定软件回归和 headless 结构证据，再接入数据源。
5. **桌面职责继续拆分**：`650ecb5` 已将 Article detail 拆到 `ui_detail_components.rs`，`98f819a` 已将响应式几何拆到 `ui_geometry.rs`，`c84e220` 已将侧栏职责拆到 `ui_sidebar.rs`。`c5c76d0` 和 `9b9f935` 增加了窄 Feed 的 toolbar 与 hero 堆叠规则。当前 `ui_components.rs` 为 `433` 行、`ui_detail_components.rs` 为 `230` 行、`ui_layout.rs` 为 `375` 行、`ui_geometry.rs` 为 `73` 行、`ui_sidebar.rs` 为 `186` 行。边界和证据见 [U2 桌面组件职责拆分记录](ui/46-u2-desktop-component-split.md)、[U2 响应式几何拆分记录](ui/47-u2-responsive-geometry-split.md)、[U2 侧栏职责拆分记录](ui/49-u2-sidebar-component-split.md) 与 [U2 响应式 UI 打磨记录](ui/50-u2-responsive-ui-polish.md)。
6. **U6 延后证据**：继续保留 release SHA、原生窗口、真实帧时间、长时间运行、安装回滚和签名证据的 `NOT_RUN` 状态。软件开发不等待硬件或原生窗口证据，但发布结论仍需要各自证据。

### 爬虫阶段增量（2026-12-22）

- RSS/Atom、Hacker News 和 GitHub parser 只保留最小文章元数据，均使用有界输入、规范 URL、去重、顺序保持和 fail-closed 错误处理。GitHub release 与 commit 保持独立 source identity；草稿 release 缺少 `published_at` 时保留未知时间，不使用 `created_at` 冒充发布时间。Hacker News 还增加了官方两步 API 的纯值适配：`topstories.json` 的有序正整数 ID 列表由 `parse_hackernews_story_ids` 解析并记录重复诊断；`HackerNewsEndpoint`/`HackerNewsRequestPlan` 固定 topstories/item URL 并分离 parser identity；已经通过 transport 的 `item/<id>.json` 对象、对象数组或 `null` 响应由 `parse_hackernews_item_responses` 按顺序合并后进入现有 story parser。两者均限制总字节、条目数量和 JSON 深度，不打开 socket、不执行真实请求或配额验收。
- [`docs/crawler-http-adapter.md`](crawler-http-adapter.md) 对应的 policy-only HTTP adapter 已实现并有本地 fixture 回归。它覆盖 HTTPS 公共主机、同主机或显式允许主机重定向、15 秒请求截止元数据、25 MiB 响应上限、`ETag`/`Last-Modified`、`304` 保留、`401/403/404/429/5xx`、timeout/cancel、解析失败和 cursor/最近成功状态不推进。
- [`docs/source-registry.md`](source-registry.md) 对应的最小内存 Source Registry 已实现。`candidate → reviewed → approved` 状态转换、`blocked/revoked` 撤销、review 过期、endpoint active、parser version/host 校验和 source/endpoint 隔离均有合成回归；只有 approved、未过期、active 且显式 opt-in 的 endpoint 才能生成 `CrawlerEndpoint`。持久化 catalog、rights evidence 和真实来源授权仍未实现。
- [`docs/source-catalog.md`](source-catalog.md) 对应的类型化 reviewed source catalog 已实现。它使用 Hacker News、GitHub 和 Rust Blog 的现有 source descriptor 生成稳定 endpoint 元数据，保持 `Reviewed`、`metadata-only`、`approval_required` 和 `schedulable=false`；不创建 `SourceRegistry` endpoint、`CrawlerRuntime` 或网络任务。
- [`docs/crawler-transport.md`](crawler-transport.md) 对应的 `siftivra-crawler-transport` 已实现有界只读 GET、手动重定向、ETag/Last-Modified、Retry-After、25 MiB 响应上限和 cancellation/fencing。transport 本地测试为 12/12；真实 HTTPS/TLS、DNS/IP rebinding 和服务端状态矩阵仍未验收。
- [`docs/crawler-ui-integration.md`](crawler-ui-integration.md) 对应的本地 crawler→contract→core→Rune UI 联调已实现。桌面默认 fixture 使用 RSS 和 Hacker News 合成响应，经过 parser、contract projection、`SourceResponse::validate` 和 Feed reducer 后再进入 UI；`crawler_outcome` 进一步统一 Parsed、empty、304、解析/HTTP/取消/撤销失败的 Feed 保留语义。桌面测试还通过合成 GitHub release 验证 `CrawlerRuntime::start/finish → CrawlerOutcome → outcome_to_feed_result → contract/core FeedItem` 连续边界。坏 XML/JSON、非法 URL、空结果和旧 Feed 保留均有回归。桌面串行测试为 164/164，真实来源 opt-in、真实 HTTPS/TLS/DNS 和原生窗口操作仍未执行。
- `crawler-all-sources` 离线 scene 已补齐全来源软件联调（绑定提交 `223b782`）：Hacker News 两步请求计划与 item 合并、Rust Blog Main/Inside Rust、GitHub release/commit 均通过 Rust parser、contract projection、core reducer 和 Rune State/Feed 映射进入独立场景；6 条合成文章覆盖 5 个 source identity，测试确认 source options 完整、文章 ID 唯一且默认 `refreshed` 场景和 UI-015 golden 不变。该切片不打开网络、不创建 worker；三项来源仍为 `reviewed`，逐端点 rights approval、真实 HTTPS/TLS、真实 source UI opt-in 和生产配额仍未执行。桌面串行测试为 164/164。
- Rust Blog Tag 软件回归已在 `12b49be` 补齐：`RustBlogFeed::Tag("async")` 经过 source policy、规范 URL、contract projection 和 `SourceResponse::validate`，并验证 summary、author、descendants 在 source boundary 清除。crawler 测试为 `81/81`，真实来源请求和 source opt-in 仍未执行。
- 桌面新增只读 `crawler-status` 状态区，显示三项官方来源的 `reviewed · approval required · metadata-only` 状态。它不接受任意 URL、不启动网络、不替代人工批准；真实来源 UI opt-in 仍待后续授权切片。
- [`docs/crawler-scheduler.md`](crawler-scheduler.md) 对应的 `CrawlerScheduler` 已实现纯值调度状态机。它只接受 Source Registry 已批准且显式 opt-in 的端点，限制单端点 in-flight、最小间隔和 stale lease，统一使用 `apply_response` 保留成功状态。crawler tests 已达到 80/80；真实 worker、持久化健康状态和网络调度仍未实现。
- [`docs/crawler-runtime.md`](crawler-runtime.md) 对应的 `CrawlerRuntime` 已把 Source Registry、scheduler 和 native transport 串成一次有界 crawl。运行时在 start/finish 重新核验 registry，transport error、取消、解析失败、304 和撤销后的旧 lease 均保持旧状态不被覆盖；transport runtime tests 已达到 12/12。
- [`docs/source-rights-and-catalog.md`](source-rights-and-catalog.md) 已记录 Hacker News、GitHub 和 Rust Blog 的官方页面只读审核证据。三项来源均保持 `reviewed`，没有伪造为 `approved`；metadata-only 的建议用途、配额、删除和 repository/内容许可边界已写明，真实请求和人工批准仍未完成。
- 当前仍未完成逐端点人工 rights approval 和真实来源 UI 联调。下一步顺序固定为：人工批准或补充授权依据 → 低频只读 transport 复核 → Rune UI 真实 opt-in 验收。
- 本阶段本地验证为 `cargo fmt --all -- --check`、`cargo test -p siftivra-crawler --locked -- --test-threads=1`（80/80，含 Hacker News 两步 API/request plan、typed reviewed source catalog、GitHub source descriptor/page merge 和 Rust Blog source adapter synthetic fixtures）、`cargo test -p siftivra-crawler-transport --locked -- --test-threads=1`（12/12）、`cargo test --workspace --locked -- --test-threads=1`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`（118/118，含 runtime→UI synthetic bridge）和 desktop strict Clippy；真实 Hacker News/GitHub/Rust Blog 请求、配额/服务端故障矩阵、真实 HTTPS/TLS、DNS/IP rebinding、Source Registry 持久化、真实来源 UI 联调未执行。

### Rust 原生数据源适配与桌面联调增量（2026-12-22）

- GitHub 适配使用 `GitHubRepository`、`GitHubEndpointKind` 和 `GitHubPageRequest` 表达仓库、release/commit endpoint 和分页请求。API 页大小限制为 `1..=100`；Atom endpoint 不伪造 API 分页；跨页合并按输入顺序保留、按规范 URL 去重，并拒绝 source identity、parser identity 或总条目上限不匹配。该实现使用 Rust 的类型和 `Result` 边界，没有逐行复制 LatestNews TypeScript。
- Rust Blog 适配使用 `RustBlogFeed::{Main, InsideRust, Tag}` 表达官方 feed。tag slug 只接受受限的小写 ASCII 形式；endpoint 只构造 `blog.rust-lang.org` 的 HTTPS feed；文章 URL 必须保持官方 host，正文、描述、作者和 descendants 在 source boundary 清除。RSS/Atom 输入继续经过有界字节、条目、深度、UTF-16 和规范 URL 检查。
- 桌面 fixture 已使用 `RustBlogFeed::Main`，并增加 GitHub release 的 parser→contract→core→Feed 合成回归。Hacker News fixture 继续使用官方两步 API 的合成响应。数字 Unix 秒/毫秒在桌面显示层使用有界 Rust Gregorian 转换显示为 UTC RFC 3339；非法或超出显示范围的值保留原值，不伪造缺失时间。
- 本地验证结果为 crawler `80/80`、crawler transport `12/12`、desktop `118/118`；workspace tests、workspace strict Clippy、desktop strict Clippy、format check 和 `git diff --check` 通过。真实来源请求、权限批准、显式 source UI opt-in、生产配额、真实 TLS/DNS rebinding 和原生窗口拖动仍未执行。三项来源继续保持 `reviewed`，不能据此创建网络任务或将 S2 标记完成。

### Hacker News 请求计划与运行时到 UI 联调增量（2026-12-22）

- `HackerNewsEndpoint` 和 `HackerNewsRequestPlan` 固定官方 `topstories.json` 与 `item/<positive-id>.json` URL，使用独立的 topstories/item parser identity，限制 `u64` 正整数 ID、请求数量和路径边界，保留输入顺序与重复诊断。请求计划只描述请求，不打开 socket、不重试、不批准来源。
- 桌面测试使用仅测试范围的 `siftivra-crawler-transport` dev-dependency，构造合成 approved+opt-in GitHub release endpoint，执行 `SourceRegistry → CrawlerRuntime::start/finish → CrawlerOutcome → outcome_to_feed_result → contract/core FeedItem`。默认 UI fixture 仍保持离线，不创建真实网络任务。
- 当前本地验证为 crawler `80/80`、crawler transport `12/12`、desktop `118/118`；workspace tests、workspace strict Clippy、desktop strict Clippy、format check 和 `git diff --check` 均通过。真实网络/TLS、逐端点 rights approval、source UI opt-in、生产配额和原生拖动仍未执行，S2 不标记完成。

### Typed reviewed source catalog 增量（2026-12-22）

- `reviewed_source_catalog` 使用现有 source-specific descriptor 生成稳定的来源元数据，覆盖 Hacker News `topstories/item`、GitHub `release/commit` API 与 Atom、Rust Blog `main/inside/tag` endpoint，并保留 parser identity、host、URL 和 endpoint identity。
- 所有目录项保持 `Reviewed`、`metadata-only`、`approval_required=true` 和 `schedulable=false`。目录不会创建 `SourceRegistry` endpoint、`CrawlerRuntime` 或网络任务；逐端点 rights approval 和用户显式 opt-in 仍是后续独立步骤。
- crawler tests 更新为 `80/80`；workspace tests、strict Clippy、fmt 和 `git diff --check` 通过。真实来源请求、TLS/DNS、权限批准和 source UI opt-in 仍未执行。

### 单源 RSS mock 采集到 Feed 映射（2026-12-24）

- `CrawlerRuntime::from_registry_with_getter` 增加只读 GET 注入点。来源仍须通过 `SourceRegistry` 的 approved、未过期、active 和显式 opt-in 检查。注入请求没有原始 URL 参数、方法选择器或凭据。默认 `from_registry` 仍使用原生 `CrawlerTransport`。
- transport 回归使用合成端点验证 `run_once` 请求 URL、请求 ID、条件请求头、响应体上限、失败后旧 batch/cursor/最近成功时间保留，以及未批准来源不会调用 GET。
- 桌面单源回归使用合成 Rust Blog RSS 响应，经过 `CrawlerRuntime::run_once`、RSS parser、现有 contract/core Feed 映射后生成两条 `FeedItem`。本地没有 socket 或真实来源请求。
- crawler transport 测试为 `14/14`，desktop 测试为 `278/278`，desktop runtime 定向测试为 `2/2`。transport strict Clippy、desktop strict Clippy 和 `cargo fmt --all -- --check` 均通过。主会话另行复跑 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 和 `cargo test --workspace --locked -- --test-threads=1`，结果均通过。
- 主会话独立验收环境为 macOS `27.2.1`（BuildVersion `26B131`）、arm64、Rust `1.100.1`。代码提交 `29e8efb0fb3e7835749170884be544208cc5710f` 已推送，且 `origin/main` 读回相同 SHA。
- 该切片不实现 crawler 后台 worker、持久化健康状态或真实来源 opt-in。真实 HTTP/TLS/DNS、来源授权、生产配额和原生窗口联调仍未执行。

### 合成 RSS 后台采集进入 Feed（2026-12-24）

本阶段主线以数据源采集和 Feed 展示为核心闭环。优先完成来源配置与采集、解析和接口响应校验、Feed 映射，以及刷新、合法空结果和失败时保留旧 Feed 的语义。Outbox 和持久化增强等辅助能力继续按各自独立计划推进，不作为本核心闭环的前置条件。本优先级说明不取消其他计划，也不降低既有 S2 或其他验收门槛。

- `crawler-opt-in-fixture` 现在为合成 RSS endpoint 创建 approved+explicit-opt-in `SourceRegistry`，再通过 `CrawlerRuntime::from_registry_with_getter` 注入本地只读 GET。只有这个场景使用注入 getter。默认 `refreshed` 和 `crawler-all-sources` 场景保持原行为。
- `State` 持有独立的 `CrawlerWorker`。一个 worker 线程串行运行 `CrawlerRuntime::run_once`、解析、contract 校验、core Feed 映射和 `FeedItem` 构造。命令与结果通道各有一个槽位。State 最多跟踪三项请求控制。队列满时显示错误并保留现有 Feed。Rune poll 只尝试读取结果，不运行网络或解析，也不 join。
- 合法 RSS 替换 Feed。合法空响应清空 Feed。HTTP 与解析失败保留旧 Feed。取消请求只表达协作取消。测试 mock 不支持中断时，`RefreshGate` 仍会拒绝旧结果。
- `on_quit_cleanup` 在后台清理线程等待 worker 终态，再 join 并完成 Rune token。两秒内未到终态时报告 `Unreaped`，进程级固定容量 supervisor 保留句柄。SessionEnd 不等待 UI。L1 Rune headless 测试实触发 cleanup hook，验证 Reaped 和 Unreaped 两种结果。真实窗口退出仍是 `NOT_RUN`。
- 定向测试中，crawler opt-in worker 为 `6/6`，Rune `App::headless_runtime` 退出清理为 `3/3`。完整回归在 macOS ARM64、Rust `1.100.1` 通过。`cargo fmt --all -- --check`、workspace strict Clippy 和 desktop strict Clippy 均通过。workspace tests 为 `454/454`，desktop tests 为 `285/285`。候选 commit SHA 为 `400ffeffc04891e263dd6b1543b3377640788a2d`。
- 本切片不推进 Outbox、阅读状态跨进程恢复、真实来源授权、来源目录持久化、生产配额、真实 TLS/DNS 或原生窗口验收。

### 合成多来源后台采集进入 Feed（2026-12-24）

- `crawler-all-sources` 使用本地注入 GET，在专用 worker 中依次采集六个合成端点，覆盖五个来源身份。每个端点使用独立请求 ID，全部成功后汇总并只更新一次 Feed。默认 `refreshed` 场景和真实来源目录保持不变。
- 每批最多六个端点。合法空端点不贡献文章，全部为空时清空 Feed。任一端点失败或批次文章 ID 重复时保留旧 Feed。取消会阻止后续端点开始，过期结果由 `RefreshGate` 拒收。
- 候选提交为 `cc5fabc0e68b5f73ae3475436ec834483f70fe24`。macOS ARM64、Rust `1.100.1` 上的多来源定向测试为 `6/6`，workspace 测试为 `454/454`，desktop 测试为 `289/289`。格式、workspace 和 desktop 严格 Clippy 与构建均通过。
- 本次只验证本地合成数据。真实来源授权、HTTP/TLS/DNS、生产配额和原生窗口验收仍未执行。

### Rune UI 第一批 OpenCode 风格重构增量（2026-12-22）

- 公开 OpenCode Rune 只作为交互原则参考。Siftivra 没有复制其源码、测试、素材或品牌；Siftivra 继续使用 AGPL-3.0-only。
- Rune UI 采用来源范围栏、Feed 时间线和详情检查器的三层工作台。来源和工作区选中态改为细边框与选中 label；Feed 行和阅读操作降低整块蓝色填充；hero、命令条和详情表面减少间距与圆角。
- 远端地址、Discover 和 Connect 控件移到侧栏的 `Remote opt-in` 上下文。未选文章时详情检查器显示紧凑空状态。现有筛选、键盘上下选择、Enter 外链、Escape 清除选择、阅读状态、crawler 状态和响应式断点保持不变。
- `1920x1080`、`1280x820`、`960x640`、`720x480` headless viewport 均正确，tree `warnings=[]`，交通灯重叠均为 `0`。desktop tests `118/118`、workspace tests、workspace/desktop strict Clippy、格式和 diff check 通过。
- 原生拖动尺寸、真实来源请求、逐端点 rights approval、source UI opt-in 和生产网络仍未执行。该切片只证明软件渲染和现有离线行为，S2 不标记完成。

### LatestNews 原型视觉对齐增量（2026-12-22）

- 最新 UI 对齐记录见 [`docs/ui-prototype-alignment-2026-12-22.md`](ui-prototype-alignment-2026-12-22.md)。该切片恢复蓝色整块选中态、原型卡片间距和圆角、主区 Scope/Filters 内的显式远程操作、右侧三张信息卡以及紧凑宽度下的纵向 Hero 和 Feed 滚动区。
- 1920x1080、1280x820、960x640、720x480 的 headless tree `warnings` 均为空；真实窗口截图确认未选中和 Down 后选中状态。交通灯覆盖品牌块是原型效果，因此 `--chrome` 日志保留对应提示。
- 刷新后的默认状态继续不选中文章，以保持现有键盘 Down 和 Escape 语义。真实来源请求、手工拖动窗口和逐端点授权仍属于后续或非阻塞边界，S2 不标记完成。

### LatestNews 原型第二轮交互与响应式对齐（2026-12-22）

- Feed 远程地址、`Discover sources` 和 `Connect service` 仅在 Feed 工作区显示。History 仅保留 `history-query`，ReadingList 和 Hidden 不显示 Feed 远程入口。
- History event detail 已统一右栏卡片的宽度、圆角、内边距和表面。Source distribution 标题增加可见数量间距。
- `960x640`、`720x480` 的 compact Feed 最小高度调整为 `700` logical px，避免 Feed 内容与右栏重叠。Feed 和 `history-fixture` headless tree 的 `warnings` 均为空。
- 第三轮几何修复为 compact right rail 设置明确父高度。Feed、ReadingList、Hidden 使用 `520` logical px，History 使用 `660` logical px。`960x640`、`720x480` 的 Feed items 底部为 `772`，right rail 从 `790` 开始，子卡片顺序和父高度均已核验。
- ReadingList 和 Hidden 的 Hero 刷新按钮保留原型层级，按钮不执行 Feed 刷新。该切片不改变默认刷新无选中项的键盘语义。

范围调整（2026-12-21）：正式 account/login、Keychain 生命周期、桌面 app lock/unlock 和本机数据加密不属于当前主线。默认运行路径保持 `SessionOnly`；显式路径使用 plain SQLite。公开 LatestNews article-search 的 `q=rust` 与 `q=rust&source=hackernews` 样本均返回 `event_ids=0`，因此未发送 event GET；这是公开测试数据限制。事件 endpoint 未执行，仅保留为 eventId 出现后的可选后续审查，不作为当前 S2 必需验收；本地 contract/fixture 已完成事件分页验证。后续主线聚焦真实 UI/响应式验收、远端显式 opt-in、worker recovery 和完整服务兼容性。

## 软件层与平台层验收分层（2026-12-21）

2026-12-22 selector-only 远端矩阵最终验收：报告见 [`docs/selector-last-two-recheck-2026-12-22.md`](selector-last-two-recheck-2026-12-22.md)。7 个 column-only、3 个 type-only 和 21 个 column+type 组合全部 HTTP `200`，均通过 `decode_batch_for_request`，并核验来源计数、`partial/errors` 和 `column/type/limit` echo；31/31 行的 selector-only 硬门槛已通过。显式 source 与 selector 混合、`since`、其他 limit 和服务端故障注入仍按计划记录，完整上游套件已在 [`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md) 通过；S2 仍未整体完成。

当前 S2 软件门槛包括 contract/API/core/desktop worker 的确定性测试、local fixture、低频只读服务兼容、plain SQLite 的确定性与隔离故障检查，以及软件 `partial/error`、selector 和 request echo 向量。selector-only `latest=true、limit=1` 的 31 行远端矩阵、显式 source+selector+since 的 `latest=true/false` `limit=20` 组合、单源 source-only+since `latest=false、limit=20`、显式 source+selector+since `latest=false、limit=1`、多显式来源组合、线上 limit clamp、秒级、日期-only 和显式时区 since 归一化以及连续 HTTP 失败后显式刷新成功的桌面回归已完成；固定 revision 的完整 TS/Rust 上游测试套件也已通过。故障注入、真实时钟回拨语义和其他未定义软件向量仍不执行；平台/跨版本/跨设备边界保持非阻塞或未定义记录。

2026-12-22 显式 source、selector 与 since 真实服务验收：报告见 [`docs/remote-source-selector-since-audit-2026-12-22.md`](remote-source-selector-since-audit-2026-12-22.md)。动态选择 `36kr-quick`、`tech`、`realtime`，发送 `sources=[36kr-quick]`、`column=[tech]`、`type=[realtime]`、`latest=true`、`limit=20`、`since=1700000000000`；HTTP `200`，`decode_batch_for_request` PASS，requested/resolved=`23/23`、returned/omitted=`23/0`、items/unfiltered=`159/459`、partial=`true`、errors=`9`，`sourceIds/columns/types/since/limit` echo 全部匹配。该维度已通过；多个显式 source、其他 since、`latest=false`、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 显式 source、selector、since 与 `latest=false` 真实服务验收：报告见 [`docs/remote-latest-false-source-selector-audit-2026-12-22.md`](remote-latest-false-source-selector-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，请求为 `sources=[36kr-quick]`、`column=[tech]`、`type=[realtime]`、`latest=false`、`limit=20`、`since=1700000000000`；HTTP `200`，`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`199/499`、partial=`true`、errors=`1`，`sourceIds/columns/types/since/limit` echo 全部匹配。该 `latest=false` 维度已通过；多个显式 source、其他 since、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 单源 `source-only + since` 真实服务验收：报告见 [`docs/remote-source-only-since-audit-2026-12-22.md`](remote-source-only-since-audit-2026-12-22.md)。动态选择 enabled source `36kr-quick`，业务请求不发送 column/type，使用 `sources=[36kr-quick]`、`latest=false`、`limit=20`、`since=1700000000000`；HTTP `200`，`decode_batch_for_request` PASS，requested/resolved=`1/1`、returned/omitted=`1/0`、items/unfiltered=`20/20`、partial=`false`、errors=`0`，`sourceIds`、空 `columns/types`、`since` 和 `limit` echo 全部匹配。该 source-only+since 维度已通过；多个显式 source、其他 since/limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 显式 source、selector、since 与 `latest=false`/`limit=1` 真实服务验收：报告见 [`docs/remote-source-selector-since-limit1-audit-2026-12-22.md`](remote-source-selector-since-limit1-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，请求为 `sources=[36kr-quick]`、`column=[tech]`、`type=[realtime]`、`latest=false`、`limit=1`、`since=1700000000000`；HTTP `200`，`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/499`、partial=`true`、errors=`1`，`sourceIds/columns/types/since/limit` echo 全部匹配。该低负载 `limit=1` 维度已通过；多个显式 source、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 多显式来源、selector、since 与 `latest=false`/`limit=1` 真实服务验收：报告见 [`docs/remote-multi-source-selector-since-limit1-audit-2026-12-22.md`](remote-multi-source-selector-since-limit1-audit-2026-12-22.md)。选择 `4hou`、`anquanke`，共同使用 `column=china`、`type=hottest`；请求为 `sources=[4hou,anquanke]`、`column=[china]`、`type=[hottest]`、`latest=false`、`limit=1`、`since=1700000000000`。HTTP `200`，`decode_batch_for_request` PASS，requested/resolved=`40/37`、returned/omitted=`37/3`、items/unfiltered=`12/772`、partial=`true`、errors=`2`，所有 source/selector/since/limit echo 匹配。该多显式来源维度已通过；其他 since/limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 远端 `limit` clamp 真实服务验收：报告见 [`docs/remote-limit-clamp-101-audit-2026-12-22.md`](remote-limit-clamp-101-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`、`latest=false` 和 `since=1700000000000`，调用方 raw `limit=101`；builder 生成的 wire body 为 `limit=100`。请求 HTTP `200`，响应 `86825` bytes，`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`249/499`、partial=`true`、errors=`0`，source/selector/since/limit echo 全部匹配且 limit=`100`。线上 limit clamp 维度已通过；其他 since 和故障注入仍未执行，完整上游套件已通过，S2 仍未整体完成。

2026-12-22 秒级 `since` 归一化真实服务验收：报告见 [`docs/remote-since-seconds-normalization-audit-2026-12-22.md`](remote-since-seconds-normalization-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，raw `since=1700000000` 秒；builder wire body 和服务 echo 均为 `1700000000000` 毫秒。请求 `latest=false`、`limit=1` 返回 HTTP `200`、`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/498`、partial=`true`、errors=`2`，source/selector/since/limit echo 正确。该秒级归一化向量已通过；其他日期字符串/未覆盖 since、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 日期-only `since` 归一化真实服务验收：报告见 [`docs/remote-since-date-normalization-audit-2026-12-22.md`](remote-since-date-normalization-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，raw `since=2023-11-14`；builder wire body 和服务 echo 均为 `1699920000000` UTC 毫秒。请求 `latest=false`、`limit=1` 返回 HTTP `200`、`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/498`、partial=`true`、errors=`0`，source/selector/since/limit echo 正确。该日期-only 归一化向量已通过；其他日期/时区字符串、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 显式时区 `since` 归一化真实服务验收：报告见 [`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，raw `since=2023-11-14T00:00:00+08:00`；builder wire body 和服务 echo 均为 `1699891200000` UTC 毫秒。请求 `latest=false`、`limit=1` 返回 HTTP `200`、`decode_batch_for_request` PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/497`、partial=`true`、errors=`1`，source/selector/since/limit echo 正确。该显式时区归一化向量已通过；时钟回拨语义、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-21 软件层 S2 gate 审计（报告见 [`docs/software-s2-gate-audit-2026-12-21.md`](software-s2-gate-audit-2026-12-21.md)）：软件测试、contract/API/core、desktop worker（96/96）、storage（61/61）、local History/event fixture、node/sources 及完整 source batch `limit=1/20` 覆盖通过；selector/latest/partial/error/request echo 全向量及 TS/Rust 100% 覆盖仍为 partial。平台检查为 nonblocking；跨版本/跨设备协议未定义，不猜测实现。当前下一步是补齐软件向量。

2026-12-22 软件层增量：`04a1e41` 收紧 `SourceMetadataItem.home`、`NodeIdentity.homepage`、文章主 URL 和 `mobileUrl` 的 HTTP(S) authority 校验，拒绝缺少主机、userinfo、非法端口、反斜杠和控制字符，并新增 contract 回归；`cargo test -p siftivra-contract --locked` 为 `57/57`。`29592d4` 新增 selector-only `latest=true` 的 request-aware batch 回归，覆盖 partial、omitted source、source-specific error 和错误 selector echo；`cargo test -p siftivra-api --locked --test response_decode` 为 `21/21`，完整 `cargo test -p siftivra-api --locked` 为 `63/63`。`652f5f3` 将验收标准调整为软件优先，明确平台/硬件检查保留风险但不阻塞当前软件层 S2；S2 仍未完成，下一步继续补齐软件 selector/latest/partial/error/request echo 向量。

2026-12-22 API 软件回归增量：`ca9c044` 覆盖 request-aware SourceBatch 的 generic `partial` error。响应的 `errors[]` 可以缺少 `sourceId`，客户端仍保留通用错误诊断；request echo 的 `limit` 不一致继续返回带 request ID 的 `ContractViolation`。API tests 更新为 `64/64`，该切片不改变硬件验收边界，S2 仍未完成。

2026-12-22 Core 软件回归增量：`3e44798` 对齐 LatestNews 的重复 URL 代表选择顺序，按 `sourceId → item.id → title → url` 稳定选择代表，并在合并 `source_ids` 前完成比较，消除同一规范 URL 的输入顺序依赖。新增反转来源输入顺序回归；`cargo test -p siftivra-core --locked` 通过 `28` 个单元测试、`14` 个 feed 测试和 `1` 个代表选择回归，core 严格 Clippy 通过。该切片不改变硬件验收边界，S2 仍未完成。

2026-12-22 Desktop 软件回归增量：`981be67` 让 fixture 和 remote SourceBatch 共用 `source_items_to_feed` 映射；缺少 `pubDate` 时回退到 source `updatedTime`，保留无日期条目，并保持反转输入顺序下的稳定排序。workspace 与 desktop 格式、测试、严格 Clippy 和构建均通过，desktop tests 更新为 `97/97`。该切片不改变硬件验收边界，S2 仍未完成。

2026-12-22 Desktop 日期回退增量：`e984e46` 将 source item 时间映射对齐为 `pubDate → extra.date → source.updatedTime`；合法 `extra.date` 优先于来源更新时间，无效 `extra.date` 回退到 `updatedTime`。新增桌面回归，desktop tests 更新为 `99/99`，workspace 测试和严格 Clippy 通过。该切片不改变硬件验收边界，S2 仍未完成。

2026-12-22 API/contract 错误范围增量：`173c290` 让 request-aware SourceBatch 拒绝带 `sourceId` 且既不属于调用方显式 `sourceIds`、也不属于响应 `filters.sourceIds` 的错误诊断；没有 `sourceId` 的 generic error 继续保留。contract tests 为 `58/58`，API tests 为 `65/65`，严格 Clippy 通过。该切片不改变硬件验收边界，S2 仍未完成。

2026-12-22 selector-only latest 只读审查：`59a3dd6` 记录 `column=tech` 和 `type=realtime` 的 `latest=true, limit=1` 请求。node/sources、selector-only、partial/error 和 request echo 均通过；column+type 首次返回 `503`，受控复核返回 `200`，未判定为稳定服务故障。请求无认证、无写入，正文未保存，event endpoint 按公开 `event_ids=0` 范围跳过。该报告不代表完整服务矩阵或 S2 完成。

2026-12-22 Desktop 错误边界回归：`7478bd1` 验证 `partial=true` 且 `errors[].sourceId` 超出请求和响应来源范围时，桌面 worker 进入 `RemoteError` 并保留旧 Feed；desktop tests 达到 `100/100`。

2026-12-22 Desktop 连续刷新恢复回归：新增 `explicit_remote_retry_after_http_error_replaces_old_feed`，通过本地有界 HTTP fixture 让第一次显式刷新返回 HTTP `503`，验证旧 Feed 保留、`RemoteError` 可见和 receiver 清空；第二次显式刷新返回成功 fixture，验证 `RemoteRefreshed`、新 Feed 替换、旧错误清除、来源列表更新和 receiver 清空。`cargo fmt --all -- --check`、desktop tests `101/101`、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过。该切片不改变真实服务、账户、加密或硬件验收范围。

2026-12-22 History 契约回归：`54604ea` 移除 ArticleSearch/Event response 的缺失 `errors` 默认值，缺失数组在 contract/API 解码层 fail-closed，显式空数组仍合法；contract tests 达到 `59/59`，API tests 达到 `66/66`。

2026-12-22 Source item extra 契约回归：`703be14` 要求非空 `NewsItem.extra` 为 JSON object，拒绝 null、string、array 和 scalar；合法对象继续用于 `extra.date` 处理。contract tests 达到 `60/60`，API tests 达到 `67/67`。

2026-12-22 Source item extra 字段边界回归：`696f684` 对齐已知 `extra` 字段 schema。`hover` 的 UTF-16 长度不超过 8192，`date` 接受有限数字或 trim 后 1–128 字符串，`info` 接受 `false` 或不超过 1024 个 UTF-16 单元的字符串，`diff` 接受有限数字，`icon` 接受 `false`、trim 后非空且不超过 4096 个 UTF-16 单元的字符串或 `url`/`scale` 对象；未知字段继续保留。contract tests 达到 `61/61`，API tests 达到 `68/68`，严格 Clippy 通过。

2026-12-22 API 软件回归增量：`b5921b7` 增加本地 7×3 selector cartesian regression，覆盖所有 column/type 组合、request-aware echo、partial/generic error 和错误 echo fail-closed；`cargo test -p siftivra-api --locked --test response_decode` 通过 `26/26`，API tests 更新为 `69/69`。完整远端矩阵仍未完成，S2 仍未完成。

2026-12-22 TS/Rust 差分审查报告：`c566a7d / docs/ts-rust-diff-audit-2026-12-22.md` 已记录已对齐行为；event limit=30、严格 source/name、未知 extra 字段是有意差异。后续完整套件报告见 [`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md)：固定 revision 的 `pnpm exec vitest -c vitest.config.ts run` 通过 `147` 个文件和 `1288` 个测试，完整上游测试证据已补齐。S2 仍未整体完成。

2026-12-22 selector 有界矩阵只读审查：`31972df` 报告 [`docs/full-selector-matrix-audit-2026-12-22.md`](full-selector-matrix-audit-2026-12-22.md)，覆盖 3 个 column-only、3 个 type-only 和 1 个 column+type 请求；全部 HTTP `200`、request-aware decode PASS，`latest=true, limit=1`，并记录 `partial`、`error` 和 request echo。这是有界矩阵，完整 selector、显式 source/since 和故障注入仍未执行。

2026-12-22 selector 剩余 column 低频只读审查：`0c9ca64` 报告 [`docs/full-selector-remaining-columns-audit-2026-12-22.md`](full-selector-remaining-columns-audit-2026-12-22.md)，动态目录中的 `world`、`tech`、`focus` column-only 请求均为 HTTP `200` 且 request-aware decode PASS；`realtime` 首次和一次复核均为 HTTP `503`，没有 batch contract 或 echo 证据。该报告补齐 7 个动态 column 中的 3 个成功样本，不能代表完整 selector 矩阵或 S2 完成。

2026-12-22 `realtime` selector 受控复核：报告见 [`docs/realtime-selector-recheck-2026-12-22.md`](realtime-selector-recheck-2026-12-22.md)。node/sources 发现通过，目录存在 `realtime` column 但 enabled source 数量为 `0`；`column=realtime, latest=true, limit=1` 首次和一次复核均返回 HTTP `503`，按状态拒绝且未进入 batch 解码。该证据只记录服务可用性缺口，不归因于客户端实现缺陷；无认证、无写入、无 event 请求，S2 仍未完成。

2026-12-22 selector 组合第一批低频只读审查：报告见 [`docs/selector-combo-batch1-audit-2026-12-22.md`](selector-combo-batch1-audit-2026-12-22.md)。`world+hottest` 为 HTTP `200`/PASS，requested/resolved=`38/36`、returned/omitted=`36/2`、items/unfiltered=`36/796`、partial=`true`、errors=`16`、echo=`world`/`hottest`/`1`；`world+normal` 为 `12/12`、`12/0`、`12/292`、partial=`true`、errors=`9`、echo=`world`/`normal`/`1`；`world+realtime` 为 `20/20`、`20/0`、`19/405`、partial=`true`、errors=`16`、echo=`world`/`realtime`/`1`；`tech+hottest` 为 `39/37`、`37/2`、`34/750`、partial=`true`、errors=`31`、echo=`tech`/`hottest`/`1`。四个组合均通过 request-aware decode；服务端 partial/errors 诊断被保留，完整矩阵仍未完成，S2 仍未完成。

2026-12-22 selector 组合第二批低频只读审查：报告见 [`docs/selector-combo-batch2-audit-2026-12-22.md`](selector-combo-batch2-audit-2026-12-22.md)。`tech+normal` 为 HTTP `200`/PASS，requested/resolved=`18/18`、returned/omitted=`18/0`、items/unfiltered=`17/431`、partial=`true`、errors=`4`、echo=`tech`/`normal`/`1`。`tech+realtime`、`finance+hottest`、`finance+normal` 首次和一次复核均为 HTTP `503`，未进入 batch 解码；没有 requested/resolved、计数、partial/errors 或 echo 证据。该服务可用性缺口不归因于客户端实现缺陷，完整矩阵仍未完成，S2 仍未完成。

2026-12-22 selector 组合第三批低频只读审查：报告见 [`docs/selector-combo-batch3-audit-2026-12-22.md`](selector-combo-batch3-audit-2026-12-22.md)。`finance+realtime` 为 HTTP `200`/PASS，requested/resolved=`20/20`、returned/omitted=`20/0`、items/unfiltered=`17/357`、partial=`true`、errors=`6`、echo=`finance`/`realtime`/`1`；`focus+hottest` 为 `34/32`、`32/2`、`30/660`、partial=`true`、errors=`26`、echo=`focus`/`hottest`/`1`；`focus+normal` 为 `8/8`、`8/0`、`8/210`、partial=`true`、errors=`2`、echo=`focus`/`normal`/`1`；`focus+realtime` 为 `14/14`、`14/0`、`11/236`、partial=`true`、errors=`3`、echo=`focus`/`realtime`/`1`。四个组合均通过 request-aware decode；服务端 partial/errors 诊断被保留，完整矩阵仍未完成，S2 仍未完成。

2026-12-22 selector 组合第四批低频只读审查：报告见 [`docs/selector-combo-batch4-audit-2026-12-22.md`](selector-combo-batch4-audit-2026-12-22.md)。`realtime+hottest` 为 HTTP `200`/PASS，requested/resolved=`48/46`、returned/omitted=`46/2`、items/unfiltered=`43/924`、partial=`true`、errors=`25`、echo=`realtime`/`hottest`/`1`；`realtime+realtime` 首次 HTTP `503`，受控复核为 HTTP `200`/PASS，requested/resolved=`14/13`、returned/omitted=`13/1`、items/unfiltered=`13/275`、partial=`true`、errors=`14`、echo=`realtime`/`realtime`/`1`。`realtime+normal` 与 `hottest+hottest` 首次及一次复核均为 HTTP `503`，非 2xx 未进入 batch 解码。受控复核成功按 PASS 记录，其他服务可用性缺口不归因于客户端实现缺陷；完整矩阵仍未完成，S2 仍未完成。

2026-12-22 selector 组合第五批低频只读审查：报告见 [`docs/selector-combo-batch5-audit-2026-12-22.md`](selector-combo-batch5-audit-2026-12-22.md)。`hottest+normal` 为 HTTP `200`/PASS，requested/resolved=`42/40`、returned/omitted=`40/2`、items/unfiltered=`40/899`、partial=`true`、errors=`21`、echo=`hottest`/`normal`/`1`；`hottest+realtime` 为 `48/45`、`45/3`、`43/928`、partial=`true`、errors=`44`、echo=`hottest`/`realtime`/`1`；`china+normal` 为 `33/31`、`31/2`、`29/660`、partial=`true`、errors=`25`、echo=`china`/`normal`/`1`；`china+realtime` 为 `35/33`、`33/2`、`31/683`、partial=`true`、errors=`27`、echo=`china`/`realtime`/`1`。四个组合均通过 request-aware decode；完整 selector-only 31 行已全部执行，但 5 个组合仍只有 HTTP `503`，远端硬门槛未通过，S2 仍未完成。 该批次的 503 状态按执行时点记录；后续低频复核已补齐，最终 31/31 selector-only 远端矩阵已通过。

2026-12-22 selector-only 完整执行汇总：动态目录确认 7 个 column（`china`、`world`、`tech`、`finance`、`focus`、`realtime`、`hottest`）和 3 个 type（`hottest`、`normal`、`realtime`）。最终复核确认 7/7 column-only、3/3 type-only、21/21 column×type，共 31/31 行 `latest=true、limit=1` selector-only 请求均通过 HTTP `200`、request-aware decode 和 selector echo；selector-only 远端硬门槛已通过。显式 source、`since`、其他 limit、故障注入、event endpoint 和平台层检查仍未执行，S2 仍未整体完成。

2026-12-22 selector 失败行最终低频复核：报告见 [`docs/selector-failed-rows-final-recheck-2026-12-22.md`](selector-failed-rows-final-recheck-2026-12-22.md)；后续低频复核报告 [`docs/selector-remaining-503-recheck-2026-12-22.md`](selector-remaining-503-recheck-2026-12-22.md) 和 [`docs/selector-last-two-recheck-2026-12-22.md`](selector-last-two-recheck-2026-12-22.md) 已补齐此前瞬时 503 行。当前 7/7 column-only、3/3 type-only、21/21 column+type 均有成功解码证据，31/31 selector-only 远端硬门槛已通过；S2 仍需完成其他软件维度。

2026-12-21 主线增量：`fafe2b5` 统一 History archive 行字段映射与 History 请求的 `source_id` 校验，使用首字符 ASCII 字母数字、控制/空白字符拒绝和 UTF-16 ≤160 边界，并通过 `cargo test -p siftivra-contract --locked`（54/54）；`86d99a4` 保留远端完整刷新前的来源筛选，来源在新结果中消失时才回退到 `All sources`，新增两条桌面回归测试并通过 desktop 84/84。两项修复均不改变账户、Keychain 或本机加密范围。S2 仍未通过。

2026-12-21 后续主线增量：`118f067` 要求 SourceBatch 在显式 source 与 column/type selector 同发时，`filters.sourceIds` 必须包含每个调用方来源的 returned/omitted 记录，同时保留服务端来源扩展；新增缺失显式来源回归，contract tests 为 55/55。`1313178` 增加同一 query 在不同 `base_url` 下的 History worker save/hydrate 隔离回归，History worker 相关测试为 12/12。两项切片均不改变账户、Keychain 或本机加密范围。S2 仍未通过。

2026-12-21 History 事件主线增量：`c95ce72` 保留 article-search 的 eventId 映射，并在 History 详情中显式加载 registered event 首屏和下一页；`8d7bf9a` 接通 `RemotePayload`、事件状态和离开 History 时的清理。事件分页复用 `ArchiveSession`，校验固定 limit、cursor、identity、去重和旧结果 fencing；事件行只保存在 State 内存，不写入 plain SQLite。新增合成回归覆盖 eventId 映射、首屏、下一页、身份变化、错误、旧结果 fencing 和状态清理，desktop tests 为 91/91。S2 仍未通过。

2026-12-21 UI 与 hydration 主线增量：`87d82bb` 让 named `history` scene 在配置错误时仍进入 History workspace，三档 headless History tree（`1200x820`、`960x640`、`720x480`）均报告交通灯重叠为 0，并显示 History archive 与 history query；`820fcf5` 验证 plain SQLite search snapshot hydration 恢复 article eventId，dynamic event rows 仍不写入数据库；`f96345b` 在窄宽度下将 hero status pills 改为纵向布局；`3017ec9` 进一步堆叠紧凑 History 标题与操作并截断长状态文本，三档 tree 均为 `warnings=[]`、交通灯重叠为 0。desktop tests 保持 91/91，S2 仍未通过。
2026-12-21 离线 History 场景与文本响应式主线增量：`8372771` 注册 `history-fixture` 离线合成场景，预置 article、event、source 和事件详情，供原生窗口和渲染树验收使用；场景不请求网络、不写 SQLite。Feed 标题/元数据和事件详情文本启用按任意位置换行。`cargo fmt --all -- --check`、desktop tests 92/92、desktop strict Clippy、`cargo build --manifest-path apps/desktop/Cargo.toml --locked`、`cargo test --workspace --locked` 和 `cargo clippy --workspace --all-targets --locked -- -D warnings` 均通过；`1200x820`、`960x640`、`720x480` 的 headless tree 均为 `warnings=[]`、交通灯重叠为 0，且保留 `history-query`、`history-event-detail`、`history-event-load`、`history-event-next`。该场景不替代真实 LatestNews 兼容性、真实原生拖动缩放或事件 endpoint 验收，S2 仍未通过。
2026-12-21 原生窗口最小尺寸只读验收（当前 HEAD `7eede76`，运行时代码基线 `8372771`）：使用 `cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene history-fixture --size ...` 启动真实 macOS 窗口。请求 `720x480` 和 `960x640` 均被窗口约束为相同的 CGWindow bounds `864x577`（显示缩放约 `0.9`，对应逻辑 `960x640`），请求 `1200x820` 得到 `1080x739`，证明初始最小尺寸约束生效。`osascript` 返回 `-25211` 辅助访问权限错误；CGEvent 拖动未改变尺寸，黑色 `screencapture` 未作为证据；手工拖动仍未验收。检查结束后已清理进程和临时文件。
2026-12-21 当前 HEAD `5d01072` 的真实窗口拖动复验：使用 `cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene history-fixture --size 1200x820` 启动窗口。CGWindowList 识别 `Siftivra · prototype` bounds `1080x739`（逻辑约 `1200x820`，显示缩放约 `0.9`）。一次 CGEvent 从右下角拖到物理坐标 `1044x582`（低于逻辑 `960x640` 目标）后，窗口 bounds 仍为 `1080x739`，尺寸未改变；System Events 返回窗口数 `0`，辅助访问权限仍不可用。检查结束后使用 Ctrl-C，`pgrep` 未发现 Siftivra/Cargo 残留。初始最小尺寸约束已有证据，手工拖动仍未验收。
2026-12-21 窗口默认尺寸切片：提交 `62e7b2e` 将 `WINDOW_INITIAL_SIZE` 设为 `(1920.0, 1080.0)`，保留 `WINDOW_MIN_SIZE=(960.0,640.0)`；`window_tests` 增加默认尺寸精确断言。`cargo fmt --all -- --check`、desktop tests `96/96`、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过；headless default scene viewport 为 `[1920.0,1080.0]`，`warnings=[]`、交通灯重叠为 `0`。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。
2026-12-21 远端显式 opt-in 只读验收（报告见 [`docs/remote-optin-acceptance-2026-12-21.md`](remote-optin-acceptance-2026-12-21.md)）：在 `SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top` 下运行 `remote` scene，退出码 `0`，viewport `[1920.0,1080.0]`，`warnings=[]`，交通灯重叠 `0`，tree 含 `remote-base-url`、`remote-refresh` 和 `remote-discover`，按钮标签明确为 `explicit opt-in`。`node`、`sources`、选定 `36kr-quick` 的 SourceBatch 和 History `q=rust` 均通过当前 Rust decoder；请求只读、无认证或 Cookie，响应正文未保存。公开样本 `event_ids=0`，event GET 按测试数据限制跳过，不阻塞当前 S2。
2026-12-21 plain SQLite 磁盘故障组合验收（报告见 [`docs/storage-fault-combo-acceptance-2026-12-21.md`](storage-fault-combo-acceptance-2026-12-21.md)）：同一 `64 MiB` 隔离 APFS 镜像中的 plain SQLite 数据库先返回 `ErrorCode::DiskFull`，随后事务写入进程收到 `SIGKILL` signal `9`；重开后 baseline cache/reading 保留，未提交 `sigkill-combo` 行不存在，镜像和 harness 已清理。现有 interrupted write、`SQLITE_FULL` 和 SIGKILL 确定性回归也分别通过。该证据不覆盖 kernel panic、断电、跨版本/跨设备 recovery 或完整主机恢复。
2026-12-21 公开服务兼容性扩展只读审查（报告见 [`docs/service-compatibility-audit-2026-12-21.md`](service-compatibility-audit-2026-12-21.md)）：node、sources、显式 source batch、selector-only batch、source+selector batch 和 History source/since 查询均通过当前 Rust request/response decoder。selector-only 请求为 `partial=true`、`omitted=3`、`errors=2`；source+selector 请求为 `partial=true`、`omitted=3`、`errors=21`，远端来源扩展被正确接受。请求未认证、未写入且未保存正文；完整来源矩阵、全部 selector、服务端故障注入、真实点击和 event endpoint 未执行。
2026-12-21 8-source batch 只读采样（报告见 [source-matrix-sample-2026-12-21.md](source-matrix-sample-2026-12-21.md)）：node/sources PASS，8 个 source 的 request-aware batch PASS，requested/resolved=8/7、items/unfiltered=115/145、partial=true、omitted=1、errors=1；无认证/写入/正文保存，harness 已清理；完整来源矩阵未执行。
2026-12-21 完整来源目录低负载只读审查（报告见 [full-source-matrix-audit-2026-12-21.md](full-source-matrix-audit-2026-12-21.md)）：使用已验证目录的 56 个 enabled source，单次 SourceBatch `limit=1` 返回 HTTP `200`，request-aware decoder PASS，requested/resolved=`56/53`、returned/omitted=`53/3`、items/unfiltered=`53/1154`、`partial=true`、`errors=4`。请求无认证、无写入、正文只在内存处理，harness 已清理；该低负载检查不覆盖所有 selector、故障注入或事件 endpoint。
2026-12-21 全来源内容低负载只读审查（报告见 [full-source-content-limit20-2026-12-21.md](full-source-content-limit20-2026-12-21.md)）：56 个 enabled source、单次 SourceBatch limit=20 返回 HTTP 200，request-aware decoder PASS，requested/resolved=56/53、returned/omitted=53/3、items/unfiltered=925/1144、partial=true、errors=3、filters sourceIds=56、limit=20、状态 Cache=41/StaleCache=12；无认证/写入/正文保存，harness 已清理；未执行 selector/latest/event/故障注入/窗口点击。
2026-12-21 latest/selector 低频只读审查（报告见 [live-latest-selector-audit-2026-12-21.md](live-latest-selector-audit-2026-12-21.md)）：显式 source `latest=true`、`limit=1` 返回 requested/resolved=`1/1`、items/unfiltered=`0/0`、`partial=false`、`errors=0`；source+selector `latest=true`、`limit=1` 返回 requested/resolved=`23/23`、items/unfiltered=`19/427`、`partial=true`、`errors=4`，request echo PASS；无认证、无写入、正文未保存；event/UI 未执行。
2026-12-21 恢复边界审计（报告见 [recovery-boundary-audit-2026-12-21.md](recovery-boundary-audit-2026-12-21.md)）：storage tests `61/61` 通过，仓库声明的 schema v1→v2、legacy export v1→v2、回滚、encrypted restore 和 unsupported version 边界通过。外部旧版/跨版本未执行，因为没有可追溯旧格式、样本和迁移协议；跨设备未执行，因为没有 key wrapping、身份绑定、冲突处理和 recovery protocol；kernel panic、断电和完整主机恢复未执行。后续需要独立 ADR 和明确协议输入，不能新增猜测性迁移代码。
2026-12-21 LatestNews TS/Rust 差分扩展审计（报告见 [`docs/ts-rust-diff-audit-2026-12-21.md`](ts-rust-diff-audit-2026-12-21.md)）：固定 revision 的既有 6 个文件、64 个测试，以及新增 11 个 source/history/API/event/url 文件、45 个测试全部通过；contract `55/55`、API `61/61` 通过。未发现行为明确、影响单一且适合当前主线的安全差异；完整测试套件和全部服务向量仍未执行。
2026-12-21 真实服务事件只读审查（当前 HEAD `7eede76`，运行时代码基线 `8372771`）：环境为 macOS arm64、Rust `1.100.1`。临时 harness 复用 `UreqTransport`/`decode_article_search`，只请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`；HTTP `200`、响应 `7928` bytes、decoder PASS、`16` items、`event_ids=0`。请求未携带认证头或 Cookie，未发事件 GET、写入、`maintenance`、`refresh`、`force` 或 `clearCache`；响应只在内存中解析，harness 已清理。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。S2 仍未通过。
2026-12-21 plain SQLite worker 重试主线增量：`d091409` 在显式 `SIFTIVRA_STORAGE_PATH` 且 `Unavailable`、旧 generation 完全 quiesced 时提供用户触发的 `retry-persistence` 控件和 `State::retry_persistence()`，重新启动有界 worker；默认 `SessionOnly` 或没有显式路径时不显示控件，也不执行重试。错误摘要限制为 24 个字符并使用省略号，避免响应式布局溢出。测试覆盖失败路径修复、Ready、写入、关闭重开和无路径拒绝。`cargo fmt --all -- --check`、desktop tests 94/94、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过；`SIFTIVRA_STORAGE_PATH=/tmp` 的 invalid-path headless tree 为 `warnings=[]` 且包含 `retry-persistence`。事件 endpoint 因公开样本没有 eventId 未执行，仅保留为可选后续审查；手工拖动缩放和完整服务兼容性验收仍未完成，S2 仍未通过。
2026-12-21 History 分页可用性修复：`d6ca40f` 增加 `State::history_event_can_load_next()`，只有存在活动 event session、事件未完成且当前不在 loading 状态时才返回 `true`。离线 `history-fixture` 预置 rows 没有 session，因此不再显示无操作的 `history-event-next`；真实事件首屏存在 cursor 时仍显示，完成页隐藏。`cargo fmt --all -- --check`、desktop tests 94/94、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过；三档 fixture headless tree 均为 `warnings=[]`、交通灯重叠为 0，保留 `history-query`、`history-event-detail`、`history-event-load`，且不包含 `history-event-next`。事件 endpoint 因公开样本没有 eventId 未执行，仅保留为可选后续审查；手工拖动缩放和完整服务兼容性验收仍未完成，S2 仍未通过。
2026-12-21 History worker 重试回归：`efb2e96` 验证 `retry_persistence()` 在修正显式存储路径后同时启动 reading/history worker，两个 worker 达到 Ready，History snapshot 写入成功，并在 generation rollover 后关闭重开仍可 hydration 原 payload。desktop tests 为 95/95；格式、严格 Clippy、构建和 workspace 验证通过。该切片不替代真实 plain SQLite 故障恢复、手工拖动缩放或完整服务兼容性验收；事件 endpoint 因公开样本没有 eventId 未执行，仅保留为可选后续审查。S2 仍未通过。
2026-12-21 History 缺失事件状态修复：`0d0726c` 在 History 文章没有 `eventId` 时显示稳定 key `history-event-unavailable` 和非交互文案 `No registered event detail`，不发网络请求；有 `eventId` 时保留 `history-event-load`。新增回归验证无事件 ID 时没有加载目标。desktop tests 为 96/96；格式、严格 Clippy、构建和 workspace 验证通过。该切片不替代手工拖动缩放或完整服务兼容性验收；事件 endpoint 因公开样本没有 eventId 未执行，仅保留为可选后续审查。S2 仍未通过。
2026-12-21 plain SQLite 真实磁盘写满复验（当前 HEAD `73526df`，无代码变更）：环境为 macOS arm64、Rust `1.100.1`，使用 16 MiB 隔离 APFS image。`Storage::open` 使用 plain SQLite WAL；baseline cache/reading 写入成功，填充 8 MiB 后循环写入 512 KiB cache rows，第 8 次返回 SQLite `ErrorCode::DiskFull`。释放 filler 后关闭重开成功，baseline cache=`baseline-cache`、reading=`Read`，失败 row `fault-8` 不存在；约 4.4 MiB WAL 恢复并清空。image 已 eject，临时 harness/image 已删除，系统盘恢复且无残留进程。仓库已有 `sigkill_recovery_tests::sigkill_process_does_not_publish_partial_transaction` 的确定性 plain SQLite SIGKILL 事务回归，验证未提交 cache/reading 事务不发布且关闭重开后 baseline 保留；本次真实 APFS DiskFull 复验没有把 SIGKILL 与 ENOSPC 放在同一场景，因此不等同磁盘故障下独立写入中断、内核崩溃或完整主机恢复。S2 仍未通过。
2026-12-21 当前 HEAD `4b8a150` 的 History 只读回归（代码基线 `efb2e96`）：环境为 macOS arm64、Rust stable `1.100.1`。临时 harness 复用 `UreqTransport`、`build_article_search_request` 和 `decode_article_search`，仅请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`；HTTP `200`、响应 `7928` bytes、decoder PASS、`16` items、`event_ids=0`，输出 `EVENT_STATUS=NOT_REQUESTED/NO_EVENT_ID`，因此未发送 event GET。请求未携带认证头或 Cookie，未发送写入、`maintenance`、`refresh`、`force` 或 `clearCache`；正文仅在内存解析，临时 harness 已清理。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。S2 仍未通过。
2026-12-21 固定 LatestNews revision 只读 TS/Rust 差分：revision `de296df70c427be159539793e03f533a9208a96a` 的临时 archive 和离线依赖安装成功；环境为 Node `v24.22.2`（上游 package 要求 `>=24.24.0`，产生 engine warning）、pnpm `12.21.0`、Vitest `3.2.7`。运行六个既有对照文件，`64` 个测试全部通过，耗时约 `244ms`；覆盖 archive/event key、分页 cursor/identity、SourceBatch partial/selector/source scope、unified feed 去重/过滤和 offline snapshot key/TTL。未发现当前 S2 可直接安全修复的单一差异；`archiveErrorLabel` 属于 LatestNews UI 文案层，Siftivra 保留结构化 HTTP/contract errors，不复制该文案。上游和 Siftivra 均未修改，临时目录已清理。S2 仍未通过。
2026-12-21 当前 HEAD 的 History 来源筛选只读回归（代码基线 `efb2e96`）：在同一环境下仅请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&source=hackernews&limit=20`；HTTP `200`、响应 `2526` bytes、decoder PASS、`5` items、`searchMode=Like`、`event_ids=0`，输出 `EVENT=NOT_REQUESTED/REASON=NO_EVENT_ID`，因此未发送 event GET。请求无认证头/Cookie、无写入或维护请求，正文只在内存解析，临时 harness 已清理。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。S2 仍未通过。

2026-12-21 真实服务只读复验：在代码基线 `1313178`（文档提交前的 HEAD `74f22a7`）上，单源 `hackernews` 的 SourceBatch `limit=20, latest=true` 返回 HTTP 200，`decode_batch_for_request` PASS，`requested/resolved=1/1`、`items/unfiltered=20/30`、`partial=false`、`omitted=0`、`errors=0`、status=`Success`。同一基线的 History `article-search` 使用动态 enabled source、`q=rust`、`since=1700000000000`、`limit=20` 返回 HTTP 200，`decode_article_search` PASS，`status=Ok`、`searchMode=Like`、`items/itemCount=0/0`、`errors=0`，source/since/limit 回显匹配，`event_ids=0`，未发送事件请求。两次审查均无认证头/Cookie/token、无写入或维护请求，正文只在内存解析，临时 harness 已删除；证据只覆盖单源 latest 和 source+since 合法空结果，不代表完整服务或 History/事件兼容。S2 仍未通过。
2026-12-21 真实服务增量：运行时代码基线 `3017ec9` 的 `q=ai` node/sources/article-search 均 HTTP `200`，响应为 `13,701/12,913/12,367` bytes，`decode_node`/`decode_sources`/`decode_article_search` 均 PASS；node 为 id=`latestnews`、version=`0.9.3`、`errors=0`，sources 为 `56` 个 source、`56` 个 enabled、`errors=0`，article-search 为 `status=Ok`、`mode=Like`（`searchMode=Like`）、`items=20`、`itemCount=20`、`errors=0`、`source`/`since` 未设置、`limit=20`、`valid_event_ids=0`。请求无认证且无写入，正文仅在内存解析，harness 已清理；未发事件 GET，不能验收真实事件 endpoint。S2 仍未通过。

当前文档基线为 `6debf3d`（`docs: record schema and platform keychain acceptance`），前一运行时代码基线为 `b262327`（`fix(desktop): isolate key provider cache scopes`；前置 `60a534d`（`test(storage): reject unsupported restore schema`）；前置 `3def26e`（`test(storage): cover history snapshot process visibility`）；前置 `de862eb`（`fix(contract): allow selector source expansion`）；前置 `314c525`（`fix(desktop): derive responsive layout thresholds`；前置 `13ac752`（`test(api): preserve unknown source error codes`）；前置 `6e1b880`（`test(storage): restore encrypted schema v1`）；前置 `8bf8453`（`test(storage): cover encrypted schema migration`）；再前置 `9a61365`（`refactor(storage): split storage modules`）；前置 `4058cd7`、`59262d7`、`c2f515b` 已完成 Storage restore、磁盘满修复和 encrypted database-file export；KeyProvider 缓存已按 profile/account 隔离；`d1cbe98` 增加 symlink restore source fail-closed，`b262327` 采用 collision-safe identity 并兼容 legacy identity；前置 `8133bba` 对齐 LatestNews 的 UTF-16 ID、source ID、date 和 URL 长度边界。历史文档基线 `3ab550b`（`docs: propose storage encryption ADR`）只记录早期 Storage 加密方案；加密方向现已批准，运行时部分实现：SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore 和 explicit key rotation 已完成；实际 SQLCipher schema v1→v2 fixture migration、restore 后 schema v1→v2 migration、关闭重开数据保留和 unsupported schema v3 字节不变回归已通过；真实隔离磁盘满、写入中断和受控崩溃重开已通过，整库导出与 restore 已有回归；未来 encrypted JSON envelope（当前未批准，不属于 S2 安全导出要求）、正式应用 account/登录 Keychain 生命周期、内核崩溃、跨版本迁移和跨设备 recovery 尚未完成。`d203437` 是上一项运行时代码切片，增加显式按 scope 的 History snapshot 过期删除边界；`6c11c85` 在此基础上拒绝缺少 `history_search_snapshots` 的 v2 export，并验证 import 事务 `SQLITE_FULL` 失败后的三表回滚和关闭重开；`1500572` 继续验证 legacy v1 import 关闭重开后可重新导出 v2；`32d262c` 增加 SourceBatch/SourceItems 响应 meta 的 canonical since/limit 过滤窗口校验；`5c73efa` 保留 response since 的正整数毫秒语义，并接受早期 canonical 毫秒值；`4d2c318` 增加 SourceBatch/SourceItems envelope bounds 校验，覆盖每源 30、unfiltered 30/3000、requested 512、arrays 100、UTF-16 字段和 errors 512/message 1024 边界。`b722c37` 已推送，移除 SourceItems/SourceBatch 必需 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 的 `serde(default)`；这些字段缺失时 fail-closed，`since`/`limit` 仍可缺失，并新增 `required_fields_tests`。`f554fa3` 已推送，新增 SourceItems/SourceBatch 的 request-aware response decoder；`3808b2c` 新增只读 SourceItems/SourceBatch HTTP request builder，构造 GET/POST、canonical since、latest 和有界 selector/path/body。`1c18025` 已将 builder 和 request-aware decoder 接入 desktop remote Feed；`clearCache` 未支持，limit 处理由后续 `74cfd81` 对齐。`d9b5231` 已完成 History archive 的显式 opt-in 桌面接入；`f319b2f` 收紧 export v1/v2 字段边界并补充 schema v1→v2 关闭重开后的幂等迁移回归；`4adbdec` 补充 history 导入写入失败后的三表原子回滚和关闭重开回归；`a44221b` 让 schema 迁移在启用 WAL 前执行，并补充迁移失败时保持数据库字节和旧数据的回归。此前的 `8314cc8` 合并了 PR #1 的 R0 文档研究，只新增 Sip 源码研究、候选来源授权审核、Source Registry 规范和独立实现提案，不改变运行时代码、LatestNews 契约或 S2 验收结论。S2 仍未通过。

`4d2c318` 在 `32d262c`/`5c73efa` 的过滤窗口记录基础上增加 SourceBatch/SourceItems envelope bounds：每源 `items`≤30、SourceItems `unfiltered_item_count`≤30、batch `unfiltered_item_count`≤3000、requested sources≤512、selector arrays≤100；`columns`、`types` 和 error `source_id` 按 UTF-16 units 限制为≤160，`errors`≤512、error `message` 按 UTF-16 units 限制为≤1024。`b722c37` 进一步要求 SourceItems/SourceBatch 的 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 字段存在，缺失时 fail-closed；`since`/`limit` 仍可缺失，新增 `required_fields_tests`，contract tests 达到 37 个。`f554fa3` 已新增 `SourceItemsRequest`/`SourceBatchRequest` 和 `decode_source_items_for_request`/`decode_batch_for_request`，校验 expected source ID、显式 source scope、selector/since/limit echo；保留旧 decoder。`1c18025` 已将这些 request builder/decoder 接入 desktop remote Feed，默认 fixture 仍使用旧 decoder，selected-source fixture 通过动态 source echo 验证 `RemoteRefreshed`。`dad687d` 进一步在 request-aware decode 后拒绝 `meta.partial=true` 或非空 `errors`，沿用 `RemoteError` 路径保留旧 Feed，并由 `remote_feed_tests.rs` 覆盖 source-specific 和 generic error；在该切片时取消/fence 尚未接入 transport，source ID 的 builder 更严格边界、`clearCache`、真实服务兼容性和更广泛的 TS/Rust 差分仍未完成。随后 `cba04e5` 将 source ID/column/type builder 的 UTF-16 units 上限对齐为 160，`3810c66` 接入 desktop remote worker cancel/fence；cancel/fence 不能物理中断阻塞的 `ureq` socket，但旧结果不会写回。S2 仍未通过。

## S0 独立初始化（1–2 工程日）

建立独立仓库、设计文档、依赖固定、纯 Rust 状态机、离线 Rune 探针、CI、验收记录。根工作区可独立编译；首次 Rune lock 通过 macOS CI 生成后审查提交。只读固定两上游 commit。退出：core CI 绿；Rune probe 编译、无头截图及主机窗口证据分别记录；没有真实工具链则状态未验收。退出条件已在提交 `68669b2` 的 S0 验收记录中形成证据。

## S1 macOS 远端真实 Feed（3–5 日，已通过）

先实现 node/sources/items/batch DTO 和验证器、fixture HTTP adapter、取消/fencing、Feed reducer、RN UI 共享视图。桌面连接实际 https://news.likanug.top，选择启用来源，显示真实标题/来源/更新时间、刷新、筛选、键盘和外链。默认 fixture，可显式开启真实服务，严控流量。然后虚拟行与滚动锚点。退出条件已在 `398950b` 前的最终代码和验收记录中通过：离线 fixture、真实服务 native Feed、来源 discovery、真实系统键盘和外链、`virtual_rows`/`ScrollAnchor` 以及旧响应 fencing 回归均有证据。S1 不进入完整替换，默认离线、手动显式刷新和低频只读边界保持不变。

## S2 档案、一致性和本地数据（1–2 周，当前开发目标）

## S2 已批准决策（运行时部分实现）

前置运行时代码基线为 `05e8b2e`（`test(storage): cover encrypted export restore roundtrip`；前置 `ed0b1f1`、`1ce6cc9`、`d1809f9`）。storage targeted tests 为 61/61；历史提交中的测试计数保持不变。

前置运行时代码基线为 `27b221c`。该切片在 `StorageKeyProvider` 增加 `clear_cached_key()`：只清除进程内 key handle 缓存，保留 Keychain 或测试 secure-store backing secret；Memory/Platform provider 均有回归测试。

前置运行时代码基线为 `0992ad5`。reading/history `Handle` 提供有序 Stop；命令队列中已有写入先完成，再发送 `Stopped`，清除 key cache 并退出。停止请求后拒绝新命令；`Handle::Drop` 尝试有序 Stop。`State`/History 收到 `Stopped` 后丢弃 worker 和 pending snapshot，避免继续写入。

当前最新运行时代码基线为 `aff6612`。`7d2498f` 的 generation fence、`fcb7538` 的窗口最小尺寸和响应式断点、`6aabd16`/`495335b` 的 worker stop/Ready 顺序基础仍保留。`aff6612` 将显式 `SIFTIVRA_STORAGE_PATH` 的 reading/history worker 改为 plain SQLite `Storage::open`，移除桌面 KeyProvider/Keychain/StorageKey 依赖和主线 Lock/Unlock UI；`PersistenceState` 改为 `SessionOnly/Starting/Ready/Unavailable`。默认无环境变量仍为 `SessionOnly`，plain SQLite IO 只在后台有界 worker 执行。正式 account/login、Keychain 生命周期和本机加密不属于当前主线。

本轮真实 Rune 原生交互复验使用隔离临时 app `Siftivra Native Acceptance` 和合成测试数据。AX 选择 Feed 文章后，详情显示 source、title、published、article ID、status 和 Open article；Save 后 saved=1 且状态为 Saved，Read 后状态为 Read，Hide 后 Feed 为 3 条；Hidden workspace 显示 1 条，Unhide 后为 0 条，返回 Feed 后恢复 4 条。Open article 打开临时 Chrome 标签 `https://example.test/articles/rust-offline`，随后关闭；该合成链接返回 `ERR_CONNECTION_CLOSED`，未发真实 LatestNews 请求。手工拖动缩放仍未执行；正式账户生命周期、系统 Keychain 原生事件和完整账户 UI 仍未完成。

- **Storage 导出边界**：`Storage::export_snapshot`/`import_snapshot` 的 v1/v2 JSON 只用于 Storage、显式迁移和内部测试。它是受字段、大小和事务校验保护的内部 plaintext compatibility snapshot，不是用户安全导出、加密备份或跨设备恢复包。安全导出和恢复使用 SQLCipher database-file export/restore。仓库没有可追溯的旧版 encrypted JSON 协议、样本或发布文件，因此 encrypted JSON envelope 当前不适用、未批准，不作为 S2 的安全导出完成条件；若未来需要便携式加密备份，必须先建立独立 ADR 并冻结格式、密钥包装、associated data、KDF、迁移和失败回滚语义。
- **加密文件发布边界（`d1809f9`）**：恢复、明文迁移和 encrypted database-file export 在 close/reopen 与 snapshot 校验成功后，通过同目录 no-replace `hard_link` 发布。目标在预检查后出现时返回 `AlreadyExists` 并保留已有目标；hard link 成功后目标已发布，临时链接清理为 best-effort，清理失败不再返回失败。临时文件和目标必须位于支持 hard link 的同一文件系统；底层拒绝 hard link 时返回错误且不覆盖目标。
- **加密 rekey 错误边界（`1ce6cc9`）**：`Storage::rotate_encryption_key` 只把 SQLCipher `CORRUPT`/`NOTADB` 映射为 `EncryptedDatabaseRejected`；`DiskFull`、`Busy` 和 I/O 错误保留为可操作的 SQLite 错误。该切片不声称已完成 rekey 后关闭重开和 KeyProvider 原子切换全流程。
- **进程 SIGKILL recovery（`ed0b1f1`）**：Unix-only 临时数据库回归让子进程在未提交事务内写入 marker，父进程通过 `Child::kill` 取得 signal 9，随后重开数据库并确认 baseline 保留、partial cache/reading rows 未发布。该证据覆盖进程 SIGKILL，不等同 kernel panic、断电、真实内核崩溃或完整主机故障恢复。
- **端到端 encrypted export/restore（`05e8b2e`）**：从源 SQLCipher 数据库生成 encrypted database-file backup，再恢复到新目标；回归验证源文件和备份字节不变、备份没有明文 SQLite 头、目标 snapshot 与关闭重开后的 snapshot 一致，并确认源目录和目标目录的 migration temp 文件清理。该确定性组合证据不等同 kernel panic、断电、跨设备 recovery 或完整主机故障恢复。
- **未知 error code**：保留为不透明字符串并向前兼容。未知 code 只保留诊断，不单独拒绝整份响应；仍按 `partial`、`errors`、scope 和 request echo 规则处理。
- **可选加密兼容能力**：仓库保留 SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore、explicit key rotation 和 `PlatformKeyProvider` 验收证据。这些能力不属于当前桌面主线，也不作为 S2 退出条件；未来如需重新启用，必须单独恢复范围并重新验收。真实应用 account、登录会话锁定、未来 encrypted JSON envelope、内核崩溃、跨版本迁移和跨设备 recovery 仍不在当前主线。
- **当前本地存储主线**：无环境变量时保持 `SessionOnly`；显式设置 `SIFTIVRA_STORAGE_PATH` 时，reading/history worker 只在后台执行有界 plain SQLite 读写，按现有 scope/query/source/since/limit 隔离并保留 worker stop、generation fence、错误可见和关闭重开检查。主线不保存 Keychain key，不要求账户身份，不提供 Lock/Unlock 控件。
- **本次 Cargo Keychain 复验**：在当前运行时代码基线 `b262327` 的 desktop Cargo 测试上下文中，使用临时隔离 Keychain、正式 service `com.bruceblink.siftivra.storage` 和两个 profile/account。通过同一 identity 的新 provider 逐字节复用、不同 identity 的密钥差异、锁定后返回 `SecureStore`、解锁后恢复进行验证；测试结束后恢复 `login.keychain-db` 搜索列表和默认设置，未发现临时 Keychain、测试 harness 或 `/tmp` 残留。真实应用 account/login session 仍未测试。
- **保留策略**：不启用自动 TTL。History 和 reading state 由用户显式删除；保留现有 caller-supplied cutoff 过期删除和 cache freshness 规则。
- **恢复验收**：软件层的隔离磁盘满、写入中断、受控崩溃重开、进程 SIGKILL recovery 和 encrypted export/restore 组合检查已通过。kernel panic、断电、完整主机恢复、跨版本和跨设备实机恢复属于非阻塞平台后续证据；跨版本/跨设备软件协议未定义前不实现猜测性迁移。测试不得触碰系统磁盘或生产数据；确定性软件故障测试继续保留。


已完成 S2 的前置切片（100 个）：API/contract 模块拆分、scope/cache TTL 策略、scope 隔离的 reading state、历史搜索和注册事件 DTO/request/decode boundary、只读 HistoryClient 编排、loopback `UreqTransport` 本地 HTTP 集成、显式 opt-in 的桌面 history scene、scene worker 的共享 Waker 唤醒修复、SQLite/WAL storage foundation、版本化 export/import、导出字段边界、受控存储失败后的重开回归、合法空事件页游标推进回归、受控异常退出后的数据库重开回归、存储打开故障边界、导入事务原子恢复测试、独立 archive row projection、history wire 边界对齐、history contract 测试模块拆分、archive envelope 的严格毫秒时间与空 errors 对齐、按 LatestNews `articleTimestamp` 规则归一化 `since`、跨 SQLite 连接的 cache 可见性与仅缓存清理回归，以及搜索 `source` 长度边界、首尾空白归一化和 echo 校验对齐，并保留首字符安全边界；跨独立进程的 committed storage 可见性与仅缓存清理回归；bounded SQLite `SQLITE_FULL` 写满模拟；Storage 打开时对不支持的 schema version fail-closed；LatestNews 日期/时区差分切片、UTF-16 source 长度差分、article search builder 的 query key 单值边界、确定性 SQLite operation interruption rollback/reopen、export replacement reopen、显式 History archive workspace 和 `SIFTIVRA_STORAGE_PATH` opt-in reading persistence worker 切片已完成。对应提交为 `736b193`、`9588d18`、`e302e86`、`fcb3140`、`d9ba6d7`、`efad646`、`1723d83`、`6404cb8`、`400a968`、`9584d60`、`53e91b8`、`fca831d`、`2e9e8d1`、`4aa6c54`、`d90e15f`、`ff735a5`、`9c17883`、`755c955`、`48fff7f`、`b03d3e1`、`982c86e`、`4260500`、`df74e9d`、`000ec28`、`8ab282a`、`731f0ed`、`b3cef26`、`739a446`、`d23564d`、`9869a81`、`79c2cb0`、`47f1e64`、`708844a`、`90b0f3e`、`0b77736`、`1f04f41`、`8c2e97e`、`3cff319`、`8fac00d`、`e253574`、`58e04d5`、`2690333` 和 `3258faa`、`47151be`、`184377b`、`201afcb`、`06bff90`、`2cd5c84`、`e64d83b`、`d9b5231`、`f319b2f`、`4adbdec`、`a44221b`、`d203437`、`6c11c85`、`4d2c318`、`b722c37`、`f554fa3`、`3808b2c`、`1c18025`、`dad687d`、`cba04e5`、`3810c66`、`fff0b3e`、`1289681`、`74cfd81`、`96fe1c2`、`cae460b`、`02436ac`、`f978b93`、`8133bba`、`9a23254`、`4058cd7`、`1ce6cc9`、`ed0b1f1`、`05e8b2e`；`siftivra-contract` 直接依赖 `time 0.3.55`，根工作区与 `apps/desktop` 的 lockfile 均已同步。仓库没有可追溯的旧版 export 格式，因此没有定义虚构的版本迁移协议；`e64d83b` 将已声明的 schema v1 幂等迁移到 schema v2，保留已有 v1 cache/reading 数据，并对更高或未知版本继续 fail-closed。完整恢复策略仍未实现。`de862eb` 修复显式 source 与 `column/type` selector 同发时的远端来源目录扩展，source-only 请求仍严格校验来源 scope；`3def26e` 扩展独立进程 History snapshot 可见性、scope 隔离和仅缓存清理回归。真实 selector expansion 只读复验已通过：node/sources 解码成功，`36kr-quick` + `tech`/`realtime` batch 为 HTTP 200、request-aware decode PASS、requested/resolved 23/22、items/unfiltered 393/482、partial=true、omitted=1、errors=5；未认证且未保存响应正文。该证据不代表完整服务兼容或完整跨进程崩溃恢复。固定 LatestNews revision 的 Vitest 对照已完成，archive `errors`、`articleMilliseconds`、日期/时区差分、article search builder 的单键 query boundary 和选定的 `since`、搜索 `source` 长度、首尾空白归一化和 echo 校验边界已对齐；LatestNews 服务端的重复 query key 解析（例如 `q=one&q=two` 返回 400）未由客户端 builder 模拟，当前只验证 builder 每个键至多生成一次；更广泛的兼容向量仍需审查，验证记录见 [`docs/s2-acceptance-record.md`](s2-acceptance-record.md)。已增加 LatestNews 参考 UI 原型、Rune Feed 工作台外壳和 session-only ReadingList/Hidden 工作区和显式 History archive workspace；公开 ReadingPersistence SQLite adapter 和 `SIFTIVRA_STORAGE_PATH` opt-in reading persistence worker；`201afcb` 进一步按原型补齐 Rune 的品牌侧栏、工作区导航、顶部标题/来源搜索、hero 状态区、来源选择、详情元数据、阅读状态和来源摘要，并把文章行改为本地选择，外链仅由详情按钮或键盘 Enter 触发；source ID 搜索回归已加入。History archive 使用显式 query/base opt-in，默认无环境变量时 State 仍为 session-only，SQLite 只在后台 worker 打开，队列和 hydration 有界，错误显示在 UI 状态中，完整迁移与恢复仍属于后续边界。原型的真实 Chrome 窗口验收确认 Feed 工作台、左侧导航、搜索、筛选、文章详情、来源和分类统计可见，原型使用合成数据且不连接真实服务。`201afcb` 的 Rune UI 结构拆分到 `ui_layout.rs` 和 `ui_components.rs`，真实窗口确认品牌侧栏、工作区导航、Feed hero、只读状态、来源选择、详情元数据、reading state 和 source summary 可见；CoreGraphics fallback 激活窗口后发送 Down，首条文章高亮且详情栏显示来源、标题、发布时间、文章 ID、状态和安全打开按钮。截图路径为 `/tmp/siftivra-rune-ui-final.png`，窗口 owner 为 `siftivra-desktop`，逻辑尺寸约 `1073x817`。本次未执行外链打开，也未将完整 AX/点击操作记为通过。`47f1e64` 增加 bounded SQLite `PRAGMA max_page_count` 写满模拟，验证当前连接和重开后的旧数据保留。该模拟不等同真实主机磁盘满、写入中断或内核崩溃。`708844a` 对齐固定 LatestNews revision 的 article search 参数，Siftivra request builder 使用 `source` 查询参数并修正原 `sourceId` 错误，API URL 断言锁定该参数。`90b0f3e` 增加 schema version fail-closed 检查；`0b77736` 完成日期/时区差分切片；`1f04f41` 对齐 source 的 UTF-16 长度边界；`8c2e97e`/`3cff319` 增加 SQLite operation interruption rollback/reopen 回归，storage tests 为 21；`8fac00d` 增加 session-only ReadingList/Hidden 工作区；`e253574` 增加 export replacement reopen；`58e04d5` 增加显式 History archive workspace，desktop tests 为 39；`2690333` 增加 ReadingPersistence adapter 和 3 个 recovery tests，desktop tests 增至 42；`3258faa` 增加 query builder 每键单值回归，API tests 增至 42；`47151be` 增加后台 reading persistence worker、hydration 上限和 Ready 前覆盖回归；`184377b` 增加 hydration override limit 回归；`f554fa3` 增加 SourceItems/SourceBatch request-aware decoder，contract tests 达到 39，API `response_decode` 达到 10。当前验证计数为 API 58、contract 52、storage 36、desktop 65。`1c18025` 的 desktop remote Feed 使用 `SourceBatchRequest`/builder/request-aware decoder；默认 fixture 仍走旧 decoder，selected-source fixture 动态回显来源并断言 `RemoteRefreshed`。本轮真实 Rune 窗口可见品牌侧栏、工作区导航、hero 状态、来源选择、详情元数据、reading state、source summary 和 glyph 操作；Down 选择后的详情栏通过 CoreGraphics/screencapture fallback 取得。未执行外链打开与完整 AX/点击交互。仍需完成 `clearCache`、真实服务兼容性、export/import 跨版本迁移与完整恢复策略、完整 History archive 持久化、完整跨进程恢复、正式应用 account/登录 Keychain 生命周期、未来 encrypted JSON envelope（当前未批准，不属于 S2 安全导出要求）、内核崩溃、跨设备 recovery、TS/Rust 剩余差异和其他存储故障测试；整库导出与 `Storage::restore_encrypted_from` restore 已有回归，真实隔离磁盘满、写入中断和受控崩溃重开已通过。退出：无静默丢失、跨 scope/身份错配、重复游标、旧结果写回；恢复校验完整；不声称快照一致性。本节是当前 S2 规划，尚未完成。

`60a534d` 增加 `encrypted_restore_rejects_unsupported_schema_without_mutation`，验证 SQLCipher schema v3 在整库 restore 阶段 fail-closed，源文件字节不变、目标文件不存在且无临时文件残留。`90b6990` 修复 `PlatformKeyProvider` 的 profile/account 缓存隔离，同一 identity 复用密钥，不同 identity 不复用旧密钥；desktop tests 达到 73 个。

`d1cbe98` 拒绝 symlink 作为 encrypted restore source，防止 sidecar 检查被别名路径绕过；storage tests 达到 56 个。`b262327` 使用长度前缀的 collision-safe KeyProvider identity，并在读取时回退 legacy identity；desktop tests 达到 75 个。

`06bff90` 继续完成 Rune 桌面 UI 的窗口边界切片：AppSpec 最小内容尺寸为 `1200x820`，初始尺寸为 `1280x860`；布局使用 44pt 标题栏安全区，并按 `Cx::window_width/height` 在窄宽度下将 Feed 与详情改为纵向滚动、缩窄搜索框和纵排 Scope/Filters，在矮窗口下滚动侧栏。该切片的 headless `--chrome --tree` 检查覆盖 `1200x820`、`960x640` 和 `720x480`，均无交通灯重叠或 tree warning；真实 Rune 窗口内容尺寸为 `1280x860`。完整原生拖动缩放仍未执行。

`2cd5c84` 强化 Storage export/recovery 边界：导出查询限制为 `MAX_EXPORT_RECORDS + 1`，导出 envelope 在序列化前复用完整校验，导出和导入共用 `MAX_EXPORT_BYTES` 上限；损坏的 reading 状态在导出时 fail-closed，超过记录上限返回 `ExportTooLarge`。该切片将 storage tests 提升到 24 个，但不实现版本迁移、History archive 持久化、加密或主机故障恢复。

`e64d83b` 建立 bounded History archive storage foundation：`HistorySearchScopeInput` 经 `HistorySearchScope::new` 校验为 scope identity，`HistorySearchSnapshot` 保存已校验 article-search payload 的有界不透明字节；`history_search_snapshot` 以 scope、query、source、since 和 limit 组合键隔离记录，并提供有界的 `put/get/remove` API。schema v1 会幂等迁移到 v2，保留已有 v1 cache/reading 数据；export v2 包含 history snapshot 行，并显式兼容 v1 export import。atomic replacement/reopen 回归已覆盖这些行。

`d9b5231` 在 `SIFTIVRA_STORAGE_PATH` 非空时接入独立 History archive 后台 worker。worker 只保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，按 scope、query、source、since、limit 隔离；默认没有 opt-in 时仍保持 session-only，不打开 SQLite，也不在 UI 线程执行 IO。dynamic event pages 不持久化。该切片不实现 retention/TTL、encryption、完整 export/import 迁移或恢复，也不代表 S2 已通过。

`f319b2f` 收紧 export 版本边界：legacy v1 缺失 `history_search_snapshots` 字段时兼容导入，显式包含该字段或 `null` 时 fail-closed；v2 始终输出该字段。schema v1→v2 migration 测试覆盖关闭重开、再次写入 history snapshot 和 `schema_version` 版本行幂等性。该切片不等同完整跨版本迁移、完整恢复、TTL/encryption 或真实主机故障验收。

`4adbdec` 补充 `history_search_snapshot` 导入失败恢复回归：在 history 表写入阶段注入 SQLite abort 后，cache、reading_state 和 history_search_snapshot 的旧数据在当前连接和关闭重开后均保留，导入新行不存在。该确定性测试不等同真实磁盘写入中断、内核崩溃、完整恢复或跨版本迁移验收。
`a44221b` 修复 Storage::open 的迁移顺序：schema v1→v2 migration 在启用 WAL 前执行；冲突 legacy history 表导致迁移失败时，主文件字节、schema_version、cache/reading 旧行和 legacy 表保持不变，重复打开继续 fail-closed。该确定性回归不等同真实磁盘写入中断、内核崩溃或完整恢复验收。

`d203437` 增加显式按 scope 的 History snapshot 过期删除边界：调用方传入 cutoff，删除 `fetched_at_ms < cutoff`，相等时间保留，负 cutoff 拒绝；该切片不设置自动 TTL 或默认保留期限。

`6c11c85` 收紧 export v2 的版本边界：缺少 `history_search_snapshots` 字段时 fail-closed，避免导入时静默清空已有 history 数据；新增 import 事务 `SQLITE_FULL` 回滚和关闭重开回归，验证旧 cache、reading_state、history_search_snapshot 保留且新记录未发布。storage tests 达到 34 个。该确定性回归不等同真实主机磁盘满、主机写入中断、内核崩溃、加密或完整 S2 验收。

`1500572` 补充 legacy v1 export 的关闭重开回归：导入后的 cache/reading 状态在重开后保留，并可重新导出为 version=2 且 `history_search_snapshots=[]`。storage tests 达到 35 个。该切片不改变协议版本，不等同完整跨版本迁移或完整恢复。

`dad687d` 收紧 desktop remote Feed 的降级边界：request-aware SourceBatch 解码成功后，如果响应的 `meta.partial=true` 或 `errors` 非空，loader 返回 `RemoteError`，沿用现有状态路径保留上一份 Feed，不把不完整数据标记为 `RemoteRefreshed`。新增 `remote_feed_tests.rs` 覆盖 source-specific 和 generic error；desktop tests 达到 58 个，API/contract/storage tests 分别为 50/39/35。该切片不提供完整 partial/degraded 状态传播，transport cancel/fence、真实服务兼容性和更广泛差分仍未完成。随后 `cba04e5` 将 source ID/column/type builder 的 UTF-16 units 上限对齐为 160；`3810c66` 接入 desktop remote worker cancel/fence，但不能物理中断阻塞的 `ureq` socket，旧结果不会写回。

`4d2c318` 收紧 SourceBatch/SourceItems response envelope bounds：每个 source 最多 30 条 item，`unfiltered` 最多 30/3000，requested source 最多 512，数组最多 100，UTF-16 字段和 errors/message 长度受限。该切片保留 unknown code、显式 `null` optional 字段语义、request echo 和 selector scope 的未覆盖边界；必需字段缺失行为由后续 `b722c37` 收紧，不代表 S2 已通过。

`b722c37`（`fix(contract): require source response arrays`）移除 SourceItems/SourceBatch 必需 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 的 `serde(default)`；这些字段缺失时 fail-closed，`since`/`limit` 仍可缺失。新增 `required_fields_tests`，contract tests 达到 37 个。显式 `null` optional 字段语义、unknown error code、request echo、selector scope、真实服务兼容性和更广泛的 TS/Rust 差分仍未完成。

`74cfd81` 使 SourceItems/SourceBatch 保留调用方的 raw `limit`，正数大于 100 时 wire/response echo 使用 `effective_limit=100`，`0` 或 malformed 值 fail-closed，并新增 API/contract 回归。

`96fe1c2` 对齐固定 LatestNews revision 的无秒时间输入：带时区的 `HH:MM` 时间（包括时区前可选空格）补齐隐式 `:00` 后归一化为 UTC 毫秒；无时区、无秒小数和畸形输入继续拒绝。contract tests 达到 45 个，覆盖正向和拒绝向量。

`cae460b` 为 Storage export 增加 `ExportSizeTracker`/`JsonSizeCounter`，按每条记录的 JSON 序列化长度提前累计并在超过 `MAX_EXPORT_BYTES` 时返回 `ExportTooLarge`，保留最终检查和原有导出格式；storage tests 达到 36 个，覆盖记录数未超限但序列化体积超限的回归。

`02436ac` 对齐固定 LatestNews revision 的 500 UTF-16 code unit 标题和来源名称边界；SourceResponse、SourceMetadataItem、NewsItem、History archive item 及独立 projection 均按 UTF-16 units 校验，新增 500/501 astral 字符回归，contract tests 达到 48 个。

`f978b93` 新增 selector scope 回归：selector-only SourceBatch 响应允许来源扩展并保留 partial/errors/omitted 与 column/type echo；显式 source 请求在响应扩大来源范围时 fail-closed。contract tests 达到 49 个。

`8133bba` 对齐固定 LatestNews revision 的剩余 UTF-16 code unit 边界：source ID、item ID、date 字符串和 URL 分别按 160、160、128、4096 units 校验；contract/history/projection/core Feed 均使用 UTF-16 计数，并新增 astral 边界回归，contract tests 达到 52 个。

`9a23254` 修正日期字符串长度检查，使日期先 trim 再按 UTF-16 units 计数；该修复保持既有拒绝边界。

`4058cd7` 增加 `Storage::restore_encrypted_from` 的整库 SQLCipher 文件恢复。源文件必须已关闭且 quiescent；`fs::copy` 只读取源文件，不打开或修改源文件。目标已存在时返回 `DestinationExists`。恢复在目标所在目录创建临时文件，复制整个 SQLCipher 文件后使用提供的 key 打开并导出 snapshot，关闭后重开并再次校验 snapshot，校验成功后才执行同目录内的原子 `rename`。源文件存在 `-wal`、`-shm` 或 `-journal` sidecar 时返回 `RestoreSourceNotQuiescent`；失败时清理临时主文件和 sidecar，并保持源文件和目标不变。该切片新增整库 restore、错误 key、已有目标和失败清理回归；并覆盖 non-quiescent source 边界，`siftivra-storage` tests 为 54/54。随后 `6e1b880` 新增组合回归 `encrypted_restore_migrates_schema_v1_and_reopens_with_data`：测试先使用 SQLCipher key 创建 schema version=1 的加密 fixture，再通过 `Storage::restore_encrypted_from` 恢复到目标文件；恢复过程迁移到 `SCHEMA_VERSION=2`，目标首次读取和关闭重开后的读取均保留 `encrypted-v1-cache` 与 `ReadingStatus::Saved`；恢复前后源文件字节完全相同，目标主文件不以明文 SQLite 头 `SQLite format 3\0` 开头。整库导出与 restore 已有回归，但正式应用 account/登录 Keychain 生命周期、未来 encrypted JSON envelope（当前未批准，不属于 S2 安全导出要求）、内核崩溃、跨版本迁移和跨设备 recovery 仍未完成，S2 继续未通过。

`8bf8453` 补充实际 SQLCipher fixture 的 schema 迁移回归：v1 fixture 使用 SQLCipher key 创建 `schema_version=1`、cache 和 reading 行；`Storage::open_encrypted` 迁移到 v2，首次读取和关闭重开后的读取均保留原 cache payload 与 `ReadingStatus::Saved`。v3 fixture 打开返回 `UnsupportedSchemaVersion { version: 3 }`，打开前后的加密数据库字节完全相同。该切片在该提交时属于 `siftivra-storage` 53/53 tests，不把 unsupported v3 当作可迁移版本。

`13ac752` 补充 request-aware SourceItems/SourceBatch 解码器的未知 `error code` opaque 保留回归，覆盖 source/batch 两条路径、`partial/errors` 和 request echo；普通 decoder/contract 回归由 `e07baaf` 覆盖。

`314c525` 将响应式布局阈值统一从 `WINDOW_MIN_SIZE` 推导，补充最小尺寸边界、宽高独立切换和初始窗口布局测试；desktop tests 达到 72 个。完整服务兼容、完整 request echo/语义和真实原生缩放验收仍未完成。

当前执行顺序保持为：在 `f319b2f` 的 export 版本边界、`d203437` 的显式过期删除边界、`6c11c85` 的 v2 fail-closed/`SQLITE_FULL` 回滚边界、`1500572` 的 legacy v1 重开边界、`b722c37` 的 SourceBatch/SourceItems envelope bounds 与必需字段 fail-closed 基础以及 `f554fa3` 的 request-aware response decoder 基础上，`dad687d` 已在 desktop loader 处理 partial/errors 并保留旧 Feed；`cba04e5` 已将 source ID/column/type builder 的 UTF-16 units 上限对齐为 160，`3810c66` 已接入 desktop remote worker cancel/fence；该 cancel/fence 不能物理中断阻塞的 `ureq` socket，但旧结果不会写回；`1289681` 已使 Rust response decoder 对显式 `null` 的 `since`/`limit` fail-closed，并保留缺失 optional 字段的兼容行为，新增 contract/API 回归，contract/API tests 分别达到 43/55；`74cfd81` 已使 SourceItems/SourceBatch 保留调用方的 raw `limit`，正数大于 100 时 wire/response echo 使用 `effective_limit=100`，`0` 或 malformed 值 fail-closed，并新增 API/contract 回归；`96fe1c2` 已对齐固定 LatestNews revision 的无秒 `HH:MM` 时区时间（含时区前可选空格），contract tests 达到 45 个；`cae460b` 已按每条 JSON 序列化长度提前限制 Storage export，storage tests 达到 36 个。后续仍需评审 dedicated error、clearCache 保持禁止，unknown error code 已确定为 opaque forward-compatible；前一运行时代码基线为 `b262327`，前置 `60a534d`、`3def26e`、`de862eb`、`314c525`、`13ac752`、`6e1b880`，前一验证计数为 API 61、contract 53、storage 56、desktop 75。SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore、explicit key rotation 和实际 SQLCipher schema v1→v2/v3 回归已实现；真实隔离磁盘满恢复已通过，整库导出与 restore 已有回归；`PlatformKeyProvider`/`StorageKeyProvider` 的正式 service、唯一临时 profile/account、独立进程写入/重开读取、锁定拒绝、解锁恢复、delete-no-entry 和清理复验已通过，真实应用 account、登录会话锁定与应用重启生命周期仍未测试。仍需完成 未来 encrypted JSON envelope（当前未批准，不属于 S2 安全导出要求）、内核崩溃、跨版本迁移、跨设备 recovery，以及更广泛的 TS/Rust 差分检查。该 ADR 记录已批准方案，运行时部分实现。只有这些检查完成后，才可以重新评估 S2 退出条件。S6 的 R0 研究文档已在历史基线 `8314cc8` 合并，但 R1–R6 仍是候选路线；不得在 S2 未通过前启动第三方采集、Source Registry 运行时实现或其他 S6 功能。

最新真实联调证据：SHA `36a3adc` 的一次低频、只读单源 GET 为 `GET /api/v1/sources/hackernews/items?limit=20`，HTTP `200`，响应约 `4577` bytes；request-aware decode 成功，source status 为 `StaleCache`，返回 `20` 条 items，`unfiltered=30`，`errors=0`，`pubDate`/`extra` 在 `20/20` 条中存在。随后在 HEAD `3810c661947fcb96de`、Rust stable `1.100.1`（`aarch64-apple-darwin`）上完成一次低频、只读单源 batch POST `/api/v1/sources/batch`：body 仅含 `limit,sources`（`sources=1` 个 `hackernews`、`limit=20`、37 bytes；`latest=false` 时省略 `latest`），HTTP `200`、响应约 `4629` bytes，`decode_batch_for_request` PASS，source echo=`hackernews` 且 `match=true`，`requested=1/resolved=1/item_count=20/unfiltered=30/partial=false/error_count=0/returned_sources=1`，source status=`Cache`，`pubDate=20`（number）、`extra=20`（object）。两次联调均未保存响应正文、token 或 Cookie，batch 未写入服务；该证据只证明当前单源 batch 路径兼容，不代表完整服务覆盖。`cancel/fence` 不能物理中断阻塞的 `ureq` socket，但旧结果不会写回。`fff0b3e` 已将 partial/errors 响应传播为显式 `RemoteDegraded`，保留 partial items、errors 和 omitted source IDs 诊断且旧 Feed 不替换；完整响应进入 `RemoteRefreshed`，非 partial 错误仍进入 `RemoteError`，并新增 6 个 desktop 回归测试。随后 `1289681` 使 Rust response decoder 对显式 `null` 的 `since`/`limit` fail-closed，并保留缺失 optional 字段的兼容行为，新增 contract/API 回归；`74cfd81` 的本地 API/contract 回归记录 `effective_limit` clamp：保留 raw `limit`，正数大于 100 时 wire/response echo=100，`0` 或 malformed 值 fail-closed；该段记录的本地回归未新增真实服务请求，多源真实审查见下文。当前验证计数为 API 58、contract 52、storage 36、desktop 65；S2 仍未通过。

2026-12-20 在 HEAD `3d4bee0`（运行时代码基线 `74cfd81`，Rust `1.100.1`, `aarch64-apple-darwin`）补充一次低频多源只读审查：`GET /api/v1/node` 返回 HTTP `200`、约 `13,701` bytes，`decode_node` PASS，`errors=0`，node identity/version 存在，endpoints 为 `13`；`GET /api/v1/sources` 返回 HTTP `200`、约 `12,913` bytes，`decode_sources` PASS，`errors=0`，目录 `56` 个来源、`56` 个 enabled、`0` 个 disabled、`7` 个 columns；随后从已验证目录选择 `2` 个 enabled source，以 `limit=20`、`latest=false` 发送一次 POST `/api/v1/sources/batch`，返回 HTTP `200`、约 `9,422` bytes，`decode_batch_for_request` PASS，`errors=0`，`requested/resolved=2/2`，返回 `2` 个 source、`40` 条 items、`unfiltered=50`、`partial=false`、`omitted=0`，两个 source 状态均为 `StaleCache`。请求未携带认证头或 Cookie，未调用 refresh/maintenance/force/clearCache 等写操作，未保存响应正文、token、Cookie 或真实账户数据。该证据扩展到一次两源 batch 读取，但不代表完整来源覆盖；未覆盖 `latest=true`、column/type 选择、partial/error 响应、完整事件/历史接口和真实服务全部兼容向量。

2026-12-21 在当前 HEAD `83db5c0` 补充一次低频、只读的公开服务兼容审查：`GET /api/v1/node` HTTP `200`、`13,701` bytes、`decode_node` PASS、id=`latestnews`、version=`0.9.3`、`errors=0`；`GET /api/v1/sources` HTTP `200`、`12,913` bytes、`decode_sources` PASS、`56` 个 source、`disabled=0`、`errors=0`；选择 `36kr-quick`、`36kr-renqi` 发送 `POST /api/v1/sources/batch`（`limit=20`、`latest=false`），HTTP `200`、`14,206` bytes、`decode_batch_for_request` PASS、`requested/resolved=2/2`、`items=40`、`unfiltered=50`、`partial=false`、`omitted=0`、`errors=0`、`returned=2`。请求未携带认证头、Cookie 或 token，未调用写入、refresh、maintenance、force、clearCache，响应正文未保存，临时 harness 已删除。该证据只覆盖 node、sources 和两源 batch 的公开只读路径，不代表完整来源、事件、History、partial/error 或全部服务兼容性。


2026-12-20 在 HEAD `a30f7e1`（运行时代码基线 `cae460b`）补充 selector 只读审查。使用已验证目录中的 `36kr-quick`、column `tech` 和 type `realtime`，`latest=true` 且显式 source 的 batch 返回 HTTP `200`、约 `349` bytes；`decode_batch_for_request` PASS，`errors=0`，`requested/resolved=1/1`，items/unfiltered 为 `0/0`，`partial=false`，状态为 `Empty`。将显式 source 与 column/type 同时发送时，服务仍返回 HTTP `200`，但把请求扩展为 `23` 个 source，`requested/resolved=23/22`、`partial=true`、`omitted=1`、`errors=5`；request-aware decoder 因显式 source scope 与响应 echo 不一致而 fail-closed。随后使用 selector-only 请求（不发送 `sources`，仅发送 column/type、`limit=20`、`latest=false`）返回 HTTP `200`、约 `109,983` bytes；`decode_batch_for_request` PASS，`errors=1`，`requested/resolved=23/22`，items/unfiltered 为 `387/466`，`partial=true`、`omitted=1`，column/type echo 保持 `tech`/`realtime`。该证据表明服务端会按 column/type 展开来源，客户端必须保留 selector echo 并拒绝显式 source scope 的扩大结果；本次未携带认证头或 Cookie，未调用写接口，未保存响应正文、token、Cookie 或账户数据。仍不代表完整服务兼容性。

2026-12-21 在当前 HEAD `9373a9a`、Rust stable `1.100.1`（`aarch64-apple-darwin`）上补充一次低频、只读 History 搜索验收。临时 harness 使用 `build_article_search_request`、`UreqTransport` 和 `decode_article_search`，只请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`；HTTP `200`、响应 `7,928` bytes，decode PASS，`status=Ok`、`searchMode=Like`、query 为 `4` 个 UTF-16 units、`items=16`、`itemCount=16`、`errors=0`、`limit=20`，`source`/`since` 均未设置。16 条结果均未返回 `eventId`，因此未发第二个事件请求。响应只在进程内解析，未保存正文、token、Cookie 或账户数据；该证据只证明当前 article-search 只读路径通过，不代表完整 History/事件接口或完整服务兼容性。

2026-12-21 在当前 HEAD `6debf3d`（前置运行时代码基线 `8bf8453`）的 macOS Rust harness 上补充一次低频、只读 History article-search 验收。请求未认证且无 Cookie；临时 harness 使用 `UreqTransport`、`build_article_search_request` 和 `decode_article_search`，只请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`。HTTP 状态为 `200`，解码后 `status=Ok`、`searchMode=Like`、`items=16`、`itemCount=16`、`errors=0`、`event_ids=0`，因此未发事件 GET。响应只在进程内解析，未保存响应正文、token 或账户数据；未发写入、`maintenance`、`refresh`、`force`、`clearCache` 请求，harness 和 `/tmp` 临时文件已清理。该证据只覆盖 `article-search`；事件分页、其他查询条件、`partial`/`error` 响应和完整 History 兼容均未验证。S2 仍未通过。

## 2026-12-21 隔离真实磁盘满修复后复验

环境为 macOS 27.2.1 arm64、Rust stable 1.100.1、`aarch64-apple-darwin`。在隔离的 16 MiB APFS image `/Volumes/SiftivraFault` 中保留约 4 MiB 可用空间，真实填充触发 `ENOSPC`/`StorageFull`；第 62 次数据库写入触发 `disk_full_attempt=62`。

首次验收留下约 3.1 MiB 的部分 SQLCipher WAL，原 key 关闭重开返回 `EncryptedDatabaseRejected`。修复后，加密 Storage 使用 SQLite `DELETE` rollback journal，明文 Storage 继续使用 WAL。复验关闭 Storage、释放 filler 后，使用原 32-byte key 重开成功；baseline cache 和 reading state 均保留。数据库、filler 和 image 已清理，`disk6` 已 eject，系统盘未受影响。该真实隔离磁盘满恢复验收已通过；写入中断、内核崩溃、跨版本迁移和完整导出恢复仍需单独验收。

## 2026-12-21 隔离真实写入中断与受控崩溃重开复验

环境为 macOS `27.2.1 arm64`、Rust stable `1.100.1`、`aarch64-apple-darwin`。两个场景均使用隔离的 16 MiB APFS image；原 32-byte key 仅在 harness 进程内使用。

- **写入中断**：写入 `10 MiB` filler 后约 `5.6 MiB` 可用空间。writer 在 `in_write:1` 状态写入 `14 MiB` payload；强制卸载卷导致进程以 `SIGKILL (137)` 结束。重新挂载并释放 filler 后，使用原 key 重开成功，baseline cache/reading 保留，interrupted row 不存在。
- **受控崩溃**：真实返回 `SQLITE_FULL`，marker 为 `error:0/DiskFull`，进程 abort 状态为 `134`。释放 filler 后使用原 key 重开成功，baseline 保留，失败 row 不存在。
- **边界说明**：另一次无 filler 的 kill 在 `in_write:0` 后该行已经提交。该次只记录为提交边界，不算失败事务恢复证据。
- **清理**：所有场景结束后均执行 `diskutil eject /dev/disk6`；临时 image 和 harness 已删除，无残留进程或卷。

真实隔离磁盘满、写入中断和受控崩溃重开已通过；内核崩溃、跨版本迁移、完整导出恢复、正式 Keychain service/account、Keychain system lock/unlock/app restart lifecycle 和跨设备 recovery 仍未完成，S2 仍未通过。

S2-P1 本地存储适配软件验收已在候选 `c513481640263dbf1a500725f86dbc8dd4afd855` 通过，详情见 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md)。S2-P2 Rune Worker 接入的软件验证见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。S2-P3 跨进程恢复的 macOS 本地软件验收已通过，详见 [S2-P3 跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。P2 的 macOS 原生保存、Cmd+Q 和重开已复核。完整平台矩阵、实际 Force Quit 与发布验收仍待执行。阅读 Worker 的交互退出、会话结束和实际线程回收已有本地软件测试。合成子进程 SIGKILL 后的恢复已通过软件验证。实际 Force Quit 与完整平台恢复仍需独立验收。mock 来源目录刷新、`partial/error`、selector 和 request echo 向量已有软件测试记录。真实服务的完整兼容性仍有未验证范围。S2-P1 本地产品测试使用合成数据，不发起真实 LatestNews 请求。plain SQLite 故障、远端显式 opt-in、公开服务只读审查和差分审计已有记录。kernel panic、断电、完整主机恢复和跨设备实机操作仍未验收。正式 account/login、Keychain 生命周期和本机数据加密不属于当前 S2 门槛。

## S3 性能与三桌面平台（1–2 周）

执行同机器 A/B 基准、30 分钟及 2 小时长测；macOS 原生优先，再 Windows/Linux。落实混合 DPI、中文/英文输入、焦点、a11y、休眠、窗口退出；包身份、安装与回滚为正式发行门禁。退出：验收文档全部硬门禁通过；差异可复现，若两轮无收益审查退出，不强制移植。

## S4 iOS/Android（分别 1–2 周探索，独立门禁）

共享 UI 与 core，平台桥、触摸、安全区、动态字体、app lifecycle/进程死亡、网络切换、凭据及受限后台工作；先 iOS simulator/真机，再 Android emulator/真实中端机。签名仅在授权后操作。退出：各自真机操作、离线恢复、IME、VoiceOver/TalkBack、功耗与安装通过；一平台失败不阻断其他研究。

## S5 Web（1–2 周探索）

共享 Rune Rust 视图 + WASM host，独立 browser fetch/IndexedDB；验证 WebGPU 和 CPU fallback、部署 WASM MIME、首帧、网络和存储、可访问性、IME、CORS/CSP，主流浏览器实测。既有 LatestNews Web 完全不改；若 CORS 不允许，暂停对真实 API 的 Web 直连并先评审经授权的独立部署策略，不绕过限制。退出：真实浏览器通过功能与资源测试，未通过保留原 Web 版本。

## S6 产品功能对齐及发布（按差距估算）

按本文件开头 S6-A/B/C 及产品继承矩阵裁决：核心阅读等价、洞察、来源健康、设置与必要导出优先；关注、受控本地采集等增量按实际需求与独立 ADR 决定。同步、local/auto 或服务端演进必须另立 ADR。独立 app identity / profile，先并行试用；许可、商标及签名正式发行门禁齐备。不得默认替换旧客户端、移动旧 tag 或修改旧安装包。退出需用户批准。

## 变更控制

每阶段独立 PR、CI 必须绿、审查与变基合并；采用固定 rev + lock，更新 Rune 必须先跑上游相关回归及自身平台矩阵。不能运行/真实环境不可用要明确记为未验收。保存证据中的 commit、设备、工具链、运行命令、样本、失败/跳过原因和回退方案。每次只推进已完成门禁后的下一项，不跨越失败项。

## 信息源与筛选能力扩展（S6 独立提案）

PR #1 已在 `8314cc8` 合并，形成基于 Sip 固定源码研究的 R0 文档基线：[独立实现与阶段验收](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/information-pipeline-research.md)、[Source Registry 规范](source-registry.md)、[候选来源目录与授权审核](source-rights-and-catalog.md) 和 [源码证据](sip-source-research.md)。R0 只完成文档研究；R1–R6 是 S6 的候选子路线，必须等待 S2 通过、独立 ADR 和授权审核，不改变当前 S2 状态、Rune 锁定版本、LatestNews 远端契约或正式发布条件，不启动任何第三方采集。
