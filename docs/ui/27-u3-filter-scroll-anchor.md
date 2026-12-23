# U3 过滤与滚动锚点软件证据

状态：**软件 PASS（app SHA `6711dc9`）；真实原生滚动和发布矩阵未执行**。

## 范围

本记录覆盖 UI-019 的可重复软件边界。测试使用固定种子的 `10,000` 行合成 Feed，
不访问真实服务，不写入用户 profile。

- `filtered_items` 继续按来源和标题查询过滤，筛选结果使用文章 ID 作为 Rune
  `virtual_rows` 的稳定 key（`item-{id}`）。
- `State::feed_scroll_anchor_id` 保存当前锚点文章 ID，`record_feed_scroll_for_items`
  在过滤或来源作用域变化后优先寻找相同 ID。
- 锚点文章仍存在时，行索引变化不会改变文章锚点。文章被删除时，旧行索引会限制到
  新列表范围，形成确定性降级；结果为空时清除锚点和偏移量。
- Feed 快照刷新、插入和重排调用 `restore_feed_scroll_after_items_change`。该方法按
  文章 ID 恢复偏移，找不到 ID 时使用旧行索引，不把旧数字偏移应用到任意新文章。
- `VirtualFeedWindow` 对 `10,000` 行、固定行高和 `640` 像素 viewport 的可见范围保持
  有界；本次回归结果最多渲染 `13` 个虚拟行（含 overscan），不会把全部行交给渲染器。

## 回归命令和结果

```bash
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked \
  tests::filtered_scroll_keeps_a_surviving_article_anchor_after_index_shift \
  tests::feed_refresh_uses_article_id_then_deterministic_index_fallback \
  tests::ten_thousand_filtered_rows_keep_virtual_render_range_bounded \
  -- --test-threads=1
```

结果：`3/3` 通过。覆盖过滤后存活 ID、刷新后的重排、删除后的确定性索引回退，
以及 `10,000` 行虚拟窗口的有界可见范围。整合后的桌面全量测试为 `155/155`。

软件证据绑定 app SHA `6711dc9`。UI-019 已在机器矩阵中记录为软件 `PASS`。

## 验收边界

这些测试证明状态机、稳定 key 和虚拟窗口范围的软件行为。它们不证明真实窗口的
鼠标滚动条、原生焦点、IME、字体回退、Retina、VoiceOver 或 GPU 绘制。最终 UI-019
软件 PASS 不代表 U3 整体或发布平台通过；未执行的原生和发布矩阵保持 `NOT_RUN`。
