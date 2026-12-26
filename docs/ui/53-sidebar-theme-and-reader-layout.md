# 侧栏主题切换与阅读布局

## 已批准的 Settings 与 Account 布局

侧栏底部提供 Settings 和 Account 入口。选择入口时，主内容区显示对应面板，侧栏保持可用。Settings 集中放置 LatestNews 地址、来源发现和显式连接操作，并可提供外观设置。打开或关闭面板保留原阅读工作区和选择，不触发服务请求。用户仍须主动执行来源发现或连接。

Account 显示未登录状态。登录、同步和账单在相应服务获得独立批准前显示为不可用。面板不收集凭据。正式账户、同步及旧数据迁移须另行批准。

### macOS 原生窗口检查

使用隔离 profile 和 release 程序，SHA-256 为 `3b53ec9e2c74f65a52568db1ae398bbe41d1841fa36c8e0c9dd42381230c1b68`。在 macOS ARM64 窗口检查深色 Account 和浅色 Settings。Back 的键盘焦点轮廓完整显示。Account 显示未登录，Sign in、Sync 和 Billing 不可用。按 Escape 返回后焦点回到原入口。Settings 连接本地服务后显示反馈，返回时保留原来源和选中的 `Synthetic article 000003`。单独打开面板没有请求测试服务。

本地服务 A 返回 HTTP 503 和 `Retry-After: 300`。随后 Feed 刷新和 Settings 来源发现均显示等待提示，没有新增请求。原有 4 篇文章和选中项保留。等待期间连接服务 B 成功，服务 B 收到 node、sources 和 batch 请求，显示 120 篇文章。检查未请求生产服务。

桌面测试 534 项通过，1 项既有测试默认跳过。桌面格式、严格 Clippy、release 构建及 59 项视觉验证脚本测试通过。

### 离屏视觉采集

提交 `dd1a51e` 的桌面 debug 程序通过 `apps/desktop/tests/visual/capture.py` 采集 32/32 张。Settings 和 Account 共 16 张，覆盖四种尺寸和深浅两种主题，尺寸范围为 `720×480` 至 `1920×1080`。四次重复 Feed 采集的像素差为零，几何数据一致。Manifest 的 SHA-256 为 `b6297aa80b3a7eb903b066772498cef50512a7bcb64274e15b4235fc1d465af1`。

UI token 审核扫描 185 个非注册表 Rust 文件并通过。设计对比度检查为 14/14。离屏采集不覆盖其他平台的原生窗口、输入和辅助技术验收。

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

## 2026-12-24 History 检视区样式统一

桌面提交 `7c515faa4d91e1cb575e827cbf1d1a5fb795fa4d` 将 History 中的 Article、注册事件、Reading 和 Sources 卡片统一到同一组内容边距、表面颜色、边框、圆角和间距。窄窗的滚动和纵向排列保持原样。宽窗的 Article 栏头仍从原生标题区下方 `y=36pt` 开始。空状态保留居中呈现。

提交前以同一篇本地文章和相同滚动位置采集六组画面，覆盖 `1280×720` 与 `960×640` 以及浅色和深色。Article 选中与未选中状态均在宽窗覆盖两种主题；紧凑窗在选中状态覆盖两种主题。Article 元数据卡片的左边缘比事件和摘要卡片多缩进 `18pt`。事件按钮高 `34pt` 且纵向排列，文章阅读按钮高 `36pt`。候选将文章、事件、阅读和来源卡片边缘对齐。事件列表内容改用扁平行和分隔线。上一组、下一组和加载下一页操作放到同一行，按钮高度统一为 `36pt`。焦点样式和受限 Tab、Enter 操作保留。

候选程序 SHA-256 为 `5ee7fb788289dc42de76b0a7146d341a80830bfe1de45687de2e3b1df0bec1f6`。环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。桌面格式、全 target 检查、严格 Clippy、构建和串行测试通过，桌面测试为 `219/219`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `55` 个非注册表 Rust 文件并通过。U3 工作区、主题和窗口尺寸离屏矩阵为 `50/50`。文章详情与阅读操作离屏矩阵为 `4/4`。混合语言与长文本离屏矩阵为 `4/4`。三份矩阵均绑定本节候选提交，原生状态在 manifest 中单独记录为 `NOT_RUN`。

本地几何回放使用 ARM64 `nginx:1.31.9-alpine` 模拟服务，只监听 `127.0.0.1:61008`。六组同状态对照检查选中与空状态、浅色与深色、宽窗与紧凑窗。结构检查确认 Article、事件、摘要卡片的内容边缘相差不超过 `1pt`，共享内容内距为 `18pt`，宽窗 Article 栏头顶边为 `y=36pt`，事件按钮同排且均为 `36pt`。浅色与深色布局坐标一致。对照结果位于本机验收目录 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/`。调整前后的几何摘要 SHA-256 分别为 `0dd4224cbf688cb5f7487f6252d5f3c88d4987b33ebc9c6ee75003bfb7949290` 和 `1193bf16e8e819cb7d4a0c22a498c117649a3b8180b287c4c6df523747332ad1`。对照页面为 `inspector-after-comparison/review.html`，SHA-256 为 `d56ed9be0aefcf6ade8dde9244bd31b2399b28f84a24f76a811e22eb2c3eb3cc`。

同一最终候选程序通过 Computer Use 在真实 macOS 窗口中切换主题。深浅模式之间切换后，选中的 History 文章和事件页均保留。Tab 可以聚焦事件分页操作，Enter 可以翻页。复核后窗口已退出。受限键盘设置没有改动，检查没有访问真实服务。模拟 Compose 容器、网络和本地端口已确认清理。

复跑几何回放需要先启动本地 mock，并使用新的输出目录。

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py

docker compose -p siftivra-event-pages -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/compose.yaml up -d --pull never --wait --wait-timeout 35
python3 /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/compare-history-inspector.py apps/desktop/target/debug/siftivra-desktop /tmp/siftivra-history-style-recheck --require-aligned
docker compose -p siftivra-event-pages -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/compose.yaml down --remove-orphans -t 2
```

需要回退该样式提交时可运行 `git revert 7c515faa4d91e1cb575e827cbf1d1a5fb795fa4d`。本节记录 History 检视区的离屏与 macOS 实机证据，不代表 S2、U5 或 U6 整体完成。其他系统和辅助技术仍需单独验收。

## 2026-12-24 栏头对齐与状态诊断换行

桌面 UI 提交 `5d813bb77f6aedf1104f47c0e939e1d142247937` 统一了侧栏品牌、工作区和文章栏头。栏头在宽窗中从 `y=36pt` 开始，高度均为 `46pt`，标题左对齐，操作靠右。宽窗侧栏采用窗口宽度的 `17%`，并限制在 `216–320pt`。窄窗保留原有侧栏比例和文章纵向排列。三栏顶底边缘继续对齐。

状态提示由横向内容改为可换行布局。提示面板保留完整的 status role 和 label，子消息键根据面板键生成。这个实现也让 UI Gallery 的五条提示各自使用唯一的消息键。

验证环境为 macOS `27.2.1` ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。候选二进制 SHA-256 为 `4a991d32e486f2cd458201808a77273e642b3c9d6c3a914f0ad6519eb7c658c9`。desktop fmt、all-targets check、严格 Clippy、build 均通过。desktop 串行测试为 `189/189`。视觉 Python 测试为 `53/53`，UI token 审核扫描 `47` 个非注册表 Rust 文件并通过，`git diff --check` 通过。

三份正式 headless manifest 绑定到提交 `5d813bb77f6aedf1104f47c0e939e1d142247937`。U3 工作区、主题和尺寸矩阵为 `50/50`，其中宽窗 `30/30`、紧凑窗 `20/20`，manifest SHA-256 为 `1dc12050b2a5d66fe898a8bcf20ab0caeac067c283ec8f693f504cae579a45e5`。每张宽窗采集均校验三个栏头。每张紧凑窗采集均校验两个当前可见栏头。它们的起点均为 `y=36pt`，高度均为 `46pt`。混合语言和长文本为 `4/4`，manifest SHA-256 为 `b081484668a8b596a0990341a2710e1dff83f48671d7d6e9386384d7033f52ef`。文章详情和阅读操作为 `4/4`，manifest SHA-256 为 `659a20731246cfa1bd174db428be35dfa0386cc683710c4f98f801713c982647`。采集根目录为 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-panel-matrix.kfmFC5u4B2/`。

macOS 宽窗实机检查使用 Computer Use 和隔离 profile。检查包括加载四篇本地文章、选择文章、从文章栏头保存、切换主题并确认 `Saved 1` 保留，以及从本地 mock 载入 partial 响应。原生窗口中，完整 status 提示可见，上一批文章和收藏状态仍在。

同一候选程序的 `1920×1080` 和 `960×640` 离屏检查各生成一张截图及结构树。两个尺寸的 status 文本均为两行，完整 label 未截断，提示消息宽度在父面板内，且 `warnings=[]`。该离屏检查不包含上一批 Feed，也不据此判断 Feed 或收藏保留。文件位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-final-qa-yg3q6dqp/`。独立软件检查还确认 Gallery 的五个状态消息键互不相同。

本次只访问 `127.0.0.1:61004` 上的合成 mock，没有请求真实上游，也没有打开文章外链。验收后已停止 mock 容器并移除其 Compose 网络，测试端口和容器均无残留。

回退本项栏头和诊断布局可以运行 `git revert 5d813bb77f6aedf1104f47c0e939e1d142247937`。该项未执行 VoiceOver、IME、其他操作系统或发布检查。S2、U5 和 U6 阶段仍未完成。

## 2026-12-24 History 阅读区滚动与边缘对齐

桌面提交 `d7723c485abe9ccd8eff1e5768c581e1bf000429` 修正了 History 选中文章、空状态和旧缓存错误状态的滚动布局。宽窗的 Article 栏头固定在视口顶部；紧凑窗滚动进入 Article 区域后，栏头固定在该区域顶部，初始 Feed 栏头仍可见。宽窗的 Reading 和 Sources 摘要固定在窗口底边。紧凑窗继续使用单一工作区滚动，摘要随内容滚动。选中文章的事件内容紧接文章元数据。此项没有修改主题颜色令牌。

修改前，匹配事件列表显示第 5–6 篇文章的滚动位置后，离屏布局的 Article 栏头在 `1280×720` 下为 `y=-69.63pt`，在 `960×640` 下为 `y=-149.63pt`，浅色和深色均会发生。隔离的 macOS `960×640` 窗口也显示 Article 标题完全移出视口。候选离屏对照覆盖两种尺寸、两种主题及两种状态：已加载事件列表显示第 5–6 篇文章，以及旧缓存错误下的空 Article。八组对照均通过。八组 Article 栏头均为 `y=36pt`；滚动事件内容后，宽窗和紧凑窗的底部摘要分别保持在 `y=720pt` 和 `y=640pt`。Article、Reading 和 Sources 共用横向边缘。文章元数据到事件卡片的间距为宽窗 `18pt`、紧凑窗 `28pt`。

候选桌面程序 `apps/desktop/target/debug/siftivra-desktop` 的 SHA-256 为 `9c04778c4e404a9bb25cbe205eba1337cbebac6cebbed8f2292fe27c5c74e3cf`。验证环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。桌面 fmt、全 target check、严格 Clippy、build 均通过，桌面测试为 `234/234`；视觉 Python 测试为 `53/53`；UI token 审核扫描 `59` 个非注册表 Rust 文件并通过；`git diff --check` 通过。

三份正式离屏矩阵都绑定提交 `d7723c485abe9ccd8eff1e5768c581e1bf000429`，manifest 中的 `native` 均为 `NOT_RUN`。U3 工作区、主题和尺寸矩阵为 `50/50`，其中宽窗 `30/30`、紧凑窗 `20/20`，manifest SHA-256 为 `a948e1dc4c6de38bfec8c9978532f9bb41cf6276e2ea4c67bf060fe2d82bc828`。文章详情矩阵为 `4/4`，manifest SHA-256 为 `31408f19b6b7498647db5979969aec65eb354696f948de4e94740f295a9d3df5`。混合语言和长文本矩阵为 `4/4`，manifest SHA-256 为 `a447b0a35ccddc2f68aadab5ed538c641b905082b23345d629207d4371e26c0c`。选中和旧缓存错误的八组离屏对照结果位于 `/tmp/siftivra-history-style.7fj2kQP1/`：`v2-selected/comparison.json` SHA-256 为 `5a330344e4efb89600e1a07ed2779cbdf99d088a4d1afc80e5fadc78e2e395f3`，`v2-stale/comparison.json` SHA-256 为 `6b79ae25de66ce59d4d12453090d7fe69699e4f56a16b185d155779b47a35d28`。

Computer Use 在同一候选程序的 `1280×720` 和 `960×640` macOS 窗口中复核了最终布局。宽窗深色切换到浅色后，事件行和页码保持不变。真实滚轮可在受限的 History 检视区中浏览；上一页和下一页操作仍显示在固定摘要上方。本地模拟服务的首次下一页响应为空；客户端继续请求后，状态显示为 `Loaded articles 5–8 of 11`。宽窗深色旧缓存错误保留完整错误提示，Article 为空，顶边与底部摘要仍对齐。紧凑浅色视图滚动进入 Article 区域后显示固定栏头和第 5–6 篇文章；向上滚动后可回到查询栏和选中结果。实机复核使用了隔离应用实例，结束后已退出。

本地 HTTP 模拟服务使用 ARM64 `nginx:1.31.9-alpine`，浏览端口为 `127.0.0.1:61008`，旧缓存错误端口为 `127.0.0.1:61007`。验收后已删除容器和网络，并确认两个端口关闭。没有请求真实来源。未执行手动拖动、VoiceOver、IME、其他系统、性能和发布检查。真实窗口结果与 `native=NOT_RUN` 的离屏 manifest 分开记录；本节不改变 S2、U5 或 U6 的整体状态。

复跑离屏检查时使用新的输出目录：

```sh
OUT=$(mktemp -d)
META="$OUT/metadata.json"
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1 > "$META"
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3.py --binary apps/desktop/target/debug/siftivra-desktop --metadata "$META" --out "$OUT/u3"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u4_detail.py --binary apps/desktop/target/debug/siftivra-desktop --metadata "$META" --out "$OUT/u4"
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3_mixed.py --binary apps/desktop/target/debug/siftivra-desktop --metadata "$META" --out "$OUT/mixed"
git diff --check
```

需要回退本次 History 阅读区布局时可运行 `git revert d7723c485abe9ccd8eff1e5768c581e1bf000429`。

## 2026-12-24 浅色工作区表面调整

桌面提交 `ca44f215056e1119e42464ad9c0d988fc8471312` 将浅色模式的侧栏和阅读摘要从纯白改为冷中性色，减弱与工作区背景之间的色块差。浅色边框 `#7B8492` 用于侧栏主题开关、侧栏搜索、远端地址、History 查询和 Article 栏头图标操作。装饰线使用较淡的颜色。浅色选中状态和焦点仍使用原语义令牌。

同一批离屏截图中的工作区底色为 `#F0F1F4`。调整前侧栏和阅读摘要为 `#FFFFFF`，各自与底色的对比度为 `1.1294:1`。候选侧栏改为 `#F2F3F6`，与底色的对比度降至 `1.0179:1`。候选摘要卡为 `#F4F5F7`，对比度为 `1.0353:1`。搜索框使用填色 `#F7F8FA` 和边框色 `#7B8492`。调整前的边框与填色对比度为 `1.3454:1`，候选为 `3.5558:1`。修正后的令牌测试分别检查浅色背景、侧栏、卡片、输入表面和选中表面上的文字对比度不低于 `4.5:1`，交互边界与焦点对比度不低于 `3:1`。

对照覆盖 Feed `1280×820` 浅色、History `1280×820` 和 `960×640` 浅色，以及 History `1280×820` 深色。四组的控件 role、标签和几何边界完全一致。三组浅色截图记录相同结构下的像素变化；深色 History 的像素差为 `0/1,049,600`。前后画面对照见 [浅色表面样式预览](</Users/bruceblink/.codex/visualizations/2026/12/23/01a2a36c-dd57-78b3-b02e-e7e70525dafd/light-surface-polish/review.html>)。机器可读比较结果位于 `/tmp/siftivra-light-polish.wYibzDAm/comparison.json`，SHA-256 为 `49323bd150e91b2f348987d45b89000825c7d5c7030aacadeeb6e1fb78b68a2f`。候选程序 SHA-256 为 `1c0ec51f38d43780ccbc08b9913ebe6c989a2b3751b16eefaf3e10c33f1330a2`。

desktop 格式、全目标检查、严格 Clippy、构建和串行测试均通过，桌面测试为 `243/243`。Python visual 为 `53/53`。UI token audit 扫描 `62` 个非注册表 Rust 文件并通过。该候选在 macOS 锁屏期间通过离屏软件检查，没有执行真实窗口验收。

正式 U3 工作区、主题和尺寸矩阵为 `50/50`，manifest SHA-256 为 `026303d4e15b4d8b6b93f9cd33c400013cd1d339522528519beb2c044a6a5ab6`。U4 detail 为 `4/4`，SHA-256 为 `f88915f0c900ab3a226eaab5cd4edf664708004cb32be984304c49774f0d7567`。U3 mixed 为 `4/4`，SHA-256 为 `1f69359c8862a59f2db28162fd0b16a5467f4f650d858524ce9979f88eaccbd6`。三份 manifest 均记录 `PASS`，绑定 `app_commit=ca44f215056e1119e42464ad9c0d988fc8471312`，`native=NOT_RUN`。采集目录分别为 `/tmp/siftivra-light-polish.wYibzDAm/official-u3/`、`official-u4/` 和 `official-mixed/`。提交 `ca44f215056e1119e42464ad9c0d988fc8471312` 已推送至 `origin/main`，远端分支读回值一致。

## 2026-12-24 浅色工作区对齐与表面整理

UI 候选以 `d498507` 为基线，提交 `27632f7a64d478ffbe35a1a9e31667407837c298` 已推送到 `origin/main`。`git ls-remote --heads origin main` 读回相同 SHA，检查时本地和远端分叉数为 `0 0`。候选程序 SHA-256 为 `738d241a8b636ac5b580e187a7c2ec3a9a7ff25e5ad84918ca6931486ba1d2f1`。

浅色画布、侧栏、未选中导航、摘要和事件内容使用相同填色，与相邻画布对比度为 `1.0000:1`。宽屏 `1280×820` 中，Article 内容和底部摘要都从 `x=696.38` 开始，面板底边为 `y=820`。History 紧凑视图的正文与摘要共用左边缘。文字操作保留链接色、悬停反馈和键盘焦点。文本输入边界对比度为 `3.2534:1`，侧栏导航焦点对比度为 `4.9106:1`。修改前 Rune 默认焦点颜色对浅色底色只有 `1.79:1`。语义令牌测试检查文本至少 `4.5:1`，必要输入和图标控件边界、焦点至少 `3:1`。装饰分隔线继续使用低对比度令牌。

完整候选通过 `cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check`、`cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets`、`cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings`、`cargo build --manifest-path apps/desktop/Cargo.toml --locked` 和 `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`。桌面测试 `247/247`。Python visual 为 `53/53`，UI token audit 扫描 `62` 个 Rust 文件并通过，批准的原型 WCAG 脚本为 `14/14`。机器可读六场景比较结果 SHA-256 为 `7efdaf3aabe7203540577371678a62eef43f93672a382dd047db39c02c3dc6e3`。Feed 和 History 深色 `1280×820` 对照都没有像素变化。

U3 工作区、主题和尺寸为 `50/50`，manifest SHA-256 为 `1227b9679ffa9aa390e6b5782b65b717b8ef80454100194d6f8a5ada5e66c448`。U4 detail 为 `4/4`，SHA-256 为 `495ca5967b3f922a6b7e0ac753900ab15e6c01b3c5658149653228dcafcd8bc1`。U3 mixed 为 `4/4`，SHA-256 为 `0410de7d0c423bf2848935b3bda825f1d25bcad329511975852a062186d30399`。三份 manifest 的 `app_commit` 均为 `27632f7a64d478ffbe35a1a9e31667407837c298`，`native` 均为 `NOT_RUN`。采集目录在 `/tmp/siftivra-s2-remote-bound.d8c7t0Ji/polish-u3/`、`polish-u4/` 和 `polish-mixed/`。

macOS `27.2.1` ARM64 原生窗口检查使用隔离的应用实例。初版候选程序 SHA-256 为 `8af1ee11857ff1c8af34fd6d8303e16e908bdf7fe4bd6a63be05642e7553ea9a`。Feed 首次加载在深色模式检查，切换浅色后检查文章选择和收藏。History mock 视图检查查询、文章行和事件详情，并确认深浅色往返时选中文章和事件仍保留。最终候选程序 SHA-256 为 `738d241a8b636ac5b580e187a7c2ec3a9a7ff25e5ad84918ca6931486ba1d2f1`，又通过 Feed 原生冒烟检查，覆盖加载、选择和主题切换。回环服务使用 ARM64 `nginx:1.31.9-alpine`，端口 `61018`。History 查询和事件读取均返回 HTTP `200`。服务清理后确认端口关闭。脱敏 HTTP 记录 SHA-256 为 `921cc5bc4f7ab0dd1172e017577944c59919982ad46e153ce0a70aff2c4e54d3`。前后对照预览见 [浅色工作区整理](</Users/bruceblink/.codex/visualizations/2026/12/23/01a2a36c-dd57-78b3-b02e-e7e70525dafd/light-workspace-refinement/review.html>)。

完整 VoiceOver、IME、手动窗口拖动、其他系统和发布检查尚未执行。三份离屏 manifest 中的 `native=NOT_RUN` 保持不变。本次记录不改变 S2、U5 或 U6 整体状态。

## 2026-12-24 浅色工作区层级与对比度调整

运行时代码提交为 `da2cee44c433d1f646546c32712d25736e65bb23`。调整前的运行时基线为 `60aa777`，其后仅增加验收文档 `7ae2f7c`。候选程序 SHA-256 为 `04fecd2bc4367c5cde9281784abc7fe507f6b8aa8ad611c2f9245e4c4106648d`。

浅色画布、侧栏和摘要共用 `#F6F7F9`，相邻表面对比度为 `1:1`。选中填色与画布的对比度由 `1.0905:1` 降至 `1.0804:1`。选中导航通过图标颜色和字重提示状态，文章行保留左侧标记。栏头、分栏和摘要使用 `1.2949:1` 的装饰线。输入轮廓与画布的对比度为 `3.2933:1`，选中标记与选中背景为 `4.789:1`。焦点对比度为 `5.174:1`。链接与画布为 `5.6571:1`，次要文字与选中背景为 `5.2016:1`。测试继续检查文字至少 `4.5:1`、必要交互轮廓和焦点至少 `3:1`，并计算悬停和按下颜色的透明叠合。

六组离屏对照覆盖 Feed 和 History 宽窗浅色、宽窗深色，以及 History 紧凑浅色和焦点浅色。控件角色、点击区域和文字位置一致，选中字重变化使文字宽度发生变化。两组深色画面像素差均为零。机器可读比较结果位于 `/tmp/siftivra-s2-history-display.dEAClCsJ/paper-comparison.json`，SHA-256 为 `cfd74752746a67fde4bbdd28d94338f71a49306f79480089ca74c190ddf4216c`。画面对照见 [History 调整前](</Users/bruceblink/.codex/visualizations/2026/12/23/01a2a36c-dd57-78b3-b02e-e7e70525dafd/light-workspace-hierarchy/history-wide-light-before.png>)和 [History 调整后](</Users/bruceblink/.codex/visualizations/2026/12/23/01a2a36c-dd57-78b3-b02e-e7e70525dafd/light-workspace-hierarchy/history-wide-light-after.png>)。

隔离候选通过 `cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check`、`cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets`、`cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings`、`cargo build --manifest-path apps/desktop/Cargo.toml --locked` 和 `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`。桌面测试为 `257/257`，Python visual 为 `53/53`。UI token audit 扫描 `65` 个 Rust 文件并通过，批准的原型对比度检查为 `14/14`。

macOS `27.2.1` ARM64 真实窗口通过 Computer Use 检查浅色 Feed 刷新、选中和收藏，以及深浅色往返后的选择保留。History 本地查询返回 HTTP `200`，选中视图和输入焦点正常。模拟事件返回 HTTP `404`、搜索返回 HTTP `503` 时，界面显示错误并保留旧结果。隔离服务使用 ARM64 `nginx:1.31.9-alpine`，仅监听 `127.0.0.1:61036`。服务已清理，端口已关闭。脱敏 HTTP 记录 `paper-native-http.log` 的 SHA-256 为 `2ba7988508bb256238dcf34d8b641ca5b9a3721a0a132e72edb89b96a4d018a3`。没有请求生产服务。

正式 U3 工作区、主题和尺寸矩阵为 `50/50`，manifest SHA-256 为 `98fa4835ed650d8d41a83b71ffca7ad4447b7b9440e00b6ee5646d3ce70921ca`。U4 detail 为 `4/4`，SHA-256 为 `7334a99c534c5450d1cd8c3db47f8344299a798411b184df51e93de3030e4f6e`。U3 mixed 为 `4/4`，SHA-256 为 `4b2a8ba5ac788571a88b332699ca15f7de583bdb2724ece7375c9c5d94e82eac`。三份 manifest 均记录 `PASS`，绑定 `app_commit=da2cee44c433d1f646546c32712d25736e65bb23`。采集目录位于 `/tmp/siftivra-s2-history-display.dEAClCsJ/` 下的 `paper-u3/`、`paper-u4/` 和 `paper-mixed/`。另在离屏 Rune 检查来源选择、Rust Blog 筛选和文章选择，均通过。

提交 `da2cee44c433d1f646546c32712d25736e65bb23` 已正常推送至 `origin/main`。`git ls-remote --heads origin main` 读回相同 SHA，检查时本地与远端分叉数为 `0 0`。

完整 VoiceOver、IME、手动窗口拖动、其他系统和发布检查尚未执行。离屏 manifest 的 `native=NOT_RUN` 与上述独立原生窗口结果分别记录。本次调整不改变 S2、U5 或 U6 的整体状态。
