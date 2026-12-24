# S2 来源请求分批与文章身份保护验收记录

## 候选与范围

- 基线 `2a404c2a5c87e94592f64024037d1441cebac11d`。同服务内存文章身份保护提交 `d262c40d88a580cb6164778903d0f51a62bde3c4`。来源分批与诊断提交 `e1dffe703c857b392f76cb93d8aa7bf7c8ece484`。
- 环境为 macOS 27.2.1 ARM64，Rust `1.100.1`。
- 一次刷新最多接受 512 个所选来源，每个 HTTP 请求最多 100 个来源，每来源请求 20 条。超出刷新上限时在请求前返回错误。
- 请求按固定来源范围分批，逐批验证回显。规范来源别名在请求前合并，界面按所选目录 ID 展示归属。错误和遗漏保留服务原字段，界面补充所选别名。
- 所有批次完成后统一按规范 URL 去重并合并来源。后续批次失败、响应无效或请求取消时，不提交中间结果。部分失败保留旧 Feed，并显示诊断。无部分失败的陈旧结果保留陈旧状态。
- 同一服务和阅读范围内，若新 Feed 将当前内存文章 ID 用于不同规范 URL，客户端拒绝更新，保留旧列表并显示错误。
- 使用合成数据与本机 HTTP 测试服务，未访问真实来源。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 根工作区与 Desktop 格式、严格 Clippy、锁定构建 | PASS |
| 根工作区串行全量测试 | PASS，日志结果汇总 464，包含一次嵌套运行 |
| Desktop 串行全量测试 | PASS，380/380 |
| 视觉测试与 UI token 检查 | PASS，53/53，token audit PASS |
| `git diff --check` | PASS |

定向用例覆盖 100、101、201、512 来源，513 来源与重复 ID 拒绝，跨批同 URL 合并、代表选择顺序、别名和目录 ID 归属、遗漏诊断、重复刷新、后续批失败、取消及陈旧结果。空目录与跨服务切换的软件用例也通过。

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

本机日志位于 `/tmp/siftivra-validation-20261225/resume-*`，临时目录可能随系统清理。根测试日志 SHA-256 为 `c9db7368e35a89d8dff12ec71c7b868da126a00dbf1c2295d885d50beaf47169`。Desktop 测试日志 SHA-256 为 `0ff0acf74a24dea3a7bcd866b7291a1bae498d282eadb17d9338571722f7a564`。

## 原生窗口验证

真实 macOS Rune 窗口连接 `127.0.0.1` 本地测试服务。101 个来源分两次 POST，分别包含 100 和 1 个来源。界面显示 101 条文章。部分失败且服务未提供错误详情时，旧列表保留。来源诊断可跳到第 6 页，显示 `source-100` 和服务未提供原因的提示。同一文章 ID 改为不同地址后，界面提示错误并保留 101 条旧文章。

窗口候选二进制 SHA-256 为 `9652ce6601b3a53fec018059f2effbe7f7abf7fa8d167e51b318c435b0aec2c0`。本地请求记录为 `/tmp/siftivra-validation-20261225/mock-101-modes-requests.log`，SHA-256 为 `3b7dc1f442024e7659cf9499b078d09542074cf53844f3804f0bfa7e67e41fc7`。

## 未完成范围

文章身份保护只比较同一服务当前内存中的旧 Feed。跨重启和 History 的文章身份、节点范围仍需独立处理。真实来源和其他平台未验。S2 整体尚未通过。
