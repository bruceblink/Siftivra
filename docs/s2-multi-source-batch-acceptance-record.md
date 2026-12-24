# S2 多来源批次聚合验收记录

## 候选与范围

- 代码提交 `f15cc1ac917774bf8fa629ac2217db292ba81156`。
- 环境为 macOS 27.2.1 ARM64，Rust `1.100.1`。
- 单次请求按来源处理文章。core 限制最多 100 个来源、每来源最多 30 条。桌面请求每来源 20 条。原有单来源与普通批次限制保持不变。
- 规范 URL 相同的文章合并来源集合。代表文章按原始来源信息比较，避免输入顺序改变结果。归并后若同一裸文章 ID 对应不同 URL，桌面拒绝该批次，保留旧 Feed 并显示错误。
- 使用合成数据和本地 HTTP 测试服务。未访问真实来源。

## 验证结果

| 检查 | 结果 |
| --- | --- |
| 根工作区与 Desktop 格式、严格 Clippy、锁定构建 | PASS |
| 根工作区串行全量测试 | PASS，测试结果汇总 461，包含一次嵌套运行 |
| Desktop 串行全量测试 | PASS，355/355 |
| 视觉测试与 UI token 检查 | PASS，53/53，token audit PASS |
| 定向批次回归 | PASS，100×20、同 URL 来源合并、三来源 6 种顺序、同 ID 不同 URL 拒绝与旧数据保留 |

复跑命令如下。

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
```

## 原生窗口证据

真实 macOS Rune 窗口连接本地 mock 服务。两个来源各返回 20 项，窗口显示 `40 visible`，来源统计各为 20。窗口测试二进制 SHA-256 为 `ef694fa1af8e8d8b2012649c374ecaeb1739729bc0e709e0ae2f540e64032bde`。

## 未完成范围

本次只检查单批结果中的 ID 冲突。不同刷新或重启后，同一裸 ID 被不同 URL 重用的情况仍可能共享阅读状态，需要单独设计稳定身份和兼容方案。该候选尚未处理空目录，后续修复见[空来源目录验收](s2-empty-source-directory-acceptance-record.md)。该候选也未实现超过 100 个来源的请求分批，未验证真实来源及其他平台。本记录不代表 S2 整体通过。
