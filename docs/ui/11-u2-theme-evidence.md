# U2.1 桌面主题切换证据

日期：2026-12-23（Asia/Hong_Kong）
状态：**软件主题切换通过；系统主题和原生平台证据未完成**。

本记录绑定提交 `c7a7443`。它只证明桌面 UI 的显式 Dark/Light 切换、状态保留和离线渲染输出，不证明 macOS 系统主题监听、原生焦点、字体回退、IME 或发布平台支持。

## 1. 实现范围

- `Appearance::{Dark, Light}` 是 UI-only 状态。它不写入 ReadingStatus、SQLite，也不改变 worker、scope、remote opt-in 或业务 reducer。
- 顶栏新增 `theme-toggle`。默认状态为 Dark，按钮 label 会说明下一次切换动作。
- `ThemeTokens::for_mode` 根据当前 Appearance 解析语义 token。
- 新增 `light` 离线 scene，用于固定生成 Light 输出；默认 Feed scene 仍使用 Dark。
- appearance toggle 回归测试确认文章选择、来源选择和 remote base URL 保持不变。

## 2. 验证命令和结果

```sh
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene light --size 960x640 --chrome \
  --snap /tmp/siftivra-u2-light.png \
  --tree /tmp/siftivra-u2-light.json
```

- Desktop tests：`127 passed; 0 failed`。
- Light tree：`warnings=[]`，包含 `theme-toggle`、`feed-items` 和 `detail-inspector`。
- Light PNG SHA-256：`9b54e8ef9a02a2186be68bbb3dcef95dc56a5ddd9639ca355d61ec3e26eec335`。
- Light tree SHA-256：`c4e17820effb0a51ec0c16b3c5a9a6fbd74ff801286e370733f316c0e06e0259`。
- 默认 `refreshed/960x640` tree 也保持 `warnings=[]`；Light 输出与默认 Dark 输出不同。

`--chrome` 日志中的交通灯与品牌块重叠提示只描述原型窗口装饰层。tree `warnings=[]` 仍是本次结构检查结果。

## 3. 未完成项

- 未监听 macOS System appearance，也未取得真实窗口主题变化证据。
- native focus、VoiceOver、系统字体、CJK/emoji、IME、Retina 和窗口生命周期仍保持 `NOT_RUN/DEFERRED`。
- Light/Dark 对比度的最终 Rune golden、hover/pressed/loading 状态和用户批准的发布截图仍未完成。

因此，本记录只证明软件层显式主题切换。U2 整体仍未完成。
