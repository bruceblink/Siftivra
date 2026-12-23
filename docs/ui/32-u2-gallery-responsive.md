# U2 UI Gallery 响应式溢出修复

状态：**软件 PASS**。`ui-gallery` 的 Button 状态行已启用 `flex_wrap`，窄窗口不再把 loading 控件推出父容器。

## 变更

- `gallery-buttons` 保留全部 Button key、role、label、disabled 和 loading 语义。
- 容器使用 `w_full().flex_wrap()`。宽窗口保持单行，窄窗口按可用宽度换行。
- 没有隐藏控件，也没有改变 UI Kit 的固定控件尺寸。

## 验证

在当前工作树使用 Rust `1.100.1` 生成 `ui-gallery` headless tree：

```bash
cargo fmt --all -- --check
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene ui-gallery --size 1920x1080 --snap /tmp/gallery-wide.png --tree /tmp/gallery-wide.json
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/validate_u2_control_states.py /tmp/gallery-wide.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene ui-gallery --size 960x640 --snap /tmp/gallery-compact.png --tree /tmp/gallery-compact.json
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/validate_u2_control_states.py /tmp/gallery-compact.json
```

结果：两个尺寸的 validator 均为 `PASS`；两个 tree 的 `warnings=[]`，viewport 分别为
`1920×1080` 和 `960×640`。之前的 `gallery-button-loading` `36pt` overflow 不再出现。
`ui_gallery::tests::gallery_keys_are_unique_and_nonempty` 为 `1/1`，workspace 严格 Clippy 通过。

## 边界

该证据覆盖 Rune headless 结构树和软件布局。它不证明真实窗口、原生焦点、IME、VoiceOver、Retina、GPU 绘制或批准 golden。
