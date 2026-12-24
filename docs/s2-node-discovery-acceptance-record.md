# S2 节点发现基础验收记录

## 候选与范围

- 候选代码 `f041c78c84fee4302195f267b798db0f2334af84`，环境为 macOS ARM64、Rust `1.100.1`。
- 按固定 LatestNews 源码 `de296df70c427be159539793e03f533a9208a96a` 读取 `/api/v1/node`。请求保留服务地址的路径前缀。`articleEvent` 为可选能力。
- 以规范化服务地址和节点自报 ID 生成长度有界的范围标识。节点 ID 未经认证。服务在同一地址重建并复用 ID 时，客户端无法识别。
- 仅节点发现禁止跟随重定向。普通数据请求仍保留原传输行为。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 根工作区格式、严格 Clippy、锁定构建和串行测试 | PASS，测试输出合计 471，包含嵌套运行 |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，392/392 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| 新增 HTTP 302 测试、API 严格 Clippy 和格式检查 | PASS，302 测试在全量测试后单独通过 |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1
cargo test -p siftivra-api --test node_discovery_native --locked -- --test-threads=1
cargo clippy -p siftivra-api --all-targets --locked -- -D warnings
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

本机回环 HTTP 测试服务返回 302。节点发现未访问重定向目标。普通请求仍可跟随重定向。测试使用合成响应，未访问真实服务。

## 未完成范围

Desktop 尚未接入节点发现。来源目录、Feed 和 History 目前未按节点隔离。后续接入须统一使用发现结果中的规范地址，并确定数据请求的重定向策略。其他平台和完整 S2 未验收。
