# S2 节点运行时隔离验收记录

## 候选与范围

- 候选代码 `45b7db2bfecbee1023453d9921a61485ccbf2d7c`，环境为 macOS ARM64、Rust `1.100.1`。
- 桌面在显式请求时先发现节点。来源目录、Feed、History 和事件分页使用规范服务地址与节点自报 ID 区分范围。桌面请求禁用重定向。旧地址范围的数据不自动迁移。
- 同一地址报告不同节点 ID 时，客户端不复用旧节点的目录、文章阅读状态或事件游标。节点 ID 未经认证。业务响应不携带节点 ID，发现与业务请求也不是原子操作。客户端无法识别复用同一 ID 的节点重建或两次请求之间的节点切换。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，406/406 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --check` | PASS |
| 根工作区格式、严格 Clippy、构建和串行测试 | 先前 `ef67959` 候选通过，测试输出合计 474，包含嵌套运行。本次桌面改动后未重跑根工作区全量 |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

本地回环测试覆盖同地址 A/B、节点发现失败或返回 302 时不请求业务、迟到响应、空目录、失败及部分响应后的原来源重试、事件游标取消、SQLite 重开读取和迟到写入保护。测试使用合成数据。此前桌面默认并行测试曾因共享 Worker 容量失败，本次只验证串行测试。

## 原生窗口验证

真实 macOS Rune 窗口使用隔离的 `http://127.0.0.1:56530` 测试服务。二进制 SHA-256 为 `ad0f34f1941a4463f3a3717d371c291bb8b016e3ec215ef39af9fe6eac8e11d2`。

窗口先加载 A，再切到 B 并保存文章。切回 A 时 Saved 为 0，再切回 B 时 Saved 为 1。来源和文章随节点切换。请求路径与来源 ID 记录在 `/tmp/siftivra-node-acceptance-20261225/requests.log`。测试服务已关闭，端口无监听。

## 未完成范围

本次未访问真实服务。其他平台、完整跨重启场景和完整 S2 仍未验收。原生窗口只验证上述操作，自动测试覆盖的失败路径未据此视为原生窗口验收通过。
