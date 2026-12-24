# S2 来源切换验收记录

## 候选与范围

- 候选代码 `0eba93ca984d9142d1e660e6feb449ca646a81fb`，环境为 macOS ARM64、Rust `1.100.1`。
- 用户从来源 A 切到 B 时，客户端取消 A 的 Feed 请求。用户再切回 A，旧结果仍被拒绝。重复选择同一来源不取消请求。
- 排队但尚未开始的 Feed 请求也会被取消。来源目录发现和 History 请求继续使用各自的请求范围。合成爬虫保留完整来源缓存，拒绝取消后的旧事件。
- 取消会隔离结果。阻塞中的 IO 可能继续占用有界 Worker，直至原有期限结束。容量满时客户端明确报告失败。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，392/392 |
| 来源切换定向测试 | PASS，6/6 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

定向测试覆盖远端 A→B→A、同源重选、排队请求、目录发现保留，以及合成爬虫旧事件拒绝和缓存保留。

## 原生窗口验证

真实 macOS Rune 窗口连接隔离的 `http://127.0.0.1:65333` 测试服务。来源 A 首次显示正常文章。延迟刷新时选择 B，再选择 A。释放旧响应后，界面继续显示 `Current hackernews article`。

窗口二进制 SHA-256 为 `74cd2d4ab67c6f656b04faafc22f47f009a15ee2cccbee9b5524ebe256f3fd36`。请求日志 `/tmp/siftivra-source-selection-acceptance/requests.log` 记录了旧响应释放。测试服务已关闭，临时日志可能随系统清理。

## 未完成范围

真实上游、其他平台和完整 S2 未验收。此记录仅覆盖指定候选的来源切换切片。
