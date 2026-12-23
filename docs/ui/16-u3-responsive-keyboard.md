# U3.3 响应式与键盘软件证据

状态：**软件几何与键盘边界通过；原生窗口证据未执行**。

## 1. 范围

本切片验证 U3.3 的确定性软件边界：

- 初始窗口保持 `1920×1080`。
- 原生最小窗口保持 `960×640`。
- `1200×820` 是布局切换阈值。宽度低于阈值时，Feed 和详情栏改为纵向排列；高度低于阈值时，侧栏进入滚动布局。
- 四个工作区 `Feed`、`History`、`ReadingList`、`Hidden` 在 Dark 和 Light 状态下都保持正的内容宽度。
- 最小窗口下，紧凑布局的 Feed 与详情栏使用显式最小高度，避免嵌套滚动区得到零高度。
- `Down` 选择第一条可见文章，`Escape` 清除详情选择；没有选择时 `Enter` 不产生外链命令。

## 2. 验证

在 macOS Apple Silicon、固定 Rust 工具链和当前工作树执行：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
```

新增测试位于 `apps/desktop/src/ui_layout_tests.rs`：

- `representative_sizes_keep_a_nonzero_feed_column_for_each_workspace_and_theme`
- `compact_workspace_scroll_contract_has_positive_viewports`
- `keyboard_selection_and_detail_clear_are_stable_in_each_workspace`

测试覆盖初始尺寸、阈值尺寸、阈值两侧和最小尺寸。它直接调用生产布局辅助函数 `responsive_geometry`，检查 compact/noncompact 的 Feed 与详情栏几何、受支持窗口的最小 Feed 宽度、紧凑滚动区最小高度、四工作区状态切换以及键盘选择边界。测试没有复制生产布局常量。

## 3. 结果边界

这些测试证明 Rune 视图输入和软件布局计算的确定性约束。它们不证明真实窗口的像素无重叠、系统缩放、字体回退、Retina、IME、VoiceOver 或原生拖动结果。真实原生窗口验收仍按 UI-029、UI-030 保持 `NOT_RUN/DEFERRED`，不能用本记录替代。
