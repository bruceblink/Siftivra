# U0.2 Rune 能力核对记录

日期：2026-12-23（Asia/Hong_Kong）  
状态：**部分证据已取得，U0.2 未完成**。

本记录只覆盖固定 Rune 源码的能力核对、Cargo 依赖身份检查，以及已有的一个 headless 试运行。它不替代 U0.2 独立实验，也不把源码声明、编译成功或 headless 输出写成原生窗口验收通过。没有修改生产代码、Rune 版本或任一 `Cargo.lock`。

## 1. 固定环境

| 项目 | 记录 |
| --- | --- |
| Siftivra Rune rev | `32ca207562f0f043d00773373f914f389ac7dc34` |
| Rust | `1.100.1`，目标 `aarch64-apple-darwin` |
| Desktop 依赖 | `apps/desktop/Cargo.toml` 使用同一 Rune rev，未声明额外 Rune feature |
| 根锁文件 SHA-256 | `4cc461cb2ecf0cef12806282c48d51a344e2c838a7466b34aca9877fb31ea2c0` |
| Desktop 锁文件 SHA-256 | `2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754` |

Rust 版本来自 `rustup run stable rustc -Vv`。锁文件哈希用于绑定本次记录；它们不表示后续提交仍使用相同内容。

## 2. Cargo 身份与默认 feature

已执行以下检查：

```sh
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1
cargo tree --manifest-path apps/desktop/Cargo.toml --locked -d \
  | rg 'rune|rune-kit|rune-core|rune-runtime'
```

结果：

- `cargo metadata` 成功。桌面包的 Rune 依赖 `uses_default_features=true`，没有在应用清单中附加 feature。
- `cargo tree -d` 的 Rune 过滤结果为空。当前桌面依赖图没有重复的 Rune、`rune-core`、`rune-runtime` 或 `rune-kit` 类型来源。
- 固定 rev 的 `crates/rune/Cargo.toml` 声明的默认 feature 如下。这里记录的是源码清单，不是产品能力验收：

```text
a11y-tree, aat, accessibility, animated, animated-icons, app-drag,
autohint, bmp, cpu-boot, css-grid, dbus, desktop-shell, devtools,
embedded-fonts, full-runtime, gif, headless, hunspell, icc, ico, icons,
jpeg, json, jspi, layer-effects, macos-media, macos-standard-menus, media,
memory-inspect, metal-backend, metal-wgsl-compiler, partial-damage,
pdf-preview, png, retained-paint, spellcheck, svg, svg-raster, terminal-grid,
text-edit, text-full, text-selection, tt-hinting, uber-shaders, virtual-list,
wayland-csd-frame, wayland-csd-title, web-browser, web-video, webp,
wgsl-compiler, windows-media, x11,
rune-core/default, rune-edit?/default, rune-gpu/default, rune-image?/default,
rune-media-av?/default, rune-media-surface?/default, rune-present?/default,
rune-render-core?/default, rune-render-fx?/default, rune-text/default,
rune-transfer?/default
```

这些默认项包含本次计划关注的 `headless`、`icons`、`svg`、`text-edit`、`text-full`、`virtual-list` 和 `embedded-fonts`。`rune-kit-core` 的源码依赖明确启用了 `css-grid`、`full-runtime`、`icons`、`text-full`、`virtual-list`；其自身默认 feature 为 `syntax`。Siftivra 当前未直接引入 `rune-kit-core` 作为应用依赖，因此这条源码信息只用于后续 adapter 评估。

## 3. 源码 API 能力核对

以下结果来自固定 rev 的 Rune/Rune Kit 源码阅读，以及当前 Siftivra 代码的使用点。它们是“存在于源码”的能力记录，尚未完成独立最小场景验证。

| 能力 | 已见 API 或源码位置 | 当前结论 |
| --- | --- | --- |
| 语义主题颜色 | `Theme` 语义字段包含 `bg`、`card`、`card_border`、`text`、`text_secondary`、`separator`、`hover`、`press` | 可作为 design-system adapter 的候选；尚未核对两主题截图和对比度 |
| 强调色 | `tok::accent` | 当前产品代码已使用；尚未冻结为 U1 token |
| 表面样式 | `El::radius`、`fill`、`border`、`font`、`color` | 当前 UI 已使用圆角、填充、边框和文字颜色；透明、阴影和裁剪仍未独立验证 |
| 选择与焦点 | `El::focus_selected`；Rune Kit sortable 组件转发 selected/focus 语义 | 可支持稳定选中状态；真实 native focus、键盘焦点环和辅助技术仍未验证 |
| 虚拟列表 | `El::virtual_rows`、`virtual_rows_version`、虚拟行测量、可见范围、稳定 key、`scroll_into_view` | 框架源码包含固定/可变高度相关实现和测试；尚未运行 3000/10000 条目实验 |
| 滚动定位 | `Tx::scroll_into_view`、`scroll_into_view_in` | 当前 Siftivra 的 Up/Down 逻辑已调用；嵌套滚动边界未验证 |
| 文字与图标 | `text-full`、`text-edit`、`icons`、`svg`、`embedded-fonts` | 源码和 feature 存在；CJK、emoji、组合字符、IME、系统字体回退尚未验证 |

## 4. 已有 headless 证据

已有 probe 命令：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene refreshed --size 960x640 --chrome \
  --snap /tmp/siftivra-u02-refreshed-960.png \
  --tree /tmp/siftivra-u02-refreshed-960.json
```

记录结果：

- 进程退出码为 `0`。
- tree 记录的 viewport 为 `[960, 640]`，scale 为 `2`。
- tree 的 `warnings` 为 `[]`。
- 关键 key 可见：刷新和远程连接控制、`feed-items` 虚拟 feed 行、reading actions，以及文章详情相关节点。
- 该命令使用当前锁文件和固定 Rune rev。它只证明一次离线 headless 场景可以生成结构输出；它不证明真实窗口、输入法、字体回退、Retina 或无障碍能力。

本证据没有复制到仓库，也没有读取真实配置或访问真实服务。截图和 tree 的临时路径可能在系统清理后消失。

## 5. 未执行项（全部保持 `NOT_RUN`）

以下实验尚未取得证据，不得从上述源码核对或 headless probe 推断通过：

- 当前 rev 与候选 rev A/B 的同场景独立比较。候选 rev 只作为计划中的隔离对照，不能改变生产 lock。
- 独立组件 probe：圆角、边框、透明/阴影、主题切换、裁剪、嵌套滚动和可访问性树。
- 系统字体与 Rune 默认字体的对照；简体中文、繁体中文、日文、emoji、组合字符和缺字回退。
- IME 输入、真实 native focus、键盘焦点环和实际辅助技术。
- Retina 1x/2x 原生窗口或其他实际缩放组合。
- 3000/10000 条目虚拟列表；动态行高、长标题、过滤、插入、重排、删除、锚点保持和 `scroll_into_view`。
- Rune Kit 逐组件的直接复用、包装、缺失能力和许可清单。

因此，U0.2 当前状态是 **NOT_RUN / 未完成**，不允许据此进入 U0.3 或 U1 的阶段验收。

## 6. 下一步与边界

下一步应在独立临时目录中补最小组件 probe，再按同一输入比较当前 rev 与候选 rev；随后补文字、IME、焦点、缩放和虚拟列表实验。实验失败时记录是应用层、Rune API、渲染器、平台或环境问题，并保留当前 rev、锁文件和可回滚代码。

本记录不改变业务契约、存储、爬虫、远程 opt-in 或窗口策略。它也不替代真实 native 窗口验收；U5 仍需按计划提供 macOS 实机证据。
