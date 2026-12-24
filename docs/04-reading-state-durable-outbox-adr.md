# ADR：阅读状态独立 Outbox 与跨进程恢复

状态：S2-P0 已于 2026-12-24 获维护者批准。S2-P1 本地存储适配软件验收已在 `c513481640263dbf1a500725f86dbc8dd4afd855` 通过。该结果不包含 Rune Worker、UI 或平台原生验收。S2-P2 Rune Worker 的软件验证见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。S2-P3 的 macOS 本地软件验收见 [跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。P2 的 macOS 原生保存、Cmd+Q 和重开已复核。完整平台矩阵和实际 Force Quit 尚未完成，S2 整体验收尚未通过。本 ADR 不批准生产数据迁移或正式发布。

## 名称与边界

- Outbox（本地待处理队列）保存已提交但尚未写入主库的阅读状态操作。它不执行远端同步。
- 主库（primary storage）保存当前阅读状态和应用缓存。Outbox 保存重启后需要继续处理的操作。
- `(origin_id, pairing_epoch)` 标识一份主库与 Outbox 的配对关系。新配对生成 UUIDv4 `origin_id` 并从 epoch `1` 开始；完整配对恢复保留这两个值，显式重置在同一 `origin_id` 下递增 epoch。它们不用于用户认证，也不能作为访问凭据。
- `operation_id` 使用 UUIDv4 唯一标识一项持久操作；它不是认证令牌或访问能力。`revision` 表示同一配对、完整阅读范围与文章的持久更新顺序。
- `mutation_id` 和 worker `generation` 继续只用于当前进程内的回调确认和过期结果检查。

## 背景与证据

研究固定运行时代码 [d7834bc12c966d571e9308bb6575b754154139ab](https://github.com/bruceblink/Siftivra/commit/d7834bc12c966d571e9308bb6575b754154139ab) 和 [S2 验收记录](s2-acceptance-record.md) 的 2026-12-24 阅读重试章节。当前主线核查基准 [2dff2f6a15a80ab5dfb6657b694588aa2f95ae03](https://github.com/bruceblink/Siftivra/commit/2dff2f6a15a80ab5dfb6657b694588aa2f95ae03) 仍保留进程内 BTreeMap、256 个不同组合键限制、mutation_id 从 1 初始化及 generation 匹配；已有验收未覆盖主库不可用期间退出后尚未确认操作的恢复。

独立研究 [报告](research/reading-state-recovery/RESEARCH.md)、[复现指南](research/reading-state-recovery/README.md)、[48 个场景原始记录](research/reading-state-recovery/evidence/test-results.txt)、[10 轮汇总](research/reading-state-recovery/evidence/repeat-summary.txt)、[仓库集成复验](research/reading-state-recovery/evidence/repository-replay.txt) 和 [校验清单](research/reading-state-recovery/SHA256SUMS)。Linux 纯 Rust / SQLite 子进程实验原始 480/480 场景执行符合预期，包括预期丢失、拒绝和检测损坏；不是运行时产品候选 CI 或 Rune 离屏/原生验收。使用合成数据、实际 SQLite 锁、路径阻塞和 SIGKILL；无真实服务或真实数据库。实验 rusqlite 与产品依赖不同，不能直接替代产品适配器。

## 方案选择

- 内存队列：保留为有界调度和最新值缓存，不作为持久化承诺。
- 同库 Outbox：健康主库条件下可减少事务边界，但主库不可写时无法接受新的持久意图；不满足本故障恢复需求。
- 独立追加日志：可隔离主库逻辑故障；必须另建校验、修尾、压缩和版本机制。实验损坏时 fail-closed，未实现自动修复。
- 独立 SQLite Outbox：推荐。主库的锁和路径故障不会自动阻止独立队列写入；保留已提交意图用于重启恢复。两个文件位于同一设备时不保证设备损坏、磁盘满或只读故障隔离。
- 未保存提示：必要的补充；不能抵抗 SIGKILL、崩溃或断电。

本地待处理意图的 Outbox 不等于远端同步。保持远端同步冻结，不改变 LatestNews API、Rune 路线、现有 schema、默认离线/session-only 或产品依赖。

## 持久化要求

1. 现有默认无 SIFTIVRA_STORAGE_PATH 的 SessionOnly 不创建 sidecar，不承诺重启恢复。只有明确启用本地持久化的 profile 可以建立独立 plain SQLite Outbox；不隐式启用正式登录、加密或 Keychain。与 [本地数据加密 ADR](02-storage-encryption-adr.md)、[账户与会话 ADR](03-account-session-keychain-lifecycle-adr.md) 当前非目标一致。
2. 区分 Volatile（仅内存）、DurablyQueued（队列事务已提交）、Applied（主库事务已提交）、Acknowledged（确认匹配并清除）、Failed 与 Unknown。只有确认 durable admission 才可声明安全排队；不能把异步投递、UI 选中或超时当成提交。提交结果不确定时保留恢复线索，并按原 operation ID 查询 Outbox 和 receipt；不能无条件宣称写入未发生。
3. 持久 envelope 包含 schema_version、origin_id、pairing_epoch、operation_id、revision、node/account/profile/article、目标状态及时间。持久 operation_id 使用 UUIDv4，用于幂等检测，不作为认证令牌或访问能力。单一逻辑写者范围内的 revision 在 admission transaction 内分配，用于最新值顺序；mutation_id/generation 仍限当前会话/worker fencing，不作持久身份。revision 分配与入队在同一事务。跨来源版本比较、跨设备同步不属于本提案。
4. 同一完整 scope 与 article 可以合并未应用的最新目标状态。保留现有 256 项有界待确认工作集，独立定义并验证持久 backlog 的项数、字节、单项长度和磁盘预算。新键超限显式拒绝、保留旧有效状态；已入队操作不静默丢弃。
5. 主库在一个事务中提交 reading state、revision/tombstone 和 receipt。重复 operation_id 且 payload 相同为幂等；内容不一致 fail-closed。较旧 revision 不覆盖较新状态；Unread 保留 tombstone 或 revision。确认仅清除对应 operation_id/revision，不删除同键更新项。至少一次投递不等于 exactly-once delivery。产品 adapter 按完整阅读键只保留当前已应用 revision 的一条 receipt。应用新 revision 与替换同键旧 receipt 在同一个事务中完成。旧 revision 重放返回 Superseded，不改写当前状态。
6. 启动核验 Outbox 与主库配对、schema 和 scope。读取主库后叠加验证过的 pending。不得将旧 profile/endpoint 的记录改写为当前选择的范围。主库或 Outbox 独立丢失、替换、导入、清理或从旧快照恢复时，不得默认继续重放。需要显式配对/序列恢复、一致性检查和可见错误。冻结备份、恢复和删除语义前禁止生产迁移。
7. Outbox 的创建、文件权限、目录持久性、路径与 symlink 检查、损坏检测、清理以及日志脱敏是 adapter 责任。区别真实主库故障与 sidecar 自身故障。两个路径都不可写时，显示未保存并允许重试或明确放弃；禁止静默内存降级为已保存。账户、认证和加密未来另立批准范围。

## 后台任务生命周期

遵循 [后台任务生命周期工程规范 V1.0](background-task-lifecycle.md)。应用级 supervisor 管理 admission、replay、取消信号、任务 ID 和句柄。窗口只显示状态并订阅更新。后台执行有界 I/O 和 fsync，不阻塞 Rune UI。窗口关闭不自动丢弃已持久化意图。过期 generation 不更新窗口视图。已提交副作用必须经过一致性检查。

应用退出停止准入，停止更新窗口视图，等待正在 admission 的操作到安全边界，按已有退出预算提案有界等待并报告实际任务回收。已 durably queued 但未应用的操作允许下次启动恢复，不无限等待主库。仅内存记录或 Unknown 入队状态必须提示用户，记录显式放弃或超时。区分业务终态与 Reaped/Unreaped；SIGKILL、token drop 或 cancel 不等于回收或回滚成功。本 ADR 不要求替换 Runtime，不更改现有 2 秒候选预算，不将其当作实测 SLA。

## 实施顺序及验收门禁

以下是 S2 软件恢复缺口的候选子切片，不新增并行产品阶段。每片独立验证并审查。保持 [验收标准](acceptance-criteria.md) 和 [主线开发计划与产品设计](01-development-and-design-plan.md) 中的软件优先、默认 SessionOnly、原生与发布边界。

### S2-P0 初审结论（2026-12-24）

初审时不批准 S2-P0。后续建议默认值回应了以下审查项。维护者于 2026-12-24 确认这些默认值，以下规则从 S2-P1 开始作为实现要求。

1. 明确 SQLite journal、`synchronous` 设置和持久接纳的确认时点。说明事务提交或确认结果不明确时，客户端怎样用 `operation_id` 查询并恢复。
2. 明确 `origin_id` 和 store/profile pairing epoch 的创建、保存、轮换及恢复规则。定义主库或 Outbox 被复制、替换、导入、清理或单独丢失时的处理。
3. 选择单写者文件锁，或定义多写者版本分配和冲突处理。当前研究实验只覆盖单一逻辑写者。
4. 定义持久 backlog 的最大条数、总字节数、单项大小、同键合并范围和超限后的用户可见结果。现有 256 项内存限制不能作为持久 backlog 的容量结论。
5. 定义备份、导出、导入、恢复和清理是否包含 Outbox。说明旧备份恢复后怎样核验配对，并防止旧操作被错误重放。
6. 分别说明普通退出、`SessionEnd` 和 Force Quit 对 Volatile、DurablyQueued、Applied、Acknowledged、Failed、Unknown 状态的用户提示和后台任务回收结果。

独立研究的 `480/480` 场景和仓库研究回放的 `48/48` 场景只验证研究代码与合成数据。它们没有验证产品 Storage adapter、Rune worker、产品锁定依赖或产品运行时。研究结果不能替代 S2-P1 产品测试。

现有 `541d584` 只在普通交互退出时等待已启用 SQLite 的待确认阅读操作。它不保证系统会话结束或强制结束时保留操作，也没有证明所有后台任务已经回收。

### 已批准的默认值

以下内容由维护者于 2026-12-24 确认，构成 S2-P1 产品实现要求。每项要求仍需由产品代码和对应测试验证。

1. **持久提交**：Outbox 使用独立 SQLite 数据库，并设置 `journal_mode=DELETE`、`synchronous=FULL`。当前写入量较低。该设置减少常驻数据库文件数量，并让回滚日志承担中断事务恢复。
   - **路径和权限**：将 `SIFTIVRA_STORAGE_PATH` 的父路径解析为规范绝对路径，并检查最终 profile 目录。最终目录必须已存在且为真实目录；Outbox 数据库和任何已有回滚日志必须是普通文件。拒绝最终目录、数据库或回滚日志为 symlink；使用已打开的目录句柄相对访问，并通过 `O_NOFOLLOW` 或平台等效选项打开文件，在打开后复核文件身份，避免检查后路径被替换。仅对新建的应用自有 profile 目录设置 `0700`。用户提供的现有目录必须由当前进程的 effective UID 所有，POSIX 模式要求为 `0700`；不自动执行 `chmod`。现有 Outbox 数据库及任何已有回滚日志必须由同一 effective UID 所有，POSIX 模式要求为 `0600`。新数据库和回滚日志按 `0600` 创建并复核。若平台支持 ACL，也不得有授予其他用户或组读取、写入或遍历权限的条目。发现所有者、类型或权限不符时，不自动修改、删除或打开用于恢复；保留文件原样、停止 Outbox 初始化并显示权限错误。用户提供的目录不存在时也 fail-closed，不自动创建或修改该路径。初次创建成功后确认目录项已经持久保存。
   - **磁盘预算**：数据库主文件最多 `4 MiB`、回滚日志最多 `4 MiB`、两者合计最多 `8 MiB`。SQLite `max_page_count` 只限制数据库主文件；adapter 必须另行执行总占用预算。无法保证事务不越界时，在承诺持久接纳前拒绝并提示。权限和空间边界仍需 S2-P1 在目标平台验证。
   - **提交状态**：只有 SQLite `COMMIT` 返回成功后，应用才能标记 `DurablyQueued`。COMMIT 或 ACK 结果不明确时，应用只在当前会话标记 `Unknown`，并保留同一个 UUIDv4 `operation_id`、原 envelope 和 revision。若进程仍存活，可查询 receipt 和 Outbox，并以相同 ID 重试。若进程在 durable commit 前结束，Unknown 可能随进程退出而丢失，不承诺跨进程恢复。启动时只核验实际存在的配对、Outbox 记录和主库 receipt：receipt 匹配时确认完成，并只清除相同 ID 与 revision 的 Outbox 记录；只有 Outbox 记录且没有 receipt 时按原 ID 重放；两边都没有时不得推断或恢复进程内 Unknown，也不得静默用新 ID 伪装成重试。记录或 receipt 内容冲突时停止处理并显示恢复错误。
2. **配对身份**：配对键为 `(origin_id, pairing_epoch)`，主库和 Outbox 均保存这两个字段。新配对生成 UUIDv4 `origin_id` 并从 epoch `1` 开始。完整配对备份与恢复保留两个值；正常重启不改变它们；明确重置在同一 origin 下递增 epoch。两边的配对元数据提交并回读核验成功后，Outbox 才能报告 Ready。缺少一个文件、单文件恢复或键不匹配均停止重放，并显示恢复错误。客户端保留现有 Outbox 文件供恢复核查，不自动覆盖或删除。
3. **写入者**：每个配对只允许一个活动 Siftivra 写入进程。一个应用级 worker 使用一条 SQLite 连接，并请求 `locking_mode=EXCLUSIVE`。启动时必须实际访问数据库并确认取得锁后，worker 才能报告 Ready；仅设置该参数不算取得锁。第二个进程取得同一路径时会收到可见的 Busy/Unavailable 状态，不接受隐式持久写入。revision 按完整阅读键在 Outbox admission transaction 内递增，不能从墙上时钟或 worker generation 生成。
4. **容量**：Outbox 最多保存 `256` 个不同的 `(node, account, profile, article)` 组合。单项序列化 envelope（包括完整 scope 与 article 字段）最多 `4 KiB`，全部 envelope payload 最多 `1 MiB`。SQLite 文件使用 `page_size=4096`、`max_page_count=1024`，数据库主文件硬上限为 `4 MiB`；回滚日志和主文件合计不得超过 `8 MiB`。相同组合的新状态可替换尚未应用的旧目标，并增加 revision。超过容量时，应用在改变界面状态前拒绝新组合并显示错误。错误处理不得删除已有 pending 或 Unread tombstone。
5. **备份、导入和清理**：完整配对备份包含主库和 Outbox 的一致快照。导出前暂停新持久接纳，并等待所有入队与主库应用任务到达事务边界；随后协调冻结两个数据库的所有写入，确认两边均无活动写入后，读取并验证同一冻结时点的两个文件。版本化 manifest 至少记录 `manifest_schema_version`、主库和 Outbox 的 `schema_version`、`origin_id`、`pairing_epoch`、两个文件名及 SHA-256。恢复时先核验 manifest、摘要和两份数据库中的配对键；任一值不匹配则拒绝恢复。无法冻结或核验任一文件时，导出失败。现有 JSON export v2 不含 Outbox；只要存在 pending，或存在 `Volatile`、Saving、Unknown 阅读操作，或 admission 尚未结束，就拒绝导出。单文件恢复和旧 v2 导入均创建新 UUIDv4 `origin_id`、从 epoch `1` 开始的新配对。若目标路径已有旧 sidecar，必须将其无损隔离，保持文件内容不变且不得再接受写入；新主库不得与它配对或自动重放它的操作。恢复界面提供“恢复已验证的完整配对备份”“保留旧 sidecar 并启动新配对”和“取消”三个选项。默认选择“取消”：保留原主库与 sidecar，不导入、不覆盖、不重放，并暂停持久写入，直至用户明确选择。P1 必须测试这些选项和默认动作。`clearCache` 不清理 Outbox。明确清除全部阅读状态时，应用停止接纳，并成对清理主库阅读记录和 Outbox；只有两边都保存同一新 `pairing_epoch` 且通过核验后才能恢复 Ready。任一步骤失败则 fail-closed，保留可恢复副本并显示错误。
6. **退出与状态提示**：持久接纳完成前，UI 显示 Saving 或 Pending，不显示已保存。普通退出先停止新操作，并按现有 `2` 秒候选预算等待正在进行的接纳操作。该预算还不是实测 SLA。已进入 `DurablyQueued` 的操作可以在退出后由下一次启动继续写主库，退出不等待主库恢复。只有 `Applied` 或 `Acknowledged` 表示主库已经更新。`SessionEnd` 和 Force Quit 不等待。`DurablyQueued` 项只承诺在其 Outbox 文件仍完整可用时可恢复。Volatile 和 Unknown 项没有该保证；若平台提供同步 SessionEnd 钩子，只记录当时可确认的未确认数量，不等待任务且不承诺完整日志。Force Quit 不承诺能写出最后日志。可见界面仍开放时，应用显示未保存提示。worker 的 `Reaped`/`Unreaped` 结果与业务操作状态分开记录。

完整配对 archive 的总长度上限为主库镜像上限、Outbox 镜像上限、manifest 上限和 archive header 上限之和。主库镜像复用 `MAX_EXPORT_BYTES`，即 `100000 × 1024 = 102400000` bytes。Outbox 镜像上限为 `4 MiB`，manifest 上限为 `1 KiB`，header 为 `32` bytes。总上限为 `106595360` bytes。Storage adapter 在 SQLite serialize 前按 `page_count × page_size` 检查镜像上限，并在 archive 构造、解码和 parts 构造入口检查总长度。超限时返回错误，不改变数据库。

S2-P1 产品存储适配已在 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md) 中绑定候选 SHA，并通过本地软件门禁。根工作区 storage 测试为 `126/126`，desktop 独立 workspace 测试为 `277/277`。独立研究仍只提供研究代码和合成数据证据。它使用 WAL/FULL，不验证产品实际使用的 DELETE/EXCLUSIVE 组合、`0700`/`0600`、文件配对或跨文件备份。P1 结果不证明 P2 Worker、P3 恢复、原生平台或正式发行已经验收。

- S2-P0（已批准，2026-12-24）：维护者确认以上默认值。该阶段完成设计批准，不代表产品实现或验收通过。研究代码保留独立 workspace，不接入产品。
- S2-P1（本地存储适配软件验收通过）：候选 SHA 为 `c513481640263dbf1a500725f86dbc8dd4afd855`。以合成 profile 验证 admission commit、主库锁定/缺失时独立 Outbox admission、配对不符时拒绝 apply、sidecar 自身失败、目录和文件权限、ACL、symlink、空间预算、事务中断、ACK 不确定和删除失败、重复 ID 冲突、迟到 revision、Unread tombstone、容量拒绝、迁移重开、归档恢复和范围隔离。`ReadingOutbox::open_for_profile` 只为 Outbox admission 打开现存 sidecar，不报告配对 Ready，也不允许主库应用操作。只有主库和 Outbox 配对键匹配时才可 apply。验收结果见 [S2-P1 存储适配验收记录](s2-p1-storage-adapter-acceptance-record.md)。代码只包含 Storage adapter 与测试，没有 P2 UI/worker 接入。
- S2-P2（本地软件验证通过）：Rune Worker 接入并复用现有 generation 和 mutation_id。测试启动 hydration+pending overlay、旧 ACK、窗口关闭/取消与 app quit、队列满、两个存储均不可写、退出期间入队未知状态和真实 join/await 终态。关闭/退出不伪报保存或回收。软件层测试与 Rune 离屏验收见 [S2-P2 Worker 验收记录](s2-p2-reading-worker-acceptance-record.md)。macOS 原生保存、Cmd+Q 和重开已复核。完整平台矩阵和实际 Force Quit 仍需独立验收。
- S2-P3（macOS 本地软件验收通过）：绑定真实候选 SHA、Rune revision、lock、合成数据，执行 L0 真实 storage/worker 和 L1 Rune 离屏跨进程正常退出、SIGKILL、路径阻塞、写入失败、确认丢失、幂等重放；重开核对所有已承诺接受的目标状态和 scope，记录 quick_check、raw logs、原始命令和退出/回收证据。主库不可用期间的持久承诺不得静默丢失；已有其它 S2 门禁仍全部适用。候选与证据见 [S2-P3 跨进程恢复记录](s2-p3-subprocess-acceptance-record.md)。真实原生和平台验收仍按独立条件执行。
- 平台后续（保持现有非阻塞边界）：L2 macOS 原生优先、Windows/Linux 及移动端实际关闭重开、真实硬件/断电/完整主机恢复、发布与性能预算。认证、加密、跨设备恢复属于另行批准能力；不把它们变成当前软件 S2 硬门槛。NOT_RUN。

回退：本 ADR 仅有设计文档与独立研究代码，可以整体 revert，不改变产品 schema 或数据。后续实现若在映射、恢复或队列边界失败，保留原库和所有已持久化 pending，不静默删除 sidecar。冻结候选，按配对和恢复要求修复。不得直接以旧 reader 读取未经批准迁移的新状态。
