# VNext V1 合成 Feed 软件验收记录

## 候选与范围

候选 `8d3f61ba645b7687fe6d40c10fdd5b9c92ab3ef3`。在 macOS 27.2.1 ARM64 使用 Rust 1.100.1 验证精确暂存内容。覆盖合成响应通过 LatestNews 接口约定检查、适配和领域处理后形成展示数据的路径。宿主负责将响应送回所属请求。此切片未接入 VNext Rune 窗口、用户库或真实服务。

测试覆盖来源分区、同 URL 不同 ID 合并并保留来源观测、同 ID 不同 URL 分离、同时间排序、时间与数量条件、合法空结果、503、部分和无效响应。失败保留对应范围的旧快照。切换来源、节点或请求代际时拒绝过期结果。测试还覆盖选择与滚动锚点、来源别名、毫秒时间边界及 `extra.date`。

## 软件验证

候选的格式、根工作区严格 Clippy、构建、工作区测试和桌面全目标编译检查通过。工作区测试共 494 项，包含 8 项 VNext 测试。独立 Python 身份实验 4 项、Rust 回执实验 16 项通过。实验结果仅覆盖实验实现。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

桌面持久化测试的隔离修复提交为 `583fb87c27ec18886b906af150e271cc0e5307ac`。基线测试复现了共享任务容量引起的失败和超时。修复保留生产环境的 8 个全局任务名额，各测试使用独立的任务所有者。精确候选的桌面默认并行测试 494/494、格式、严格 Clippy 和构建通过。

## 旧运行时模拟采集

提交 `c78931632f6d710d731b67bce1cc636b288240c1` 的树为 `848cd048a620488817200a9ad7d007498fc4af84`。该候选的桌面格式、严格 Clippy、构建和默认并行测试通过，测试为 498/498。视觉测试 53 项及 UI 检查通过。测试覆盖单源刷新后保留目录、空结果重试原来源、切换服务后目录隔离，以及 Rune 计时器回退。

macOS ARM64 原生窗口使用二进制 SHA-256 `b3d7bcf21db651f3988d5b00b11ec0f36022016fa99f25870b6ffaf966e5c629`。加载 All 模拟预览后，目录有 5 个来源，Hacker News 显示 1/2。选择 Hacker News，等待 120 秒后点击一次 Refresh，显示 2/2。打开文章 302 后目录仍有 5 个来源。Return to Feed 恢复 4 篇示例文章。执行 Cmd+Q 后，系统运行应用列表中已无候选进程。任务是否全部回收仍未验证。

桌面检查的复跑命令如下。

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
```

脚本在 1920×1080 和 960×640 检查 Discover 离屏渲染。两种尺寸均找到 Feed、Hacker News 来源行、目录和返回入口，渲染警告列表为空。命令行渲染进程退出时记录过 `worker owner dropped before join`，960×640 运行随后记录任务已回收。离屏结果仅证明渲染，完整任务回收仍待验证。

## 后续验收

V1 整体仍待验收。VNext Rune Feed 与详情、关闭窗口取消、无阻塞界面输入输出、完整 LP-T01/02 矩阵及低频显式只读联调尚未完成。Siftivra 的 Rune 固定版本为 `32ca207`。RoamSend 实验使用 Rune `080b627` 和 Rune Components `bc7a529`。Rune Components 的 `0.1.0` 尚未发布。进入 VNext Rune 接入前需统一两个产品的依赖版本，并验证各自构建。其他平台原生验收仍待完成。
