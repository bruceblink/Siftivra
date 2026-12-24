# Siftivra 信息采集与筛选研究及候选指标

本文保留 S6 可选研究的技术方案和候选验收指标。当前阶段顺序与批准边界见 [主线开发计划与产品设计](01-development-and-design-plan.md)。

## 2026-12-24 路线范围更新
本文件保留历史 R0–R6 研究提案；以下旧状态是提案形成时的记录。当前 `44bd9290c298afc1d508d7a7bb28410a3b1aa964` 已有 crawler、transport、Registry 和合成 Rune UI 联调（见 [证据](crawler-ui-integration.md)），并非全部未实现，亦非真实端点获批。S2 产品路径现为显式启用 plain SQLite/Outbox；Keychain/产品加密仍非当前 S2 门槛。以 [继承矩阵](latestnews-product-parity.md) 与 [当前阶段计划](01-development-and-design-plan.md) 为准：LatestNews 已实现候选聚类、事件治理、索引、洞察、来源健康，必须优先复用这些服务。R1–R6 后续是 S6 有条件的独立候选机制，不按编号从零重做已通过的合成切片；无需求实证/独立 ADR/来源批准/授权 opt-in 时 defer。学习 Sip 的机制与测试思想，按自己契约实现；禁止复制实现、fixture/素材、批量目录或绕过访问授权。


历史状态（提案形成时）：研究提案，未实现、未验收。`3ab550b` 和 `d203437` 是提案形成时的历史文档与运行时代码基线；当前阶段以 [01-development-and-design-plan.md](01-development-and-design-plan.md) 和 [s2-acceptance-record.md](s2-acceptance-record.md) 为准，该记录的运行时代码基线为 `9a23254`。当时记录的 S2 决策是：未知 error code 保持 opaque forward-compatible；采用 macOS Keychain + 可移植 `KeyProvider` 的整库加密方向；不启用自动 TTL；恢复验收使用隔离、可重复的真实磁盘故障和崩溃重开检查。该历史记录中的完整信息采集提案尚未实现、未验收，不得因此扩大当前 S2 范围。参考 [Sip 源码研究](sip-source-research.md)、[候选目录及授权](source-rights-and-catalog.md)、[Source Registry](source-registry.md)。

## 历史研究正文

以下组件状态、计划和指标记录研究形成时的判断。当前实现和验收状态以 [主线开发计划与产品设计](01-development-and-design-plan.md) 和对应候选的专项记录为准。

## 1. 与现有产品和工程的边界

当前开发阶段以 01-development-and-design-plan.md 为准：S1 已过，S2 尚未完成。现有 siftivra-contract 有 NodeData/SourceMetadataItem/NewsItem DTO 和严格验证，siftivra-api 实现远端读 transport，siftivra-core 纯逻辑含 feed/refresh/archive/reading/virtual_feed，siftivra-storage 负责 SQLite/WAL、历史和 export；apps/desktop 已有 Rune 窗口、状态、后台 reading persistence 和显式 opt-in History archive worker。`d9b5231` 在 `SIFTIVRA_STORAGE_PATH` 非空时保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，按 scope/query/source/since/limit 隔离；无 opt-in 时仍 session-only，不在 UI 线程执行 IO。动态事件分页不持久化。`f319b2f` 收紧 export v1/v2 字段边界并补 schema v1→v2 关闭重开回归；`4adbdec` 补 history 导入写入失败时三表原子回滚和关闭重开回归；`a44221b` 补 schema 迁移失败时保持数据库字节和旧数据；`d203437` 提供显式按 scope 的过期删除边界，时间相等保留且不设自动 TTL 或默认保留期限；完整 export/import 迁移与恢复、已批准 retention/encryption 的运行时实现和真实故障验收仍待完成。现存 archive Session 仍是动态分页，不是严格快照。

目标是在 LatestNews 远端节点之外，逐步形成可选择的独立来源、可追踪本地阅读、可信事件发现及解释排序。保持单一 Rust/Rune 技术路线，保留现有桌面原型布局；不引入 NSH、React 运行时、电子书、英语学习、视频创作、全文重新发布、生产双写、跨端同步或建设新服务端。既有 LatestNews、Rune 和生产部署只读。MVP 仍是现有 S1/S2 范围；新增 local collector 需要 S6 受控本地采集的独立 ADR 批准，不能越过当前 S2 及现行平台门禁。可以按独立 PR 先制定纯数据契约/合成 fixture，但未获批准不得启动新网络请求、改变阶段或永久存储行为。S3–S5 平台研究继续原计划，不被本提案代替。

## 2. 逻辑结构（不预建空 crate）

- Source discovery：纯候选搜索及解析放 core 或 contract；目录、权利和 schema 验证入 contract；用户可浏览候选和审批状态。SourceMetadataItem 仍是远端 wire DTO，通过显式 adapter 映射，不修改其字段或身份。
- Collector port：在 siftivra-api 或未来明确 app 边界中定义 discover/preview/pull 的接口。输入绑定 scope/source/endpoint/rights revision/generation、deadline、budget/cursor；输出为 metadata batch + per-source status、next cursor、observed time。网络解析与 IO 在后台。初次仅 native RSS/Atom、现有 LatestNews transport 不动。每个 API 连接器独立，私密 OAuth 通过系统安全凭据存储，禁止浏览器 Cookie 导入和私有 API。
- Policy gate：在调度前、重定向、响应后、持久化前及导出前验证来源权限与网络策略。默认 HTTPS、DNS 和实际连接地址均检查公网/IP 白名单、防 DNS rebinding，拒绝回环/私网/链路本地/云 metadata 等，测试专用的显式 loopback transport 不在生产开放。禁止 userinfo、非 HTTP(S)、跨 origin 凭据、重定向越权。限制响应解压、XML 深度/实体（禁止外部实体）、HTML/JSON 大小。明确 user-agent、尊重 robots/条款及 Retry-After；权限失败终止，而不是切换代理或档案站。
- Scheduler：复用 RefreshGate/代数 fencing；初始全局最多 2 个并发，同 host/source 1 个；普通前台轮询最少 120s，真实 LatestNews 继续手动显式低频；第三方更严格上限优先；排队 128，按 scope 合并 refresh，不静默丢持久任务。15s 截止、每页最多 100 items、feed 2 MiB 解压后（现有 LatestNews 25 MiB 契约单独不变），累计每次最多 3 页；指数退避+抖动、429/Retry-After、401/403 禁止自动回退。后台、休眠自动暂停；重连不补跑历史周期；用可控时钟及随机种子。候选值须在 ADR 和压力测试中确认。
- Storage：现有 SQLite WAL 与单写任务、事务提交规范；新增表先 migration review。原子提交 occurrence + cursor + health；失败不前进，已撤销/取消旧 generation 不写回；重试同 operation_id 幂等。持久工作和缓存分区，遇 bounded queue 满显式背压/失败。唯一约束、tombstone 和恢复测试保护 reading state。Web 相同 domain contract、独立 browser fetch 与 IndexedDB/适配存储；不绕 CORS。移动端只前台显式用户操作，系统后台预算内按平台能力单独验收。
- Rune UI：延续左侧工作区及来源、中央虚拟列表、右侧详情，窄屏详情栈。新增“来源目录/健康”“本地剪藏”入口仅在阶段验收后显示；使用现有 AppSpec/Cx/El 和 immutable view model，后台消息通过有界 worker + Waker；不在 Rune poll 进行网络、重解析或写 SQLite。行 key 使用本地稳定 article_id，排序切换/刷新保留 ScrollAnchor；绝不修改 Rune 固定 revision/工具链/lock。

## 3. 正文与剪藏

提取按权利和质量优先级路由：先使用发布者 RSS/API 提供的合法摘要或正文；其次用户显式触发的 URL、独立实现静态 HTML 提取（标准 metadata + DOM main/article + 有评估的开源提取依赖，核查其独立许可和锁）；合法且明确许可的网站可建立本站适配器；弱结果只标记 excerpt/weak，保留原文链接。动态渲染仅未来经批准的平台桥、用户可见页面剪藏或已获授权的专用 adapter，不默认使用隐藏 WebView、服务端渲染、Wayback 或 Cookie 代抓。允许提取与允许转载分别判断。

输出原始和规范链接、source/author/published/checked_at、提取器版本、结构化正文/纯文本、内容 hash（仅允许内容时）、质量/失败码及证据来源。脚本、iframe、危险链接、事件处理器、主动远程资源默认禁用；数学、代码块、列表、图片 alt 保留，有明确资源权限才下载图片（建议 16 张、每张 1 MiB、总 8 MiB）；未获授权时只显示文字和原链接。测试中使用合成 HTML，包含 XSS、XML entity、失效资源、相对 URL、懒加载、CJK、代码和数学。剪藏采用 operation_id → pending → 写临时文件/校验散列/原子替换 → DB ready；故障用重开恢复检测孤立对象、不完整事务，不谎称文件系统与 DB 单事务。正文或图片无许可则仅保存链接、用户原创笔记或允许的片段。默认本地，不上传或调用外部模型。首次交付只做粘贴 URL/选中文本和本地 Markdown 导出预览，浏览器扩展、全局快捷键、外部目录自动挂载均后评估。

## 4. 过滤、文章去重和事件发现

过滤顺序：权利门禁（不可绕过）→ 结构与内容安全 → 用户屏蔽、重复曝光、主题/语言/来源偏好 → 可解释排序。每次过滤有 rule_id/version 和最小 reason，支持用户修改软规则、撤销隐藏、诊断误判；权利限制不可由普通偏好覆盖。禁止将政治等内容的情感词作为默认事实或可信度依据；垃圾、低价值和敏感标签只作可配置信号。用户显式选择 chronological 时不隐式重排。

去重层次：
1. 来源内用 platform stable ID 或明确、版本化的 fallback key，幂等 upsert，优先完整且经授权版本。保留 observed/published、原始来源。
2. 跨来源规范 URL 与合法精确内容指纹生成 ArticleIdentity 关联；转载保留多个 occurrence；域名/路径/查询用标准解析，不全小写，不删除有意义参数。相同 URL 新版不能覆盖历史证据；可能冲突时显示待确认。
3. 近重复用独立标准算法（token shingle/MinHash 或 SimHash），候选生成和阈值从自有合成/合法标注样本调参。近重复默认只提示，不自动永久合并；支持反向拆分/alias。
4. 事件聚类独立于文章去重、LatestNews 事件 API。用时间窗口、实体（项目/版本/组织）、动作及标题或允许摘要的词项相似度组合形成候选；先倒排索引限制候选，再比较代表及冲突证据，避免简单传递 A~B~C 把不同发布合并。时间窗初始 72h 可调，超过窗口仅通过明确版本/事件证据关联。不同版本号、同名实体不得硬合并。输出候选 ID、成员、代表、依据、时间范围、版本，支持拆分与合并且保留 lineage。重复转载不算独立证据，publisher_group_id 已知相同不增加独立来源数；未知独立性单独标注。相似度或来源数量不是事实验证。
5. LatestNews registered event 仍只来自远端契约，绝不将本地 candidate 写为 canonicalEventId 或注册时间；现有 keyset 仍无快照保证。若本地事件视图要可重放，按固定 input_watermark 和 immutable RankSnapshot 构建；不得声称远端一致性因此改善。

## 5. 排序策略及评估

第一阶段默认时间顺序（未知发布时间置后，observed_at 与 stable article_id 作平局顺序）。可选“精选”按明确的独立初始方案加权：0.35 时效 + 0.30 用户主题匹配 + 0.20 明确人工来源优先级 + 0.15 有根据的独立证据覆盖（各特征 0..1），无足够证据则按既定缺省值并注明缺失。已读/隐藏和权限先过滤；转载不加热度，来源优先级不是准确率。初始权重为设计候选而非实验结果或 Sip 参数。记录 reason_code、各部分贡献和稳定 tie-break；有固定时钟、输入 watermark 和排序版本。
后续才试用 BM25、余弦/RRF、MMR 或 per-publisher quota，以用户可控制的可解释多样性减少同源霸屏；与 chronological、简单权重做离线 A/B，不直接实现 Sip 的 Thompson 权重、双语词典或简报阈值。用户可关闭行为学习、清除画像；画像只存在本地。事件简报从候选中可选择 N 条重要动态，保留原始链接和来源，数量不足如实显示，不自动生成摘要或向量检索。AI 扩展另立 ADR、许可与用户 opt-in。

## 6. 分阶段推进与硬验收

当前仅 R0 文档研究；R1-R6 为 S6 子路线候选，不是新的 S2 完成标准。各阶段独立小 PR，先测试、审查、变基合并，任一失败停止。现有 macOS 优先及三桌面/移动/Web 原生门禁保持不变。

### R0：研究、规范与权利审核
交付四份文档、固定 SHA 和许可证据；只加入文档链接，不复制数据。验收：所有实际事实可回溯源码；每个候选有入口与状态；明确未运行/未验证；无 Code/Asset 搬运。仍需 S2 完成和 S6 ADR 批准，目录导入单独审批。

### R1：Registry 与独立发现契约
实现 v1 schema、候选审核/订阅状态机、迁移和合成 OPML；供 Rune 浏览、筛选、申请启用。验收：至少覆盖 50 个合成正反例；所有未审核、到期和撤销端点 100% 不发请求；重复导入同一目录 0 重复实体、100% 保留本地授权；同名不同身份、迁址、恶意 URL、越权、版本迁移失败均回归；公开导出无 token 或私有 URL。未获许可不随包发布候选明细。

### R2：基本 RSS/Atom 及少量官方连接器
在 R1 通过后开发有界调度及协议适配器，先本地 fixture 后每个获准来源独立 opt-in。优先 RSS/Atom，之后 HN/GitHub；Bluesky/Mastodon/V2EX/Substack 单独审核；受限平台不排入必交付。至少 100 个合成 XML/JSON/HTTP 向量，含 304、429、301、越权重定向、超大内容、截断、取消、掉线、合法空、部分失败。每个向量结果确定；并发 2、同源 1、容量 128 不越界；重放 1,000 次无新增重复、失败/过期 response 不推进 cursor、重启无静默丢失。真实端点仅经明确批准、小样本低频只读，不用生产压力测试。

### R3：正文提取与本地剪藏
先通用 HTML 后少量合法特殊页面；使用 60 份独立合成或明确许可 fixture（中英、数学、代码、弱 shell、截断、恶意 HTML、损坏图片）。标注正文段落，候选目标：至少 90% fixture 的正文字符级 precision/recall F1 ≥0.90；首页/错误页不标 full；危险脚本、网络请求、私网资源皆不执行。以 1,000 次合成写入/重开、故障注入每个提交边界验证无假 ready、用户原创笔记零丢失、重复剪藏幂等及可导出；权利 deny/unknown 的全文、图片、外发和导出零泄漏。实机 macOS 选择/保存/打开/取消/重开分别留证。

### R4：去重、内容筛选与事件候选
以至少 300 对合法/合成文章标注（相同文章/转载、同事件独立报道、相似但无关各有 100 对；中英混排、同名不同版本、短标题、跨时间），固定标注与种子，训练/阈值调参集和 holdout 按事件分隔。精确去重测试 100% 保身份与 provenance；近重复 holdout precision ≥0.95、recall ≥0.85（报告置信区间及误判），事件 pairwise precision ≥0.90、recall ≥0.80（明确这是候选目标）；未知来源独立性不增加确认数。对误判可拆分、硬过滤可测试，所有已读/收藏保持；固定输入和版本重复计算一致。未达门禁只显示建议，不宣称聚类通过。

### R5：可解释排序与阅读工作区
提供时间/精选显式模式、解释原因、来源分散、滚动锚点；用 R4 标注及独立至少 50 个查询/主题评估 NDCG@10、来源集中度与遗漏。暂定精选 NDCG@10 不低于时间基线且来源集中度降低，重要单一来源不强制排除；无收益默认维持时间排序。3,000/10,000 合成条目，固定硬件记录 p50/p95/p99/max、内存、分配、CPU、网络及超时；排序 worker p95 初始预算 100ms/3,000、300ms/10,000（非承诺；不包括 UI），真实 Rune 仍须满足现有 60Hz 和 A/B 门禁。报告全部样本，不以 CPU-only 代替原生帧。至少测试撤销学习偏好、稳定 tie-break、刷新不跳位、权限变更后旧结果失效。

### R6：平台适配及发行审查
先 macOS，再 Windows/Linux，移动/Web 独立门禁。必须原生可见窗口/触摸/IME/a11y/休眠恢复/退出、资源配额、离线恢复、跨进程一致性和导出。移动后台和 Web CORS 受宿主能力限制，不强行一致。正式发行需逐源许可记录、依赖 notices、隐私说明、用户授权、可删除/导出、签名与回滚；稳定运行 30min 并在发行前 2h，旧 LatestNews 独立运行。不通过则禁用对应 connector/platform，保留旧有效状态；用户数据不以缓存回退方式删除。

## 7. 复跑与证据格式

每个实现 PR 记录 upstream 与本仓库 SHA、工具链/lock、合成 fixture 版本、随机种子、环境/平台、原始结果、失败/跳过/未运行、指标分布及回退。根工作区执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`；涉及桌面另跑 Rune 现有独立工作区和原生矩阵。以上为未来复跑命令，本次仅文档，不声称执行。所有 P0/P1、数据丢失、越权、授权泄漏、请求身份错配阻断。无实际合法来源或环境时标 not-run，不降低门禁。

最终目标不是镜像 Sip，而是构建独立、可授权、可审计的信息聚合系统。先完成现有 S2，再在不改变 Rune 和 LatestNews 边界下按 ADR 逐步实现。
