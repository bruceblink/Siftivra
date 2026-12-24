# Siftivra 总体架构 V2.0

本文保留组件、数据流和平台的详细技术说明。产品范围与阶段顺序统一维护在 [主线开发计划与产品设计](01-development-and-design-plan.md)。

核查基线 `44bd9290c298afc1d508d7a7bb28410a3b1aa964`。采用既有 LatestNews 服务端 + 独立 Rune 客户端 + 可选受控本地采集的渐进替换架构。以 [兼容契约](latestnews-contract.md) 和 [产品继承矩阵](latestnews-product-parity.md) 为准，不修改 LatestNews、Rune 上游、生产部署或接口。以下目标不等同运行时全部完成。

## 系统边界与实际 Workspace

LatestNews 服务端保有来源采集、缓存/索引、事件注册与审核、洞察、健康、联邦及既有认证入口；Web/PWA 原样保留。Siftivra 消费其公开、经授权的 `/api/v1` 读取契约。现有 Electron 与 Siftivra 独立运行，待迁移和发布门禁后再决定旧桌面退出。

根 workspace 当前六个实际 crate：

- `siftivra-contract`：Serde DTO、结构/范围/请求回显验证、来源与事件身份，入站失败 fail-closed，保留 forward-compatible 错误。
- `siftivra-api`：请求 builder、fixture transport、显式 ureq/rustls 有界阻塞 HTTP（后台 Worker 执行，不假称 socket 可物理取消）。浏览器传输为未来适配。
- `siftivra-core`：纯业务、显式时钟、Feed reducer、阅读状态、缓存选择、虚拟列表及动态分页；不依赖 HTTP、SQLite、Rune 或 host。
- `siftivra-storage`：SQLite、schema、缓存/阅读、导入导出、本地配对 Outbox；正式桌面默认 SessionOnly，显式 opt-in 后使用当前 plain SQLite 路径。SQLCipher/KeyProvider 研究不等于产品默认加密。
- `siftivra-crawler`：Parser、Source Registry、端点权利策略、lease/scheduler 与已验证数据投影。
- `siftivra-crawler-transport`：有界 GET、响应限制与取消/fence；不分配远端来源身份。
- 独立 `apps/desktop` workspace：固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`、Rust 1.100.1 和锁文件，拥有状态/视图、平台桥及后台 Worker；不在 UI poll 执行阻塞 IO。

依赖方向 desktop → API/contract/core/storage/crawler；transport → crawler；contract/core 无 Rune/宿主依赖。未来 app/ui 共享 crate 仅在实际复用需求出现后抽取，iOS/Android/Web host 均尚属规划。不预建空抽象、不更换技术路线。

## 数据所有权与洞察扩展

- 远端目录为服务端事实来源，本地 Registry 为可选采集许可而非远端目录替身。保留 endpoint/node/account/profile 以及 source namespace；跨节点相同 ID 不能静默合并，规范 URL 去重保留来源集合，不以 title hash 或 eventId 代替 article identity。
- 远端文章、登记事件与 alias/registeredAt 由 LatestNews 提供；Feed reducer 不写入事件注册表。计划增加 Insights request/response contract → API → 后台 worker → reducer/view model → Rune；校验请求范围、计数/限额、partial/errors、主题身份、来源覆盖和 generatedAt；仅已登记身份进入 event GET。候选/冲突不得自动注册。若远端服务能力缺失则显式 unavailable，不假造成功或另建服务。
- 本机阅读数据的权威是隔离 profile 下的主库和配对 Outbox/receipt；快照可丢弃重取，用户状态不是缓存。缓存/历史/洞察按 scope 分区；未批准本地洞察持久化，不增加 schema 或默认 retention。保存项与阅读状态在映射 ADR 通过前不写旧系统。
- 未来 SyncHub、身份管理、加密交付、严格历史快照、本地索引及生产 collector 各需 ADR 和平台能力验证。禁止直接复制 Sip AGPL 实现；标准化、排序、剪藏与权利政策按独立规范研发。

## 数据流

```mermaid
flowchart TD
  A[LatestNews v1 / local fixtures] --> B[Bounded IO]
  J[Optional approved collector] --> B
  B --> C[Wire and request validation]
  C --> D[Core reducer and request identity]
  D --> E[Atomic scoped cache]
  D --> F[Immutable view snapshot]
  F --> G[Rune poll / keyed view]
  G --> H[Native or Web host]
  G --> I[User command]
  I --> D
  I --> K[Reading Worker]
  K --> L[Scoped Outbox and receipt]
  L --> D
```

按 endpoint/node/account/filters/session generation 隔离。后台执行 IO 和重解析，cancel/timeout 后丢弃旧响应。单个查询 latest-wins，来源并发和分页不得互相覆盖；持久动作有独立可靠顺序与错误反馈。初始最多 2 个在途请求、前台刷新不快于 120 秒、失败指数退避带抖动且尊重 Retry-After；隐藏/睡眠暂停自动调度，唤醒不补跑历史周期。队列设容量，刷新按同 scope 合并，用户持久动作不得丢弃。生产实际负荷另行批准。

现有服务 HTTP 拉取，并非 SSE/WebSocket。结构化列表更新使用稳定 key、虚拟行与正常 commit；Rune Live 用于进度/时间/计数局部更新，不绕过业务 reducer。poll 仅在可见状态变化返回 true；避免 UI 阻塞和每帧重建。Rune 的通用独立渲染线程仍是目标，不作为设计已实现前提。60/120 Hz 是合成性能场景，不是生产拉取频率。

## 一致性

归一化同源/规范 URL，保留来源集合及稳定排序；部分失败只允许同 scope 旧有效记录回补，合法空不回补。保留完整历史快照，禁止静默以 partial 替代。事件页绑定首屏 canonicalEventId 和 registeredAt、nextCursor、会话 generation；固定 limit=30，拒绝计数、身份、游标错误，合法空可见页仍继续（单次手动最多 5 个空页后提示继续）。失败/取消不前进、重复 id 去重。已实现的 archive Session 是历史归档读取的前置原型，完整 JSON/time/HTTP 验证是 S2。动态成员变化无法保证固定快照；UI 提示重载，绝不声称完整快照。严格快照若成产品需求，必须独立评审版本化服务端方案。

## 存储

明文 SQLite WAL、单写任务与原子事务（Outbox/加密路径按各 ADR 的 journal 模式）；schema_version、profile、node_scope、feed_snapshot、feed_source、article、reading_state、local_action、migration_log 等为逻辑表提案。所有查询带 node/profile；事务提交前完整校验，失败不改变有效快照。缓存默认 7 天 freshness，未来 >60 秒 invalid，在线 reload 30 分钟；最多 12 个快照先沿用，压测再定容量，LRU 不清理阅读数据。记录 fresh/stale/invalid/missing 与降级来源；端点切换不得串读、绝不静默把旧 scope 拿作新 scope。SQLite 不直接移入浏览器，Web 独立持久适配；测试 quota、事务、重启、私密窗口。用户数据只显式导入导出，不双写旧客户端；远端同步冻结；本地 Outbox 已有实现及局部验收，未来同步仍需要独立协议、冲突策略和恢复验证。

本地用户操作在主库不可用期间的恢复方案见 [阅读状态独立 Outbox 与跨进程恢复 ADR（已批准）](04-reading-state-durable-outbox-adr.md)。S2-P1 存储适配软件验收已通过，详见 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md)。本地 Outbox 不启用远端同步。默认 SessionOnly、已批准接口、产品依赖与后台任务生命周期规则保持不变。S2-P2 阅读 Worker 的软件验证和 macOS 原生保存、Cmd+Q、重开证据见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。阅读任务先提交独立 Outbox，再核验主库 receipt 并确认同一操作。S2-P3 的 macOS 本地软件验收见 [跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。完整平台矩阵和实际 Force Quit 仍待验收，S2 整体尚未通过。

## 平台

- macOS 优先，Metal/native window；Windows D3D12 和 Linux Vulkan 路线需实测。
- iOS UIKit RuneView/LayerHost + CAMetalLayer、CADisplayLink；SwiftUI 可嵌入，系统凭据/触摸/后台有限。上游 M6 in progress。
- Android Kotlin/JNI RuneView + SurfaceView/Choreographer；GPU surface 生命周期、进程销毁、ARM64 和 Vulkan/GLES 回退实测。
- Web WASM + Canvas + WebGPU/CPU fallback。上游 WEB.md 明确实验性且 WebGL2 GPU renderer 已退役（部分 PLAN 描述滞后）。共享 Rust 视图不等于统一宿主；需 Https、wasm-bindgen、CORS、CSP、浏览器存储、DOM a11y 与 IME 检查；不可关闭 CORS 或借修改 LatestNews 服务来通过。必要时暂停 Web，旧 Web/PWA 独立保留。SEO/DOM 文档流不是 canvas 的默认强项。
- 原生生命周期均明确取消、停止、恢复与资源回收。禁止移动端任意 JS 插件；本地采集后续单独 ADR。

## 退出

阶段失败先固定最后可用 rev，保留纯核心和修复证据。连续两轮不可达性能或原生问题超预算则保持实验/调整宿主；单平台失败只阻断该平台。保留旧客户端与服务、单独 profile、测试导出；用户数据导出校验后才允许清理试验缓存。正式发行和替代须单独授权。
