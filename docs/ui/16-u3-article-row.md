# U3.2 ArticleRow 语义与稳定锚点记录

状态：**软件切片已实现，已完成定向回归；U3 整体仍未完成**。

## 1. 范围

本切片只调整桌面 ArticleRow 的可访问语义和稳定行标签。每一行继续使用
`item-{article_id}` 作为 Rune 虚拟列表 key 和滚动锚点。行内容继续使用固定
`FEED_ROW_HEIGHT`，不改变筛选、阅读状态、外链安全校验或真实来源授权。

## 2. 变更

- 行增加 `article` role。
- 行的 accessible label 同时包含标题、来源、发布时间和阅读状态。
- 选中行的 label 使用 `Selected article` 前缀，未选中行使用 `Article` 前缀。
- 来源列表按输入顺序以 `, ` 连接；阅读状态使用统一的有限标签集合。
- 原有 `Save`、`Read`、`Hide` 按钮 key 和回调保持不变。

## 3. 定向验证

在 macOS 工作区、固定 `rustc 1.100.1` 和锁文件下执行：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1 reading_ui
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
```

测试覆盖单来源未选中、多来源顺序、选中状态和四种阅读状态标签。该证据是软件层语义证据，不等价于真实原生窗口、VoiceOver 或字体/IME 验收。
