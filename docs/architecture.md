# Siftivra 架构

## 边界与依赖方向

初始根 Workspace：siftivra-core（纯 Rust，已建），apps/desktop（独立 Rune 探针，已建；在工具链和 lock 稳定后决定合并工作区）。后续 crate 是规划，不是已存在：

- siftivra-contract：Serde DTO、结构验证、请求绑定、来源/事件标识和原始行字段映射；不依赖 Rune。
- siftivra-core：Feed 与分页状态机、去重排序、阅读状态、请求 fencing、缓存选择。仅纯函数和显式时钟。
- siftivra-api：传输端口；native 使用异步 HTTP 客户端，Web 使用 fetch；统一超时、取消、限制、错误映射。
- siftivra-storage：缓存、持久用户数据、schema/migrations；native SQLite，Web IndexedDB 或经验证的 OPFS 实现。
- siftivra-app：调度、应用状态/命令、repository 组合，按实例隔离作用域。
- siftivra-ui：Rune AppSpec / Cx / El，共享视图、虚拟列表、设计 tokens；仅依赖应用接口及只读 view model。
- apps/desktop, apps/ios, apps/android, apps/web：启动、系统权限/生命周期/链接/凭据/文件路径的平台桥。

依赖方向 hosts → ui/app → core/contract；IO adapter 实现 app 定义的端口；core 不导入 HTTP、SQLite、Rune 或宿主。不要为未来平台提前搭建空抽象。

## 数据流

```mermaid
flowchart TD
  A[LatestNews v1 / local fixtures] --> B[Bounded IO]
  B --> C[Wire and request validation]
  C --> D[Core reducer and request identity]
  D --> E[Atomic scoped cache]
  D --> F[Immutable view snapshot]
  F --> G[Rune poll / keyed view]
  G --> H[Native or Web host]
  G --> I[User command]
  I --> D
```

按 endpoint/node/account/filters/session generation 隔离。后台执行 IO 和重解析，cancel/timeout 后丢弃旧响应。单个查询 latest-wins，来源并发和分页不得互相覆盖；持久动作有独立可靠顺序与错误反馈。初始最多 2 个在途请求、前台刷新不快于 120 秒、失败指数退避带抖动且尊重 Retry-After；隐藏/睡眠暂停自动调度，唤醒不补跑历史周期。队列设容量，刷新按同 scope 合并，用户持久动作不得丢弃。生产实际负荷另行批准。

现有服务 HTTP 拉取，并非 SSE/WebSocket。结构化列表更新使用稳定 key、虚拟行与正常 commit；Rune Live 用于进度/时间/计数局部更新，不绕过业务 reducer。poll 仅在可见状态变化返回 true；避免 UI 阻塞和每帧重建。Rune 的通用独立渲染线程仍是目标，不作为设计已实现前提。60/120 Hz 是合成性能场景，不是生产拉取频率。

## 一致性

归一化同源/规范 URL，保留来源集合及稳定排序；部分失败只允许同 scope 旧有效记录回补，合法空不回补。保留完整历史快照，禁止静默以 partial 替代。事件页绑定首屏 canonicalEventId 和 registeredAt、nextCursor、会话 generation；固定 limit=30，拒绝计数、身份、游标错误，合法空可见页仍继续（单次手动最多 5 个空页后提示继续）。失败/取消不前进、重复 id 去重。已实现的 archive Session 是历史归档读取的前置原型，完整 JSON/time/HTTP 验证是 S2。动态成员变化无法保证固定快照；UI 提示重载，绝不声称完整快照。严格快照若成产品需求，必须独立评审版本化服务端方案。

## 存储

SQLite WAL、单写任务与原子事务；schema_version、profile、node_scope、feed_snapshot、feed_source、article、reading_state、local_action、migration_log 等为逻辑表提案。所有查询带 node/profile；事务提交前完整校验，失败不改变有效快照。缓存默认 7 天 freshness，未来 >60 秒 invalid，在线 reload 30 分钟；最多 12 个快照先沿用，压测再定容量，LRU 不清理阅读数据。记录 fresh/stale/invalid/missing 与降级来源；端点切换不得串读、绝不静默把旧 scope 拿作新 scope。SQLite 不直接移入浏览器，Web 独立持久适配；测试 quota、事务、重启、私密窗口。用户数据只显式导入导出，不双写旧客户端；同步冻结，后续需幂等 operation ID、outbox、冲突策略及恢复验证。

本地用户操作在主库不可用期间的恢复方案见 [阅读状态独立 Outbox 与跨进程恢复 ADR（已批准）](04-reading-state-durable-outbox-adr.md)。S2-P1 存储适配软件验收已通过，详见 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md)。本地 Outbox 不启用远端同步。默认 SessionOnly、已批准接口、产品依赖与后台任务生命周期规则保持不变。S2-P2 阅读 Worker 的软件验证和 macOS 原生保存、Cmd+Q、重开证据见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。阅读任务先提交独立 Outbox，再核验主库 receipt 并确认同一操作。S2-P3 的 macOS 本地软件验收见 [跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。完整平台矩阵和实际 Force Quit 仍待验收，S2 整体尚未通过。

## 平台

- macOS 优先，Metal/native window；Windows D3D12 和 Linux Vulkan 路线需实测。
- iOS UIKit RuneView/LayerHost + CAMetalLayer、CADisplayLink；SwiftUI 可嵌入，系统凭据/触摸/后台有限。上游 M6 in progress。
- Android Kotlin/JNI RuneView + SurfaceView/Choreographer；GPU surface 生命周期、进程销毁、ARM64 和 Vulkan/GLES 回退实测。
- Web WASM + Canvas + WebGPU/CPU fallback。上游 WEB.md 明确实验性且 WebGL2 GPU renderer 已退役（部分 PLAN 描述滞后）。共享 Rust 视图不等于统一宿主；需 Https、wasm-bindgen、CORS、CSP、浏览器存储、DOM a11y 与 IME 检查；不可关闭 CORS 或借修改 LatestNews 服务来通过。必要时暂停 Web，旧 Web/PWA 独立保留。SEO/DOM 文档流不是 canvas 的默认强项。
- 原生生命周期均明确取消、停止、恢复与资源回收。禁止移动端任意 JS 插件；本地采集后续单独 ADR。

## 退出

阶段失败先固定最后可用 rev，保留纯核心和修复证据。连续两轮不可达性能或原生问题超预算则保持实验/调整宿主；单平台失败只阻断该平台。保留旧客户端与服务、单独 profile、测试导出；用户数据导出校验后才允许清理试验缓存。正式发行和替代须单独授权。
