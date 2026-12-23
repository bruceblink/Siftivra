# U2 Button 与 IconButton 状态软件证据

状态：**软件 PASS（app SHA `9ba80ed`）；真实 hover、原生焦点和批准 golden 未执行**。

## 范围

本切片覆盖 UI-012 的软件边界。控件使用本地合成状态，不访问网络、持久化 worker 或真实用户数据。

- `ControlSemantics::is_focusable` 将 `disabled` 和 `loading` 控件从键盘焦点顺序中移除。
- `ControlSemantics::accepts_activation` 对 `disabled` 和 `loading` 状态 fail closed，防止重复命令。
- `button` 和 `icon_button` 使用稳定 key、`button` role、显式 accessible label，并为 loading 控件追加 `· Loading`。
- `selected` 和 `pressed` 控件保留可聚焦和可激活语义；`disabled` 与 `loading` 控件保持不可聚焦、不可激活。
- 离线 UI gallery 继续提供 default、selected、pressed、disabled、loading、IconButton、TextInput 和 status 样本。

## 回归证据

纯 Rust 定向测试：

```bash
cargo test --manifest-path apps/desktop/Cargo.toml --locked \
  ui_kit::tests -- --test-threads=1
```

结果：`6/6` 通过。新增回归覆盖：

- disabled/loading 控件的 focusable 和 activation fail-closed 行为；
- loading accessible label；
- selected/pressed 控件仍可聚焦和激活。

离线 Rune tree 检查：

```bash
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene ui-gallery --size 1280x800 \
  --snap /tmp/siftivra-u2-control-states-v1/gallery.png \
  --tree /tmp/siftivra-u2-control-states-v1/gallery.json
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/validate_u2_control_states.py \
  /tmp/siftivra-u2-control-states-v1/gallery.json
```

结果：`UI-012 control-state tree: PASS`，tree `warnings=[]`，viewport `1280×800`。当前 tree SHA-256 为
`b81957dd878a1ef0a286ce8a7c26c034bc5445796f1a4d096355245f3be0b498`；PNG SHA-256 为
`1c8e4438d2a84a71546c1dc0993226317a1c9d7ee95f925becd30999717b497e`。
整合后的桌面全量测试为 `161/161`，软件证据绑定 app SHA `9ba80ed`。

## 验收边界

这些结果证明 adapter、语义状态、可访问标签和离线 tree 的软件行为。它们不证明真实鼠标 hover、原生键盘焦点、VoiceOver、IME、GPU 绘制、批准 golden 或发布平台验收。UI-012 已在 acceptance matrix 记录为软件 `PASS`；该状态不代表 U2 整体完成。
