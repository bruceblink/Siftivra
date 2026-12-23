# U0.2 软件虚拟列表能力证据

状态：**UI-006 软件 PASS（app SHA `c0d1825`）；Rune 原生渲染和动态高度仍未执行**。

## 范围

本记录只通过固定高度的虚拟列表软件边界。它不把核心几何模型或 headless 结构树当作原生窗口证据。

- `siftivra-core::virtual_feed::VirtualFeedWindow` 在 `3000` 和 `10000` 行上保持有界可见范围、锚点往返、追加、过滤和删除边界。
- 当前桌面 UI 使用 `item-{article_id}` 稳定 key。UI-019 软件回归验证过滤后保留文章 ID、刷新/重排按 ID 恢复，以及删除后的确定性索引回退。
- 当前桌面回归验证 `10,000` 行虚拟窗口最多提供 `13` 个可见/overscan 行，不把完整快照交给渲染器。

## 当前提交的验证

环境：macOS Apple Silicon，Rust `1.100.1`，app SHA `c0d1825`。

```bash
cargo test -p siftivra-core --test virtual_feed_u02 --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked feed_ -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked \
  ten_thousand_filtered_rows_keep_virtual_render_range_bounded -- --test-threads=1
```

结果：core 虚拟列表 `2/2`；桌面 `feed_` 过滤结果为 `25/25`（包含文章 ID 重排、刷新和滚动锚点回归）；`10,000` 行有界渲染回归 `1/1`。

## 验收边界

该软件 PASS 覆盖固定高度模型、稳定 key、过滤/插入/删除后的状态锚点和有界渲染。Rune `virtual_rows` 的真实 3000/10000 元素挂载、动态行高、真实 `scroll_into_view`、帧时间、内存、原生滚动条、字体、IME、Retina、VoiceOver 和发布 golden 仍为 `NOT_RUN`。UI-005 的 Rune A/B 仍只覆盖旧候选提交的单场景 headless 对比，未绑定本 app SHA，因此继续保持 `NOT_RUN`。
