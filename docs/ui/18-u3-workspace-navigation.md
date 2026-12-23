# U3 四工作区导航软件证据

状态：**导航语义已实现；完整 UI-016 矩阵和原生焦点验收待后续绑定**。

## 1. 变更范围

桌面侧栏的四个固定入口继续使用现有 `State::set_workspace` 回调，并增加稳定的
Rune key、当前项 selected 语义和明确的无障碍标签：

| workspace | key | selected label |
| --- | --- | --- |
| Feed | `workspace-feed` | `Open Feed workspace (selected)` |
| History | `workspace-history` | `Open History archive workspace (selected)` |
| ReadingList | `workspace-reading-list` | `Open Reading list workspace (selected)` |
| Hidden | `workspace-hidden` | `Open Hidden workspace (selected)` |

未选中的入口保留 `role=button`、`focusable=true` 和对应的 `Open … workspace` 标签。
该切片不启动网络请求，不修改远程授权，也不改变 workspace 状态转换逻辑。

## 2. 软件回归

`ui_components` 模块的回归测试检查四个固定标签的 key 和 selected/未选中标签映射。
真实视图结构的 headless key、role、focusable 和 selected 树检查应在下一次 UI-016
矩阵运行中绑定当前候选 SHA；本记录不把纯函数测试写成原生窗口证据。

建议命令：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
git diff --check
```

macOS 原生窗口焦点、VoiceOver、IME 和鼠标操作仍保持 `NOT_RUN/DEFERRED`。
