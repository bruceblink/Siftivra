# U3 键盘选择矩阵软件证据

状态：**软件键盘边界通过；原生键盘、IME 和辅助技术未执行**。

## 1. 范围

本切片直接调用 `State`、`on_key` 和 Rune `Tx`，验证当前 Feed 过滤结果上的键盘命令：

- 默认状态没有选中项。
- `Down` 在没有选中项时选择第一条。
- `Up` 在没有选中项时选择最后一条。
- 在第一条或最后一条继续移动时保持边界，不产生错误选中。
- `Escape` 清除选中项；没有选中项时不产生副作用。
- 过滤结果为空时，`Up`、`Down` 和 `Enter` 不选择文章，也不打开外链。
- `Enter` 只为当前选中的安全 HTTP(S) URL 产生 `Tx` 外链命令；不安全 URL 被拒绝。
- 选择文章时，`Tx` 产生 scope 为 `feed-items` 的 `item-{id}` 滚动目标；空结果不产生滚动目标。

测试使用本地合成 Feed fixture。它不启动 HTTP、爬虫、远程服务或真实浏览器窗口。

## 2. 验证命令与结果

在 macOS Apple Silicon、Rust `1.100.1` 和锁定依赖下执行：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
git diff --check
```

新增回归测试：

- `keyboard_matrix_covers_default_edges_empty_results_and_safe_enter`
- `keyboard_enter_opens_only_the_selected_safe_url`
- `keyboard_selection_requests_the_scoped_scroll_anchor`

提交 `95c7c7ee3e07c661d81d41a29665002008d06036` 的桌面测试结果为 `141/141`，格式检查、严格 Clippy 和差异检查通过。滚动目标的详细证据见 [U3 键盘滚动锚点软件证据](18-u3-keyboard-scroll-anchor.md)。

## 3. 结果边界

这些测试证明软件状态机、过滤结果和外链命令边界。它们不证明真实窗口焦点、macOS 键盘事件、中文 IME、VoiceOver、系统缩放或 Retina 行为。上述原生证据继续按 UI-030 保持 `NOT_RUN/DEFERRED`。
