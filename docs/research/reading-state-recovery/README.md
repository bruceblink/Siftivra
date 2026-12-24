# Siftivra 独立阅读状态恢复实验

2026-12-24。独立研究程序，不是 Siftivra 的补丁。仅使用合成状态与临时 SQLite 数据库。

## 复现

需要 Linux 或 macOS（POSIX，用于 SIGKILL、select 和目录同步）、Rust stable、Cargo、C 编译器、Python 3（含 sqlite3）。实际验收平台为 Linux x86_64；macOS 未运行。首次构建需访问 crates.io 或已有依赖缓存。rusqlite 0.32.1 使用 bundled SQLite，Cargo.lock 固定依赖。

```sh
cargo build --locked
python3 -u verify.py
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
sha256sum -c SHA256SUMS
```

最后一个命令校验归档原始输入和证据（不校验重新编译的二进制）。macOS 可用 shasum -a 256 -c SHA256SUMS。不要使用 python -O（测试使用 assert）。

重复验收：

```sh
for i in $(seq 1 10); do python3 -u verify.py || exit 1; done
```

verify.py 创建随机临时目录，分别初始化每个案例的数据库；结束时删除这些文件。实际杀死的是测试程序自身的子进程，不触及其他进程。测试在 Linux 通过进程退出码验证 SIGKILL。子进程使用标准输入输出事件作为故障点屏障，读取超时 10 秒；不通过 sleep 猜测时序。Python 负责锁和验证；持久化、重放、确认逻辑均由 Rust 执行。

## 协议

CLI: `siftivra-recovery-lab init|run DIRECTORY memory|warn|outbox|same|log`。init 拒绝既有目录；run 要求实验标记 LAB_ONLY。请仅通过 verify.py 使用，不可指向真实用户数据库。不支持并发进程操作同一个队列目录。

- `memory`：内存映射，关闭时允许丢弃；近似当前待确认模型，不是上游源码。
- `warn`：内存映射，显式 exit 在未确认时返回 UNSAVED；discard 明确放弃。EOF、SIGKILL 不受此策略保护。
- `outbox`：独立 SQLite 文件，提交后报告 DURABLE。
- `same`：主数据库与队列同库，其他逻辑与 outbox 一致。
- `log`：单写者追加日志；记录 FNV-1a 校验和，同步文件；创建时同步目录。不实现自动尾部修复或压缩。

命令：set NODE ACCOUNT PROFILE ARTICLE STATUS；pending；flush normal|precommit|ackloss；exit；discard（仅内存方式）；ack SEQ（测试专用注入）。precommit 在未提交事务中暂停；ackloss 在事务提交但队列未确认时暂停。continue 为屏障释放命令。未确认的内存记录不具有跨进程保证。

## 证据

evidence/test-results.txt：最终 48 个案例；evidence/repeats/run-01.txt 至 run-10.txt：十轮完整日志；evidence/repeat-summary.txt：汇总；evidence/quality.txt：工具链、格式、严格 Clippy、锁定构建；evidence/binary-sha256.txt：运行二进制摘要（未打包二进制）。
evidence/first-run.txt 与 format.txt 保留前期运行和首次未安装 rustfmt 的诊断。随后已安装 rustfmt、clippy 并通过最终门禁。

## 限制

实验假定单逻辑写者、单来源编号空间，主库与 sidecar 配对不变。内存模式故意在重启时重新从 1 分配编号；它不是一个支持跨进程操作编号的生产方案。SQL 表和日志格式是最小原型，不是 Siftivra schema。receipt 表没有回收，Unread 使用 tombstone，日志不压缩，未加密。不包含 Rune、实际桌面关闭窗口、多进程调度、真实账户授权、磁盘断电、ENOSPC、SQLite 注入式 I/O 错误或真实数据库迁移验收。

## 仓库集成说明（2026-12-24）

本目录是独立 Cargo workspace，不加入根工作区或产品构建图。仓库收录时仅补充 manifest 的许可证、publish=false、工具链最低版本与独立 workspace；原实验实现、验证脚本和锁文件保持不变。原始十轮记录、原始运行二进制摘要与原实验清单保留在 evidence；原清单用于历史比对（因此其中 Cargo.toml、README.md 与当前版本不同），本目录 SHA256SUMS 校验当前归档。repository-replay.txt 单独记录仓库集成后的真实复跑。与生产方案不同，实验使用 rusqlite 0.32.1 bundled SQLite；不替换主线依赖，不发布二进制。生产方案与当前默认 SessionOnly、显式 SIFTIVRA_STORAGE_PATH、plain SQLite 及后台任务生命周期规范对齐，以 [ADR](../../04-reading-state-durable-outbox-adr.md) 为准。
