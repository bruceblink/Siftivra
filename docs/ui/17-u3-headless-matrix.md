# U3 headless 工作区矩阵证据

日期：2026-12-23

状态：**软件 headless 矩阵通过；原生窗口验收未执行**。

## 1. 范围和边界

本记录验证当前候选提交的 Rune 软件视图。它检查四个已注册 workspace、两种应用主题、五个窗口尺寸、PNG 解码、Rune 结构树和关键布局几何。五个尺寸包含初始窗口、原生最小窗口、宽度阈值两侧和高度阈值两侧。

该记录不证明真实 macOS 窗口、鼠标拖动、Retina、字体回退、IME、VoiceOver 或原生 renderer 行为。它不能替代 UI-029、UI-030 或 U3 发布门禁。

## 2. 固定环境

| 项目 | 值 |
| --- | --- |
| 应用提交 | `7e715b2118631c6cb80ca46cd7245d7eb0dac956` |
| Rune revision | `32ca207562f0f043d00773373f914f389ac7dc34` |
| Rust | `1.100.1`，`aarch64-apple-darwin` |
| 平台 | macOS Apple Silicon |
| scale | `1` |
| 存储 | `SessionOnly`，隔离临时 HOME |
| 网络 | `sandbox-exec` 拒绝网络 |
| renderer | Rune headless，backend 未断言 |
| binary SHA-256 | `24c8bb5c4282ab7ed0bfe77027197340375fdf9526b88176839380610f8f9916` |
| metadata SHA-256 | `c11dc38542d8633269d28f1ce6a6bee650ce1985f3c62dc637516907ac44e736` |
| manifest SHA-256 | `9d6067f5cf3ad15b7166359ad9ab1be4f67a449336e0cff8b6fe555d74311234` |

证据目录为 `/tmp/siftivra-u3-headless-final`。该目录不属于仓库，系统清理后可能消失。

## 3. 实际命令

```sh
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1 \
  > /tmp/siftivra-u3-metadata-final.json
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3.py \
  --binary apps/desktop/target/debug/siftivra-desktop \
  --metadata /tmp/siftivra-u3-metadata-final.json \
  --out /tmp/siftivra-u3-headless-final
```

`capture_u3.py` 要求 tracked worktree clean，使用隔离 HOME 和 `sandbox-exec`，并拒绝在无法启用网络隔离时运行。Light 场景通过 Rune `tap` 脚本激活真实 `theme-toggle` 控件，不直接修改状态文件。

## 4. 矩阵和结果

| workspace | Rune scene | Dark | Light | 尺寸 |
| --- | --- | --- | --- | --- |
| Feed | `refreshed` | PASS | PASS | `1920×1080`, `1200×820`, `1199×820`, `1200×819`, `960×640` |
| History | `history-fixture` | PASS | PASS | `1920×1080`, `1200×820`, `1199×820`, `1200×819`, `960×640` |
| ReadingList | `reading-list` | PASS | PASS | `1920×1080`, `1200×820`, `1199×820`, `1200×819`, `960×640` |
| Hidden | `hidden` | PASS | PASS | `1920×1080`, `1200×820`, `1199×820`, `1200×819`, `960×640` |

总计 `40/40` captures 通过。每个 capture 均满足：

- PNG 尺寸和编码有效，图像不是空白或单色。
- Rune `warnings=[]`。
- `workspace-sidebar`、`workspace-hero`、`feed-toolbar`、`feed-items`、`feed-rows`、`detail-inspector`、`article-detail`、`reading-summary` 和 `source-summary` 存在且 key 唯一。
- 每个 workspace 至少有一个 `item-{id}` ArticleRow key。
- Feed 与详情栏在 wide 布局不重叠；compact 布局中详情栏位于 Feed 下方。
- 检查的关键元素没有超出视口右边界。

`/tmp/siftivra-u3-headless-final/manifest.json` 保存每个 PNG 的 SHA-256、结构树摘要和几何记录。Light 与 Dark 的像素摘要不同，证明主题切换脚本被执行；该结果不等于系统主题监听验收。脚本还验证 theme-toggle、ArticleRow、Save/Read/Hide、刷新/搜索控件的 role、focusable、disabled 和显式 opt-in 标签。

## 5. 验收状态

本记录已为 UI-020 提供并绑定当前候选 SHA 的软件 PNG/tree/geometry 与关键动作语义证据，UI-020 已记录为 `PASS`。UI-016、UI-017、UI-021、真实窗口和原生平台用例不由本记录通过；U3 整体仍未完成。
