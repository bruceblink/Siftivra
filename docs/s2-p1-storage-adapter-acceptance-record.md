# S2-P1 存储适配验收记录

## 验收范围

- 候选提交：`c513481640263dbf1a500725f86dbc8dd4afd855`
- 阶段结果：S2-P1 本地存储适配软件验收通过
- 总体状态：S2 尚未通过，S2-P2 尚未开始
- 样本：隔离临时目录中的合成 profile、合成文章键和合成阅读操作
- 真实服务：未请求 LatestNews，未读取真实账户或生产数据

本记录中的 Outbox 指本地待处理队列。sidecar 指独立 Outbox 数据库文件。ACK 指按 operation ID 和 revision 确认后清除同一操作。本文只验收 Rust Storage 与独立 Outbox 的本地软件行为，不代表 Rune Worker、UI 或平台原生验收通过。

设计边界见 [阅读状态独立 Outbox 与跨进程恢复 ADR](04-reading-state-durable-outbox-adr.md)。

## 环境与固定输入

| 项目 | 值 |
| --- | --- |
| 提交 | `c513481640263dbf1a500725f86dbc8dd4afd855` |
| 操作系统 | macOS `27.2.1`，BuildVersion `26B131` |
| 内核 | Darwin `27.2.0` |
| 架构 | ARM64，`aarch64-apple-darwin` |
| Rust | `1.100.1`，commit `20ddd0171` |
| 根锁文件 | `Cargo.lock` SHA-256 `bcbe98fc75a9ce629e86108af250fe2d061bce2b6d28f4eba74e4eca0b4d8197` |
| Desktop 锁文件 | `apps/desktop/Cargo.lock` SHA-256 `fa0660e42a41106d95e3f820ce6b5a002b64fa09c40a2666b0830366f77aed47` |

每个测试使用临时目录和合成 SQLite 数据。测试不连接 LatestNews。测试不使用真实账户、Cookie 或 token。

## 构建与测试结果

根工作区的格式、检查、严格 Clippy、构建和串行测试均通过。

```text
cargo fmt --all -- --check                                  PASS
cargo check --workspace --all-targets --locked              PASS
cargo clippy --workspace --all-targets --locked -- -D warnings  PASS
cargo build --workspace --locked                            PASS
cargo test --workspace --locked -- --test-threads=1         PASS
```

Storage 包测试为 `126/126` 通过。

```text
cargo test -p siftivra-storage --locked -- --test-threads=1
126 passed, 0 failed
```

Desktop 使用独立的 `apps/desktop/Cargo.lock`。Desktop 的格式、检查、严格 Clippy、构建和串行测试均通过。

```text
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check  PASS
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked  PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings  PASS
cargo build --manifest-path apps/desktop/Cargo.toml --locked  PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1  PASS
277 passed, 0 failed
```

根工作区串行测试日志中的 `siftivra-storage` 套件为 `126/126`。Desktop 套件为 `277/277`。本次本机原始日志暂存于 `/tmp/siftivra-s2p1-acceptance-JmHfLb`。根工作区测试日志 SHA-256 为 `29a202d2346cacb051e6f8342f61b31b1b9df96d34cc3728c207276fe5a8de9c`。Desktop 测试日志 SHA-256 为 `88d8cdb25536782a961a21607769bc4ffb4dae8697158517cd1f93d535770912`。

## 验收内容

| 范围 | 实测结果 |
| --- | --- |
| 持久接纳 | Outbox 使用独立 SQLite。只有 `COMMIT` 成功才报告 `DurablyQueued`。单键 revision 在事务内分配，同键 pending 可合并。 |
| Unknown 与重试 | 入队或 ACK 提交结果不明确时保留原 operation ID、envelope 和 revision。新 admission 在 Unknown 未解决时被拒绝。原操作经回读后重试。成功解决后清除当前会话 UUID。连续 Unknown 测试确认旧 UUID 不累积。 |
| 主库应用 | 主库事务同时保存 reading state、revision、Unread tombstone 和 receipt。主库锁冲突时返回可见错误，reading state 与 receipt 不变，Outbox pending 保留。主库 commit Unknown 后，原操作重放成功。 |
| ACK | ACK 只删除匹配 operation ID、revision 和 envelope 的 pending。ACK commit Unknown 返回显式状态，并可按原 operation 读取结果。DELETE 语句错误保留原 SQLite 错误，pending 不变。 |
| 配对与启动核验 | 主库和 Outbox 使用 `(origin_id, pairing_epoch)`。启动检查 pending 与 revision 的键、revision、operation ID 和 envelope 一致。revision envelope 必须与列和配对身份一致。已 ACK revision 不得存在 pending。损坏 sidecar 被拒绝，主库和 sidecar 字节不变。 |
| 独立 Outbox 打开 | `ReadingOutbox::open_for_profile` 只打开现存 sidecar，不打开主库，也不报告配对 Ready。在主库锁定或缺失时可持久接纳。主库缺失时完整配对打开返回错误。配对未与主库核验或配对键不一致时，主库应用操作返回错误。拒绝后 pending 保留，sidecar 字节只包含本次 admission 的变更。 |
| 容量与空间 | 最多 `256` 个不同阅读键。单个 envelope 不超过 `4 KiB`，pending payload 不超过 `1 MiB`。Outbox 主文件不超过 `4 MiB`，主文件与 rollback journal 合计不超过 `8 MiB`。边界超限会被拒绝。 |
| 路径与权限 | 测试拒绝 profile 目录权限不符、文件权限不符、symlink 和其他用户或组 ACL grant。新 Outbox 文件模式为 `0600`。现存目录不会自动 chmod 或创建。 |
| 配对备份与恢复 | 备份核对 manifest、配对键和 SHA-256。恢复前对 staged main 与 Outbox 执行 `quick_check`。错配和摘要错误会在目标文件变更前拒绝。旧 sidecar 会保留原字节并被隔离。中断恢复后可重试。 |
| 迁移与清理 | 主库 v3 receipt schema 迁移到 v4，保留当前有效 receipt。重复应用同一阅读键后只保留当前应用 revision 的一条 receipt。旧 revision 返回 `Superseded`，不改写当前状态。clear-all 同时清理 reading state、revision、receipt 和 Outbox 记录，并推进 pairing epoch。 |
| 范围隔离 | 相同文章键在不同 node、account 和 profile 下保持独立 revision、pending 和应用结果。 |

完整配对归档设有有限大小上限。主库镜像复用 `MAX_EXPORT_BYTES`，即 `100000 × 1024 = 102400000` bytes。Outbox 镜像上限为 `4 MiB`。Manifest 上限为 `1 KiB`，archive header 为 `32` bytes。归档总上限为 `106595360` bytes。序列化前通过 SQLite `page_count × page_size` 预检。超限时拒绝导出，不改变数据库内容。

## 未验收范围与剩余风险

- S2-P2 Rune Worker 和 UI 接入尚未开始。
- S2-P3 离屏恢复与完整产品验收尚未执行。
- 未执行真实 LatestNews 请求。
- 未执行 Windows 或 Linux 编译和测试。
- 未执行 macOS 原生窗口、VoiceOver、IME、Retina、安装、升级或发布验收。
- 主库锁和缺失路径有合成回归。独立损坏主库的 admission 行为未另设单独用例。
- 两个文件位于同一设备。设备损坏、断电、内核崩溃和完整主机恢复不在本记录范围内。

因此，S2-P1 本地存储适配软件验收通过。S2 整体仍未通过。后续进入 P2 前，仍须按开发计划完成 worker、界面状态更新、取消和退出生命周期工作。
