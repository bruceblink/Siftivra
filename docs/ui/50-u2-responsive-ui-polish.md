# U2 响应式 UI 打磨记录

状态：**本地软件证据 PASS**。本记录绑定代码提交 `c5c76d0` 和 `9b9f935`，用于记录窄 Feed 宽度下的布局修复和响应式验收结果。

## 1. 修复范围

在 `1280×820` 下，Feed 列宽约为 `438px`。toolbar 的 Scope 状态文本、History hero 的搜索动作和状态标签继续横向排列时会越过父容器，并在 Rune tree 中产生 overflow warning。

`ui_geometry::TOOLBAR_STACK_WIDTH` 设置为 `560px`。`toolbar_stacks` 根据 Feed 宽度和宽度布局状态决定是否堆叠内容。

- Feed 宽度小于 `560px` 时，toolbar 的 Scope/Filters 行纵向排列。
- Feed 宽度小于 `560px` 时，hero 的标题、刷新动作和状态标签纵向排列。
- 宽 Feed 继续使用三栏参考布局的横向排列。
- `1200px` 宽度断点、最小窗口尺寸、稳定 key、文案和交互保持不变。

## 2. 软件验收

- `cargo fmt --all -- --check` 通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` 通过，desktop `166/166`。
- `cargo test --workspace --locked -- --test-threads=1` 通过，API `77`、contract `61`、core `45`、storage `61`、crawler `81`、crawler-transport `12`。
- `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q` 通过，`31/31`。
- `PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py` 通过。
- `git diff --check` 通过。

本机 macOS headless 采集覆盖 Feed、selected 和 History 三个场景，以及 `1920×1080`、`1280×820`、`960×640`、`720×480` 四种尺寸，共 `16/16` captures。所有结构树 `warnings=[]`，四次重复 Feed capture 的 `changed_pixels` 均为 `0`。本次 manifest 位于 `/tmp/siftivra-responsive-capture.GjD8nJ/evidence/manifest.json`，SHA-256 为 `b720c773f773393d3d936b1c8a3e4d039fd32d0fe39454f66eca4e9bbcfac6ba`。

## 3. 验收边界

本记录覆盖软件响应式布局和 headless 结构树。真实窗口、macOS CI、原生字体、IME、VoiceOver、Retina、GPU、发行和真实服务请求继续按独立用例记录。
