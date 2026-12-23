# U2 菜单与对话框软件边界

状态：**NOT_RUN**。当前产品没有可验收的菜单或对话框路径，因此不把常驻按钮和文本框误记为 UI-014 通过。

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

## 缺口和最小下一步

UI-014 继续保持 `NOT_RUN`。下一步需要先批准一个具体产品路径，例如来源筛选的操作菜单或文章操作溢出菜单，再实现最小菜单状态、触发器焦点、键盘移动、Escape 返回触发器和禁用项 fail-closed 回归。实现后还要补 Rune tree/headless 证据；真实原生焦点和 VoiceOver 仍按 U5 单独验收。
