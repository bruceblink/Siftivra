# S2 空来源目录验收记录

## 候选与范围

- 代码提交 `da5bc6d26b3ce55a6620829c4162a483ad274574`。隔离暂存候选运行于 macOS 27.2.1 ARM64，Rust `1.100.1`。
- Rune 固定为 `32ca207562f0f043d00773373f914f389ac7dc34`。Desktop 锁文件 SHA-256 为 `fa0660e42a41106d95e3f820ce6b5a002b64fa09c40a2666b0830366f77aed47`。
- 已发现的目录为空或全部禁用时，显式连接和同服务刷新生成空 Feed，不发送无来源的 batch 请求。未知目录仍保留原连接行为。切换服务和取消旧请求时保留范围隔离。
- 测试使用合成数据和本机回环 HTTP 服务。未访问真实来源。

## 验证结果

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 串行全量测试 | PASS，362/362 |
| 视觉测试与 UI token 检查 | PASS，53/53，token audit PASS |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked remote_transport_tests::empty_directory -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
```

定向测试覆盖全禁用、已有内容变空、重复刷新、跨服务和请求取消。合法空批次与无启用来源使用不同提示。普通空批次的 Rune 视图测试在外部轮询后刷新视图，再检查空状态布局。

## 原生窗口与边界

真实 macOS 窗口连接本地空目录测试服务。发现、连接和再次刷新后，窗口显示无启用来源及重新发现指引。HTTP 日志只有 `GET /sources`，没有 batch POST。窗口二进制 SHA-256 为 `ac40fba6f5e166ab5fab46125a281a1e900bbeb7bff1038170d20e3e65f236fe`。

真实来源和其他平台未验证。此切片通过不代表 S2 整体验收通过。
