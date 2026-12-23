# U3 阅读状态和作用域软件证据

状态：**软件 PASS（app SHA `c6a51ac`）；真实原生与发布验收未执行**。

## 1. 范围

本切片使用桌面 `State`、本地合成 crawler fixture 和 `filtered_items_for_state`，验证阅读状态与 workspace 的边界：

- `Saved`、`Read`、`Hidden` 和 `Unread` 在同一文章上互斥切换。
- `ReadingList` 只显示 `Saved`，`Hidden` 只显示 `Hidden`，`Feed` 不显示 `Hidden`。
- 从 `Saved` 切换到 `Read` 或 `Hidden` 后，保存计数立即归零，不留下旧状态。
- 同一文章 ID 在不同 `ReadingScope` 下保持独立状态和保存计数。
- 切回原作用域后，原作用域的状态仍保持；新作用域不会读取旧作用域的状态。

测试只使用本地合成数据，不连接 HTTP、LatestNews、爬虫服务或真实用户数据。

## 2. 实现调整

`State::saved_count` 现在只统计当前 `reading_scope` 的 `Saved` 记录。此前它遍历所有作用域，作用域发生变化时可能把其他作用域的保存数量显示在当前 workspace 中。

## 3. 验证命令与结果

环境：macOS Apple Silicon，Rust `1.100.1`，锁定依赖。

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- reading_tests --test-threads=1
git diff --check
```

结果：

- 格式检查通过。
- `reading_tests` 通过 `4/4`，其中新增：
  - `reading_actions_are_mutually_exclusive_across_workspaces`
  - `reading_scope_change_does_not_leak_status_or_counts`
- 差异检查通过。
- 整合后的桌面全量测试为 `155/155`。
- 软件证据绑定 app SHA `c6a51ac`。

UI-018 已在机器矩阵中记录为软件 `PASS`。该状态只覆盖本地软件行为，不代表 U3 整体或原生发布门禁通过。

## 4. 边界

该证据覆盖软件状态机、workspace 过滤和内存作用域隔离。它不证明真实窗口、原生焦点、IME、VoiceOver、真实 profile、跨进程恢复或断电恢复；这些边界仍按 U5/U6 和 UI-027 记录。
