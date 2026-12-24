# S2-P3 跨进程恢复验收记录

## 候选与环境

| 项目 | 值 |
| --- | --- |
| 产品代码提交 | `680a6784d875506b7a0458db6567eedcebbe101c` |
| 测试提交 | `5dbe407b7b8a2e37f6e6c191d9462c6e5fbaab89` |
| Rune revision | `32ca207562f0f043d00773373f914f389ac7dc34` |
| 环境 | macOS 27.2.1，BuildVersion 26B131，ARM64，Rust 1.100.1 |
| 根 Cargo.lock SHA-256 | `bcbe98fc75a9ce629e86108af250fe2d061bce2b6d28f4eba74e4eca0b4d8197` |
| Desktop Cargo.lock SHA-256 | `fa0660e42a41106d95e3f820ce6b5a002b64fa09c40a2666b0830366f77aed47` |

本次 S2-P3 的 macOS 本地软件范围已通过。S2 整体状态仍需按完整验收条件裁决。

## 测试范围

`s2p3_subprocess_tests` 使用独立的合成临时目录和产品数据库。父进程只结束自己启动且已到达检查点的子进程。检查点通过标准输出通知，子进程等待标准输入。父进程保留并回收读取线程，普通子进程的标准输出重定向到空设备。

- L0 存储检查覆盖 Outbox 接纳后进程结束、主库提交后 ACK 前进程结束、同一操作重复应用和两份数据库的 `quick_check`。测试核对原 operation ID、revision、完整阅读范围和唯一 receipt。
- L1 使用 Rune 离屏运行时启动实际 Worker，检查恢复后的阅读状态并执行交互退出。正常退出路径通过 Worker 写入。测试验证同文章在另一 node 的既有状态保持不变。
- 主库路径阻塞和 Outbox 写入失败使用临时目录及 SQLite 触发器。测试检查 Worker 报错和已有配对状态保留。

ACK 丢失检查点位于主库提交成功之后、调用 Outbox ACK 之前。测试通过产品 Storage API 建立该状态，再由 Worker 恢复。该检查点没有模拟 SQLite 返回不确定提交结果。

## 复跑与结果

```sh
cargo test --manifest-path apps/desktop/Cargo.toml --locked s2p3_subprocess_tests -- --test-threads=1 --nocapture
```

定向测试 `5/5` 通过，包含四个父进程场景和一个默认空入口。额外串行重复五轮均为 `5/5`。根工作区测试输出合计 457 次通过，其中一次来自子进程探针。Desktop 全量测试为 `325/325`。根工作区和 Desktop 的格式、检查、严格 Clippy 和构建均通过。视觉软件测试 `53/53`，UI token 检查通过。

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --workspace --all-targets --locked
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --workspace --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked s2p3_subprocess_tests -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
```

本机日志保存在 `/tmp/siftivra-p2p3-final.0IzdE0`。主要日志 SHA-256 如下，临时目录可能被系统清理。

| 日志 | SHA-256 |
| --- | --- |
| root-test.log | `cf53c91825c6c14fb27ca055c22301ffa16e56e23b6fe73c8a0fe8b3dfdde32a` |
| desktop-test.log | `b2af47aee7741e0b0b88b7c4d1e50989c416aa28ba9063b1ee7d1b2114357130` |
| p3-test.log | `6a50660b1a0d788aa71498fffdc4d33e4770db0da7e79ee2659a9f171d6a6ff6` |
| p3-repeat-1.log | `0353c425b5725c00eee3cf1be1dbbbb80d0d3da44a88378909bdae4c78a78860` |
| p3-repeat-2.log | `aabee40a1aa4c31e13e75e633ac1432ef05b4a68cd1c10cdce82c54c778722b8` |
| p3-repeat-3.log | `4af0b66d2c7f5f1254ca80a650f28f9fc46f4e7ac3ad873667228851bca7257b` |
| p3-repeat-4.log | `4af0b66d2c7f5f1254ca80a650f28f9fc46f4e7ac3ad873667228851bca7257b` |
| p3-repeat-5.log | `6a50660b1a0d788aa71498fffdc4d33e4770db0da7e79ee2659a9f171d6a6ff6` |

## 未验证事项

P2 的 macOS 原生保存、Cmd+Q 和重开已有 [独立记录](s2-p2-reading-worker-acceptance-record.md)。完整平台矩阵、系统注销、实际 Force Quit、断电、设备故障、Windows 和 Linux 产品验收仍待独立记录。S2 整体状态需结合其余软件条件判断。
