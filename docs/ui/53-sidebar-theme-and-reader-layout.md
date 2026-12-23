# 侧栏主题切换与阅读布局

`b232c38b31de2dcee2b1e965bb011c90a666044d` 已推送到 `main`。本记录覆盖桌面布局切片。LatestNews 接口、来源审核和存储边界保持原有规则。

## 布局调整

- 窗口保留 `36pt` 原生拖动区域。侧栏把品牌标题和亮暗主题按钮放在同一行，按钮为 `36×36pt`。搜索框固定在侧栏滚动区上方。
- 侧栏继续提供 Feed、Discover、History、Reading 和 Hidden 工作区、来源筛选及远端显式 opt-in 控件。首次按 `Tab` 会聚焦主题按钮。按 `Enter` 或空格会切换主题。下一次 `Tab` 进入搜索框。
- 主区域显示当前工作区、说明、刷新动作和状态。无操作的筛选标签已移除。初始 Feed 文案提示用户刷新以加载本地样本。
- Feed 文章行保留完整辅助标签与固定行高。元数据、标题和副标题使用紧凑层级。标题最多显示两行。选中行保留保存动作和焦点提示。保存动作不会改变固定行高。
- 详情区优先显示来源、文章标题、可用的安全外链和保存、阅读、隐藏操作。阅读状态、发布时间和文章编号仍可查看。静态示例正文已移除。
- 窗口宽度低于 `1200pt` 时，主列表和详情纵向排列，由 `workspace-content` 滚动。来源和阅读统计放在完整详情之后。较宽窗口保留三栏，并允许详情区独立滚动。

## 验收结果

提交 `b232c38b31de2dcee2b1e965bb011c90a666044d` 的父提交是 `48766798837d17f20720e261ed4aff7e3bd59e73`。验证环境为 macOS `27.2.1`、ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。

同一 Rust 源码和 Cargo 锁文件在提交前与提交后均通过完整检查。提交后复跑时只有本文及统一计划文档尚未提交。根工作区格式、check、严格 Clippy 和 build 通过，串行测试为 `338/338`。独立桌面清单的格式、all-targets check、严格 Clippy 和 build 均通过，串行测试为 `179/179`。macOS 真实窗口测试使用提交前构建的同一桌面程序，其 SHA-256 为 `78ca4c63ebf15ac15ac45dca5d6e8d22fd5a56f03cac2bf973242f00818228c2`。

正式的 U0.1、U3、混合语言和长文本、U4 四份矩阵报告在干净的 `b232c38` 工作树上运行。视觉 Python 测试为 `42/42`。`audit_ui_tokens.py`、`test_ui_token_audit.py` 和 `git diff --check` 均通过。四份 manifest 都将 `app_commit` 绑定到 `b232c38b31de2dcee2b1e965bb011c90a666044d`。

四项正式离线采集均绑定该 SHA，并在拒绝网络的本地沙箱内通过。

| 检查 | 采集数 | Manifest SHA-256 |
| --- | ---: | --- |
| U0.1 离线基线 | `16/16` | `0f57d614d21d18dcc89efa6513eca34023f8af8e56084266d3595af2d34819cc` |
| U3 工作区、主题和尺寸 | `50/50` | `e89fd9965fc24169e5a084fadfb615a61404a5b8f57a9f92c483494b44321df9` |
| U3 混合语言与长文本 | `4/4` | `9d8cbd815d324ee2d501f1d49b3327cee1696229749d6ba267cd541a5b2cbfb9` |
| U4 文章详情和阅读操作 | `4/4` | `a7f203db5e3abed819648174b4368a4786ad3f2dfe6789ded7a1f6a463fd29ec` |

U0.1 在 `1280×820pt` 采集五张 Feed 图像。第一张作为基准，后四张分别与它比较。四次图像和几何差异均为零。U3 覆盖五个工作区、浅色和深色主题及五种尺寸。新增的混合语言检查确认固定文章行内可见文字不越界，也确认长文章标题、阅读操作和统计卡保持可滚动且不互相重叠。

macOS 真实窗口检查使用提交前构建的同一桌面程序。检查确认主题按钮位于品牌同行，`Tab`、`Shift+Tab`、`Enter` 和空格行为正确。刷新后四篇本地样本显示正常。选中 Rust Blog 后剩两篇，搜索后剩一篇，收藏后摘要显示 `Saved 1`。浅色和深色之间切换时，来源筛选、搜索、选中文章和保存状态均保留。测试没有打开外链，也没有请求真实服务。

## 复跑命令

以下命令在 macOS 上运行。每个 `--out` 目录必须是新目录。采集脚本会检查干净的 tracked worktree，并使用离线网络沙箱。

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1

cargo fmt --all --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1

OUT=$(mktemp -d)
META="$OUT/metadata.json"
BIN=apps/desktop/target/debug/siftivra-desktop
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1 > "$META"
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture.py --binary "$BIN" --metadata "$META" --out "$OUT/u0"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3.py --binary "$BIN" --metadata "$META" --out "$OUT/u3"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3_mixed.py --binary "$BIN" --metadata "$META" --out "$OUT/mixed"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u4_detail.py --binary "$BIN" --metadata "$META" --out "$OUT/u4"
```

`git revert b232c38b31de2dcee2b1e965bb011c90a666044d` 可以单独回退本布局提交，保留父提交 `48766798837d17f20720e261ed4aff7e3bd59e73` 中的来源修复。

headless 矩阵、构建和本次真实窗口检查不能替代完整原生验收。VoiceOver、IME、GPU、设备性能、CI、签名和发布检查均为未执行或未评估。它们不属于本次已验证范围，U5/U6 阶段状态保持不变。

## 2026-12-24 三栏上下边缘对齐

桌面布局提交 `2a7716164fd3c400f3371d7de3cb9e0c37139903` 移除了工作区顶部和底部额外的 `16pt` 留白。宽窗下，侧栏、Feed、分栏线和 Article 详情的顶部对齐到原生标题栏下缘 `y=36pt`，底部对齐到视口下缘。Article 详情主面板不再带独立悬浮卡片外框，内部阅读状态、来源和事件仍按内容分组。窄窗继续纵向排列，工作区滚动视口延伸到窗口底部。

环境为 macOS `27.2.1` ARM64、Rust `1.100.1`、Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。候选程序 `apps/desktop/target/debug/siftivra-desktop` 的 SHA-256 为 `552f94d0dfe6327a44503f25321b51923092d1eced005cbe47fe75e5993c8ad1`。本次通过以下检查：

```text
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check                     PASS
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets      PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings  PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1  185/185 PASS
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target  PASS
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q  48/48 PASS
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py  PASS（扫描 45 个非注册表 Rust 文件）
git diff --check  PASS
```

U3 离线矩阵覆盖五个工作区、两种主题和五个窗口尺寸，共 `50/50` 张采集。原始 manifest 位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-aligned-ui-s8d99u12/u3/manifest.json`，SHA-256 为 `441d376d2381344aa1738fbd8579f7529238b91ff95e5b5ade6955695d00864e`。manifest 将 `app_commit` 绑定到本节提交，将 `binary_sha256` 绑定到上述候选程序，并记录离线网络沙箱和 `native=NOT_RUN`。矩阵命令如下：

```sh
OUT=$(mktemp -d)
META="$OUT/metadata.json"
BIN=apps/desktop/target/debug/siftivra-desktop
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1 > "$META"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3.py \
  --binary "$BIN" --metadata "$META" --out "$OUT/u3"
```

采集尺寸为 `1920×1080`、`1200×820`、`1199×820`、`1200×819` 和 `960×640`。宽窗校验侧栏、Feed、Article 和分隔线的顶底坐标。窄窗校验 Feed、分隔线和 Article 的堆叠次序及底边滚动视口。

另在隔离应用目录和临时 profile 中启动真实 macOS 窗口，通过回环本地 HTTP mock 显示历史搜索结果和注册事件首屏。屏幕检查确认可见的工作区上下边缘与侧栏对齐。mock 服务、文章、事件数据均为本地合成数据。没有连接真实服务。未执行 IME、VoiceOver、Retina 对照、其他系统、性能和发布检查。该单项窗口结果不提升 S2、U5 或 U6 的整体状态。

需要回退这项布局提交时可运行 `git revert 2a7716164fd3c400f3371d7de3cb9e0c37139903`。
