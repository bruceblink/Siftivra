# LatestNews 原型 UI 对齐记录

日期：2026-12-22

## 视觉基线

本次对齐使用用户提供的 LatestNews 参考截图和仓库内的
`design-prototype/latestnews-reference` 作为视觉基线。Siftivra 只复用布局关系和交互目标，不复制 LatestNews 或 Rune 上游的源码、测试、素材或品牌。

## 实现范围

- 侧栏宽度调整为 `244` logical px。Feed、All sources 和来源按钮使用蓝色整块选中态。
- 品牌区、工作区导航、hero、Scope/Filters、文章行和右侧检查器使用较大的内边距、圆角和卡片间距。
- 右侧栏固定为 `286` logical px，包含 Article detail、Reading state 和 Source distribution 三个卡片。
- Scope/Filters 卡片包含远程地址、`Discover sources` 和 `Connect service`。远程请求仍要求用户显式操作，默认 refreshed 场景继续使用离线 fixture。
- 侧栏底部保留 LatestNews 显式 opt-in 提示卡。爬虫目录状态保留在无障碍标签中，不增加原型中没有的可见卡片。
- 文章行选中时使用整卡蓝色填充。Save、Read 和 Hide 操作使用圆角方块。紧凑宽度下 Hero 的 Refresh 按钮纵向排列，Feed 滚动区设置最小可测量高度。
- 原型初始选择第一篇文章。Siftivra 继续保持现有 `State` 语义，刷新后默认没有选中项，发送一次 `Down` 后选择首条文章。这样不会改变首次键盘选择和 Escape 清除选择行为。

## 第二轮对齐

- 远程地址、`Discover sources` 和 `Connect service` 只在 Feed 工作区显示。History 工作区保留 `history-query`，ReadingList 和 Hidden 工作区不显示 Feed 远程入口。
- ReadingList 和 Hidden 保留 Hero 的刷新按钮层级。按钮标记为仅适用于 Feed 工作区，点击不会刷新 Feed 数据。
- History event detail 卡片统一使用右栏的 `286` logical px 宽度、`16` px 内边距、`16` px 圆角和 `theme.card` 表面。
- Source distribution 标题与可见数量之间增加间距。
- `960x640` 和 `720x480` 的 Feed 外层最小高度调整为 `700` logical px。Hero、Scope/Filters、Feed 列表和右栏按顺序布局，Feed 列表不会与右栏重叠。

## 第三轮响应式几何对齐

- 紧凑宽度下 `detail-inspector` 具有明确的父容器高度。Feed、ReadingList 和 Hidden 使用 `520` logical px，History 使用 `660` logical px，以覆盖 Article detail、Reading state、Source distribution 和 History event detail。
- `960x640` 和 `720x480` 的元素树确认 Feed 列表底部为 `772`，右栏从 `790` 开始。右栏父容器高度分别为 `520` 或 `660`，子卡片按顺序排列，Feed 与右栏没有垂直重叠。

## 软件验证

环境为 macOS arm64、`aarch64-apple-darwin`、Rust stable `1.100.1`。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo check --manifest-path apps/desktop/Cargo.toml --locked` | 通过 |
| `cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings` | 通过 |
| `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` | 118/118 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| `cargo test --workspace --locked -- --test-threads=1` | 通过 |

Rune headless 检查命令如下：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-align3-1920.png --size 1920x1080 --chrome --tree /tmp/siftivra-ui-align3-1920.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-align3-1280.png --size 1280x820 --chrome --tree /tmp/siftivra-ui-align3-1280.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-align3-960.png --size 960x640 --chrome --tree /tmp/siftivra-ui-align3-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-align3-720.png --size 720x480 --chrome --tree /tmp/siftivra-ui-align3-720.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene history-fixture --snap /tmp/siftivra-ui-align3-history-960.png --size 960x640 --chrome --tree /tmp/siftivra-ui-align3-history-960.json
```

四个元素树的 `warnings` 均为空，并包含 `workspace-sidebar`、`workspace-hero`、`feed-toolbar`、`remote-base-url`、`remote-discover`、`remote-refresh`、`article-detail`、`reading-summary` 和 `source-summary`。`--chrome` 日志保留一条交通灯覆盖品牌区的提示。该覆盖是原型中的设计效果，交通灯位于品牌块上方。

第二轮还运行了 `history-fixture` 的 `960x640` headless 检查。该元素树的 `warnings` 为空，包含 `history-query` 和 `history-event-detail`，不包含 `remote-base-url`、`remote-discover` 或 `remote-refresh`。`history-event-detail` 宽度为 `286` logical px。

## 真实窗口证据

使用 `cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed` 启动真实 Rune 窗口。CoreGraphics 窗口列表识别到 owner `siftivra-desktop`。截图文件如下：

- 未选择状态：[siftivra-ui-native-final3.png](/tmp/siftivra-ui-native-final3.png)
- 发送一次 Down 后的选中状态：[siftivra-ui-native-final3-selected.png](/tmp/siftivra-ui-native-final3-selected.png)

选中截图显示首条文章的蓝色整卡、文章操作按钮、右侧 Article detail 内容和 Open article 按钮。检查结束后已停止临时桌面进程。

## 未覆盖项

- 本次没有执行手工拖动窗口改变尺寸。软件范围使用 `960x640` 最小尺寸、`1920x1080` 默认尺寸和四档 headless 响应式证据。
- 本次没有发起真实来源请求。远程连接和来源发现仍保持显式 opt-in，现有离线 fixture、contract、worker 和状态测试继续作为行为证据。
