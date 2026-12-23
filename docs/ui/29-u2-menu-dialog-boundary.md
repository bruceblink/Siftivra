# U2 菜单与对话框软件边界

状态：**NOT_APPLICABLE（当前产品范围）**。批准的 Feed 工作台没有菜单或对话框路径，因此不为没有产品需求的交互增加组件。

## 当前实现核对

- `docs/ui/08-rune-kit-inventory.md` 已记录 Rune `Menu`、`MenuItem` 和 `MenuState` 仍为延后包装能力。
- 当前桌面视图使用常驻 `Button`、`IconButton` 和 `TextInput`。来源、工作区和远程操作没有菜单状态、对话框状态或打开菜单后的焦点返回路径。
- 当前应用级键盘路由只处理 Feed 选择、显式外链和输入框焦点边界。它没有菜单打开、菜单项移动、Escape 关闭或禁用菜单项命令。

## 验证

在当前工作树执行：

```bash
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
```

桌面测试为 `161/161`，格式检查和 workspace 严格 Clippy 通过。该结果只证明现有按钮、输入框和应用状态回归，不证明不存在的菜单或对话框行为。

## 适用性结论

UI-014 对当前批准产品范围不适用。来源筛选、工作区切换、刷新、阅读状态和外链操作均使用可见的常驻控件；当前没有隐藏次要操作、确认弹窗或需要焦点返回的 modal 流程。`docs/ui/08-rune-kit-inventory.md` 将 Menu/Dialog 记录为延后包装能力，这与当前范围一致。

如果后续产品需求新增来源操作菜单、文章溢出菜单或确认对话框，应把本用例重新置为 `NOT_RUN`，先实现触发器焦点、键盘移动、Escape 返回、禁用项 fail-closed 和 Rune tree/headless 证据。真实原生焦点和 VoiceOver 仍按 U5 单独验收。
