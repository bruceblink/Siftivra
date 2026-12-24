# S2 Feed 时间筛选验收记录

## 候选与范围

- 候选代码 `1fc9657ec5a689f5d6d69c94f13d741b9d00eb27`。时间解析修复为 `af794f95625f0fee8b1f179d8a37c7138e70b7f1`。
- 环境为 macOS ARM64、Rust `1.100.1`。窗口使用 Debug 二进制，SHA-256 为 `6e7431ecb0e30c3df537a13beb1544f8e4b17c3ab273fe795323be34c26eac6a`。
- 默认显示全部时间。选择 24 小时、3 天或 7 天后，界面提示刷新以应用。选择时间本身不发送请求。
- 每次刷新捕获一个 UTC 时钟值。所有来源批次使用同一个起始时间。失败或部分结果保留原显示范围，合法空结果清空旧列表。
- 本地合成采集保留完整来源缓存。切换工作区时恢复已显示的筛选结果、选择和滚动位置。刷新期间和失败后不得显示未筛选缓存。
- 使用合成数据和 `127.0.0.1` 本地 HTTP 测试服务。未访问真实来源。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 根工作区格式、严格 Clippy、锁定构建和串行测试 | PASS，测试输出合计 466，包含嵌套运行 |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，388/388 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --check` | PASS |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

默认并行 Desktop 测试曾失败。多个测试在同一进程内共享最多 2 个 crawler Worker 槽和 8 个持久化 Worker 槽，部分测试未能启动 Worker。串行全量测试通过。并行测试仍未通过。

## 原生窗口验证

真实 macOS Rune 窗口发现 101 个来源，并显示 101 篇文章。选择 24 小时后，请求日志未出现额外请求，界面提示刷新以应用。刷新后服务收到 100 和 1 个来源的两批请求，两批 `since` 均为 `1798042099796`，界面仍显示 101 篇文章。

首次窗口检查发现带毫秒的发布时间触发 core 整数溢出。`af794f9` 修复小数秒解析，随后窗口检查通过。请求日志位于 `/tmp/siftivra-validation-20261225/mock-feed-time-requests.log`。该目录可能随系统清理。

## 未完成范围

其他平台、真实来源和完整 S2 未验收。此记录只证明指定候选的时间筛选切片通过。默认并行测试的容量冲突仍需单独处理。
