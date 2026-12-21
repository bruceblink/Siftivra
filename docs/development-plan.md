# Siftivra 分阶段开发计划

当前 S2。S1 阶段验收已通过，进入 S2 开发；原项目继续运行。S2 尚未完成，不得提前标记完成。工期为工程量级粗估，不是承诺。

当前运行时代码已推进到 `1313178`（`test(desktop): isolate history cache by base url`；前置 `118f067` 收紧 SourceBatch 显式来源回显）。显式 `SIFTIVRA_STORAGE_PATH` 的桌面 reading/history worker 已切换到有界 plain SQLite，运行路径不依赖 KeyProvider、Keychain 或 StorageKey；默认无环境变量继续为 `SessionOnly`。`PersistenceState` 仅表示 `SessionOnly/Starting/Ready/Unavailable`，worker stop、generation rollover/quiesce、旧事件丢弃、scope/query 隔离、错误可见和关闭重开边界保持不变；主线 Lock/Unlock 控件和未使用的 `account_session.rs` 已移除。当前 API tests 为 61/61，contract tests 为 55/55，storage tests 为 61/61，desktop tests 为 84/84，S2 前置切片计数为 94。SQLCipher、KeyProvider、Keychain 和加密导出/恢复代码保留为可选兼容能力，不作为当前 S2 退出条件。

范围调整（2026-12-21）：正式 account/login、Keychain 生命周期、桌面 app lock/unlock 和本机数据加密不属于当前主线。默认运行路径保持 `SessionOnly`；显式路径使用 plain SQLite。后续主线聚焦真实 UI/响应式验收、远端显式 opt-in、worker recovery 和完整服务兼容性。

2026-12-21 主线增量：`fafe2b5` 统一 History archive 行字段映射与 History 请求的 `source_id` 校验，使用首字符 ASCII 字母数字、控制/空白字符拒绝和 UTF-16 ≤160 边界，并通过 `cargo test -p siftivra-contract --locked`（54/54）；`86d99a4` 保留远端完整刷新前的来源筛选，来源在新结果中消失时才回退到 `All sources`，新增两条桌面回归测试并通过 desktop 84/84。两项修复均不改变账户、Keychain 或本机加密范围。S2 仍未通过。

2026-12-21 后续主线增量：`118f067` 要求 SourceBatch 在显式 source 与 column/type selector 同发时，`filters.sourceIds` 必须包含每个调用方来源的 returned/omitted 记录，同时保留服务端来源扩展；新增缺失显式来源回归，contract tests 为 55/55。`1313178` 增加同一 query 在不同 `base_url` 下的 History worker save/hydrate 隔离回归，History worker 相关测试为 12/12。两项切片均不改变账户、Keychain 或本机加密范围。S2 仍未通过。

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
- **恢复验收**：隔离、可重复的真实磁盘满、写入中断、受控崩溃重开、进程 SIGKILL recovery 和 encrypted export/restore 组合检查已通过；kernel panic、断电、跨版本迁移、跨设备 recovery 和完整恢复策略仍需单独验收。测试不得触碰系统磁盘或生产数据；确定性故障测试继续保留，剩余恢复证据完成前 S2 不通过。


已完成 S2 的前置切片（92 个）：API/contract 模块拆分、scope/cache TTL 策略、scope 隔离的 reading state、历史搜索和注册事件 DTO/request/decode boundary、只读 HistoryClient 编排、loopback `UreqTransport` 本地 HTTP 集成、显式 opt-in 的桌面 history scene、scene worker 的共享 Waker 唤醒修复、SQLite/WAL storage foundation、版本化 export/import、导出字段边界、受控存储失败后的重开回归、合法空事件页游标推进回归、受控异常退出后的数据库重开回归、存储打开故障边界、导入事务原子恢复测试、独立 archive row projection、history wire 边界对齐、history contract 测试模块拆分、archive envelope 的严格毫秒时间与空 errors 对齐、按 LatestNews `articleTimestamp` 规则归一化 `since`、跨 SQLite 连接的 cache 可见性与仅缓存清理回归，以及搜索 `source` 长度边界、首尾空白归一化和 echo 校验对齐，并保留首字符安全边界；跨独立进程的 committed storage 可见性与仅缓存清理回归；bounded SQLite `SQLITE_FULL` 写满模拟；Storage 打开时对不支持的 schema version fail-closed；LatestNews 日期/时区差分切片、UTF-16 source 长度差分、article search builder 的 query key 单值边界、确定性 SQLite operation interruption rollback/reopen、export replacement reopen、显式 History archive workspace 和 `SIFTIVRA_STORAGE_PATH` opt-in reading persistence worker 切片已完成。对应提交为 `736b193`、`9588d18`、`e302e86`、`fcb3140`、`d9ba6d7`、`efad646`、`1723d83`、`6404cb8`、`400a968`、`9584d60`、`53e91b8`、`fca831d`、`2e9e8d1`、`4aa6c54`、`d90e15f`、`ff735a5`、`9c17883`、`755c955`、`48fff7f`、`b03d3e1`、`982c86e`、`4260500`、`df74e9d`、`000ec28`、`8ab282a`、`731f0ed`、`b3cef26`、`739a446`、`d23564d`、`9869a81`、`79c2cb0`、`47f1e64`、`708844a`、`90b0f3e`、`0b77736`、`1f04f41`、`8c2e97e`、`3cff319`、`8fac00d`、`e253574`、`58e04d5`、`2690333` 和 `3258faa`、`47151be`、`184377b`、`201afcb`、`06bff90`、`2cd5c84`、`e64d83b`、`d9b5231`、`f319b2f`、`4adbdec`、`a44221b`、`d203437`、`6c11c85`、`4d2c318`、`b722c37`、`f554fa3`、`3808b2c`、`1c18025`、`dad687d`、`cba04e5`、`3810c66`、`fff0b3e`、`1289681`、`74cfd81`、`96fe1c2`、`cae460b`、`02436ac`、`f978b93`、`8133bba`、`9a23254`、`4058cd7`、`1ce6cc9`、`ed0b1f1`、`05e8b2e`；`siftivra-contract` 直接依赖 `time 0.3.55`，根工作区与 `apps/desktop` 的 lockfile 均已同步。仓库没有可追溯的旧版 export 格式，因此没有定义虚构的版本迁移协议；`e64d83b` 将已声明的 schema v1 幂等迁移到 schema v2，保留已有 v1 cache/reading 数据，并对更高或未知版本继续 fail-closed。完整恢复策略仍未实现。`de862eb` 修复显式 source 与 `column/type` selector 同发时的远端来源目录扩展，source-only 请求仍严格校验来源 scope；`3def26e` 扩展独立进程 History snapshot 可见性、scope 隔离和仅缓存清理回归。真实 selector expansion 只读复验已通过：node/sources 解码成功，`36kr-quick` + `tech`/`realtime` batch 为 HTTP 200、request-aware decode PASS、requested/resolved 23/22、items/unfiltered 393/482、partial=true、omitted=1、errors=5；未认证且未保存响应正文。该证据不代表完整服务兼容或完整跨进程崩溃恢复。固定 LatestNews revision 的 Vitest 对照已完成，archive `errors`、`articleMilliseconds`、日期/时区差分、article search builder 的单键 query boundary 和选定的 `since`、搜索 `source` 长度、首尾空白归一化和 echo 校验边界已对齐；LatestNews 服务端的重复 query key 解析（例如 `q=one&q=two` 返回 400）未由客户端 builder 模拟，当前只验证 builder 每个键至多生成一次；更广泛的兼容向量仍需审查，验证记录见 [`docs/s2-acceptance-record.md`](s2-acceptance-record.md)。已增加 LatestNews 参考 UI 原型、Rune Feed 工作台外壳和 session-only ReadingList/Hidden 工作区和显式 History archive workspace；公开 ReadingPersistence SQLite adapter 和 `SIFTIVRA_STORAGE_PATH` opt-in reading persistence worker；`201afcb` 进一步按原型补齐 Rune 的品牌侧栏、工作区导航、顶部标题/来源搜索、hero 状态区、来源选择、详情元数据、阅读状态和来源摘要，并把文章行改为本地选择，外链仅由详情按钮或键盘 Enter 触发；source ID 搜索回归已加入。History archive 使用显式 query/base opt-in，默认无环境变量时 State 仍为 session-only，SQLite 只在后台 worker 打开，队列和 hydration 有界，错误显示在 UI 状态中，完整迁移与恢复仍属于后续边界。原型的真实 Chrome 窗口验收确认 Feed 工作台、左侧导航、搜索、筛选、文章详情、来源和分类统计可见，原型使用合成数据且不连接真实服务。`201afcb` 的 Rune UI 结构拆分到 `ui_layout.rs` 和 `ui_components.rs`，真实窗口确认品牌侧栏、工作区导航、Feed hero、只读状态、来源选择、详情元数据、reading state 和 source summary 可见；CoreGraphics fallback 激活窗口后发送 Down，首条文章高亮且详情栏显示来源、标题、发布时间、文章 ID、状态和安全打开按钮。截图路径为 `/tmp/siftivra-rune-ui-final.png`，窗口 owner 为 `siftivra-desktop`，逻辑尺寸约 `1073x817`。本次未执行外链打开，也未将完整 AX/点击操作记为通过。`47f1e64` 增加 bounded SQLite `PRAGMA max_page_count` 写满模拟，验证当前连接和重开后的旧数据保留。该模拟不等同真实主机磁盘满、写入中断或内核崩溃。`708844a` 对齐固定 LatestNews revision 的 article search 参数，Siftivra request builder 使用 `source` 查询参数并修正原 `sourceId` 错误，API URL 断言锁定该参数。`90b0f3e` 增加 schema version fail-closed 检查；`0b77736` 完成日期/时区差分切片；`1f04f41` 对齐 source 的 UTF-16 长度边界；`8c2e97e`/`3cff319` 增加 SQLite operation interruption rollback/reopen 回归，storage tests 为 21；`8fac00d` 增加 session-only ReadingList/Hidden 工作区；`e253574` 增加 export replacement reopen；`58e04d5` 增加显式 History archive workspace，desktop tests 为 39；`2690333` 增加 ReadingPersistence adapter 和 3 个 recovery tests，desktop tests 增至 42；`3258faa` 增加 query builder 每键单值回归，API tests 增至 42；`47151be` 增加后台 reading persistence worker、hydration 上限和 Ready 前覆盖回归；`184377b` 增加 hydration override limit 回归；`f554fa3` 增加 SourceItems/SourceBatch request-aware decoder，contract tests 达到 39，API `response_decode` 达到 10。当前验证计数为 API 58、contract 52、storage 36、desktop 65。`1c18025` 的 desktop remote Feed 使用 `SourceBatchRequest`/builder/request-aware decoder；默认 fixture 仍走旧 decoder，selected-source fixture 动态回显来源并断言 `RemoteRefreshed`。本轮真实 Rune 窗口可见品牌侧栏、工作区导航、hero 状态、来源选择、详情元数据、reading state、source summary 和 glyph 操作；Down 选择后的详情栏通过 CoreGraphics/screencapture fallback 取得。未执行外链打开与完整 AX/点击交互。仍需完成 `clearCache`、真实服务兼容性、export/import 跨版本迁移与完整恢复策略、完整 History archive 持久化、完整跨进程恢复、正式应用 account/登录 Keychain 生命周期、未来 encrypted JSON envelope（当前未批准，不属于 S2 安全导出要求）、内核崩溃、跨设备 recovery、TS/Rust 剩余差异和其他存储故障测试；整库导出与 `Storage::restore_encrypted_from` restore 已有回归，真实隔离磁盘满、写入中断和受控崩溃重开已通过。退出：无静默丢失、跨 scope/身份错配、重复游标、旧结果写回；恢复校验完整；不声称快照一致性。本节是当前 S2 规划，尚未完成。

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

当前下一步：完成真实 UI/响应式验收、远端显式 opt-in 验收、plain SQLite worker recovery 和完整服务兼容性审查。正式 account/login、Keychain 生命周期和本机加密不阻塞当前主线。手工拖动缩放、跨版本/跨设备 recovery、内核崩溃证据和更广泛服务兼容性仍未完成。

## S3 性能与三桌面平台（1–2 周）

执行同机器 A/B 基准、30 分钟及 2 小时长测；macOS 原生优先，再 Windows/Linux。落实混合 DPI、中文/英文输入、焦点、a11y、休眠、窗口退出；包身份、安装与回滚为正式发行门禁。退出：验收文档全部硬门禁通过；差异可复现，若两轮无收益审查退出，不强制移植。

## S4 iOS/Android（分别 1–2 周探索，独立门禁）

共享 UI 与 core，平台桥、触摸、安全区、动态字体、app lifecycle/进程死亡、网络切换、凭据及受限后台工作；先 iOS simulator/真机，再 Android emulator/真实中端机。签名仅在授权后操作。退出：各自真机操作、离线恢复、IME、VoiceOver/TalkBack、功耗与安装通过；一平台失败不阻断其他研究。

## S5 Web（1–2 周探索）

共享 Rune Rust 视图 + WASM host，独立 browser fetch/IndexedDB；验证 WebGPU 和 CPU fallback、部署 WASM MIME、首帧、网络和存储、可访问性、IME、CORS/CSP，主流浏览器实测。既有 LatestNews Web 完全不改；若 CORS 不允许，暂停对真实 API 的 Web 直连并先评审经授权的独立部署策略，不绕过限制。退出：真实浏览器通过功能与资源测试，未通过保留原 Web 版本。

## S6 产品功能对齐及发布（按差距估算）

洞察、关注、导出、来源健康、设置、升级、受控本地采集可选。同步、local/auto 或服务端演进必须另立 ADR。独立 app identity / profile，先并行试用；许可、商标及签名正式发行门禁齐备。不得默认替换旧客户端、移动旧 tag 或修改旧安装包。退出需用户批准。

## 变更控制

每阶段独立 PR、CI 必须绿、审查与变基合并；采用固定 rev + lock，更新 Rune 必须先跑上游相关回归及自身平台矩阵。不能运行/真实环境不可用要明确记为未验收。保存证据中的 commit、设备、工具链、运行命令、样本、失败/跳过原因和回退方案。每次只推进已完成门禁后的下一项，不跨越失败项。

## 信息源与筛选能力扩展（S6 独立提案）

PR #1 已在 `8314cc8` 合并，形成基于 Sip 固定源码研究的 R0 文档基线：[独立实现与阶段验收](information-pipeline-plan.md)、[Source Registry 规范](source-registry.md)、[候选来源目录与授权审核](source-rights-and-catalog.md) 和 [源码证据](sip-source-research.md)。R0 只完成文档研究；R1–R6 是 S6 的候选子路线，必须等待 S2 通过、独立 ADR 和授权审核，不改变当前 S2 状态、Rune 锁定版本、LatestNews 远端契约或正式发布条件，不启动任何第三方采集。
