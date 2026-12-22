# plain SQLite 磁盘故障与进程中断组合验收

## 范围

本记录验证同一 plain SQLite 数据库在同一隔离 APFS 镜像中先发生 `SQLITE_FULL`，再在事务写入期间发生 `SIGKILL` 时，已提交数据是否保留，未提交行是否不发布。该记录不覆盖内核崩溃、断电、跨版本迁移、跨设备恢复或完整主机恢复。

## 环境与版本

- 仓库提交：`1baa16695d97db137391a2784fada9ac3d764493`
- 系统：macOS `27.2.0`，`arm64`，`aarch64-apple-darwin`
- Rust：`1.100.1`（仓库 `rust-toolchain.toml`）
- 临时镜像：`64 MiB` APFS，卷名 `SiftivraFaultCombo`
- 数据库：镜像内的 plain SQLite `database.sqlite`，使用 WAL
- 临时 harness：`/tmp/siftivra-fault-combo`，只引用仓库 `crates/siftivra-storage`

## 命令与结果

先构建临时 harness：

```sh
cargo build --manifest-path /tmp/siftivra-fault-combo/Cargo.toml --offline
```

随后由 harness 创建并挂载 APFS 镜像，执行：

```sh
cargo run --manifest-path /tmp/siftivra-fault-combo/Cargo.toml --offline -- \
  parent /Volumes/SiftivraFaultCombo/database.sqlite /Volumes/SiftivraFaultCombo
```

关键输出：

```text
DISK_FULL_ATTEMPT=25 ERROR=... ErrorCode::DiskFull ...
REFILL_STOP error=No space left on device (os error 28)
CHILD_DISK_FULL_MARKER=... ErrorCode::DiskFull ...
CHILD_EXIT=signal: 9 (SIGKILL)
RESULT=PASS disk_full_attempt=25 baseline_preserved=true combo_row_absent=true
```

场景步骤如下：

1. 写入 `baseline` cache 和 `article-before=Read` reading 状态。
2. 写入 `48 MiB` filler，并循环写入 `512 KiB` cache 行；第 `25` 次写入返回 `ErrorCode::DiskFull`。
3. 删除 filler，关闭并重开数据库，确认 baseline 数据仍存在。
4. 启动子进程，在 `BEGIN IMMEDIATE` 事务中等待；父进程再次填满镜像。
5. 子进程尝试写入 `8 MiB` 的 `sigkill-combo` 行，收到 `ErrorCode::DiskFull` 后保持进程存活；父进程发送 `SIGKILL`。
6. 删除第二个 filler，重开数据库，确认 baseline cache/reading 保留，`sigkill-combo` 行不存在。

状态：**通过**。这是同一镜像和同一数据库的顺序组合证据。它证明磁盘写满后的 plain SQLite 重开和写入事务被 `SIGKILL` 中断后的未提交行清理边界；它不证明操作系统内核崩溃、断电或完整主机故障恢复。

## 现有确定性回归复核

以下测试在同一提交、同一工具链下通过：

```sh
cargo test -p siftivra-storage --locked recovery_tests::interrupted_write_transaction_rolls_back_and_reopens_cleanly -- --nocapture --test-threads=1
cargo test -p siftivra-storage --locked recovery_tests::sqlite_full_write_failure_preserves_previous_data_after_reopen -- --nocapture --test-threads=1
cargo test -p siftivra-storage --locked sigkill_recovery_tests::sigkill_process_does_not_publish_partial_transaction -- --nocapture --test-threads=1
```

结果分别为 `1 passed; 0 failed`。一次错误的多过滤器 Cargo 命令只返回参数用法，没有执行测试；随后已按单过滤器重跑，未将该错误命令计为验证结果。

## 清理与限制

- harness、APFS 镜像和 filler 均在脚本结束时删除；`hdiutil detach -force` 返回 `0`。
- 挂载点不再出现在 `mount` 和 `diskutil list` 输出中，未发现 harness 残留进程。
- 未修改运行时代码、Cargo.lock、生产数据或系统磁盘。
- 未执行内核 panic、断电、跨版本迁移、跨设备 recovery 和完整主机恢复；这些项目仍不是本记录的通过项。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
