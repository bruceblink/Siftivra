# S2-P1a：独立阅读状态 Outbox 准入切片

基线：PR #9 已 Rebase Merge，main 为 `d83c109cd91cdc18ebe26a54f65c34c7170d9409`。遵循 [阅读状态 Outbox ADR](04-reading-state-durable-outbox-adr.md) 与 [后台任务生命周期规范](background-task-lifecycle.md)。本切片只实现产品 Storage crate 的可独立测试准入组件；未启用桌面 sidecar，不修改目标库 schema 或现有读取/写入行为。

## 已实现范围

- `ReadingOutbox::create` 显式独占创建，`open` 不隐式新建、不覆盖现有文件。使用当前产品 rusqlite 0.44.0 和现有锁文件；独立 plain SQLite 数据库，不开启 SQLCipher。
- `OutboxIdentity` 绑定调用方提供的 origin、epoch、account、profile；相同文章在不同节点独立；不同账户/profile 的请求和错配重开拒绝。调用方必须从可信目标配对元数据提供 identity，不能从 sidecar 自证身份。
- `ReadingIntent` 是不可变 envelope，格式版本为 1；(origin, epoch, revision) 组成 operation identity。持久序列与最新目标状态在一个 IMMEDIATE 事务内提交。墙钟仅作为业务字段，不用于排序。
- 256 个不同待确认键，512 KiB 逻辑 payload 预算（UTF-8 字节、每项固定开销及身份字段）；单项复用现有 StorageScope/ArticleKey 校验。现有键允许替换；新键超过预算拒绝。4096 页、4096 字节页的主文件上限为 16 MiB；DELETE journal 避免保留无界 WAL；不等于文件系统总配额。FULL 同步；250ms SQLite busy timeout 是候选锁等待预算，不是硬 I/O 截止。
- `pending` 有界且在同一读事务内校验；保留 Unread tombstone 意图。确认按完整 envelope 匹配，不清理更高 revision。commit 返回错误区分为 CommitUnknown，禁止将不确定提交当作未保存或已失败。精确删除方法仅供后续已验证目标 receipt 的调用者使用；当前无生产调用路径。
- 文件创建 Unix 0600、目录同步；拒绝直接路径 symlink 及 symlink sidecar，拒绝新建时存在孤立 journal。可信 app-owned profile 目录是前提；不声称能抵抗恶意目录竞态。Windows 文件权限、目录持久性和平台退出仍待验收。
- 只使用独立合成临时库。保留默认 SessionOnly、显式 plain SQLite、LatestNews 契约、当前 UI 和既有门禁。

## 验收与后续

本切片没有新增 worker、UI 订阅或后台任务。后续 P1b 必须先设计真实主库配对身份、迁移/备份导入/恢复规则及 durable receipt + projection 事务；禁止生产重放直到证明旧序列、冲突、ACK 丢失、Unread 版本水位及数据库配对。P1c 再完成真实存储故障矩阵与回收预算，包括磁盘满、COMMIT 结果不确定和损坏。随后按 ADR 推进 P2/P3。

证据级别：L0 产品 Storage crate 单元与进程级测试；非完整 S2、非 Rune L1 或原生 L2 验收。SIGKILL 只代表终止进程，不等同于掉电。跨进程/并发写者正式锁、主库配对、真正 receipt、生产恢复、原生和发布门槛未实现，不绕过。

复跑命令：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p siftivra-storage --locked outbox_tests -- --test-threads=1
cargo test --workspace --locked -- --test-threads=1
```

### 本地证据（2026-12-24）

Linux x86_64，Rust 1.100.1，固定主线 Cargo.lock。首轮定向测试为 10/10（9 个场景和一个 subprocess helper；实际 child 被 SIGKILL 后校验退出码及重开结果），随后补充孤立 journal 创建拒绝与 schema 版本 accessor；最终源码的根工作区 fmt 与 strict Clippy 已通过，根工作区串行测试已启动，结果等待独立确认。不能将首轮定向测试作为后续修改的最终验收。远程 CI 与真实 Rune 平台检查仍待执行。
