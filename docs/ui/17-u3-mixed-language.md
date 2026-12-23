# U3.3 混合语言与长文本软件回归

状态：**软件字符串边界通过；字体、IME 和原生像素证据未执行**。

## 1. 范围

本记录验证 ArticleRow 的实际标签辅助函数在混合语言和长文本输入下不丢失内容：

- 英文、中文、日文和 emoji 标题保持完整；
- 多来源名称按 `FeedItem` 的稳定顺序出现在标签中；
- 长标题、长来源和带有长路径的 HTTPS URL 不被 UI 字符串边界截断；
- 阅读状态和选中状态仍使用有限、确定的标签；
- URL 继续经过现有 `safe_external_url` 边界，测试不打开外链。

测试使用真实 `FeedItem`、`article_row_label`、`source_names` 和
`safe_external_url`，没有在测试中复制 ArticleRow 的业务逻辑。

## 2. 验证命令与结果

在 macOS Apple Silicon、Rust `1.100.1` 和当前锁文件下执行：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1 reading_ui
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
git diff --check
```

结果：格式检查、严格 Clippy 和 `reading_ui` 定向测试均通过；定向测试为
`4/4`。

## 3. 边界

这些断言证明字符串和访问标签在软件层保持完整。它们不证明字体 fallback、字形存在、CJK 输入法、VoiceOver、Retina 缩放或真实窗口像素没有裁剪；这些项目仍属于原生平台验收。
