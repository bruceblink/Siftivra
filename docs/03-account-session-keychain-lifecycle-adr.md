# ADR：桌面账户、会话和 Keychain 生命周期

状态：保留为可选设计，不属于当前主线；正式账户、Keychain 生命周期和本地 app lock 不在当前 S2 必需范围。本文不代表正式 account/login/session 模型已经接入。

当前运行时代码基线为 `aff6612`（`feat(desktop): use plain sqlite persistence`）。正式账户、Keychain 生命周期和本地 app lock 不属于当前主线。`aff6612` 的桌面显式 `SIFTIVRA_STORAGE_PATH` 运行路径使用 plain SQLite worker，默认无环境变量保持 `SessionOnly`；主线不接入远端认证、KeyProvider、Keychain 或账户 UI，也不显示 Lock/Unlock 控件。本文保留为未来可选设计和历史边界。

范围调整（2026-12-21）：用户明确不要求正式 account/login、Keychain 生命周期、桌面 app lock/unlock 或本机数据加密。当前桌面主线保持 session-only；显式 `SIFTIVRA_STORAGE_PATH` 已使用有界 plain SQLite 本地存储。本文保留为未来可选设计和历史边界，不再作为当前 S2 的批准门禁或退出条件。未使用的 `account_session.rs` 已移除；当前主线不接入 State、KeyProvider、Keychain 或正式 UI。

## 术语和命名规则

| 术语 | 英文标识 | 职责 | 不包含的职责 |
| --- | --- | --- | --- |
| 本地配置档 | `profile` | 标识同一设备上的一组本地设置和数据目录 | 不表示远端账户，不作为认证结果 |
| 账户作用域 | `account_scope` | 标识经过账户提供方确认的稳定、不透明账户主体 | 不保存口令、访问令牌或显示名称，不等同 `local` |
| 登录会话 | login session | 保存当前进程内的短期认证状态、账户主体和会话 generation | 不把令牌写入 SQLite、普通导出、日志或 UI 文本 |
| 密钥提供者 | `KeyProvider` | 按 `profile` 和 `account_scope` 获取、创建、轮换和删除存储密钥 | 不决定账户权限，不保存文章内容 |
| 后台工作线程 | worker | 在 UI 线程之外持有短期 key handle，执行有界 Storage 读写和恢复 | 不接受跨账户请求，不把 key handle 返回 UI |
| 应用锁定 | app lock | 使当前会话停止新的存储操作并清除 worker 可访问的 key handle | 不删除数据库或 Keychain 条目 |
| 系统密钥链锁定 | Keychain lock | 表示平台 Keychain 暂时不能提供密钥 | 不表示账户注销，也不允许继续使用已缓存的密钥 |
| 解锁 | unlock | 重新取得密钥、验证数据库并恢复一个新的会话 generation | 不绕过账户认证，不从旧 worker 恢复密钥 |

正文使用 `identity = (profile, account_scope)` 表示本地密钥身份。`account_scope` 必须来自账户提供方返回的稳定主体标识，经入口层规范化后形成不透明值。邮箱、显示名称、查询内容、环境变量和访问令牌不能作为密钥身份。固定代码标识符保留英文拼写。

## 背景和当前证据

- 当前 `apps/desktop/src/state.rs` 在启用 `SIFTIVRA_STORAGE_PATH` 时固定使用 `profile=default`、`account_scope=local`。这两个值表示本地测试范围，不代表正式账户。
- 当前 `PlatformKeyProvider` 在 identity 命中内存缓存时不再次访问 Keychain。系统 Keychain 锁定后，已有进程可能继续使用内存中的密钥。这个行为不能作为锁定安全语义。
- 当前 desktop tests 为 82 个；plain SQLite worker 覆盖有界 hydration/write、worker stop、generation fence、scope 隔离、错误可见和关闭重开。SQLCipher/Keychain 验收仍是可选兼容能力，不代表当前桌面主线。
- 当前 SQLCipher Storage、显式明文迁移、数据库文件导出/恢复和 key rotation 已有运行时代码。加密 JSON envelope、跨设备 recovery 和正式账户生命周期仍未完成。
- 2026-12-21 的真实 Rune 原生复验使用隔离临时 app `Siftivra Native Acceptance` 和合成测试数据。AX 选择 Feed 文章后详情显示 source、title、published、article ID、status 和 Open article；Save 后 saved=1 且状态为 Saved，Read 后状态为 Read，Hide 后 Feed 为 3 条；Hidden workspace 显示 1 条，Unhide 后为 0 条，返回 Feed 后恢复 4 条。Open article 打开临时 Chrome 标签 `https://example.test/articles/rust-offline`，随后关闭；该合成链接返回 `ERR_CONNECTION_CLOSED`，未发真实 LatestNews 请求。该复验未执行手工拖动缩放，也不覆盖正式账户或系统 Keychain 生命周期。

`6aabd16` 在显式 `SIFTIVRA_STORAGE_PATH` 持久化路径中加入 `PersistenceState`：默认无环境变量时保持 `SessionOnly`；setup 先启动 reading worker，收到 `Ready` 后再启动 history worker，避免同一 SQLCipher 数据库并发打开；两个 worker 都发送 `Ready` 后才进入 `Unlocked`。`State` 保存 path、provider 和 `Notify` 的 `Arc`，不保存 key bytes。lock 停止新写入、rollover/quiesce、清理 worker key cache，并进入 `Locked`；unlock 复用同一 provider/backing，使用新 generation 启动两个 worker，两个 `Ready` 到达后再进入 `Unlocked`。unlock 或 worker 失败进入 `Unavailable`，旧数据库数据不变；`Locked`/`Unavailable` 拒绝 reading/history Storage 写入。该状态机只服务本地显式持久化，不代表正式账户或登录状态。

## 决策

### 身份来源和边界

1. 应用启动时先取得本地 `profile`。只有账户提供方确认登录主体后，才建立 `account_scope` 和 login session。
2. `account_scope` 由账户提供方返回的稳定主体标识生成。生成过程必须有界、确定，并拒绝空值、控制字符、未规范化值和跨提供方碰撞。日志只使用脱敏标识。
3. `profile` 和 `account_scope` 共同决定 `KeyProvider` 查询身份。不同 identity 不共享 key handle。账户切换必须先结束旧 identity 的 worker，再建立新 identity。
4. 没有有效 login session 时，应用可以保持 session-only 状态。它不能把 `local`、用户名或上一次会话当作正式账户。

### 会话状态和 generation

运行时采用以下有界状态：

| 状态 | 允许的动作 | 转移条件 |
| --- | --- | --- |
| `SessionOnly` | 使用内存 fixture 或不持久化的 UI 状态 | 账户主体不可用，或用户未选择持久化 |
| `Unlocking` | 只等待一次有界解锁操作 | 取得 key、打开数据库和验证成功后进入 `Unlocked` |
| `Unlocked` | 使用当前 identity 执行有界读写 | app lock、Keychain lock、注销、账户切换或 worker 失败 |
| `Locked` | 只接受 unlock 或注销 | 清除 key handle、取消/排空 worker 完成后进入 `Unlocking` 或 `SessionOnly` |
| `Switching` | 停止旧 identity，不接受旧请求 | 旧 worker 完成或超时隔离后进入新 identity 的 `Unlocking` |
| `Unavailable` | 显示结构化错误，不执行隐式明文回退 | KeyProvider、Storage 或迁移故障被用户处理 |

每次创建、切换、锁定或解锁都生成新的 session generation。worker 请求必须携带 generation；旧 generation 的结果即使晚到也不能写入新 identity。

### KeyProvider 和 worker 生命周期

1. worker 是唯一可以接触 `StorageKey` 或 key handle 的组件。UI、普通状态对象和日志不接收密钥材料。
2. worker 启动时通过 `KeyProvider` 获取当前 identity 的 key。获取成功后才打开 SQLCipher Storage，并执行 schema、scope 和 reopen 验证。
3. app lock、Keychain lock、注销或账户切换时，先停止接受新的持久化动作，再取消并排空在途操作。排空有明确期限；超时后 fence 旧 generation，关闭 Storage，并把未完成操作报告为失败。
4. worker 关闭前清除 key handle 和临时 `StorageKey`。清除后不得从内存缓存继续执行读写。旧数据库、旧 Keychain 条目和已提交数据保持不变。
5. unlock 必须从 `KeyProvider` 重新取得 key，不能复用旧 worker 的 key handle。只有数据库成功打开、schema 验证、必要的 close/reopen 检查和 generation 安装都成功后，状态才进入 `Unlocked`。
6. worker 失败、队列满、取消、超时或 Storage 打开失败时，保留旧数据，停止该 generation 的写入，并向 UI 返回可操作错误。不得静默重试、返回空数据或切换明文。

### 系统锁定、应用锁定和账户切换

- 系统 Keychain 锁定产生 `KeychainLocked`。当前 worker 必须按 app lock 流程清除 key handle；已经在内存中的 key 不能使系统锁定失去作用。
- 用户主动锁定产生 `AppLocked`。锁定不删除数据库或 Keychain 条目，只停止依赖解锁状态的 Storage 操作。
- 账户切换先执行旧 identity 的 lock、worker quiesce 和 key 清除，再创建新 identity。旧请求、旧 reading state 和旧 history snapshot 不得写入新 identity。
- 注销先停止 worker 并清除 key handle。删除数据库、导出副本和 Keychain 条目必须是用户明确操作；删除失败时保留旧数据和必要的恢复信息，不把失败显示为成功。
- 应用退出和崩溃恢复遵循同一身份边界。重启不从数据库、环境变量或 JSON snapshot 恢复 key；应用必须重新取得账户主体和 Keychain key。

### 错误、日志和用户反馈

建议使用结构化错误类别：`AccountUnavailable`、`SessionExpired`、`KeychainLocked`、`KeyUnavailable`、`IdentityMismatch`、`WorkerQuiesceTimeout`、`StorageOpenFailed`、`MigrationFailed`、`RekeyFailed`、`RecoveryUnavailable`。

日志只记录错误类别、脱敏的 `profile`/`account_scope`、session generation 和操作阶段。禁止记录口令、token、key material、nonce、文章正文、完整 URL 和账户显示名称。用户界面显示短消息和下一步动作，例如“解锁 Keychain”“重新登录”或“保留旧数据并重试”。

## 迁移和兼容边界

1. 当前 `profile=default`、`account_scope=local` 数据不能自动标记为正式账户数据。正式账户接入需要用户选择目标账户，并在临时目标中完成有界复制、解密回读、scope 校验和 close/reopen 验证。
2. 迁移成功前保留旧数据库、旧 key 和旧 identity。失败时目标不发布，旧数据继续可读；不能把空目标当成迁移成功。
3. 账户之间默认不合并 reading state、History snapshot 或 cache。跨账户复制必须是单独的用户可见导出/导入操作，并继续使用当前 SQLCipher database-file 路径。
4. JSON v1/v2 是内部 plaintext compatibility snapshot。它不能成为账户恢复包，也不能携带会话或 key。encrypted JSON envelope、跨设备恢复和账户合并需要独立 ADR。
5. 不支持 KeyProvider 的平台进入 `encryption unavailable`，不自动保存明文、不降级到 `local` identity。

## 验收矩阵

### 确定性测试

- identity 规范化、长度边界、空值拒绝、不同账户隔离和历史身份碰撞回归。
- app lock 清除 key handle；系统 Keychain lock 后旧 worker 停止读写；unlock 重新取 key 并使用新 generation。
- 账户切换停止旧 worker，旧结果不能写入新账户；注销和删除失败保留旧数据。
- worker 取消、超时、队列满、Storage 打开失败和迁移失败都保持旧数据库不变。
- key rotation 只有在临时目标 close/reopen 验证成功后才发布新 key；旧 key 和新 key 的失败顺序有回归。
- 应用重启重新取得账户主体和 Keychain key；无会话时保持 session-only，不读取旧导出中的 key。

### macOS 原生验收

- 使用隔离临时 Keychain、合成账户主体和临时数据库，不接触真实账户或生产数据。
- 启动、获得焦点、登录后解锁、主动锁定、系统 Keychain 锁定/解锁、账户切换、注销、关闭和再次启动都取得真实窗口/进程证据。
- 验证锁定期间没有新的 Storage 读写，解锁后数据保留，旧 worker 和旧 generation 没有结果写回。
- 验证权限拒绝、Keychain 删除、数据库损坏、错误 key 和 worker 超时的可见错误及旧数据保持。
- Computer Use 不可用时，CoreGraphics/screencapture 只能作为窗口存在和可见状态的有界 fallback；它不能替代系统点击、完整 AX 或真实账户登录证据。

### 跨平台验收

- 每个平台单独定义 `KeyProvider` adapter、锁定事件、密钥清除和重启语义。
- CI 的 MemoryKeyProvider 只验证接口和状态机，不作为系统 Keychain 通过证据。

## 当前实现状态和退出条件

当前桌面不接入正式 account/login/session、账户切换或系统 Keychain 原生锁定/解锁事件。桌面主线使用 plain SQLite：显式 `SIFTIVRA_STORAGE_PATH` 启动有界 reading/history worker，状态仅表示 `SessionOnly/Starting/Ready/Unavailable`，worker 使用独立 generation 进行旧事件隔离。无环境变量时保持 `SessionOnly`。SQLCipher、KeyProvider、Keychain 和 app lock 只作为未来可选能力，正式账户设计不阻塞当前 S2 主线。

正式账户生命周期不属于当前 S2 退出条件。当前主线只要求默认 `SessionOnly`、显式 plain SQLite 路径、有界 worker IO、generation fence、关闭重开和错误可见；正式账户身份来源、login session 认证、账户切换、系统 Keychain 原生事件、正式账户 UI、应用重启和账户迁移继续保留为未来可选范围。

## 关联文档

- [`docs/02-storage-encryption-adr.md`](02-storage-encryption-adr.md)：整库加密、KeyProvider 和恢复基础。
- [`docs/01-development-and-design-plan.md`](01-development-and-design-plan.md)：S2 当前计划和未完成项。
- [`docs/s2-acceptance-record.md`](s2-acceptance-record.md)：已执行证据和验收边界。
