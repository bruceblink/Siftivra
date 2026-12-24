# S2 History 节点范围存储准备验收记录

## 候选与范围

- 桌面候选 `fb46a3c339d0d008710654bbc95f7d1732e8b6c9`。基于 API 候选 `ef67959b96ba613c9c218bae761903a46fbc8f3b`。环境为 macOS ARM64、Rust `1.100.1`。
- API 支持显式禁用重定向。默认请求行为保持不变。来源批次 POST 和 History GET 的本地回环测试验证了禁跳转路径。
- History 存储支持节点身份范围。新范围与旧 `desktop` 加 URL 范围隔离，原始记录不迁移。Worker 命令和读取回调携带原 `location` 与相应请求信息。旧界面拒绝 Node 读取回调。
- 当前桌面查询仍使用旧范围。本切片只准备存储接口，尚不提供运行时节点隔离。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 根工作区格式、严格 Clippy、锁定构建和串行测试 | PASS，针对 `ef67959`，测试输出合计 474，包含嵌套运行 |
| API 重定向本地回环测试 | PASS，2/2 |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，针对包含 `fb46a3c` 的候选，394/394 |
| 节点范围定向测试、History 测试组 | PASS，2/2 和 19/19，独立审查通过 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1
cargo test -p siftivra-api --test ureq_redirect_policy --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked node_scope -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline history_persistence -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

临时 SQLite 测试在同一 URL 下写入节点 A、节点 B 和旧格式记录。关闭并重开数据库后，各范围仍读取各自记录。Worker 测试验证回调保留请求票据和节点范围。

## 未完成范围

未访问真实服务。此次没有原生界面变更，原生窗口验收不适用。其他平台和完整 S2 未验收。后续须接入节点发现，并统一来源、Feed 和 History 的运行时范围与数据请求重定向策略。
