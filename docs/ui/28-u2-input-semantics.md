# U2 输入框编辑语义软件证据

状态：**软件 PASS（app SHA `863c640`）；原生 IME 和焦点验收未执行**。

## 范围

本切片覆盖 `global-search`、`history-query` 和 `remote-base-url` 使用的 `TextEdit` 状态边界：

- 输入框处于 focused 状态时，应用级 `Up`、`Down`、`Enter`、`Escape` 和 `Tab` 不进入 Feed 选择、滚动或外链打开路径。
- 输入框失去焦点后，应用级 `Down` 恢复 Feed 选择，保持原有键盘导航行为。
- CJK、组合字符和 emoji 在选区、插入和 UTF-8 字符边界操作后保持完整。
- 该保护只阻止应用级路由。Rune 文本输入层仍负责实际编辑、候选词和提交行为。

测试使用本地合成 Feed，不访问网络，不打开外链，不写入用户 profile。

## 实现调整

`ui::on_key` 在读取可见文章之前检查三个 `TextEdit::focused` 标志。任一输入框获得焦点时，应用级处理器返回 `false`，让 Rune 输入控件继续处理编辑事件。这样可以避免输入框中的导航键或回车误触发全局选择和外链动作。

## 验证命令与结果

环境：macOS Apple Silicon，Rust `1.100.1`，锁定依赖。

```bash
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
```

当前整合工作树结果：`161/161` 通过。软件证据绑定 app SHA `863c640`。新增回归包括：

- `focused_text_input_does_not_route_keys_to_feed_selection_or_external_links`
- `text_input_unicode_selection_is_preserved_at_character_boundaries`
- `blurring_text_input_restores_global_keyboard_navigation`

## 验收边界

该证据只覆盖软件状态和应用级键盘路由。真实 macOS IME 候选窗口、native focus、VoiceOver、字体回退、Retina 和真实窗口操作仍未执行。UI-013 已在机器矩阵记录为软件 `PASS`；该状态不代表 U2 整体完成。
