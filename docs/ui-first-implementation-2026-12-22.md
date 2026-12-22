# Rune 桌面 UI 第一阶段实现记录

日期：2026-12-22

本记录只覆盖 Siftivra 的桌面 UI。爬虫、真实数据源接入和数据联调不属于本阶段。

## 本次实现

- 工作区导航按钮（Feed、History archive、Reading list、Hidden）增加明确的选中状态和可访问性选中标记。
- Feed 和 History 工作区在加载、错误和部分成功状态下显示独立的状态提示行。
- 状态提示允许长文本换行，避免窄窗口横向挤压。
- 保留 LatestNews 参考原型的侧栏、顶部搜索、Feed/History 工作区、详情栏和空结果结构。
- 保留窗口默认尺寸 `1920x1080`、最小尺寸 `960x640`，在 `1200x820` 以下堆叠详情栏并允许内容滚动。

## 软件验收

以下检查在 macOS arm64、Rust stable `1.100.1` 上执行：

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` | 102/102 通过 |
| `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings` | 通过 |
| `cargo build --manifest-path apps/desktop/Cargo.toml --locked` | 通过 |
| `cargo test --workspace --locked` | 通过 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |

无头视口检查使用 `--scene refreshed --chrome --tree`：

- `1200x820`：生成 PNG 和元素树，traffic-light overlap 为 `0`，树警告为空。
- `960x640`：生成 PNG 和元素树，traffic-light overlap 为 `0`，树警告为空。
- `720x480`：生成 PNG 和元素树，traffic-light overlap 为 `0`，树警告为空；该尺寸仅用于响应式布局观察，真实窗口仍受 `960x640` 最小尺寸限制。
- `history` 场景在无远端配置时生成可见 `status-notice`，显示 `Error` 状态；该检查只验证 UI 状态呈现，不发起远端请求。
- `1200x820` 元素树将当前 Feed 工作区和 All sources 标记为 `itemSelected=true`，并保留可聚焦按钮语义。

## 未覆盖项

- 未实现爬虫、来源抓取、真实远端联调或数据源与 UI 的连接。
- 本记录不替代真实原生窗口拖动、跨平台字体和屏幕阅读器验收。当前验收以软件渲染树、视口和测试证据为准。
