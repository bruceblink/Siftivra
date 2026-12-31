# Siftivra 主线开发计划与产品设计

产品名称统一为 Siftivra。2026-12-31 起，按[自主采集与 LatestNews 退役决策](08-local-collection-adr.md)实施。以下旧服务、远端接口与性能样本只说明迁移前行为及历史证据，不再定义产品依赖。

> 2026-12-25 设计调整：维护者批准重新设计 Siftivra。现有客户端与数据边界继续适用。产品定位、架构与阶段路线见 [Siftivra 产品定位、参考架构和开发路线](05-vnext-product-and-architecture.md)。本轮 V0 设计与独立契约已经验收，见 [V0 验收与领域身份 ADR](06-vnext-v0-acceptance-and-identity-adr.md)。V1 合成 Feed 到领域展示数据的切片已通过软件验证，见 [V1 合成 Feed 验收记录](07-vnext-feed-acceptance-record.md)。接入 Rune Feed 与详情前，先统一 Siftivra 和 RoamSend 的 Rune 与 Rune Components 固定版本，并验证两个产品的构建。随后验证窗口生命周期。本文件原有 S0–S6 仍记录旧运行时历史及现行边界。不得据此删除旧目录、迁移真实数据或改变 LatestNews 服务。

用户已选定先前版桌面界面作为后续开发的视觉基线。基线提交为 `c78931632f6d710d731b67bce1cc636b288240c1`，目录树为 `848cd048a620488817200a9ad7d007498fc4af84`。该版本的 Rune 为 `32ca207562f0f043d00773373f914f389ac7dc34`，桌面 `Cargo.lock` 的 SHA-256 为 `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e`。后续采集与展示沿用该界面的布局、语义颜色和操作位置。本轮领域处理、读取任务和测试继续推进。正式接入仍须满足依赖配对、构建和窗口验收条件。

2026-12-26 依赖审计核对了各仓库源码和锁文件。Siftivra 的 `apps/desktop/Cargo.toml` 与 `Cargo.lock` 固定 Rune `32ca207562f0f043d00773373f914f389ac7dc34`。RoamSend 根 `Cargo.toml` 的正式应用使用 GPUI 和 NSH。其 `experiments/rune-r0/Cargo.toml` 与锁文件固定 Rune 和 Rune Kit Core `080b6271e3f0d3e15b2d7c0a718265217a6a8084`，并引用 Rune Components 候选 `bc7a5291bcbfc8a2a7564adae6aaf68c41b417f2`。Rune Components 远端 `main` 的 `ad737fc9be82bda3a14175081ef9da32b34e2dd4` 仍将 `compatibility-policy.json` 标为开发中、未发布。远端发布和标签数量均为 0。此次核查覆盖源码、锁文件和发布记录，生产依赖配对仍待完成。领域逻辑继续接入用户选定的现有桌面界面。V1 新渲染与 Feed 原型替换、共享组件正式接入须满足双产品固定版本和发布条件，并分别验证构建与窗口生命周期。

用户已确认 `709e370` 的桌面样式为当前界面基准。深浅主题设置区、可拖动分隔线和底部卡片宽度按该版本保持一致。阅读库与快照恢复代码提交为 `96bb68a`。该批准不改变共享组件接入条件。

## 1. 使用范围与术语

本文是产品设计、架构边界和阶段顺序的唯一主线入口。专项协议、ADR、UI 规范、验收标准和历史记录保留各自的详细证据。修改阶段顺序或产品边界时，先更新本文，再更新受影响的专项文档。

- **工作区（Workspace）**指 Feed、Discover、History、Reading 和 Hidden 等界面。Rune 负责展示和接收操作，业务状态由 core 管理。
- **本地来源目录**负责来源身份、权利审核与用户启用。现有 SourceRegistry 在内存中运行，持久目录待接入。远端目录只属于待退役的兼容路径。
- **文章（Article）**与**已登记事件（Registered event）**有不同身份。客户端可显示候选事件，但不能把候选当作已登记事件。
- **软件验收**覆盖代码、合成数据、本地 HTTP 和无头检查。**原生验收**需要真实窗口、设备或安装包证据。两者分别记录。
- **Outbox**指本机阅读操作的独立持久记录。它支持本机恢复，不提供跨设备同步。

## 2. 产品定位与范围

Siftivra 的首要目标是帮助用户在有限时间内更准确地理解世界。公共概览不能由点击偏好决定。个人关注负责相关性，时间线负责变化，统计和原文负责核查。先用已有数据验证理解质量，再决定是否增加来源。详见[产品设计与需求分析](09-topic-and-event-tracking.md)。

产品不再以 LatestNews 为后端。固定当前 Rune 与 Rust 版本，复用已有采集器、调度器、阅读库和界面。旧路径仅留作过渡和回归，不扩展服务接口，不自动迁移用户数据。

| 优先级 | 范围 | 完成条件 |
| --- | --- | --- |
| P0 减少误判 | 事件与证据、公共简报、个人关注、长期对照和更正 | E1–E3：同源不重复计证，能核查数据并识别未知，能回看修订 |
| P1 深入理解 | 专题比较、覆盖盲区、可追溯 AI 摘要与公开讨论分析 | E4–E5：与普通列表和无模型版本比较，分别报告漏报和误判 |
| P2 候选增强 | 通知、同步、报告、网页和更多连接器 | 不预设账号、云服务、模型或商业模式 |

默认范围不包括电子书、英语学习、音视频创作、全媒体知识管理、泛社交连接器全集、自动事件注册、全文再发布、生产双写或自建账号服务。同步、旧数据迁移、正式账户和产品加密须单独批准。移动端和 Web 的发布范围以各平台实测为准。

## 3. 工作区与交互

首版先验证世界概览和个人关注两个独立入口。中间是一份有限简报，右侧展开事件、数据与证据。阅读器协助核查，不把未读量作为目标。以下为既有界面和历史验收，不代表新体验已经上线。

- Feed 使用来源与工作区侧栏、中央虚拟列表和右侧详情。刷新保留选择与滚动锚点，新项提示由用户决定是否跳转。来源归属、发布时间、加载、合法空、部分失败、陈旧缓存和错误分别显示。默认刷新离线样本。显式连接成功后，刷新只请求同一规范服务地址的当前来源范围。编辑地址后须重新连接。其他服务的目录在连接成功前不替换当前 Feed 来源。
- Feed 支持全部时间、最近 24 小时、3 天和 7 天。用户选择时间后，界面提示刷新以应用。一次刷新使用同一个 UTC 起始时间，所有来源批次共享该值。失败或部分结果保留原显示范围并提示状态。合法空结果清空旧列表。
- 桌面 Feed、连接和来源发现共用服务的 Retry-After 等待记录。服务返回有效的 429 或 503 等待时间后，同一服务的后续请求遵守该时间。界面保留已有文章和目录并提示等待。切换服务不混用等待记录。此项实现的原生窗口和完整回归结果须分别记录。
- Discover 区分远端目录与本地来源策略。默认展示离线测试数据，打开页面不启动第三方请求。审核状态和用户启用状态分别显示。
- 用户可在 Discover 选择 Load local mock sources，预览本地模拟采集结果。选择来源后，Refresh 运行该来源的采集任务。Return to Feed 恢复原 Feed 的来源、连接和阅读范围。
- History 按 term/source/since/limit 查询，显示实际 searchMode 和错误。已登记事件使用服务端游标继续加载。动态分页不保证固定快照。候选事件不提供已登记事件详情入口。
- Reading 与 Hidden 展示当前范围的状态。用户操作区分 SessionOnly、Saving、DurablyQueued、Applied、Unknown 和 Rejected。旧操作结果不能覆盖较新的操作。
- Insights 按能力逐步接入。设置和诊断只启用实际可用的操作，不泄露凭据。旧快照不能显示为实时结果。
- 保留已批准的三栏原型、语义颜色、扁平列表和窄窗口布局。标题栏使用原生窗口控件，主题按钮位于侧栏。窄窗口允许列表与详情堆叠。装饰分隔线与必要交互轮廓分别满足现有无障碍要求。保留键盘焦点、中文混排和辅助功能名称。
- 用户批准将 Settings 和 Account 入口放在侧栏底部。入口在主内容区打开对应面板，侧栏继续显示。Settings 包含现有 LatestNews 地址、来源发现和显式连接操作，可提供外观设置。打开或关闭面板保留阅读工作区与选择，不启动服务请求。Account 显示未登录状态。登录、同步和账单在服务获得独立批准前不可用，不收集凭据。正式账户、同步和迁移仍须单独批准。
- macOS ARM64 原生窗口已验证深色 Account、浅色 Settings、Back 焦点、Escape 返回和原来源及文章选择保留。模拟服务返回 503 后，Feed 和来源发现遵守 Retry-After；切换另一服务仍可连接。提交 `dd1a51e` 的离屏视觉采集 32/32 通过，其中 Settings 和 Account 为 16 张。构建摘要、请求和测试结果见[侧栏布局检查](ui/53-sidebar-theme-and-reader-layout.md#macos-原生窗口检查)及[离屏视觉采集](ui/53-sidebar-theme-and-reader-layout.md#离屏视觉采集)。其他平台仍需单独验收。
- 已选桌面基线保留 Today 标题、侧栏品牌同行主题按钮、固定搜索框、工作区和来源导航、时间与来源筛选、文章列表和右侧详情。深浅色均沿用现有语义颜色。选择文章后显示详情和阅读操作。本轮采集结果接入时沿用这些位置和状态反馈。
- 对比时在 macOS 原生窗口刷新先前版的 4 篇模拟文章，并通过 Down 选择文章检查详情。用户选定的截图展示未选中文章的状态。原生对比程序 SHA-256 为 `a131d3f9776c0b2d3e14826a09bcd2e5711d3054840da7a2303f42c0e99aba77`。先前版与本轮候选分别使用各自的模拟数据，在 1280×800 深浅色下生成选中详情的离屏图，渲染警告均为空。离屏对比不代替正式接入的原生验收。

UI 细节见 [UI 开发与验收规范](ui/development-and-acceptance-v1.md)、[侧栏主题与阅读布局](ui/53-sidebar-theme-and-reader-layout.md) 和 [UI 用例矩阵](ui/acceptance-matrix-v1.json)。移动端采用单栏详情栈，并分别验证触摸、安全区、动态字体和辅助技术。

## 4. 架构与数据边界

```mermaid
flowchart TD
  A[用户选择的本地订阅文件] --> B[后台有界 IO]
  C[获准的本地采集] --> B
  B --> D[契约与请求身份验证]
  D --> E[core 状态更新]
  E --> F[不可变视图状态]
  F --> G[Rune 界面与平台适配]
  G --> H[用户操作]
  H --> E
  H --> I[阅读 Worker]
  I --> J[主库与配对 Outbox]
  J --> E
```

| 组件 | 负责范围 |
| --- | --- |
| `siftivra-contract` | 数据结构、请求回显和来源/事件身份验证。拒绝无效外部数据 |
| `siftivra-api` | 请求构造、测试传输和有界 HTTP 读取 |
| `siftivra-core` | 纯业务状态、时钟、Feed、分页、阅读状态与虚拟列表。无 UI、HTTP 或 SQLite 依赖 |
| `siftivra-storage` | SQLite、范围隔离、导入导出、本机主库与 Outbox 恢复 |
| `siftivra-crawler` | 解析、Source Registry、来源策略与调度。真实请求必须单独获准 |
| `siftivra-crawler-transport` | 有界 GET、响应限制和取消，不分配远端来源身份 |
| `apps/desktop` | 固定 Rune revision 的视图、平台桥和后台 Worker。UI 不执行阻塞 IO |

请求、缓存和阅读状态应绑定 endpoint、node、account、profile 与查询范围。桌面来源目录、Feed 和 History 已使用节点发现的规范地址及自报 ID 区分范围。桌面节点请求和数据请求禁用重定向。切换服务后，旧结果不能写入新范围。节点 ID 未经认证，业务响应不携带节点 ID，发现与业务请求之间无法保证原子性。规范 URL 去重保留全部来源和稳定排序。合法空不使用旧数据回填，部分失败只使用同范围有效缓存，并标明状态。

后台任务遵守 [生命周期规范](background-task-lifecycle.md)。按范围合并刷新，限制并发和队列，取消或超时后拒绝过期结果。持久操作保留顺序和明确失败结果。仅兼容入口遵守 [LatestNews 接口约定](latestnews-contract.md) 的请求回显、错误和分页约束。动态事件分页校验身份、注册时间和游标，不承诺严格快照。

默认 SessionOnly。用户显式启用后使用本机 SQLite 和配对 Outbox。缓存可重新获取，用户状态不能按缓存清理。主库与 Outbox 的恢复、确认和失败行为见 [已批准的阅读状态 ADR](04-reading-state-durable-outbox-adr.md)。账户生命周期、Keychain 和正式产品加密不属于当前 S2 验收范围。禁止自动迁移真实数据或写入旧应用目录。

详细模块约束见 [架构技术说明](architecture.md)。固定 Rune revision、Rust 工具链与 Cargo.lock。升级依赖须单独验证原生回归。

V2 独立 URL 阅读库现在提供按稍后读时间查询的 `ReadingListKind::Later`，与收藏及隐藏列表分别读取。分页游标按完整阅读范围与列表类型隔离；取消稍后读不影响已保存的收藏状态。存储使用现有 `later_at` 字段，无须迁移数据库。宿主仍通过单一有界阅读 Worker 读取。该切片只覆盖存储和 Worker；桌面独立稍后读列表、原生工作流和共享 Rune 版本配对仍待验收。此切片不调整现有桌面界面。

V2 桌面阅读列表身份准备：宿主的分页游标、失败记录和显式继续请求统一按 `(ReadingScope, ReadingListKind)` 隔离。切换列表不会吞掉其他列表未提交的继续请求；分页失败等待显式重试，成功写入后仅失效受影响阅读范围的缓存游标。真实 SQLite 与有界 Worker 回归覆盖收藏、稍后读、隐藏、两个阅读范围，以及切换列表后的继续请求恢复。仍不新增稍后读工作区，不改变现有视觉基线，不改变数据迁移、共享依赖配对或原生验收条件。

## 5. 阶段顺序与当前状态

### 验证方向：新闻事件分析与独立采集

L1 文件预览后，先用本地样本开展 E1 事件与证据分组，再验证 E2 双入口与回访、E3 Rune 查证流程。E4–E5 待首版评估。详见[产品需求与验收](09-topic-and-event-tracking.md)。L1–L4 是数据基础，不要求完成全部采集功能才验证理解质量。

1. L1：本机 RSS/Atom 原始条目直达 URL V1 和 Feed。文件预览已在 PR #25 合并；Discover 接入仍待实现。不得先按旧规则合并 URL。
2. L2：在本机持久化来源、权限和订阅；支持预览后确认及 OPML 往返。接入已审核端点的直连刷新、条件请求、失败退避、停止与恢复。
3. L3：接入 Today、搜索、历史及阅读状态。实测离线重启、多源部分失败和来源切换。与 S3 原生验证并行，不以旧服务作为前置。
4. L4：按 ADR 08 做无旧服务验收，移除旧运行时调用和配置。旧基线保留只读，不用兼容模式掩盖失败。

以下 S0–S6 是已有工程及平台验收记录。历史通过项不自动转为 L1–L4 通过。

| 阶段 | 工作与退出条件 | 状态 |
| --- | --- | --- |
| S0 | 独立仓库、纯状态机、固定依赖、离线探针和基础验收 | 已通过，见 [S0 记录](s0-acceptance-record.md) |
| S1 | macOS 显式只读 Feed、来源选择、刷新和原生交互 | 已通过，见 [S1 记录](s1-acceptance-record.md) |
| S2 | 历史分页、来源范围、数据一致性、阅读持久化与故障恢复 | 当前模拟数据与本地软件范围通过，LP-T01–04 通过。正式发布、共享 Rune 依赖配对及平台条件仍待完成，见[当前验收记录](06-vnext-v0-acceptance-and-identity-adr.md#v2-桌面阅读接入记录) |
| S3 | 同设备性能对照，macOS 优先，Windows/Linux 分别验证原生窗口、输入、辅助技术和安装恢复 | macOS 模拟来源读取、正常重启、指定强制退出恢复及远端读取退出回收切片已验证。超时场景报告未回收任务。性能对照、系统会话结束和其他平台仍待验收 |
| S4 | iOS/Android 分别探索与验证触摸、生命周期、网络和恢复 | 待平台验证 |
| S5 | Web/WASM 适配、浏览器存储、输入、辅助技术与 CORS/CSP | 仅开放可直连来源与本地导入，不依赖 LatestNews |
| S6 | 本地洞察、来源健康、设置与导出、发行审查 | 待本地闭环及适用平台验证 |

S3 已使用同一组离线合成输入核对固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 的聚合结果。30 个来源、3000 和 10000 条已加载文章的数量、来源映射和顺序均通过。正常 Feed 页面限制为 120 条，初显 40 条。上游单批响应最多包含 100 个来源，每源最多 30 条。样本不代表合法的单批网络响应。Siftivra 的 `cfg(test)` 软件测试在两组样本中均挂载 11 个文章行。筛选 `source-01` 后分别得到 100 和 334 条，均挂载 14 行。此项只验证聚合和测试运行时的列表行为，S3 同设备性能和其他平台验收仍未完成。

使用已在本机安装依赖的 LatestNews 仓库，离线提取固定提交到临时目录。探针核对 `tsx` 和 `zod` 与该提交的锁文件，拦截 Node 的 `fetch` 和 `Socket` 连接，并禁止 Git 懒取。探针不修改上游工作树。macOS 可用系统沙箱拒绝测试进程的网络访问。运行如下。

```sh
sample_dir=$(mktemp -d)
python3 scripts/performance/generate_feed_fixture.py --rows 3000 --output "$sample_dir/feed-3000.json"
python3 scripts/performance/generate_feed_fixture.py --rows 10000 --output "$sample_dir/feed-10000.json"
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' \
  node scripts/performance/check_latestnews_loaded_feed.mts /path/to/LatestNews "$sample_dir"
for rows in 3000 10000; do
  /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' \
    /usr/bin/env SIFTIVRA_S3_FEED_FIXTURE="$sample_dir/feed-$rows.json" \
    cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline \
      s3_synthetic_feed_external -- --ignored --nocapture --test-threads=1
done
```

不使用 macOS 沙箱时，单组桌面测试命令为 `SIFTIVRA_S3_FEED_FIXTURE="$sample_dir/feed-3000.json" cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline s3_synthetic_feed_external -- --ignored --nocapture --test-threads=1`。其他平台须另行限制网络访问。

S3 原生单侧记录基于 `f215614a879ee56ce2a0894bf3f4b178630210b4`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。环境为 macOS 27.2.1（26B131）、ARM64、Apple M5 Pro、使用电池、3456×2234 Retina、标称 120 Hz、系统字体。Rust 1.100.1 的 `cargo build --manifest-path apps/desktop/Cargo.toml --release --locked --offline` 通过。使用 SHA-256 为 `7c108fa715f727ee02ad180caf988b4e7d2b93af30f0053c199e0e99370bac0f` 的 3000 条样本启动本地测试服务。真实窗口收到 30 来源各 4 条，共 120 条。筛选 `source-01` 显示 4 条，切回全部显示 120 条。收藏并标记首篇已读后，Cmd+Q 退出，确认进程结束。用同一隔离 profile 重开并连接同一端口后，Reading 恢复 `Synthetic article 000001`，显示 Saved 1、Read 1。

首次连接的服务日志序号 1–3 为 3 次 HTTP 200 完整写出，共 24914 字节。服务端写出不证明客户端已完整消费。一次原生进程内存样本为 102499456 字节。尚无双端配对、冷热中位数、帧率或输入到呈现数据。其他平台与完整性能验收仍待完成。

### 本轮 History 等待与远端读取退出检查

代码提交 `e1a91808f7304d33b1d767d9199ba03d96777511` 将 History 搜索和事件分页接入共享 Retry-After。提交 `70925589801eaf7f254ec3d92fd367ec2e15012a` 跟踪退出时的远端读取任务。使用后者构建的 release 程序 SHA-256 为 `ee836bb6f03722bcab88f222078d57bc5eb5ba82541de6d7a07723074d53ee3f`。桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。环境为 macOS 27.2.1 ARM64。测试使用独立应用和隔离目录，仅访问本地模拟服务。

在原生窗口搜索 `rust`，加载已登记事件第一页。服务对 `after=event-row-1` 返回 HTTP 503 和 `Retry-After: 10`。立即重试显示等待 10 秒，第一页保留，服务未收到新请求。到期后再次请求相同游标，HTTP 200，第二页追加成功。原始 History 日志 SHA-256 为 `b8b78f277c6326e71d6e519e70edac8cbd31e51727d6be4e886f5d9b709bbe8c`。

退出测试先显示 30 个来源的 120 篇模拟文章，再挂起批次响应并按 Cmd+Q。允许服务完成响应时，日志先记录 `remote read shutdown active=1`，随后服务写出完整 HTTP 200，应用记录 `remote read worker joined task_id=2 result=2`。从按键发出到确认进程消失为 109 毫秒。超时场景在 2 秒预算到期时记录 `remote read worker unreaped`，应用记录远端读取清理未完成。服务在进程退出时收到 EOF。按键发出到确认进程消失为 2148 毫秒，包含检查工具开销。此前 `244212b` 在相同设置下约 140 毫秒退出，缺少远端任务回收证据。两次检查不用于性能排名。回收、超时和时间线原始证据 SHA-256 分别为 `d05c89cfd1870e1f3594f4e96c7fe79b6bd81268ced2c9444ff31ca808991eb3`、`88de8b4abb2eaa245208c278c7e449525e7da3dec03d7bcc3bf0dd3d4ab02fbf`、`a33f0cc16a28747572255cc0f838b651159ad7a3a8517177e0b90cf882c8e299`。

本轮 Rust workspace 测试、严格 Clippy 和格式检查通过。桌面测试 539 项通过，1 项既有测试默认跳过。视觉脚本 59 项、性能脚本 17 项通过。上述退出检查覆盖交互退出的远端读取回收与超时，阅读持久化恢复、系统会话结束、完整 S3 性能对照和其他平台仍待验证。

固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 在隔离副本中完成离线 ARM64 生产优化构建，使用 Node 24.24.0、pnpm 12.21.0 和 Electron 44.9.0。固定 pnpm 版本已通过压缩包 SHA-512 核对，使用预先比较过的本机依赖缓存。对照输入 SHA-256 为 `7c108fa715f727ee02ad180caf988b4e7d2b93af30f0053c199e0e99370bac0f`，旧客户端仅在模拟数据中使用 `ext.siftivra-s3.*` 来源别名，保留标题、日期、URL 和数量。最初的回环沙箱启动在 Chromium 的 SingletonSocket 绑定及渲染沙箱初始化时失败。将系统沙箱限制到指定端口后，Chromium 内部沙箱仍无法初始化，模拟服务收到 0 次请求。

### S3 配对服务与内存采集

`loopback_feed.py --paired` 为两个客户端提供同一份 30 来源、每来源 4 篇的模拟数据。`ready.json` 的 `siftivra_url` 使用 `127.0.0.1`，`latestnews_url` 使用 `localhost`。两者均连接同一回环端口。服务按主机名选择来源标识，LatestNews 使用 `ext.siftivra-s3.*`，目录还按其接口格式设置颜色与间隔。文章标题、日期、URL、顺序和数量保持一致。请求日志记录客户端和连续序号。记录只反映服务处理和写出情况，客户端是否消费需另行核对。配对报告按客户端和序号范围检查日志归属，保留失败请求。

在 macOS ARM64 上，使用已确认的应用根进程 PID 采集一次进程组物理内存。采集程序读取 `ps` 的 PID 和 PPID，逐进程调用 `footprint`，并检查采集期间进程组是否变化。输出包含归一化进程头、数值、文件 SHA-256 和单调时钟起止时间。失败时保留已取得的证据和失败原因。内存是各进程 `phys_footprint` 之和，可能重复计算共享映射。运行前须核对根 PID 属于本次测试应用。

```sh
service_dir=$(mktemp -d)
python3 scripts/performance/loopback_feed.py --paired --fixture "$sample_dir/feed-3000.json" \
  --ready-file "$service_dir/ready.json" --log-file "$service_dir/requests.jsonl"
```

在另一终端将 `app_pid` 设为本次测试应用的根进程 PID，使用同一 `service_dir` 运行以下命令。

```sh
python3 scripts/performance/capture_native_footprint.py \
  --pid "$app_pid" --out "$service_dir/footprint-01"
```

`capture.json` 中的原始文件路径相对于采集目录。写入配对报告时，在每个 `raw` 路径前加采集目录名，并将 `metric.raw` 改为该次尝试的 `raw` 数组索引。采集区间表示读取内存数据所用时间。首条可见、输入到呈现和帧间隔需要独立的原生证据。

配对服务和报告的客户端归属检查见提交 `06d4b9d8a1f2d52eb8c552625c1f8e3e92174d6e`。进程内存采集工具见提交 `24eb23aa219bb1be2226941676cd0e2ffa13434f`。本轮性能脚本 23 项测试通过。

在独立目录启用仅允许指定回环地址的 HTTP 代理，并显式配置 LatestNews 测试端点后，macOS 原生窗口显示 LatestNews 阅读洞察。仓库内的配对服务收到带 `latestnews` 标记的来源目录请求，返回 HTTP 200，共 30 个来源。其他未提供的数据接口返回预期的 HTTP 404。代理拒绝 CONNECT，Cmd+Q 后确认窗口关闭。该代理未提供系统级网络隔离证据。此次目录检查尚未加载旧客户端 Feed，尚无双端配对计时数据。

本轮 macOS 27.2.1 ARM64 原生窗口检查使用源码 `7092558` 的 release 程序，SHA-256 为 `ee836bb6f03722bcab88f222078d57bc5eb5ba82541de6d7a07723074d53ee3f`。使用新的隔离阅读目录并显式启用本地阅读。选择 `source-03` 后显示 4 篇，收藏并标记 `Synthetic article 000003` 为已读。Cmd+W 关闭最后一个窗口，确认进程结束。使用同一目录重开并显式连接同一本地服务，Reading 显示同一文章及 Saved 1、Read 1。两次正常连接共记录 6 次 HTTP 200。返回 Feed 后显示 120 篇。一次单端内存采集为 `148440096` 字节，采集区间为 `70.839459` 毫秒。该数值仅对应此窗口和采集时刻，尚无双端配对计时。

使用仓库内的 `--paired` 服务重新连接 Siftivra 后，原生窗口显示 120 篇。服务记录 node、目录和批次共 3 次 HTTP 200，响应写出 24914 字节，来源数为 30。日志的客户端标记为 `siftivra`。该新端点的 Reading 显示 Saved 0、Read 0，先前端点的已保存文章仍属原范围。此次单端内存为 `147620920` 字节，采集区间为 `69.654875` 毫秒。

本地测试服务可使用上述样本启动。`--port` 固定端口，便于退出后重新连接。服务通过 Ctrl+C 停止。使用新的临时目录保存 ready 文件与日志，避免覆盖既有记录。

```sh
service_dir=$(mktemp -d)
python3 scripts/performance/loopback_feed.py --fixture "$sample_dir/feed-3000.json" \
  --ready-file "$service_dir/ready.json" --log-file "$service_dir/requests.jsonl" --port 60990
```

在另一终端使用隔离的 `SIFTIVRA_READING_PROFILE_DIR` 启动已构建的桌面程序，在设置中显式启用本地阅读并连接 ready 文件中的地址。原生配对记录使用 `native_samples_report.py` 的 `--example` 生成未测模板，填写实际版本、环境、原始文件摘要和每次尝试。`--conditions` 输出场景摘要，报告保留失败与噪声。未测指标须填写原因。原始文件放在输入 JSONL 所在目录内。配对运行需交替两端顺序，冷热各至少 10 对，每个交互场景至少 7 对。

```sh
python3 scripts/performance/native_samples_report.py --example > "$service_dir/pairs.jsonl"
python3 scripts/performance/native_samples_report.py "$service_dir/pairs.jsonl" --conditions
python3 scripts/performance/native_samples_report.py "$service_dir/pairs.jsonl" --output "$service_dir/report.json"
```

模板不包含实测结果。`--require-complete` 可检查最低配对数量。报告不自动判定性能目标通过。原生呈现、GPU 和功耗需要独立的原始证据。历史 LatestNews 对照仍需独立采样。

### S3 原生已加载文章与 CPU 采样

使用 `native-perf` 构建隔离的桌面测试程序。`SIFTIVRA_S3_NATIVE_FIXTURE` 指向生成的样本文件，`SIFTIVRA_READING_PROFILE_DIR` 指向独立阅读目录。测试场景将已加载文章送入桌面状态和正常视图，不发送刷新请求。使用以下命令构建程序。

```sh
cargo build --manifest-path apps/desktop/Cargo.toml --release --locked --offline --features native-perf
```

在 macOS 27.2.1、Mac17,8、Apple M5 Pro、ARM64、3456×2234 Retina、接通电源的环境中，原生窗口分别显示 3000 篇和 10000 篇。两组均有 30 个来源。选择 `source-01` 后分别显示 100 篇和 334 篇，返回全部来源后恢复 3000 篇和 10000 篇。两份输入的 SHA-256 分别为 `7c108fa715f727ee02ad180caf988b4e7d2b93af30f0053c199e0e99370bac0f` 和 `783bb0856277152b378a8615ff831035a90e00e01478347eff676e14d31b57ad`。程序 SHA-256 为 `565b1f267d0ba773451bf414c0ac611664edfd8f815791f069d35f9dbd4dc5aa`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。测试场景见提交 `16b00ce45a4fe57371bb7d4ab7e44ae3ecd5ccc7`。默认桌面测试通过 543 项，启用该功能后通过 546 项，两组各默认跳过 1 项。两种配置的严格 Clippy 和 release 构建均通过。

窗口注册在禁止网络的系统沙箱中失败。实际窗口检查使用独立阅读目录，未启用系统级网络隔离。大规模样本从本地文件加载，不经过来源接口。

固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 的临时测试构建将同一份 JSON 注入 Feed 查询初始数据，关闭该页面的网络请求。测试使用独立目录和不可用的回环代理。Node 24.24.0、Electron 44.9.0 的原生窗口显示 30 个来源。两组样本经 `source-01` 筛选和返回后，匹配数依次为 3000、100、3000 和 10000、334、10000。两组初次载入均为 40/120，3000 组单源为 40/100。两端首篇均为 `Synthetic article 000001`。测试补丁 SHA-256 为 `4864f03d2f3e4a82de7658128b0db2d2a49fe55abe8a96374ea6cca8b018db2d`，打包清单 SHA-256 为 `c6231e6e5e208ee72c4a4203c642131e6aae332f3731d4b6dbe2e7739b0079a6`。首次构建缺少 `package.json`，窗口未进入渲染页面。修正临时包后完成检查。

在返回全部来源并等待窗口空闲后，使用测试应用的根 PID 采集 CPU 和内存。以下命令中的 `app_pid` 和 `service_dir` 分别指本次测试进程和新建的采集目录。

```sh
python3 scripts/performance/capture_native_cpu.py --pid "$app_pid" --seconds 1 --out "$service_dir/cpu.json"
python3 scripts/performance/capture_native_footprint.py --pid "$app_pid" --out "$service_dir/footprint"
```

CPU 工具按两个采样点的进程 CPU 时间差和单调时钟间隔计算使用率，单核满载为 100%。两个采样点须包含相同进程组。仅在采样区间内创建并退出的子进程无法计入。两次各 1 秒的空闲采样中，3000 篇的 CPU 使用率为 `0.036365%`，内存为 `150963256` 字节。10000 篇的 CPU 使用率为 `0.022592%`，内存为 `138773584` 字节。数值仅对应各次采样。冷热各 10 对、每个交互场景 7 对、相同条件的电源与窗口设置、呈现和 GPU 记录、持续运行及其他平台检查仍待完成。

LatestNews 返回全部来源后，3000 篇的空闲 CPU 使用率为 `0.151758%`，内存为 `225596840` 字节。10000 篇的 CPU 使用率为 `0.154374%`，内存为 `277436032` 字节。测试构建将样本打包进程序，Siftivra 从外部文件读取。两端窗口尺寸、主题和列表展示方式不同。上述单次采样用于检查工具与数据，不支持性能排名。CPU 采集和报告脚本见提交 `01f9575be6949d428caa57ccb6e2ddea7bbde59b`，共 26 项测试通过。两端共四组 CPU 和内存原始采样已重新计算核对。该 Mac 的 `xcrun` 未找到 `xctrace`，呈现时间记录仍待可用的采集工具和实测。

### S3 正常 Feed 双端原生检查

在同一台 Apple M5 Pro、macOS 27.2.1（26B131）、ARM64 Mac 上，通过本地配对服务向两端提供同一组 30 来源、120 篇合成文章。输入 SHA-256 为 `7c108fa715f727ee02ad180caf988b4e7d2b93af30f0053c199e0e99370bac0f`。Siftivra 候选 `76bf7eacd286bdbc3e435dc905fb7976818077c3` 的 release 程序 SHA-256 为 `9d14586985f0d17b5ceb4879e22a9d94559980d49d55a64da008396acc2a5713`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。深色原生窗口显示 120 篇和来源目录。选择 `source-01` 并刷新后显示 4 篇，目录保留。服务日志序号 6–7 记录单来源请求。切回全部来源并刷新后恢复 120 篇，日志序号 8–9 记录全量请求。

LatestNews 固定在 `de296df70c427be159539793e03f533a9208a96a`。临时构建仅设置隔离启动路由和 30 个预设关注来源，使用原有请求、响应验证和渲染路径。浅色原生窗口显示 30 个来源、120 篇、已显示 40/120，以及首篇 `Synthetic article 000001`。适配补丁 SHA-256 为 `26d07ddb494964d816681c6994d08fb51609b071407b2778fbfe532e87beb158`，输出清单 SHA-256 为 `3909d9a015572444857a2701b99e9b8ce1dbe3d95ac38775da0cc880c946e7f2`。两端使用独立测试目录。

Siftivra 首次连接的服务日志序号 1–3 共 3 次 HTTP 200，写出 24914 字节。LatestNews 序号 10–12 共写出 26161 字节，其中 2 次 HTTP 200 共 26135 字节，另有本地 `/api/v1/auth/capability` 返回预期 HTTP 404，写出 26 字节。代理拒绝一次 CONNECT。服务写出量不代表客户端完整消费量。请求日志 SHA-256 为 `ce9b3fbc3fbcf33715c428178c45f2a4775346ae8696c702c7e4280d801a9f52`，代理日志 SHA-256 为 `f9ea4bb886760333f2415e867ae8a8cf1c654f38158820cbacc5963418ab9e50`。Siftivra 窗口为 3456×2056 像素，LatestNews 为 2560×1700 像素。两端主题也不同。此项确认相同输入的功能路径，完整性能配对仍待验收。

macOS ARM64 持续采样工具按固定时钟间隔采集一个应用进程组的 CPU 和物理内存。默认采集 120 槽，每槽间隔 15 秒，共 30 分钟。每槽保存原始数据与 SHA-256。失败、错过或中断的槽位保留在报告中。根进程退出或身份变化时停止，剩余槽位记为未执行。运行时使用已确认的应用根 PID 和尚不存在的输出目录。工具见提交 `6c058b9`。

```sh
python3 scripts/performance/capture_native_sustained.py --pid "$app_pid" --out "$service_dir/sustained"
python3 scripts/performance/verify_native_sustained.py "$service_dir/sustained/summary.json"
python3 -B -m unittest discover -s scripts/performance -p 'test_*.py' -q
```

离线核验工具检查原始文件 SHA-256，重算 CPU 使用率和进程组物理内存，并核对槽位时序及终态。输出单端 30 分钟采样状态，完整 S3 验收仍需其他证据。新增核验工具后的 Python 性能脚本 45 项测试通过。

只读核验已覆盖上次中断保存的 94 槽和本次运行中的前 25 槽。完整终态仍需单独确认。

本轮性能脚本 34 项测试通过。macOS ARM64 使用 LatestNews 根进程短测，2/2 槽通过。30 分钟持续运行结果须单独记录。冷热配对、交互呈现、GPU、功耗和其他平台验收仍待完成。

#### 单端持续采样中断记录

使用上述采样命令，对候选 `76bf7eac` 的 Siftivra 原生窗口采集 30 来源、120 篇合成 Feed。默认间隔 15 秒，计划 120 槽。进程结束前保存了 94 槽，序号 0–93 均记录为成功。`summary.json` 仍为 `running`，未写入终态，余下 26 槽未采集。最后一次摘要写入时间为 2026-12-26 16:00:00（UTC+8）。

复核 376 个原始文件的 SHA-256，并核对 CPU 和内存数值。已保存样本的 CPU 使用率为 0–2.461674%，进程组物理内存为 82232328–119505928 字节。第 58 槽附近另一个应用进程短暂启动，可能影响该时段及后续样本。保留全部已记录样本。摘要 SHA-256 为 `be4c2c038ff793dd976a0b02927f512712cd4b0e54ea7029dbc6cde96b16ff5a`。完整 30 分钟采样和双端持续配对仍待复测。

#### 单端 30 分钟持续采样复测

候选 `9c3f10a2b24cac366849b067cf3ef523b1f584df` 的 tooling 构建完成 30 来源、120 篇本地 Feed 的单端采样。程序 SHA-256 为 `13fb2d425d474f5200494cd9760179419df806389ce81f83cc3ee57b189a248f`。窗口为 1280×850 点，追踪关闭。请求主题为浅色，起始 tree 的主题按钮显示当前为深色。设备为 Apple M5 Pro、macOS 27.2.1 ARM64，内屏 120 Hz，开始和结束时均使用电池。

采样持续 1800.005 秒，120 槽均成功，间隔 15 秒。480 个原始文件通过摘要和数值核验。CPU 使用率 p50 为 0.002623%，p95 为 0.0049425%，最大值为 0.239818%。进程组物理内存 p50 为 79168544 字节，p95 为 84395859.2 字节，最大值为 84542496 字节。退出得到确认，隔离应用进程已回收。`summary.json` SHA-256 为 `08be3786c6ce53024ea5a5ceae31661332160a5edadabe8746a24b92a021a480`，核验摘要 SHA-256 为 `67987dc8d241e4b18e659bf15d2179b5b9758fb71b5e0d5a67994a70fdabbc22`。单端采样终态通过，双端持续配对、固定 60 Hz 和实际呈现目标仍待验收。

#### 显示与供电条件

本机只读显示检查记录活动内屏为 1728×1117 点、3456×2234 像素、120 Hz，使用电池。同尺寸的系统显示模式包含 60 Hz，可用于后续实验，本次未切换。

#### 冷暖启动配对采集入口

使用 `node scripts/performance/collect_native_startup_pairs.mjs /absolute/config.json`。配置中的 `siftivra_binary`、`latestnews_build`、`ready_file`、`request_log`、`out` 使用绝对路径，并填写两端提交和锁文件摘要、Siftivra 程序摘要、窗口尺寸、主题及回环代理地址。使用固定 LatestNews 的本地构建和 Playwright、配对回环 HTTP 服务，以及仅允许该服务的代理。可提供绝对路径的 `display_evidence`。

工具生成 `manifest.json`。冷、暖各运行 10 对为默认值，交替两端顺序。冷启动每次使用新的隔离 profile。暖启动先分别预热两端，再复用各自 profile 重启。记录实际窗口尺寸、主题、内容就绪时间、CPU、内存、请求和退出结果。首条物理呈现与输入到呈现延迟需要独立取证。

Siftivra 的 `remote-light` 场景仅在 `native-perf` 功能下可用，只接受明确的回环地址，并从启动时设置产品浅色主题。构建使用 `--features native-perf,rune/tooling`。此前 `--theme light` 改变系统主题，已保存的持续运行起始 tree 中产品主题按钮仍显示深色。新增采集脚本的 9 项 Node 单元测试通过。

本机执行 `cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --features native-perf,rune/tooling -- --test-threads=1`，548 项通过，1 项已有大型外部数据测试默认跳过。同一功能组合的严格 Clippy、release 构建和 Cargo fmt 检查通过。Siftivra release 程序 SHA-256 为 `e66c09dfc7950a21f0887a0a6aca2819557067acbf5e252f86f1f5e33ce9f42a`。

Siftivra 原生窗口预检在临时 60 Hz 模式下显示 120 篇，内容区为 1280×818 点、缩放 2 倍、浅色主题。首篇为 `Synthetic article 000001`，视口行边界为 `[233.6, 378.1, 432.8, 104]`，正常退出码为 0。此前 LatestNews 的独立预检使用 120 Hz。

2026-12-26 的固定 LatestNews 原生窗口预检显示 120 篇，首篇为 `Synthetic article 000001`。内容区为 1280×818 点、缩放 2 倍、浅色主题，正常退出码为 0。独立显示模式短测临时切换至同尺寸 60 Hz，读回后退出并观察到恢复 120 Hz。该短测未启动应用。

#### 冷暖启动配对结果

候选 Siftivra `ff170aedf9e5e2083947d176c855d0abbc01db1e` 与 LatestNews `de296df70c427be159539793e03f533a9208a96a` 完成冷、暖各 10 对采集。交替两端顺序，共 40 次测量和 2 次预热。两端均为 1280×818 点、缩放 2 倍、浅色、60 Hz、使用电池，加载同一批 30 来源、120 篇。结束后恢复 120 Hz。Siftivra 程序 SHA-256 为 `e66c09dfc7950a21f0887a0a6aca2819557067acbf5e252f86f1f5e33ce9f42a`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。LatestNews 主程序 SHA-256 为 `5709cfca4ea27b4074bcd79461ab2b977a2792cf3e6a05ac90c02c9b66de1a9a`，锁文件 SHA-256 为 `80cb322e21e99803102d438d474a91736ac379217ee0806d7b3c64ab5f36f8cc`。

内容就绪时间从启动调用计时，单位为 ms。分位数按排序后的 `(n−1)q` 线性插值。CPU 和物理内存列为各组 p50。

| 场景 | 客户端 | 就绪 p50 | p95 | p99 | max | CPU % | 物理内存字节 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 冷 | Siftivra | 231.483 | 250.634 | 250.843 | 250.896 | 0.537673 | 83354656 |
| 冷 | LatestNews | 471.953 | 748.877 | 887.538 | 922.203 | 3.134159 | 371750288 |
| 暖 | Siftivra | 231.075 | 249.387 | 256.120 | 257.804 | 0.4500485 | 82109472 |
| 暖 | LatestNews | 452.015 | 517.619 | 556.309 | 565.982 | 3.220806 | 382432680 |

冷、暖清单分别核对 130、132 个原始文件。每次测量均收到一次完整 Feed 响应。Siftivra 每次记录 3 次 HTTP 200，共写出 24914 字节。LatestNews 每次记录 2 次 HTTP 200 和 1 次 HTTP 404，共写出 26161 字节，其中成功响应为 26135 字节。暖启动复用各端 profile 后仍发起 Feed 请求。清单 SHA-256 分别为 `b3eb58c7e5bef546fb8b902545e748091d954bd500924b9b0b36cdbe47d73ac4` 和 `0e2ab4aa7676fa761873eceed0160c8b6c9195adf3c1a03a534fe884413737e5`。完整物理首屏和交互呈现、GPU、功耗、双端长时前台条件及其他平台仍待实测。

#### 60 Hz 双端持续资源采样

Siftivra `ff170aedf9e5e2083947d176c855d0abbc01db1e` 与 LatestNews `de296df70c427be159539793e03f533a9208a96a` 使用同一批 30 来源、120 篇合成文章。输入 SHA-256 为 `7c108fa715f727ee02ad180caf988b4e7d2b93af30f0053c199e0e99370bac0f`。Siftivra 程序 SHA-256 为 `e66c09dfc7950a21f0887a0a6aca2819557067acbf5e252f86f1f5e33ce9f42a`，LatestNews 主程序 SHA-256 为 `5709cfca4ea27b4074bcd79461ab2b977a2792cf3e6a05ac90c02c9b66de1a9a`。两端依次运行，窗口为 1280×818 点、缩放 2 倍、浅色。显示模式起始记录为 60 Hz，供电为电池。

两端各采集 120 槽，间隔 15 秒。采集和离线核验均以退出码 0 结束，窗口正常退出。资源核验报告 SHA-256 为 `e53fb14e82a7f687d5c0159b254258523c736e518e054e154da38b209f24ab9f`。

| 客户端 | 成功槽位 | 时长（秒） | CPU p50（%） | CPU p95（%） | 物理内存 p50（字节） | 物理内存 p95（字节） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Siftivra | 120/120 | 1800.001 | 0 | 0 | 99255328 | 99255328 |
| LatestNews | 120/120 | 1800.008 | 0.1308 | 0.36382315 | 175822296 | 177002763.2 |

Siftivra 的 20 次离散前台观测均显示测试进程非前台，覆盖约第 40–116 槽。另一次窗口检查记录窗口已显示且被遮挡。观测间隔内及更早时段的状态未知，LatestNews 没有对应前台观测。进程物理内存之和可能重复计算共享映射。当前数据不足以比较两端资源优势。物理呈现、交互延迟、GPU、功耗、持续前台条件和其他平台仍待验证，完整 S3 状态为 `NOT_EVALUATED`。

**下次双端复测：按槽记录前台状态。** 在 macOS ARM64 上分别指定两个客户端的应用根进程和不同的新目录。保持两次采集参数一致：

```sh
python3 scripts/performance/capture_native_sustained.py --pid "$APP_PID" --out "$OUT" --observe-frontmost
python3 scripts/performance/verify_native_sustained.py "$OUT/summary.json"
```

每个成功槽在 CPU 采样前和物理内存采样后各查询一次 AppKit 的前台应用。工具不激活窗口，不记录其他应用的名称或进程号。每次查询最多等待 1 秒，计入原槽位预算。核验器检查 `frontmost.json` 的摘要、进程身份、槽号及观测时间。报告的 `frontmost_slots` 只统计资源采集成功的槽：

- `both`：两次均为目标应用。不证明期间持续在前台或窗口未被遮挡。
- `other`：至少一次明确为非目标应用。另一点未知时也归入此类。
- `unknown`：未发现明确的非目标观测，但至少一次无法判断。
- `unobserved`：未启用观测或使用旧版记录。旧记录不补造观测值。

不得删除非前台或未知槽后排名。失败、错过和未执行的槽仍在 `counts` 单列。探针自身可能干扰采样，不能将开启与未开启探针的结果直接比较。下一步仍需核对遮挡、刷新率、工作负载和共享内存；即使全部为 `both`，也不表示 S3 通过。

#### 原生呈现时间取证

Siftivra `eb7bedbb7ca182bb679715fd614608c7668f5564` 的 debug 程序通过 `--scene remote --native --trace <文件> --frames 180` 采集。测试使用本地 HTTP 的 30 来源、120 篇 Feed，窗口为 1728×1028 点，缩放 2 倍，刷新率 120 Hz。强制连续绘制产生 180 帧记录，其中 179 帧确认呈现，1 帧的呈现时间为空。178 个呈现间隔的 p50 为 16.667 ms，p95 为 25.000 ms，p99 为 28.834 ms，最大值为 66.667 ms。首篇 `item-source-01-item-000001` 的行在第 0 帧有视口内布局记录。第 1 帧未出现该行的更新或移除记录，首个非空 `present_ms` 为跟踪开始后 192.795 ms。此判断使用 Rune 增量记录的行状态。

LatestNews `de296df70c427be159539793e03f533a9208a96a` 使用隔离配置及 Electron 44.9.0，通过 Chromium 启动追踪采集 20 秒。原始 trace 有 34467 个事件，其中 84 个 `Display::FrameDisplayed` 均缺少 `display_trace_id`。按整数 ID 核对，83 个生成帧 ID 中 81 个出现在聚合记录，84 个提交帧 ID 均可匹配。84 条 `PipelineReporter` 的帧 ID 组合与聚合记录一致，其中 77 条为 `STATE_PRESENTED_ALL`，7 条为 `STATE_PRESENTED_PARTIAL`。同一 surface 可进入多个 display，不能按数量关联显示事件。

49 条 `EventLatency` 均为鼠标移动，只有 2 条带可匹配的帧 ID。记录缺少目标文章的 DOM 标记和目标操作的输入证据，文章呈现与交互延迟仍待验证。两端采样条件不同，交互配对仍待实测。核对依据为[固定 Chromium trace 字段定义](https://chromium.googlesource.com/chromium/src/base/+/3df327c0593aa630c17fe147ccec8af475789f3d/tracing/protos/chrome_track_event.proto)。离线核查报告 SHA-256 为 `ecdace75cd015b7d78e65c6d9e05ed0ea8e4fec6f4899da19648f68f412f468c`，对应原始 trace SHA-256 为 `7da0102d6d7801186aa8f0b6ae892b1a190ba598046cd36cefb9ba6ff1349102`。

Siftivra debug 程序 SHA-256 为 `5b49238f68f62ccb55e677099bc0ad5ac40c10af5c41e53d8badf7d0c23f5fac`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`。两份原始 trace 的 SHA-256 分别为 `2862f765129aff76772e68db7e429178434eafb1d9083cd941d32a6b30d48e85` 和 `7da0102d6d7801186aa8f0b6ae892b1a190ba598046cd36cefb9ba6ff1349102`。完整 30 分钟采样、冷热与交互配对、GPU、功耗及其他平台检查仍待完成。

优化构建使用 `9c3f10a`，其 Rust 实现与 `eb7bedb` 一致。Rust 1.100.1 下执行 `cargo build --manifest-path apps/desktop/Cargo.toml --release --locked --offline --features rune/tooling` 通过。程序 SHA-256 为 `13fb2d425d474f5200494cd9760179419df806389ce81f83cc3ee57b189a248f`。复跑使用 `--scene remote --native --trace <文件> --frames 180 --size 1280x850 --theme light`。本地 HTTP 日志序号 7–9 均为完整 HTTP 200，共 30 来源、120 篇。追踪头记录 1280×850 点、缩放 2 倍、120 Hz。180 帧中 179 帧确认呈现，1 帧时间为空。178 个间隔的 p50 为 8.333 ms，p95 为 8.334 ms，p99 和最大值均为 16.667 ms。首个确认的 `present_ms` 为 110.935 ms。原始 trace SHA-256 为 `bdef4fd5ac2cfc1b05cefb3f8ea65210558c5b1335e24887f332c88712cc0c41`。

两次 Siftivra 采样均强制连续绘制，每种构建仅测一次，窗口尺寸和构建模式不同。固定 60 Hz 目标仍待实测。持续采样工具的 SIGTERM 终止处理修复见 `db0294d`，该候选的性能脚本 38 项测试通过。前次采样的具体终止信号未知。

### S3 macOS 阅读恢复与退出检查

后续 macOS 原生恢复检查使用候选 `bb9a841a8a90e3511113a9e5d2e4e5c4459dbde6`，桌面锁文件 SHA-256 为 `a1434246eb072beff47c26b49bba860e3e7b489242e5602cf2bf798e37ea5923`，release 程序 SHA-256 为 `47401ff8b36d9449833d4c8682ba6d15876a5a8f659f64a5adb01b27c58747e7`。环境为 macOS 27.2.1（26B131）、ARM64、Rust 1.100.1。`cargo build --manifest-path apps/desktop/Cargo.toml --release --locked --offline` 通过。使用前述 30 来源各 4 篇的本地模拟服务，以独立应用身份和独立阅读目录启动 `Siftivra Recovery Check`。

在真实窗口启用本地阅读后，收藏并标记首篇 `Synthetic article 000001` 为已读。界面显示 Saved 1、Read 1，详情操作显示 Unsave、Mark unread。在活动监视器按测试应用的确切进程身份选中并执行强制退出，确认应用和进程列表中均无该进程。重新打开同一测试应用，显式连接同一本地服务后，Reading 恢复该文章，详情仍显示收藏和已读。Feed 中从首篇按 Down，选择移至 `Synthetic article 000002`。首次连接和重连各记录 3 次 HTTP 200，每次连接共写出 24914 字节。最后使用 Cmd+Q 正常退出并确认进程结束。此检查覆盖操作完成后的强制退出，写入进行中被强制终止、系统会话结束和睡眠恢复仍待独立验证。

同一候选的独立原生窗口检查中，连接本地 30×4 模拟服务后，选择 Synthetic source 03 显示 4 篇。Discover 的 Load local mock sources 显示 5 个来源选项和 5 篇文章。选择 Hacker News 显示 1 篇，立即刷新提示尚未到期并保留 `A bounded Hacker News crawler`。Return to Feed 恢复原本地端点、`source-03` 和 4 篇文章。服务日志仅记录初次连接的 3 次 HTTP 200，Discover 和返回 Feed 期间没有新增服务请求。此检查未请求真实来源。

`cargo test --workspace --locked --offline` 通过。默认跳过的固定来源对照已单独在离线沙箱运行，20/20 个向量符合上游预期，19 个结果等价，另 1 个为已记录的未知错误码差异。`cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1` 通过 526 项，另有 1 项 S3 外部样本测试默认跳过。该项随后在禁止网络的沙箱分别使用 3000 和 10000 条样本通过。两组各挂载 11 行，筛选后分别显示 100 和 334 条，各挂载 14 行。这些数字来自软件测试。

S2-P0 阅读恢复默认值已批准。旧配对实现的 P1 存储适配、P2 阅读 Worker 和 P3 macOS 本地跨进程软件切片见 [P1](s2-p1-storage-adapter-acceptance-record.md)、[P2](s2-p2-reading-worker-acceptance-record.md)、[P3](s2-p3-subprocess-acceptance-record.md)。P2 的指定 macOS 保存、退出和重开有原生证据。当前新 URL 库使用单事务与回执。指定 macOS 操作完成后的强制退出恢复见上方 S3 记录。写入进行中强制退出、系统会话结束和完整平台矩阵仍待验证。

本节以下的历史切片保留当时的验收状态。当前 S2 软件结论以阶段表和[当前验收记录](06-vnext-v0-acceptance-and-identity-adr.md#v2-桌面阅读接入记录)为准。

History 的来源、时间和数量条件已通过[查询条件切片验收](s2-history-filters-acceptance-record.md)。该切片通过不代表 LP-T03 或 S2 整体验收通过。

历史搜索和已登记事件的读取会话见[后续候选记录](s2-history-filters-acceptance-record.md#后续候选的历史读取会话)。该候选的正式窗口接入和完整 LP-T03 验收仍待完成。

已登记事件的空页连续读取见[事件空页与游标验收记录](s2-history-filters-acceptance-record.md#后续候选的事件空页连续读取)。每次操作最多连续读取 5 个空页，达到上限后由用户继续。完整 LP-T03 和正式窗口验收仍待完成。

本次局部证据见 [远端 Feed 刷新](s2-remote-feed-refresh-acceptance-record.md)、[多来源批次聚合](s2-multi-source-batch-acceptance-record.md) 和 [History 搜索模式](s2-history-search-mode-acceptance-record.md)。

已发现空目录和全部禁用来源的处理见[空来源目录验收](s2-empty-source-directory-acceptance-record.md)。该切片通过，S2 整体验收仍未通过。

来源分批、遗漏诊断和同服务内存文章身份保护见[来源请求分批与文章身份保护验收](s2-source-request-batching-acceptance-record.md)。本地软件和指定 macOS 窗口检查已通过。节点范围的运行时验证见下方记录，完整跨重启与平台验收仍待完成。

Feed 时间筛选的本地软件和指定 macOS 窗口检查已通过，见[Feed 时间筛选验收](s2-feed-time-filter-acceptance-record.md)。该结果仅覆盖本切片。完整 S2 和其他平台仍待验收。

来源切换后的过期 Feed 请求处理已通过[来源切换验收](s2-source-selection-acceptance-record.md)。切换来源会取消旧请求，重新选择原来源也不能接收旧结果。目录发现和 History 请求不受此操作取消。

节点发现基础已通过[节点发现验收](s2-node-discovery-acceptance-record.md)。桌面接入和指定节点范围已通过下方切片验收，S2 整体尚未通过。

API 已支持显式禁用数据请求重定向。History 的节点范围存储准备见[存储准备验收](s2-history-node-scope-acceptance-record.md)。来源目录、Feed 和 History 的节点运行时隔离见[节点运行时隔离验收](s2-node-runtime-scope-acceptance-record.md)。旧地址范围的数据不自动迁移，完整 S2 仍未验收。

来源代表和目录元数据已通过[来源代表与目录元数据验收](s2-source-catalog-metadata-acceptance-record.md)。Feed 保留已知的代表来源和完整来源集合。桌面按节点保存来源与栏目快照，并为显示中的 Feed 保留独立快照。来源条目保留 ID、名称、标题、禁用状态、栏目 ID 和栏目名称。

Feed 栏目筛选已通过[栏目筛选验收](s2-feed-column-acceptance-record.md)。筛选只作用于当前已加载的 Feed，按代表来源归入栏目。单源模式不能代表全部来源的栏目内容。选择 All sources 并刷新时，若已发现的启用来源数量不超过刷新上限，客户端会分批请求这些来源。各批次完整成功后才更新 Feed。每个来源仍受请求数量和时间范围限制，结果不包含所有历史文章。完整 S2 仍未验收。

多来源刷新后续批次失败的处理已通过[来源批次失败验收](s2-source-batch-failure-acceptance-record.md)。客户端保留原 Feed，并区分已请求但未核验和尚未请求的来源。成功重试后清除诊断。该切片通过后，完整 S2 仍待验收。

Feed 来源类型筛选已通过[类型筛选验收](s2-feed-source-type-acceptance-record.md)。筛选按代表来源的类型作用于当前已加载文章，不向服务发送类型参数。别名类型冲突或来源信息缺失时显示 Unknown。文章阅读身份的两项回归仍未通过，完整 S2 尚未验收。

筛选后的 Feed 刷新及快速切换已通过[滚动锚点验收](s2-filtered-feed-scroll-acceptance-record.md)。刷新按可见文章恢复位置。切换筛选时，原文章仍匹配则保留位置，否则选取原列表中最近的可见文章。深度滚动后切换筛选，再删除原锚点或接近列表末尾的组合仍待验证。同一帧连续切换及非 Feed 工作区搜索尚未专测。

Feed 新文章提示已通过[新增提示验收](s2-feed-new-items-acceptance-record.md)。同一已显示范围内的完整成功刷新会提示新加载的可见文章。用户点击提示后才跳到列表顶部。紧凑布局已通过 Rune 运行时检查，窄窗口原生检查仍待完成。

旧运行时的阅读状态文章身份问题仍未修复。Siftivra 本轮已批准独立 URL 身份，见 [V0 验收与领域身份 ADR](06-vnext-v0-acceptance-and-identity-adr.md)。旧运行时的决策记录如下。本地模拟服务已复现：同一规范 URL 在 Feed 与 History 中使用不同 ID 时，阅读状态不一致；同一节点复用原始 ID 指向不同 URL 时，另一篇文章可能继承旧状态。当前内存检查不能覆盖旧列表清空或应用重启后的情况。已有持久记录和 Outbox 操作只有文章 ID，没有 URL，无法可靠地自动关联到文章。

以下为旧运行时当时待选择的方案。旧运行时尚未批准迁移范围：

1. 使用独立版本的 URL 阅读 key。Feed、History 和事件详情使用已验证的规范 URL 生成同一阅读 key，保留服务 ID 用于事件关联。旧记录和待处理操作原样保留并按原 key 恢复；旧收藏不会自动显示为新 key 的状态，用户可重新保存。
2. 使用 URL 阅读 key，并另行设计旧记录关联方案。先确认可验证的 ID 与 URL 对应证据、冲突处理及待处理操作顺序，再由用户单独批准迁移范围。无法确定 URL 的记录保留原样，不自动关联。

决策前保持现有行为。两个方案均须使用本地模拟数据验证 Feed 与 History 状态一致、同 ID 不同 URL 不串用，以及 SQLite 重启和 Outbox 按原操作恢复。不得依据当前同 ID 的文章推断旧记录的 URL，不修改旧应用数据。本项尚未修复或验收。

Siftivra 的独立阅读库已通过[软件验收](06-vnext-v0-acceptance-and-identity-adr.md#v2-独立阅读库软件验收)。新库按规范 URL 和来源范围保存阅读状态与操作回执。初次独立验收时桌面尚未接入新库。旧数据保持原状。

独立阅读写入任务和 SQLite 页容量耗尽恢复的验收记录见[阅读写入任务软件验收](06-vnext-v0-acceptance-and-identity-adr.md#v2-阅读写入任务软件验收)。

Feed、History 和已登记事件的阅读身份使用同一规范 URL。跨视图读写与重启恢复的验证范围见[跨视图阅读身份验收](06-vnext-v0-acceptance-and-identity-adr.md#v2-跨视图阅读身份软件验收)。桌面阅读接入、显式启用、事件续读及 LP-T01 至 LP-T04 的当前软件结论见[桌面阅读接入记录](06-vnext-v0-acceptance-and-identity-adr.md#v2-桌面阅读接入记录)。

当前来源联调使用用户选定的 mock 数据。已有合成 crawler 到 Rune 的联调不代表真实来源获批。真实请求须逐端点完成权利审核并由用户显式启用，只允许获准用途的低频只读请求。默认不启动真实采集，不使用维护令牌或生产压力测试。

合成 Hacker News 动态发现及其跨刷新状态已通过[模拟动态采集验收](s2-mock-crawler-discovery-acceptance-record.md)。专用测试场景从 `topstories` 选择已单独批准的文章端点，核验响应 ID 后更新 Feed。同一次场景安装中，Worker 保留已接受的 ID 列表、端点快照和已启动请求的间隔。真实来源和跨进程持久化仍待验收，完整 S2 尚未通过。

合成单源 RSS 的跨刷新状态已通过[模拟 RSS 刷新验收](s2-mock-rss-refresh-acceptance-record.md)。同一次场景安装中，Worker 保留已启动请求的间隔和已接受的快照。未到刷新时间时保留当前文章并显示提示。到期后的 304 复用已接受的快照。跨进程持久化仍待验收。

本次修正远端单源刷新返回合法空结果后的提示。切换来源时，空态说明上次刷新未加载文章，并提示刷新当前选择。macOS ARM64 使用独立阅读目录和本地 30 来源模拟服务，通过 Rune inspect 语义点击验证。来源 01 的 24h 刷新返回 HTTP 200 和 0 篇。切换来源 02 未发请求，显式刷新后显示 4 篇。按窗口 ID 检查截图，应用和服务均正常退出。桌面测试 545 项通过、1 项忽略，视觉脚本 59 项通过。独立阅读提示和物理鼠标操作尚未验收。

Discover 的本地模拟采集入口已通过[入口验收](s2-discover-mock-entry-acceptance-record.md)。用户可在普通启动后加载模拟来源，选择来源并刷新。退出预览时恢复原数据范围。真实来源和其他平台仍待验收，完整 S2 尚未通过。

Discover 多来源模拟预览的跨刷新状态已通过[多来源刷新验收](s2-mock-multisource-refresh-acceptance-record.md)。同一次预览中，Worker 按端点保留请求间隔、响应验证信息和已接受的快照。任一所选端点未到期时，本批不发请求。动态 `topstories` 需要先获取 ID 列表，才能检查本次选中的文章端点。跨进程持久化仍待验收。

采集端处理来源限流的后续候选见[多来源刷新验收记录](s2-mock-multisource-refresh-acceptance-record.md#后续候选的来源限流处理)。调度按端点保留 429 和 503 的有效等待时间。

采集端连续失败的退避候选见[采集失败退避记录](s2-mock-multisource-refresh-acceptance-record.md#后续候选的采集失败退避)。调度按端点延长连续失败后的等待时间，成功读取或确认已有快照有效后恢复正常间隔。

Discover 多来源预览现已支持动态 Hacker News。单源刷新、空结果重试和服务切换的测试及原生窗口检查见 [V1 合成 Feed 验收记录](07-vnext-feed-acceptance-record.md) 的旧运行时章节。

旧版 LP-01–09 暂作[能力核对清单](latestnews-product-parity.md)，不要求复刻服务。LP-05/06 改为本机实现；旧系统数据迁移、停服和删除另行授权。

### 本地采集必需项与 S6 可选研究路线

R0 保留研究证据。R1、R2 已提升为下列 L1–L3 的必要能力，不再等 S6。R3–R6 仍按需评估。

| 候选 | 条件与结果 |
| --- | --- |
| R1 | 本地来源目录、审核与启用状态、迁移和导入。未审核、撤销或过期来源不得调度 |
| R2 | RSS/Atom 和少量官方连接器。先本地测试，再逐端点批准和显式启用 |
| R3 | 获准正文提取与剪藏。验证内容质量、权利限制、导出及故障恢复 |
| R4 | 文章去重和事件候选。固定合法标注集，报告误合并、漏合并并支持纠正 |
| R5 | 可解释排序和阅读。与时间顺序对照，收益不足则保留时间排序 |
| R6 | 按平台验证与发行审查。许可、隐私、签名、安装、升级和回滚均须通过 |

实验样本、候选指标和失败处理见 [信息采集与筛选研究](information-pipeline-research.md)。来源许可见 [候选来源与权利审核](source-rights-and-catalog.md)。未获许可不得复制或发布目录、正文和素材。

### UI 开发与验收顺序

UI 的 U0–U6 是与产品阶段对应的专项顺序。U1 视觉方向已获批准。已有的软件通过记录只适用于对应候选，不能视为完整原生验收。

| 顺序 | 工作与当前边界 |
| --- | --- |
| U0 | 固定离线基线，验证 Rune 能力和软件检查。已有软件子项证据，原生字体、输入、焦点和性能尚未完整验证 |
| U1 | 高保真原型和语义设计。用户已批准视觉方向 |
| U2 | 语义令牌、组件适配和离线组件测试。已有软件子项通过，完整原生状态仍需验证 |
| U3 | 资讯工作台、导航、列表、选中和滚动锚点。已有软件和无头矩阵证据，真实窗口和输入仍需分别验证 |
| U4 | 详情、阅读、搜索和信息发现。已有软件状态与历史分页证据，完整原生交互仍未通过 |
| U5 | 按平台验证窗口、IME、辅助技术、休眠恢复和退出。已有指定 macOS 原生切片，完整平台矩阵仍待验证 |
| U6 | 性能、稳定性、签名、安装、升级与回滚。正式发行条件尚未完成 |

U0–U4 的局部软件证据不替代 S2。U5/U6 的平台和性能工作在 S3–S6 按拟发布平台完成；未执行的发布检查不阻塞当前独立软件切片，也不能标为通过。详见 [UI 规范与用例](ui/development-and-acceptance-v1.md)。

## 6. 验收与证据

完整条件见 [验收标准](acceptance-criteria.md)。LP-T01–04 属于 S2，覆盖来源请求和错误、URL 与范围、历史分页、阅读恢复及交互期限。LP-T05–07 属于 S6，覆盖状态映射、洞察、健康与导出。LP-T08 前移至 L2，LP-T09 和 LP-T11 仍按独立 ADR 执行，覆盖本地采集、算法对照与同步。LP-T10 属于 S3–S6，覆盖原生平台和发行。未实现的可选能力须说明未运行或不适用的理由。

每个切片记录候选 SHA、工具链、锁文件、环境、样本、命令、原始结果和 PASS/FAIL/NOT_RUN。软件检查按变更范围执行，Rust 代码的常用检查如下。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

上述命令是复跑入口。实际执行结果以对应候选的记录为准。真实窗口、IME、辅助技术、GPU、设备、性能、签名和回滚需分别验证。无头截图和编译不能证明原生验收通过。正式发行前须完成适用的平台、许可与发布条件，详见 [许可证决策](licensing.md)。

## 7. 交付与变更控制

每个独立切片完成对应验证并审查。代码 PR 的适用 CI 必须通过，整合前检查分叉并变基到目标分支。日常开发不主动轮询 CI，发布或用户明确要求时再持续监测。当前用户已授权在 main 直接开发和推送，按该授权执行。推送前获取远端，检查分叉并按需变基，只进行普通推送。失败时保留已验证提交和诊断，不跨越未通过的阶段。回退到最近通过的版本时保留用户数据，不影响旧客户端和服务。

历史验收与旧决策见 [开发历史记录](development-history-2026-12-24.md)。本文不将历史测试计数、研究结果或计划目标当作当前候选的验收结果。
