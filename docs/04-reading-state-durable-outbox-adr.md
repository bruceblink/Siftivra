# ADR：阅读状态独立 Outbox 与跨进程恢复

状态：提案；S2-P0 初审未通过，待补充后复审。日期：2026-12-24。此文档不改变当前 S2 完成状态，不批准生产迁移或正式发布。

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

## 持久化契约

1. 现有默认无 SIFTIVRA_STORAGE_PATH 的 SessionOnly 不创建 sidecar，不承诺重启恢复。只有明确启用本地持久化的 profile 可以建立独立 plain SQLite Outbox；不隐式启用正式登录、加密或 Keychain。与 [本地数据加密 ADR](02-storage-encryption-adr.md)、[账户与会话 ADR](03-account-session-keychain-lifecycle-adr.md) 当前非目标一致。
2. 区分 Volatile（仅内存）、DurablyQueued（队列事务已提交）、Applied（主库事务已提交）、Acknowledged（确认匹配并清除）、Failed 与 Unknown。只有确认 durable admission 才可声明安全排队；不能把异步投递、UI 选中或超时当成提交。提交结果不确定时保留恢复线索并对账；不能无条件宣称写入未发生。
3. 持久 envelope 包含 schema_version、origin_id、store/profile pairing epoch、operation_id、revision、node/account/profile/article、目标状态及时间。持久 operation_id 用于幂等检测，单一逻辑写者范围内 revision 用于最新值顺序；mutation_id/generation 仍限当前会话/worker fencing，不作持久身份。版本分配与入队在同一事务。跨来源版本比较、跨设备同步不属于本提案。
4. 同一完整 scope 与 article 可以合并未应用的最新目标状态。保留现有 256 项有界待确认工作集，独立定义并验证持久 backlog 的项数、字节、单项长度和磁盘预算。新键超限显式拒绝、保留旧有效状态；已入队操作不静默丢弃。
5. 主库将 receipt 与 projection 在同一事务提交。重复 operation_id 且 payload 相同为幂等；内容不一致 fail-closed。较旧 revision 不覆盖较新投影；Unread 保留 tombstone 或版本水位。确认仅清除对应 operation_id/revision，不删除同键更新项。至少一次投递不等于 exactly-once delivery。receipt 与 tombstone 回收必须有安全水位及恢复证明。
6. 启动核验 Outbox 与主库配对、schema 和 scope；读取主库后叠加验证过的 pending；不得将旧 profile/endpoint 的记录改写为当前选择的范围。主库或 Outbox 独立丢失、替换、导入、清理或从旧快照恢复时不得默认继续重放；需要显式配对/序列恢复、对账和可见错误。冻结备份、恢复和删除语义前禁止生产迁移。
7. Outbox 的创建、文件权限、目录持久性、路径与 symlink 检查、损坏检测、清理以及日志脱敏是 adapter 责任。区别真实主库故障与 sidecar 自身故障。两个路径都不可写时，显示未保存并允许重试或明确放弃；禁止静默内存降级为已保存。账户、认证和加密未来另立批准范围。

## 后台任务生命周期

遵循 [后台任务生命周期工程规范 V1.0](background-task-lifecycle.md)。应用级 supervisor 拥有 admission、replay、取消信号、任务 ID 和句柄；窗口只拥有投影与订阅。后台执行有界 I/O 和 fsync，不阻塞 Rune UI。窗口关闭不自动丢弃已持久化意图；过期 generation 不更新 UI，但已提交副作用必须对账。

应用退出停止准入，失效窗口投影，等待正在 admission 的操作到安全边界，按已有退出预算提案有界等待并报告实际任务回收。已 durably queued 但未应用的操作允许下次启动恢复，不无限等待主库。仅内存记录或 Unknown 入队状态必须提示用户，记录显式放弃或超时。区分业务终态与 Reaped/Unreaped；SIGKILL、token drop 或 cancel 不等于回收或回滚成功。本 ADR 不要求替换 Runtime，不更改现有 2 秒候选预算，不将其当作实测 SLA。

## 实施顺序及验收门禁

以下是当前 S2 软件恢复缺口的候选子切片，不新增并行产品阶段；每片独立 PR、审查、CI 通过后变基合并。保持 [验收标准](acceptance-criteria.md) 和 [开发计划](development-plan.md) 当前软件优先、默认 SessionOnly、原生与发布边界。

### S2-P0 初审结论（2026-12-24）

当前不批准 S2-P0。方案选择和状态名称已经列出，但以下决策仍需补充。

1. 明确 SQLite journal、`synchronous` 设置和持久接纳的确认时点。说明事务提交或确认结果不明确时，客户端怎样用 `operation_id` 查询并恢复。
2. 明确 `origin_id` 和 store/profile pairing epoch 的创建、保存、轮换及恢复规则。定义主库或 Outbox 被复制、替换、导入、清理或单独丢失时的处理。
3. 选择单写者文件锁，或定义多写者版本分配和冲突处理。当前研究实验只覆盖单一逻辑写者。
4. 定义持久 backlog 的最大条数、总字节数、单项大小、同键合并范围和超限后的用户可见结果。现有 256 项内存限制不能作为持久 backlog 的容量结论。
5. 定义备份、导出、导入、恢复和清理是否包含 Outbox。说明旧备份恢复后怎样核验配对，并防止旧操作被错误重放。
6. 分别说明普通退出、`SessionEnd` 和 Force Quit 对 Volatile、DurablyQueued、Applied、Acknowledged、Failed、Unknown 状态的用户提示和后台任务回收结果。

独立研究的 `480/480` 场景和仓库研究回放的 `48/48` 场景只验证研究代码与合成数据。它们没有验证产品 Storage adapter、Rune worker、产品锁定依赖或产品运行时。研究结果不能替代 S2-P1 产品测试。

现有 `541d584` 只在普通交互退出时等待已启用 SQLite 的待确认阅读操作。它不保证系统会话结束或强制结束时保留操作，也没有证明所有后台任务已经回收。

- S2-P0（待复审）：补齐以上决策并由维护者审查。研究代码保留独立 workspace，不接入产品。产品实现保持 NOT_RUN。
- S2-P1：独立 Rust 存储 adapter 与真实 Siftivra Storage 集成，以合成 profile 验证 admission commit、主库锁/路径错误与 sidecar 自身失败、事务中断、ACK 丢失/删除失败、重复 ID 冲突、迟到版本、Unread tombstone、容量拒绝、迁移重开、磁盘满、恢复配对和范围隔离。真实产品依赖与 lock 固定；不得借研究 crate 通过代替产品测试。NOT_RUN。
- S2-P2：Rune Worker 接入并复用现有 generation 和 mutation_id。测试启动 hydration+pending overlay、旧 ACK、窗口关闭/取消与 app quit、队列满、两个存储均不可写、退出期间入队未知状态和真实 join/await 终态。关闭/退出不伪报保存或回收；软件层测试与现有 headless 适用用例分开记录。NOT_RUN。
- S2-P3：绑定真实候选 SHA、Rune revision、lock、合成数据，执行 L0 真实 storage/worker 和 L1 Rune 离屏跨进程正常退出、SIGKILL、路径阻塞、写入失败、确认丢失、幂等重放；重开核对所有已承诺接受的目标状态和 scope，记录 quick_check、raw logs、原始命令和退出/回收证据。主库不可用期间的持久承诺不得静默丢失；已有其它 S2 门禁仍全部适用。NOT_RUN。
- 平台后续（保持现有非阻塞边界）：L2 macOS 原生优先、Windows/Linux 及移动端实际关闭重开、真实硬件/断电/完整主机恢复、发布与性能预算。认证、加密、跨设备恢复属于另行批准能力；不把它们变成当前软件 S2 硬门槛。NOT_RUN。

回退：本 PR 仅有文档与独立研究代码，可以整体 revert，不改变产品 schema 或数据。后续实现若在映射、恢复或队列边界失败，保留原库和所有已持久化 pending，不静默删除 sidecar；冻结候选，按配对和恢复契约修复。不得直接以旧 reader 读取未经批准迁移的新状态。
