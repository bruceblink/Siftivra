# U3 键盘滚动锚点软件证据

状态：**键盘选择和滚动目标的软件边界已补充；原生键盘、IME 和辅助技术未执行**。

## 范围

本切片直接调用 `State`、`on_key` 和 Rune `Tx`。它验证：

- `Down` 在无选中状态下选中第一条，并向 `feed-items` 请求 `item-1`；
- 下一次 `Down` 请求下一条 `item-2`；
- 空过滤结果不产生滚动目标；
- 既有测试继续覆盖 `Up`/`Down` 边界、`Escape`、空列表和安全外链 `Enter`。

测试使用本地合成 Feed fixture。它不启动 HTTP、爬虫、远程服务或真实浏览器窗口。

## 验证

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
git diff --check
```

新增回归测试：`keyboard_selection_requests_the_scoped_scroll_anchor`。

## 边界

这些断言证明软件键盘处理器发出的 scoped scroll request。它们不证明真实窗口焦点、鼠标滚动、中文 IME、VoiceOver、系统缩放或 Retina 行为。
