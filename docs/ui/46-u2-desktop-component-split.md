# U2 桌面组件职责拆分记录

状态：**软件 PASS**。本记录绑定代码提交 `650ecb5`，用于说明 Article detail 组件的职责边界和后续拆分顺序。

## 1. 本次变更

`apps/desktop/src/ui_components.rs` 中的 Article detail、reading action state 和 reading action builder 已移动到 `apps/desktop/src/ui_detail_components.rs`。`ui_layout.rs` 直接挂载 detail module，并继续提供原有布局入口。

本次拆分保持以下行为：

- `detail_panel` 的稳定 key、角色、标签和安全外链规则不变。
- Save、Read、Hide 的互斥状态转换不变。
- History event detail 的加载和空状态不变。
- UI layout、State、worker、contract 和 crawler 的接口不变。

## 2. 文件边界

| 文件 | 当前行数 | 职责 |
| --- | ---: | --- |
| `ui_components.rs` | 430 | 品牌、导航、来源、状态和共享 UI 组件 |
| `ui_detail_components.rs` | 225 | Article detail、reading toolbar 和 detail action |
| `ui_layout.rs` | 611 | 页面编排、响应式布局和 workspace 组合 |

`ui_layout.rs` 仍超过 600 行。下一次拆分只在能够明确区分 view model 或布局职责时执行，保留稳定入口和测试边界。

## 3. 验收证据

- `cargo fmt --all -- --check` 通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` 通过，`165/165`。
- `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `git diff --check` 通过。

这些检查证明当前软件行为和质量边界保持不变。真实窗口、原生焦点、字体回退、IME、VoiceOver、Retina、GPU 和发行签核仍按独立验收用例记录。

