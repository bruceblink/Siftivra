# S2 来源批次失败验收记录

## 候选与范围

代码提交 `e33f0266cd786ba1d8f487b94b247437350caeb4`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录覆盖多来源 Feed 的后续批次失败处理。

客户端保留原 Feed。来源诊断分别显示本批已请求但未核验的来源，以及后续尚未请求的来源数量。诊断保留所选目录别名和本次请求节点。客户端使用 HTTP 状态或错误类别描述失败，不显示响应正文。成功重试后清除诊断。切换来源、时间或地址时清除旧诊断。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-batch-index.FfQkFW`。候选不包含工作区保留的两项文章身份回归。桌面全量测试未跳过测试项。主会话日志位于 `/tmp/siftivra-batch-index-test.log`。

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 串行全量测试 | PASS，451/451 |
| 视觉测试与 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --cached --check` | PASS |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --cached --check
```

本地 HTTP 测试覆盖 201 个来源、后续批次 HTTP 503、坏 JSON、断连、重试和请求取消。范围切换测试检查旧诊断清理及旧 Feed 保留。跨节点状态和 Rune 标签测试直接注入错误，尚未完成该组合的端到端 HTTP 验证。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口和 `127.0.0.1:54903` 本地模拟服务。基础候选二进制 SHA-256 为 `05107691ab398bfe58f7704e0aa6a8a8d7d3402aa2c0ad1a162bd5acc5c2f467`。窗口先加载 201 篇文章。第二批失败后，窗口保留旧 Feed，显示 100 个来源未核验、1 个来源未请求。诊断末页显示 `v2ex-share` 和 `selected as v2ex`。恢复模拟服务后，同范围重试成功。

最终候选二进制 SHA-256 为 `f4ad8c35874eb489d8320d1314021ac66a154a6d1bc2c4a4e50b81934f49948a`。原生复验确认 HTTP 503 显示为请求失败，窗口显示未核验来源及无旧 Feed 的提示。本次复验未重复测试恢复重试。模拟服务已停止，请求日志位于 `/tmp/siftivra-batch-demo/requests.log`。

## 未完成范围

工作区保留两项未通过的文章身份回归，分别涉及同 URL 不同 ID 和同 ID 不同 URL。文章身份及旧记录处理方案仍待决定。完整 S2、真实来源和其他平台尚未验收。
