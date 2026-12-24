# S2 History 查询条件验收记录

## 候选与范围

- 代码提交 `15e90c5442fb4927dead450f4c3fdeb6d0dba14c`。在隔离暂存候选上验证，环境为 macOS 27.2.1 ARM64、Rust `1.100.1`。
- History 支持输入查询词、可选来源、起始时间和 1–100 条结果上限。用户点击 Search 后才请求服务。
- 请求、响应校验和缓存使用同一组条件。非法输入保留旧结果并显示错误。条件或服务变化后，迟到结果不能覆盖当前范围。合法空结果替换旧结果。
- 测试使用本机回环 HTTP 服务和合成数据。未访问真实来源。

## 软件与窗口结果

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 完整测试 | PASS，352/352 |
| History 定向测试 | PASS，8/8 |
| SQLite 查询范围隔离 | PASS，1/1 |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked history_tests::search_ -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked persisted_history_filters_have_separate_cache_scopes -- --test-threads=1
```

测试覆盖 31 条和 100 条结果的本地 HTTP 读取与缓存回读，来源、时间、上限和服务地址的缓存隔离，以及输入变化后的旧响应拒绝。Rune 测试覆盖 1200×820 和 960×640 的表单布局与输入焦点。

真实 macOS 窗口连接本地测试服务。输入 `rust`、`history-source`、`2025-01-01T00:00:00Z` 和 `31` 后，请求参数为 `q=rust&limit=31&source=history-source&since=1735689600000`。合法空结果和 LIKE 模式正常显示。窗口测试二进制 SHA-256 为 `db49a918fb19b25a79256f272de9a9ac1ee2398e7b5d9b65e61064df09fdd731`。

## 未完成范围

其他平台未验证。此记录仅证明本切片通过。LP-T03 和 S2 整体仍未完成验收。
