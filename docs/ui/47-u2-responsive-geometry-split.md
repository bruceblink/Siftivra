# U2 响应式几何拆分记录

状态：**软件 PASS**。本记录绑定代码提交 `98f819a`，用于说明响应式布局计算的职责边界。

## 1. 本次变更

`apps/desktop/src/ui_layout.rs` 中的响应式阈值、几何常量、`ResponsiveLayout`、`ResponsiveGeometry`、`responsive_layout` 和 `responsive_geometry` 已移动到 `apps/desktop/src/ui_geometry.rs`。

布局组合仍通过 `ui_layout.rs` 使用同一组几何结果。三栏宽度、紧凑布局阈值、最小内容高度和窗口安全区规则保持不变。

## 2. 文件边界

| 文件 | 当前行数 | 职责 |
| --- | ---: | --- |
| `ui_layout.rs` | 553 | 页面编排、侧栏、工具栏、Feed、详情栏和 workspace 组合 |
| `ui_geometry.rs` | 69 | 响应式阈值、布局类型和宽高计算 |

## 3. 验收证据

- `cargo fmt --all -- --check` 通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` 通过，`165/165`。
- `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `git diff --check` 通过。

真实窗口拖动、原生字体、IME、VoiceOver、Retina、GPU 和发行签核继续按独立验收用例记录。
