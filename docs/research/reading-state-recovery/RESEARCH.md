# Siftivra 阅读状态持久化与跨进程故障恢复研究报告

2026-12-24。独立实验，不修改远程仓库，不访问真实用户数据库。

## 1. 研究问题与证据基准

固定代码提交 d7834bc12c966d571e9308bb6575b754154139ab：
https://github.com/bruceblink/Siftivra/commit/d7834bc12c966d571e9308bb6575b754154139ab

通过 GitHub 读取 main 的 S2 验收记录：
https://github.com/bruceblink/Siftivra/blob/main/docs/s2-acceptance-record.md
读取时 Git blob 为 d372bb0b1fa1d34be04d142dac431616c8965c07；相关章节为“2026-12-24 SourceBatch 精确计数与阅读状态重试”。该章节记载候选阅读重试的原生测试、Retry 后与重开后的数据一致性及 quick_check=ok，同时明确存储不可用期间退出不在验收范围。固定代码提交处的该文档 blob 为 c05662c4b424d51f267bc82ef0320e032ce9f159，并非用于引用上述后续验收章节的版本。不要将记录中 230/230 桌面测试和 11/11 worker 测试当作本实验的测试结果。

固定源码证据：
- apps/desktop/src/state.rs（blob 48e9150703ff359afc15f401390b1b2512118887）第92、114、175–176、237–238行：256项上限、PendingReadingUpdate、BTreeMap、进程内编号从1开始。
- apps/desktop/src/state/reading_scope.rs（blob bb243002618a2c7efd6708b2f9a466fc3f4dfbee）第11、23、65–86、93–119行：本地/端点范围构造使用 local/default；在配置持久化时接受状态，限制不同范围与文章组合数量，保存尚未确认的最新操作。非持久化模式有意不记录待确认项。
- apps/desktop/src/persistence_session.rs（blob 16737ae77e5311de3f3bed1f51be44d66d534583）第60、82、99–102、137–168、279–282行：generation 过滤、hydration 不覆盖 pending、匹配 mutation_id 确认、按 generation 再入队、滚动持久化会话。
- apps/desktop/src/reading_persistence_worker.rs（blob 6747eba2d98c2caea03fb21bfeeeaeb023695c6b）第193–215行：调用 set_for_scope 成功才发送 WriteApplied；失败返回 WriteFailed 并终止 Worker。

以上源码仅做只读核查，实验没有链接或运行原项目。Siftivra 的 pending 内存映射可在同一进程的 Worker 切换中保留，但进程退出即消失；mutation_id 和 generation 本身不提供跨进程持久化。现有范围结构具备节点、账户、profile 字段，但固定 desktop 构造使用 local/default，不足以声明真实多账户身份鉴权已实现。

## 2. 假设与实验设计

五个实验模式，四类思路：
1. memory：近似进程内最新值映射。
2. warn：memory 加正常退出拦截。
3. outbox：独立 SQLite Outbox；主库和 Outbox 分开提交。
4. same：主库与 Outbox 同一个 SQLite 文件；作为故障域对照，仍分开执行投递和确认。
5. log：独立追加日志，含 SET/ACK 记录、FNV-1a 校验和与文件 sync_all。

Rust 负责队列、SQL 事务、确认及恢复。Python 仅作为编排器、独立 SQLite 读者和锁持有者。在每个案例建立新目录，禁止初始化既有目录。SQLite journal_mode=WAL，Rust 连接 synchronous=FULL，busy_timeout=0（确保锁故障确定发生；并非生产重试参数）。Python 连接持有真实 BEGIN IMMEDIATE 写锁。在阻塞路径案例中，将实验主库暂移并在其路径建立目录。恢复后复原原库。故障点采用 stdout/stdin 握手，SIGKILL 由父进程发出并检查退出码；所有 fixture 自动清理。

Rust 原型的 Outbox 以 (node,account,profile,article) 为主键，记录最新未确认值；持久化单调序列在同一入队事务内分配。目标库在同一个事务内插入 receipt 并更新 reading，只有较新版本才能覆盖 projection；Unread 用 tombstone 保存版本。ACK 精确删除当前 seq。重复相同 envelope 无操作；相同 seq、不同 payload 报错。序列空间假设单一来源、单写者和数据库配对不变；生产版本需绑定独立 origin/epoch。

## 3. 实际运行证据

执行环境 Linux 6.18.64 x86_64，Rust 1.100.1（20ddd01716a87c0fcf06ae4752d85a4abc15bcdf）、Cargo 1.100.1、rusqlite 0.32.1、Rust bundled SQLite 3.46.0、Python SQLite 3.55.0。双 SQLite 版本分别承担应用与独立观察/锁角色。

最终完整矩阵 48/48；最终源码重复运行 10 轮，480/480 场景通过。这里 PASS 表示实验期望成立：包含预期丢失、预期拒绝和预期检测损坏，不代表所有策略都实现了恢复。未作概率性寿命或性能估算。

cargo fmt --all -- --check、cargo clippy --locked --all-targets -- -D warnings、cargo build --locked 全部通过。最初环境没有 Rust，安装 stable minimal 后首次格式检查因未装 rustfmt 失败；补装后最终格式检查通过。独立实验源和 lockfile 随证据包交付。运行二进制 SHA-256 为 1c82f87dbc7e02054823b3e202b012a4498caad55881a3a033a2edbda6dee5c4。

### 3.1 正常退出

五种模式在主库健康、flush 完成并确认后，新进程均恢复 Saved，receipt=1。正常退出可以利用有界 drain，但目标库不可用时 drain 不能作为持久化承诺。

### 3.2 写入失败期间退出或 SIGKILL

主库持有真实写锁时：
- memory：VOLATILE 1，flush 返回 database is locked；正常退出和 SIGKILL 后均恢复0项。
- warn：正常 exit 返回 UNSAVED 1，继续等待或显式 discard；测试显式 discard 后恢复0项；SIGKILL 后恢复0项。
- outbox：DURABLE 1，主库写失败但队列保留；正常退出和 SIGKILL 后均恢复1项。
- same：入队本身因 database is locked 被拒绝；恢复0项，不存在被承诺持久化后丢失的记录。
- log：同步写入成功，主库写失败但日志保留；正常退出和 SIGKILL 后均恢复1项。

目录阻塞主库路径后的 SIGKILL 对照结果一致：outbox/log 恢复1项，memory/warn 恢复0项，same 拒绝新的持久化操作。memory/warn/outbox/log 同进程释放写锁后重试均成功。

### 3.3 主库事务中断

在已执行 INSERT、未提交 COMMIT 的屏障处，对每种模式执行 SIGKILL。独立读取在终止前后均看到0 receipt、0 projection。重启时独立 Outbox、同库 Outbox、追加日志 replay=1，最终 receipt=1；两种内存方式 replay=0，最终 receipt=0。

### 3.4 ACK 丢失与实际 ACK 写失败

在 COMMIT 完成、队列删除前执行 SIGKILL；独立读取在终止前后都看到1 receipt、1 projection。内存策略重启没有 envelope；已提交结果保持。三种持久队列都重新提交相同 envelope，最终 receipt 仍为1，队列清空。不是“仅投递一次”，而是至少一次投递、单来源下幂等效果。
额外案例：主库提交后独立锁住 Outbox，释放 ACK 屏障，DELETE 返回 database is locked。重启后 pending=1，重放结束仍为1 receipt，证明真实确认写入失败可以恢复。

### 3.5 顺序、账户隔离、容量

三种持久队列均通过：Save→Unread 更新后注入旧 ACK(seq=1)，新操作(seq=2)未被删除；相同文章在不同 node/account/profile 独立存储；重启分配 seq=6 而不是重置为1。独立 Outbox 额外验证旧已应用 envelope 重放不改变 Unread；同 seq 不同 payload 拒绝并保留 pending；旧从未应用过的 seq=1 在 seq=2 后首次抵达，receipt 新增但 projection 仍维持 Unread。此为真实 SQL 逻辑范围隔离，不等于真实登录、授权或密钥隔离。

五种模式均验证256不同键上限；第257个新键被拒绝；已存在键可替换成最新状态；重启后持久方式恢复256项、内存方式恢复0项。

### 3.6 独立恢复存储自身故障

Outbox 自身被写锁阻塞时，入队被拒绝。追加日志路径被目录替换时，写入前读取失败，同样拒绝接受新项。恢复存储后操作可成功。这里测试的是锁/路径拒绝，不是 ENOSPC 或 fsync 后不确定错误。追加日志尾部人为注入不完整记录时，校验检测并拒绝所有后续写入/回放；此前完整前缀仍保留，但未自动恢复。不能宣称日志已经具备自动损坏修复能力。

## 4. 架构比较与决策

内存队列：实现最简单、延迟低，适合暂态优化。无法保证接受后崩溃恢复。
独立 SQLite Outbox：推荐。使用事务、唯一约束和恢复查询，能隔离主库逻辑写锁和路径故障。增加异库提交边界；必须具备幂等重放。两个文件如果位于同一磁盘，不会自动隔离磁盘损坏、容量耗尽或文件系统只读。
同库 SQLite Outbox：主库健康时可直接在一个事务内更新投影并清理队列，复杂性较低；本实验刻意分为独立投递/ACK两阶段作为比较。主库不能写时，无法接受新的可持久化请求。
追加日志：可在主库不可用时接受操作，顺序明确；生产必须实现 framing、CRC、长度上限、目录 fsync、撕裂尾部修复、压缩替换原子性、读写并发约束、版本演进、空间上限及恢复演练。最小原型不推荐直接进入生产。
未保存提示：所有存储路径都不可写时的必要安全网，不是持久化本身。

## 5. 建议的 Siftivra 生命周期与持久化契约

- 明确区分 Volatile、DurablyQueued、Applied、Acknowledged、Failed/Unknown。用户操作不等于持久化确认。
- Rune UI 只负责意图提交与状态展示；独立 Rust 持久化组件负责 admission/Outbox/replay。不要在 UI 线程同步 fsync。快速乐观展示必须附未保存状态，直到 sidecar commit 被确认。
- Outbox 与主库同一逻辑 profile，独立路径；持久化 envelope 包含 schema_version、origin_id（持久化实例标识）、epoch/配对标识、operation_id、revision、node/account/profile/article、目标状态与时间。operation_id 用于重复检测，revision 用于顺序；不用墙钟或 worker generation 当作持久版本。主库恢复、重建、导入或 sidecar 丢失可能导致回滚或 ABA，要求显式配对检查与迁移/恢复策略，不静默重置序列。
- UI 保留 mutation_id/generation 作为会话相关编号与过期回调防护；跨进程使用持久标识。ACK 只能清除对应 operation_id/revision，旧 ACK 不得清除新操作。
- admission 事务分配序列且 upsert 最新值；有明确上限、字节预算、无空间时拒绝/背压；256 项暂作为待确认工作集上限，不必等于 durable backlog 上限。原型将二者设置为同一个上限便于对照。
- hydration 先读取主库，再叠加同一 scope 的持久 pending 状态，防止重启闪回；重放目标 scope 必须来自已验证 profile，不用当前 UI 选择重写 envelope。账户切换/删除时按显式策略暂停旧 scope 或安全清理；不能借其他账户身份写入。
- 目标事务原子写 receipt + projection；版本较旧的操作最多登记 receipt，不改变 projection。Unread tombstone 或版本水位须保留，直到安全回收条件成立。不能根据时钟或固定 TTL 随意清理 receipt；先有重放水位和恢复边界证明。
- 退出时停止 admission，等待在途 admission 的结果（有界）；已进入 durable queue 的操作可后台重放或下次启动恢复，无需等待主库无限期恢复；无法确认 admission 时标记 Unknown 并提示重试，不把 I/O 错误一概视为未写入。
- 只有内存中尚未持久化的操作时，阻止无提示的正常退出，提供等待、重试或明确放弃选项；强制终止无法保证这部分恢复。
- 明确提示“已在本地安全排队（等待应用）”“未保存（本地存储不可用）”“已保存”。区分 main unavailable、outbox unavailable、pending backlog、ACK failure 和未知提交状态。敏感标识与日志遵循 profile 数据保护策略。

## 6. 生产验收计划（未执行）

P0：冻结语义和数据格式，定义单写者、备份/恢复、账号范围与配对规则；关闭现有 S2 缺口的具体门禁。
P1：新增独立 Rust Outbox 模块与真实 Siftivra storage adapter，使用事务与 durable ID，验证版本 tombstone、故障注入、同键合并、256项限制、持久序列恢复。
P2：接入 Rune 持久化 Worker，保留 generation fence 和旧 ACK 保护；在 hydration 阶段叠加待确认项，异步 admission，明确提示和退出协议。
P3：使用固定 Siftivra 候选 SHA，在独立临时 profile 对真实程序进行离屏跨进程实验。包括 SIGKILL、数据库路径占用、锁与确认丢失，不以原型替代。
P4：macOS 原生关闭与重启，随后在 Windows/Linux 和移动端生命周期分别验证；操作系统/文件系统断电模拟、磁盘满、错误注入、备份恢复、加密数据库和实际账户鉴权属于独立验收。
P5：度量操作延迟、存储开销、队列积压、启动恢复和长时间断网；定稿清理策略。不满足任何关键持久化保证则不把 S2 标为完全通过。

## 7. 证据等级与局限

当前只完成 Linux 的独立 Rust/SQLite 进程级实验。未执行 Siftivra 应用二进制、Rune 离屏、原生窗口、移动端、真实用户数据库操作，也未修改远程仓库。实验使用单逻辑写者和单来源编号，未覆盖并发写者、主库跨设备同步、认证授权、log compaction、磁盘耗尽、断电或底层 I/O 故障。SIGKILL 会终止进程，但并不等同于掉电。原型的 SQLite receipt 未设清理策略，日志损坏拒绝回放而非自动修复，追加日志未加密；不能直接投入生产。

最终建议：以独立 Outbox 为核心，内存映射作为调度缓存，状态提示作为最后安全网。把“已接受”与“已持久化”作为产品和工程双重契约，不用进程内成功推断跨进程恢复。
