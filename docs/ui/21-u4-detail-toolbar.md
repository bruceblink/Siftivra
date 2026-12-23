# U4.1 ArticleDetail 与 ReadingToolbar 软件证据

状态：**详情阅读工具栏的软件切片已实现并通过定向回归；原生窗口与真实外链未执行**。

## 范围

- Article detail 面板新增 `article-reading-toolbar`，包含 Save/Unsave、Mark read/Mark unread 和 Hide/Unhide。
- 控件使用现有 `ReadingStatus` 互斥状态。当前状态使用 `selected` 语义，激活后只改变对应文章状态。
- 控件使用稳定 key：`detail-reading-save`、`detail-reading-read`、`detail-reading-hide`。
- 外链继续经过 `safe_external_url`，详情面板不自动打开链接。
- History event detail 和远程 opt-in 边界保持不变。

## 验证

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
git diff --check
```

桌面测试结果为 `144/144`。新增回归覆盖 Save、Read、Hide 的状态切换映射。

## 边界

该记录证明软件状态和 Rune 语义控件。真实窗口点击、系统焦点、辅助技术和真实外链打开仍未执行。完整 UI-023 矩阵需要后续绑定当前候选 SHA。
