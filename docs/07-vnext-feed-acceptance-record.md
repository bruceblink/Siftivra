# Siftivra V1 合成 Feed 软件验收记录

## 候选与范围

候选 `8d3f61ba645b7687fe6d40c10fdd5b9c92ab3ef3`。在 macOS 27.2.1 ARM64 使用 Rust 1.100.1 验证精确暂存内容。覆盖合成响应通过 LatestNews 接口约定检查、适配和领域处理后形成展示数据的路径。宿主负责将响应送回所属请求。此切片未接入本轮 Rune 窗口、用户库或真实服务。

测试覆盖来源分区、同 URL 不同 ID 合并并保留来源观测、同 ID 不同 URL 分离、同时间排序、时间与数量条件、合法空结果、503、部分和无效响应。失败保留对应范围的旧快照。切换来源、节点或请求代际时拒绝过期结果。测试还覆盖选择与滚动锚点、来源别名、毫秒时间边界及 `extra.date`。

## 软件验证

候选的格式、根工作区严格 Clippy、构建、工作区测试和桌面全目标编译检查通过。工作区测试共 494 项，包含 8 项本轮实现的测试。独立 Python 身份实验 4 项、Rust 回执实验 16 项通过。实验结果仅覆盖实验实现。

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

## 本地视图与依赖验证

提交 `70977e13e514d93e11b8dc33df2187a5c435a94a` 的树为 `908a5e34e5e72c25bfa6a7dfd54ea9da97cd7fbe`。本地搜索检查文章的全部来源观测。刷新后保留仍存在的选择，文章消失时清除选择。原滚动锚点消失时，选择原列表中最近的保留行。切换节点时清除旧位置。有效空结果清空列表，失败保留同范围快照。取消同范围请求时保留已有诊断。格式、严格 Clippy、构建、根工作区测试 498 项和桌面全目标编译检查通过。窗口与完整生命周期仍需原生验收。

在临时导出的 Siftivra `fdbd48a` 中，使用 Rune 和 Rune Kit Core `080b6271e3f0d3e15b2d7c0a718265217a6a8084`、Rune Components 和契约 `bc7a5291bcbfc8a2a7564adae6aaf68c41b417f2`。Rust 1.100.1、macOS ARM64 下，桌面编译检查、构建和默认并行测试通过，498/498。现有桌面尚未使用 Rune Components，编译报告该依赖未使用。临时锁文件 SHA-256 为 `5f240616c906c2fed800abbc30940d7027420c4145d400ba2d18d6ea07d52095`。

RoamSend `7113595` 的 R0 实验使用相同依赖。Rust 1.99.1、macOS ARM64 下，全目标编译检查、构建和 6 项测试通过。R0 锁文件 SHA-256 为 `90b0d16297062e4c9cd5b7f2eed410d13f7ce7cb793d3a43b7365045c9900bd8`。复跑使用以下命令，Siftivra 在临时导出目录使用重新生成的锁文件。

```sh
cargo check --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline
# 在 RoamSend experiments/rune-r0 目录执行
cargo check --locked --offline --all-targets
cargo build --locked --offline
cargo test --locked --offline
```

Rune Components 远端 `ad737fc9be82bda3a14175081ef9da32b34e2dd4` 的策略仍将 0.1.0 标为未发布，`production_integration=false`。以上验证说明候选依赖可以共同编译。正式接入须核验发布策略和两个产品的实际锁文件，并验证组件使用及原生窗口。

## 来源批量响应对照

提交 `11f4834dc48bc8dc5080e91a886e29b431ee42e1` 的树为 `08c61ad67c7bb83ac4bb3fbc0a50b8a2da0501e5`。格式、严格 Clippy、构建和根工作区 500 项测试通过。Rust contract 与 API 分别通过 20/20 个合成向量。样本 SHA-256 为 `ea4a532fdc7ca8661e27cb31b7bf8c17ebb944fbc104ad3969097bd86acbe85f`。

使用 Node 24.22.2 对照 LatestNews `de296df70c427be159539793e03f533a9208a96a` 的响应验证函数。脚本核对 `tsx` 4.23.15 和 `zod` 4.6.7 与该版本锁文件一致。20 个向量中 19 个结果相同。遇到未知错误码时，Rust 保留该码供后续读取，LatestNews 的 TypeScript 验证拒绝该响应。此差异已在样本中记录。

```sh
node scripts/check_source_batch_parity.mjs /Users/bruceblink/Project/LatestNews
```

本次对照覆盖验证函数中的选择条件回显。后续的服务端选择条件展开验证见本文的固定版本对照记录。完整 LP-T01 仍待验证。

## 来源失败诊断

提交 `6367a8ee1f786b38715cf08fece5e08e9e7f6276` 的树为 `0bca2a8a65e9bb6f6c96d5203f080b7246b75c1d`。在 macOS 27.2.1 ARM64、Rust 1.100.1 下，格式、严格 Clippy、构建、根工作区 504/504 项测试和桌面全目标编译检查通过。本轮 API 测试 13/13 通过。

通过验证的同范围失败响应提供安全的请求来源 ID、类型化原因和遗漏标记。HTTP 错误仅保留状态码。未知错误码使用通用来源原因，诊断不保留响应中的任意文本或不安全的来源 ID。迟到的响应不能修改诊断。无效的响应只产生通用失败状态，不能提供来源诊断。陈旧和部分响应保留同范围已接受的数据，取消同范围请求时保留上次诊断。诊断目前可供软件层读取，Rune 界面接入仍待验证。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

## 显式连接与来源查询

提交 `b774876a2cdc120cb81e5168e812e0ac76bb2400` 的树为 `efca3c66c950d3bb6752b7af513397e29c1c77d9`。在 macOS 27.2.1 ARM64、Rust 1.100.1 下，根工作区格式、严格 Clippy、构建和默认测试 513/513 通过。本轮 API 测试 20/20、桌面全目标编译检查通过。两个 Cargo.lock 未变。

本地测试响应先返回节点，再返回来源目录。调用方显式选择来源后，连接才请求固定批量读取接口。请求 ID 和响应 ID 必须一致。端点与节点身份、账户范围、用户配置范围共同限定请求和快照。测试覆盖来源重定向、禁用和未知 ID，空目录不发起文章请求。传输失败保留同范围数据，有效空结果清空列表。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline
cargo test --locked --offline -p siftivra-api --lib vnext_feed
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

节点声明和本地账户范围不证明用户已认证。实际认证、Rune 窗口交互和真实服务联调仍待验证。

## 读取任务生命周期

提交 `842b00e5a8abe74b02f5c9b67414950734772bc3` 的树为 `9fe38126dc3420aca601a4f71a37f3ce1775d97c`。在 macOS 27.2.1 ARM64、Rust 1.100.1 下，根与桌面工作区的格式、严格全目标 Clippy、锁定依赖的离线构建和默认并行测试均通过。根工作区 521/521，新增 Worker 测试 8/8，桌面 498/498。

生产环境最多使用两个读取任务通道。每个通道最多保留一个执行中任务、一个等待任务和一个完成结果。通道满时返回 `Busy` 并保留已接纳任务。测试覆盖取消、丢弃结果、过期任务被替换、节点发现期间关闭后跳过目录请求，以及任务异常退出。任务异常退出有独立的回收结果。关闭使用固定截止时间，重复关闭不延长期限。只有实际等待任务结束后才报告回收成功，超时任务仍由原所有者保留。销毁 Worker 时启动清理。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline
```

这些结果来自本地测试响应。取消不会中断已经阻塞的传输。任务所有者等待传输完成或达到传输超时，测试通过控制传输的阻塞和释放验证回收。原生窗口关闭回调和真实服务联调仍待验证。账户字段仅用于本地范围划分。V1 整体验收尚未完成。

## 临时构建的 macOS 原生窗口验证

基于 Siftivra `972ef3f4ac6e2bb16b5dd0c6feb7bd0e1d11e125` 的临时导出，树为 `6eda8f8cb4383d7b34ccb705cecd10a93b31da33`。使用 Rust 1.100.1、macOS 27.2.1 ARM64。临时桌面锁文件 SHA-256 为 `5f240616c906c2fed800abbc30940d7027420c4145d400ba2d18d6ea07d52095`。Rune 和 Rune Kit Core 固定为 `080b6271e3f0d3e15b2d7c0a718265217a6a8084`，Rune Components 和契约固定为 `bc7a5291bcbfc8a2a7564adae6aaf68c41b417f2`。在临时桌面工作区执行下列检查。

```sh
cargo check --locked --offline --bin vnext_probe
cargo build --locked --offline --bin vnext_probe
cargo clippy --locked --offline --bin vnext_probe -- -D warnings
```

原生窗口首轮二进制 SHA-256 为 `ec265f1ebb8659a4f48307e14babbf2df8269981a25dfee4ddaa8b3ebc104168`。点击 Connect 后显示 Research、Systems 和禁用的 Archive。点击 Refresh 前没有发起批量请求。刷新后显示 4 篇文章、5 条来源观测。打开 Shared release notes 可查看 research-1 和 systems-1。搜索 engineering 后仅显示 Systems engineering brief，原选择清除。选择 Last hour 并刷新后显示 3 篇。选择 Systems 并刷新后显示 2 篇，来源目录保留。恢复全部来源和时间后显示 4 篇。部分失败保留同范围的 4 篇并显示 Retained(Partial)。有效空结果清空列表并保留目录。Cmd+Q 后窗口退出。

另一次原生测试在节点请求阻塞时执行 Cmd+W。窗口显示 Connecting，关闭后释放节点请求。日志只有 `node_enter id=3` 和 `node_released id=3`，没有目录或批量请求。生命周期日志记录 `cleanup_begin_closed` 和 `worker_join Reaped`。该结果覆盖受控阻塞传输和窗口关闭路径。

首轮窗口检查发现探针标题区域高度和位置偏差。修正后原生二进制 SHA-256 为 `2bb47e11dd87be0111a744721add4e048a93a3693b9f19e0167bab55fb960ce2`，构建和严格 Clippy 检查通过。1280×800 原生窗口显示贯穿窗口的标题栏，将系统共享控件与三个区域的标题分开。切换浅色后，4 篇文章及详情中的两个来源标识仍可见。

修正后的原生窗口启动时显示连接提示，Refresh 在连接前禁用。连接期间两个操作均禁用。连接成功后显示来源目录和选择来源后刷新提示。受控部分失败保留 4 篇及已选详情，提示保留旧文章并可刷新重试。有效空结果保留目录，清空列表和详情，提示更改筛选或刷新。再次在节点请求阻塞时关闭窗口，日志记录 `window_closed`、`cleanup_begin_closed`、`worker_join Reaped`。传输日志仅含节点进入和释放，没有目录或批量请求。系统运行应用列表中已无两个候选进程。

离屏脚本另在 1280×800 深色和 960×640 浅色下检查完整详情，两个场景均无渲染警告。标题栏起点为 y=0、高度为 36，三个区域从 y=36 开始，Siftivra、Feed 和 Article 标题的 y=63、基线为 86。离屏结果仅用于核对几何位置，原生关闭结果来自上述真实窗口。

紧凑布局修正后的二进制 SHA-256 为 `aa71952014502b085c833dbb4d9fbcbea262a02cfca5db8c947e203dce901b16`。构建和严格 Clippy 通过。960×640 浅色离屏检查显示 Archive 与 Unavailable 各自完整显示，Dark 主题操作文字位于按钮内，三个标题仍为 y=63、基线为 86，渲染警告为空。1280×800 与 960×640 离屏场景均无渲染警告。最终候选在 1280×800 原生窗口连接后显示目录，Archive 在无障碍树中保留完整名称和禁用状态。刷新后显示 4 篇文章，Shared release notes 详情包含两个来源标识。切换浅色后文章和来源标识仍可见，Cmd+Q 后系统运行应用列表中已无候选进程。960×640 仅完成离屏检查。

```sh
# 在临时桌面工作区，使用测试脚本和临时输出路径
cargo run --locked --offline --bin vnext_probe -- --size 1280x800 --scale 1 --at <seconds> --script <input.json> --snap <output.png> --tree <output.json>
cargo run --locked --offline --bin vnext_probe -- --size 960x640 --scale 1 --at <seconds> --script <input.json> --snap <output.png> --tree <output.json>
```

产品验收按用户完成的任务检查。启动时应让用户知道当前离线，并能找到连接入口。连接后应显示所选来源和时间范围，便于判断列表为何变化。刷新失败时应说明原因并保留同范围文章，有效空结果应明确显示无文章。来源目录应保留，用户可以切换来源。详情应显示合并文章的来源与各自的文章标识。标题栏与内容区的高度、边距和对齐也需在真实窗口核对。首轮结果覆盖上述交互路径，正式界面仍需验证提示文字和布局。

## V1 本地 HTTP 回环回归

以 `6becf5c68cc656716191b3e0d391cf9ca91675a5` 为基线，测试文件 `crates/siftivra-api/tests/vnext_feed_loopback.rs` 的 SHA-256 为 `d064c29a37a707f7a0f7980e4f4e1fb1d3b72b039227ecb6e4715e38e287157b`。在 macOS 27.2.1 ARM64、Rust 1.100.1 下，通过真实 `UreqTransport` 和读取任务访问临时回环 HTTP 服务。服务只返回合成数据，测试结束后等待服务线程和读取任务退出。

`native_feed_preserves_provenance_and_scope_on_partial_failure_and_empty` 验证先读取节点和目录，显式刷新后才提交批量请求。测试核对 GET、POST、来源、时间和数量。规范 URL 相同的文章合并并保留两条来源观测。部分失败保留原列表、选择和来源诊断。HTTP 503 保留原列表和选择。合法空结果清空列表和选择，目录仍可用。

`switching_endpoint_drops_a_late_native_response` 在首个服务的批量响应阻塞时切换服务。旧响应不进入新范围，跨连接使用的票据被拒绝且不发请求。第二个服务的有效响应正常展示。两个测试均通过。这些结果覆盖显式 Feed 查询的本地回归。完整 LP-T01/02 矩阵、正式窗口接入和真实服务联调仍需分别验收。

```sh
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback
cargo clippy --locked --offline -p siftivra-api --test vnext_feed_loopback -- -D warnings
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

上述检查均通过。根工作区测试共 523 项通过，包含新增的 2 项回环测试。桌面命令仅验证全目标编译。

## V1 固定版本来源选择对照

以 Siftivra `f4d7356407e0303a3c65e23ebc8b91d37ffd2356` 为基线，对照 LatestNews `de296df70c427be159539793e03f533a9208a96a`。在 macOS 使用固定 Git 导出运行实际 TypeScript 选择函数、批量解析、响应构建和验证函数。测试注入内存读取与缓存函数，并使用系统沙箱禁止网络。未运行 HTTP 路由，未访问真实来源。

对照覆盖显式来源与别名、`source` 和 `sources` 合并、未知和禁用来源、栏目与类型展开、混合及无效选择条件、时区和数量回显、合法空结果、部分失败和后台等待。Rust 适配器与上游生成的 19 个场景结果一致，其中 11 个有效、8 个无效。生成的 JSON 文件 SHA-256 为 `64981b3920f8d5bd4c9a21966fd3643abf850a024b6842f0bdebc96b96d27579`。Node 24.22.2、`tsx` 4.23.15、`zod` 4.6.7 和 `h3` 2.0.8 用于本次验证，依赖版本与上游锁文件一致。原有 20 个响应向量仍有 19 个结果一致。未知错误码的差异见前述记录。

后台等待时，上游可在 `omittedSourceIds` 中列出来源并返回空 `errors`。本地 HTTP 回环测试使用真实 `UreqTransport` 复查该情况，确认客户端保留 3 篇旧文章和当前选择，并为来源生成 `Omitted` 诊断及 `omitted=true`。更新后的测试文件 SHA-256 为 `7c14052d99cb7bdfc370968629618090dc765e37ed9a544af3ceccf4bc780cec`，回环测试 2/2 通过。

```sh
: "${LATESTNEWS_CHECKOUT:?Set LATESTNEWS_CHECKOUT to the local LatestNews checkout}"
oracle_path=$(mktemp)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' \
  node scripts/check_source_batch_parity.mjs "$LATESTNEWS_CHECKOUT" \
  --selection-fixtures "$oracle_path"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$oracle_path" \
  cargo test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback
rm "$oracle_path"
```

根工作区格式、严格 Clippy、构建、测试及桌面全目标编译检查均通过。根工作区测试为 523 项通过，另有 1 项对照测试默认忽略。该测试使用生成的 JSON 单独执行并通过。

此对照保留已批准的桌面基线 `c789316`。验证范围限于固定版本的合成场景。完整 LP-T01/02、正式窗口接入、真实服务联调及发行仍须分别验收。

## 缓存列表滚动位置恢复

基于 Siftivra `134c83acaa2a1e1844aba78f598b4be2c72bbedc`。本次修复纯核心中的缓存列表切换和刷新位置。已批准的桌面基线 `c789316` 保持原样。验证使用合成文章和请求结果。

- `switching_to_cached_query_restores_anchor_before_refresh_or_failure` 先缓存筛选结果，再回到完整列表并记录滚动位置。切回缓存列表时，原锚点已不在该列表。修复前，界面立即显示缓存列表，锚点仍指向已消失的文章。修复后，客户端立即选择原列表中最近的保留文章并重置行内偏移。刷新返回 HTTP 503 时保留该位置和仍可见的文章选择。
- `refresh_uses_position_in_displayed_cached_query_after_switch` 在缓存列表刷新期间改变滚动位置，再返回不含该文章的新结果。修复前，恢复过程使用切换前的列表顺序，无法找到新锚点。修复后，客户端根据当前显示的缓存列表选择最近的保留文章。相同文章仍存在时保留行内偏移。

两个回归测试在修复前失败，修复后通过。核心文件 `crates/siftivra-core/src/vnext/feed.rs` 的 SHA-256 为 `1639a08938162d5427ca1c75326fb6a60cc673a18fe75e40456c0b645e7f34c0`。视图测试文件 `crates/siftivra-core/src/vnext/feed/view/tests.rs` 的 SHA-256 为 `b2f920cb4cd39621ea1799c0006ee609899ea196d2faaf80b3372143e5962de6`。

```sh
cargo test --locked --offline -p siftivra-core --lib vnext::feed::view::tests::
cargo clippy --locked --offline -p siftivra-core --all-targets -- -D warnings
```

以上视图测试 7/7、核心严格 Clippy 和 `git diff --check` 通过。在 macOS 27.2.1 ARM64、Rust 1.100.1 下，精确候选的根工作区格式、严格全目标 Clippy、构建、默认并行测试和桌面全目标编译检查均通过。根工作区 525 项通过，另有 1 项生成测试数据后单独执行的对照测试默认忽略。该对照测试已单独执行，19 个来源选择和响应场景均一致。复跑命令如下。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

此结果覆盖核心软件行为。完整 LP-T02 和正式窗口滚动验收仍待完成。

## 缓存列表最近使用顺序

基于 Siftivra `158d66354fcdae9ad4467d9722780576d68ebb02`。本轮实现的内存中最多保留 16 个完整查询快照。每个快照仍按端点、节点、账户、配置、来源、时间和数量范围区分。已批准的桌面基线 `c789316` 保持原样。

`revisiting_a_snapshot_protects_it_from_eviction_on_later_refresh` 先填满 16 个快照，再查看第一个并取消刷新。原实现按查询键顺序删除快照，加入第 17 个时丢失刚查看的列表。候选记录最近查看的请求代际，加入新快照时删除最久未查看的一个。测试还检查重新查看的列表在 HTTP 503 后保留，以及被删除的列表不再命中。

`cached_empty_results_remain_distinct_from_other_scopes` 使用合法空结果检查范围隔离。切换节点后不显示原空快照。返回原节点时，失败重试仍将该空结果识别为已保留的快照。

核心文件 `crates/siftivra-core/src/vnext/feed.rs` 的 SHA-256 为 `931fdadac7e116beb0ad3689a6e6b0fe4b9e720e9f03867fa76e72ec1982edfc`。公开接口测试文件 `crates/siftivra-core/tests/vnext_feed_cache.rs` 的 SHA-256 为 `87a4550b8d2a2c8f3d837f35fac5bef4219c99d45c261c572c546ea340b92051`。缓存测试 2/2、核心严格 Clippy 和格式检查通过。

在 macOS 27.2.1 ARM64、Rust 1.100.1 下，精确候选通过根工作区格式、严格全目标 Clippy、构建、默认并行测试和桌面全目标编译检查。根工作区 527 项通过，另有 1 项对照测试默认忽略。使用单独生成的测试数据执行该测试后，19 个来源选择和响应场景均一致。复跑命令与上一节相同。

本次变更仅涉及核心内存快照。回退该项变更会恢复原来的快照淘汰顺序。桌面布局、旧客户端和持久数据不在本次变更范围。完整 LP-T02 和正式窗口验收仍待完成。

```sh
cargo test --locked --offline -p siftivra-core --test vnext_feed_cache
cargo clippy --locked --offline -p siftivra-core --all-targets -- -D warnings
```

## 多来源分批读取

基于 Siftivra `005cf47232738773d3244a1a7d87d192c8919d07`。本次在核心和读取任务中实现最多 512 个来源的刷新。每个 HTTP 请求最多包含 100 个来源，最多顺序发送 6 批。各批共享可选的 UTC 起始时间和每来源数量限制，并核验各自的请求身份、来源与筛选回显。旧运行时的分批规则见[来源请求分批验收](s2-source-request-batching-acceptance-record.md)。

读取任务保留单通道所有权，为每批分配独立请求 ID。全部批次成功后才发布完整结果。任一批次失败、部分返回或陈旧时停止后续请求，保留同一查询范围的旧列表。已请求但无法核验的来源标为 `Unverified`，尚未请求的来源标为 `NotRequested`。经过验证的来源诊断保留原有含义。每次发送前检查取消状态。已经阻塞的调用仍由读取任务持有，直到返回或传输超时后回收。界面线程不执行网络读取或等待回收。

核心文件 `crates/siftivra-core/src/vnext/feed.rs` 的 SHA-256 为 `564b475581a7fbf24bfd82af2b157f216f4bee43266cd94d75d21a6628409435`。读取任务文件 `crates/siftivra-api/src/vnext_feed/worker.rs` 的 SHA-256 为 `32aa5f4ff8e984f48597205d5b02ad40d12f8bcae39dc0dcde51decd8c55d395`。任务测试文件 SHA-256 为 `c26f7ec101c4477861c1b20bc2ab5cfefd763039a31630c060c622b4a383fbf6`。

macOS ARM64、Rust 1.100.1 下，读取任务测试 10/10 通过。合成传输验证 201 个来源使用 3 个独立请求 ID，后续操作使用独立编号范围。关闭测试在首批传输阻塞时关闭任务，确认后续批次不发送、迟到结果不发布，任务句柄已回收。复跑命令如下。

```sh
cargo test --locked --offline -p siftivra-api --lib vnext_feed::worker::tests::
```

201 来源 HTTP 回环测试 1/1 通过。基线拒绝该查询。修复后，真实 `UreqTransport` 在回环上发送 100、100、1 个来源。201 条来源观测合并为 200 篇文章，共享文章保留两条来源观测。第二批返回 503 或部分结果时不发送第三批，旧文章和选择保留。测试核对已请求但未核验、尚未请求及来源专属诊断。重试成功后更新列表。合法空结果清空列表并保留目录。测试结束时读取任务和回环服务线程均已回收。测试文件 `crates/siftivra-api/tests/vnext_feed_batched_loopback.rs` 的 SHA-256 为 `952d5a8a5d05b9de037dfff3de6d1ab6f291bab7f0eb3b281d4e018667d218a3`。

```sh
cargo test --locked --offline -p siftivra-api --test vnext_feed_batched_loopback
```

适配测试覆盖 512 个来源的 `100×5+12` 分批、513 个来源拒绝、请求 ID 溢出时不发送，以及第二批请求 ID 不匹配时停止后续发送。适配测试 9/9、本轮单元测试 31/31 通过。连接文件 `crates/siftivra-api/src/vnext_feed/connection.rs` 的 SHA-256 为 `0fd2934428371769361521eac55e7c760ed84400cb0d3694263ad814e6fce53c`，对应测试文件的 SHA-256 为 `d767c57d04de72cffc1ae9bfd53660d72e364b5ee68fba22e422dcd4164758c3`。

根工作区格式、严格 Clippy、构建、默认测试和桌面全目标编译检查通过。根工作区 532 项通过，另有 1 项对照测试默认忽略。单独生成固定版本的对照数据后，该测试通过，19 个来源选择和响应场景一致。复跑命令如下。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
```

此切片使用合成数据。回退会恢复每次查询最多 100 个来源的行为。已批准的桌面基线 `c789316` 保持原样。正式窗口接入、真实服务联调和完整 LP-T01/02 仍待验收。

## 连接会话与请求接纳

基于 Siftivra `e997778f909a7251c2a3845e8571aec5d66565b5`。本次连接会话由宿主持有 `ReadOwner`，负责关闭读取任务并等待句柄回收。会话使用 `ReadClient` 提交请求和读取结果。新节点和来源目录验证成功前，保留原连接、文章和选择。连接失败时仍可查看原列表。刷新需要与已验证连接匹配的服务地址。

核心的 `start_with_admission` 先验证查询并生成候选票据。读取任务接纳成功后，核心才更新当前查询、请求代际、滚动位置和缓存访问顺序。接纳失败时保留原视图及原待处理票据。`clear_current` 清除当前查询、选择、滚动位置和诊断，保留按完整范围区分的缓存与递增代际。清理后迟到票据不能写入当前状态。

在 macOS ARM64、Rust 1.100.1 下，核心视图测试 10/10 和核心严格 Clippy 通过。测试覆盖接纳失败后旧票据仍可处理、无效查询和代际耗尽时不提交任务、清理后拒绝迟到结果，以及重新查看原范围时复用缓存。核心文件 `crates/siftivra-core/src/vnext/feed.rs` 的 SHA-256 为 `af9c0c85aea7854a3747e4aa11ec31e853e2fec85f5ab2c76c83fa18f4bcf770`。视图测试文件的 SHA-256 为 `ec85cdf7ecb0ee9054281d15d3fa98175d14443da7dfc0c52e3a6913b5cd93fc`。

```sh
cargo test --locked --offline -p siftivra-core --lib vnext::feed::view::tests::
cargo clippy --locked --offline -p siftivra-core --all-targets -- -D warnings
```

读取任务异常退出时，任务先在锁内停止接纳请求，再通知宿主。若较新的请求已被接纳，宿主收到该请求的一次 `Panicked` 结果。取消或关闭后不发布结果。任务句柄回收仍报告 `Panicked`。受控测试在通知期间阻塞任务，核对新请求被拒绝且终态结果仍可读取。修复前测试发现，异常后仍可提交新请求。

读取任务测试 12/12、API 严格 Clippy 和差异检查通过。`crates/siftivra-api/src/vnext_feed/worker.rs` 的 SHA-256 为 `38a1b5830c765a349f6f378a6071f98a7bb0228db8cc1e104ce6aa037359f742`。同目录下 `worker/tests.rs` 和 `worker/tests/panic.rs` 的 SHA-256 分别为 `a9013912fcf2ff9ad7d4d0ce26c7d73ad87a9a51ffd747532715d47cb1a52d01` 和 `a5c2de7863512f6075c88e53c037c593b0a79fa7026fcd6648902367b3482af9`。

```sh
cargo test --locked --offline -p siftivra-api --lib vnext_feed::worker::tests::
cargo clippy --locked --offline -p siftivra-api --lib -- -D warnings
```

`FeedSession` 保存已验证的连接和当前 Feed，使用 `ReadClient` 提交和接收结果。宿主继续持有唯一的 `ReadOwner` 并负责回收。连接成功仅加载目录，文章需要显式刷新。编辑服务地址后，刷新请求会被拒绝，用户须先连接新地址。连接 B 返回 503 时，A 的目录、文章、选择和滚动位置保留。B 的节点和目录验证成功后，旧范围的当前视图被清除，显式刷新才加载 B 的文章。取消后迟到结果不再发布。读取队列忙时，连接和刷新保留已接纳的请求及其视图。

本地 HTTP 回环测试 6/6 通过，其中 4 项覆盖上述会话路径。`crates/siftivra-api/src/vnext_feed/session.rs` 的 SHA-256 为 `b77e0b4486731f52e3922392f98d19bb2e475021f2185869fd8df24834b4c5f8`。回环测试文件和会话测试模块的 SHA-256 分别为 `66ed9c18d17dfce8fd04b6b5d4f36c863469f44a1d7df27b3687c4c3c3650abe` 和 `98c2048e9742e91698f266b64c391d8958f025ac1d67b1fb2d621496004d4f74`。

macOS ARM64、Rust 1.100.1 下，工作区 541 项测试通过。默认忽略的对照测试已单独执行并通过。禁止网络的系统沙箱内，固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 的 20 个原有向量全部符合上游预期。Siftivra 有 19 个结果一致，另一个保留未知未来错误码作为不透明诊断。新增的 19 个来源选择和响应场景均一致，其中 11 个有效、8 个无效。复跑命令如下，对照数据生成方式见本文的固定版本来源选择对照章节。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback
```

本次未连接真实服务。桌面目录与已批准的 `c789316` 基线一致。正式窗口接入、视觉验收和完整 LP-T01/02 仍待完成。

## 已加载文章的栏目与来源类型筛选

基于 Siftivra `b32cd984c5566367fa2e5974fbcebd06038ff33d`，在 macOS ARM64 27.2.1、Rust 1.100.1 下验证。筛选作用于当前已加载列表，不发起 HTTP 请求，也不修改查询范围。栏目和来源类型按排序后第一条来源观测分类。搜索仍匹配全部观测，详情保留全部来源。缺失分类显示 Unknown。来源别名的栏目或类型冲突时，对应字段显示 Unknown。

`apply_with_catalog` 只在请求票据有效且结果成功时保存目录。目录随文章快照按完整查询范围保存。刷新失败或收到过期结果时，原目录保持不变。切回缓存范围时同时恢复该范围的目录。筛选隐藏当前选择后，宿主可调用 `retain_visible_selection` 清除选择，重新选择 All 不会打开旧详情。滚动锚点按可见列表恢复位置，原行被过滤时选择最近的可见行并重置行内偏移。筛选无匹配不会将成功的非空快照标记为空。

核心视图测试 13/13、核心 all-targets 严格 Clippy 和差异检查通过。新增测试覆盖目录范围隔离、失败保留、过期结果拒绝、代表来源与多来源搜索、组合筛选、隐藏选择清理、锚点和合法空结果。

```sh
cargo test --locked --offline -p siftivra-core --lib vnext::feed::view::tests::
cargo clippy --locked --offline -p siftivra-core --all-targets -- -D warnings
```

核心文件的 SHA-256 如下。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-core/src/vnext/feed.rs` | `abb3010149fd6d48e00345e5d85985657004d675f26169fc9416f36a7b1e7a93` |
| `crates/siftivra-core/src/vnext/feed/catalog.rs` | `20e5e94c39e78c335fec05addafa7f0eed4595bc1b789f2ff847c470e20aad56` |
| `crates/siftivra-core/src/vnext/feed/view.rs` | `9b418a597b481b5c1efa36b53b52a48ce9f7bbb9c19e3d90bcbfe0a1ef56014d` |
| `crates/siftivra-core/src/vnext/feed/view/tests.rs` | `0b21bf18a868fe876fdd8322a21eb88760c9d181289d339a0ae7aaf8f245a816` |
| `crates/siftivra-core/src/vnext/feed/view/tests/filters.rs` | `bf51dd387403e07c0115085c1161c725b2c461afdf42278815287d67ffde840d` |

API 目录分类测试 2/2、本地 HTTP 回环测试 8/8、API all-targets 严格 Clippy 通过。测试确认栏目和类型筛选及选择不发送 HTTP 请求，多来源文章保留出处。相同范围重新连接后刷新返回 503 时，显示原快照的目录名称。成功刷新后更新目录，其他缓存查询保留各自目录。切换端点后不复用原目录。目录测试还覆盖别名字段分别冲突、禁用别名、名称回退和无效可选字段。

```sh
cargo clippy --locked --offline -p siftivra-api --all-targets -- -D warnings
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback
```

会话文件 `crates/siftivra-api/src/vnext_feed/session.rs` 的 SHA-256 为 `5c278efef527732d56c316ee243a31ed3459db0a0be6ab01559fd17e4db7b355`。同目录下 `connection/catalog.rs` 的 SHA-256 为 `35a464131cb1c8d7ace069cfa76c8381ccd8d20f6d829bcbcad3d975919ffb58`。回环测试模块 `crates/siftivra-api/tests/vnext_feed_loopback/filters.rs` 的 SHA-256 为 `1907c3e6754fdf395da91dc3b25ec39f611c3b5c52414589ba400ab35c8bf27d`。根目录 `Cargo.lock` 的 SHA-256 为 `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b`。

冻结代码后的工作区 548 项测试通过，另有 1 项默认忽略的对照测试已单独运行并通过。格式、工作区严格 Clippy、构建、桌面全目标编译检查和差异检查通过。禁止网络的沙箱中，固定 LatestNews 对照仍有 20/20 个上游向量符合预期，Siftivra 19/20 个结果一致，另一个按既有约定保留未知错误码。11 个有效和 8 个无效的来源选择场景全部通过。桌面目录与已批准的 `c789316` 基线一致，桌面锁文件未变。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --exit-code c789316 -- apps/desktop
git diff --check
```

本次使用本地测试数据。真实服务联调、正式窗口接入和视觉验收仍未执行。完整 LP-T01/02 仍待验收。

## 来源状态与更新时间

以 `d783856fe42bcafd895a0921e54ef0108c6ae2be` 为基线。该提交的运行代码与 `c5666fc` 一致。环境为 macOS 27.2.1 ARM64、Rust 1.100.1。

Siftivra 将成功读取的来源状态和服务更新时间与文章、目录一起保存到对应查询快照。来源即使没有文章，也可保留合法空状态。来源切换和端点切换使用各自范围的快照。失败、取消或过期结果不能覆盖已接受的数据。成功的空结果会清除旧文章并更新来源状态。旧调用没有提供来源信息时，状态表为空。

服务的数值 `updatedTime` 按毫秒处理。可解析的日期字符串转换为毫秒。含义不明确的数字字符串和无效日期不显示为确定时间。多批请求全部成功后才提交状态表。请求、取消、任务所有者和回收的边界保持不变。

核心 86 项测试通过，含 3 项新增来源状态测试。API 单元测试 41 项通过，含 5 项新增解析与解码测试。本地 HTTP 测试共 10/10 通过，其中单服务回环 9 项、分批回环 1 项。测试覆盖新读取与缓存混合、毫秒精度和日期字符串、来源及端点隔离。第二批失败时保留原有 201 个来源的状态和时间，成功空结果替换旧数据。503、陈旧或降级结果保留原文章和状态。回环测试已回收读取任务。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-core/src/vnext/feed/read.rs` | `e37f7e5d66847368edb95e4023277aacdbd00ca0a8093bb55b53ee4c3979d3c3` |
| `crates/siftivra-core/src/vnext/feed/view/tests/source_updates.rs` | `061838937b55f826578551991d68280c58eef74ae1620902c18bc120e1edc3fc` |
| `crates/siftivra-api/src/vnext_feed/freshness.rs` | `086bbbc4f63f5d406710d893d132ed35053928afd7e27ffc5c3e11f98570cbbb` |
| `crates/siftivra-api/src/vnext_feed/tests/read_metadata.rs` | `56df724d63292566ed86cb6ba2ac83b8fe90c205fe3627f82171c1c35271c4dd` |
| `crates/siftivra-api/tests/vnext_feed_loopback/freshness.rs` | `46d3c59aa2833d0bc8ea6d9c2622440c0d5ca234a35cc651c04bc0a24e4ce22d` |
| `crates/siftivra-api/tests/vnext_feed_batched_loopback.rs` | `f1fac180283e9aab3d9fb4bc6fdb4ea70359231609a518a8d86ba0624b399bb3` |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --check
```

工作区 557 项测试通过，固定版本来源选择对照已单独运行通过。禁止网络的沙箱中，固定 LatestNews 的 20/20 个向量符合上游预期。Siftivra 19/20 个结果一致，另一个按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效，均通过。桌面目录与批准的 `c789316` 基线一致。本次使用本地模拟服务，正式窗口接入、原生视觉和完整 LP-T01/02 仍待验收。

## LP-T01 与 LP-T02 证据核对

以 Siftivra `5c4572072477a62728fe726993233df1a27fc2c6` 为代码基线。下表区分纯软件测试、回环 HTTP 和原生窗口证据。现有证据覆盖列出的场景，两个用例的整体结论仍待验收。测试使用合成数据。

| 要求 | 已有证据与边界 |
| --- | --- |
| LP-T01 来源分区与未知 ID | `source_explicit_count_matrix` 核对 100 个显式来源的请求、状态、计数与遗漏；`explicit_source_omission_needs_a_matching_source_diagnostic` 检查通用及错误来源诊断不能解释遗漏。`source_explicit_diagnostics` 检查解码后的来源和诊断 ID。 |
| LP-T01 选择条件 | 固定 LatestNews 选择函数和响应验证的 19 个场景覆盖别名、`source`/`sources` 合并、未知及禁用来源、栏目和类型展开、混合和无效选择。脚本检查指定场景的选择集合和诊断，Rust 对照检查请求构造与响应接受/拒绝。服务负责展开栏目和类型，客户端检查返回分区、显式来源及回显。`selector_expansion_accepts_explicit_source_and_rejects_unscoped_mismatch` 和 `selector_expansion_rejects_missing_explicit_source` 检查该边界。 |
| LP-T01 回显 | `batch_request_context_checks_selector_echo_and_accepts_partial_empty_result`、`source_and_time_echo_are_required_and_failures_do_not_cross_queries` 和固定对照的 wrong-time/limit/column/type/source 场景核对时间、数量、栏目、类型和来源。 |
| LP-T01 失败与空 | `failures_retain_exact_scope_and_empty_clears` 覆盖 503、partial、无效回显与合法空；`stale_and_degraded_sources_are_typed_and_do_not_replace_a_complete_feed` 覆盖陈旧和降级。回环 `native_feed_preserves_provenance_and_scope_on_partial_failure_and_empty` 与 `complete_refresh_is_atomic_across_source_batches` 验证请求失败和后续批次失败保留原范围数据。 |
| LP-T01 遗漏诊断 | `validated_source_diagnostics_survive_retry_and_never_cross_scope` 核对来源专属原因、遗漏标记和范围隔离。已选来源出现在 `omittedSourceIds` 时可无 `errors`，回环检查 `Omitted` 诊断。未被选择的显式来源仍需匹配的来源错误。无效响应不产生来源专属诊断。 |
| LP-T02 URL 与排序 | `url_identity_is_independent_of_upstream_id`、`reused_upstream_id_cannot_transfer_state_between_distinct_urls` 和 `potentially_semantic_variations_remain_distinct` 覆盖主机与默认端口归一化、不同 ID 和语义 URL 差异。`complete_partitions_group_by_url_and_keep_each_observation` 核对同 URL 多来源、同 ID 不同 URL 及同时间排序。 |
| LP-T02 范围与迟到 | `each_scope_field_fences_snapshots_positions_and_diagnostics` 检查节点、账户、配置隔离及迟到票据；`switching_endpoint_drops_a_late_native_response` 和 `failed_connection_retains_current_feed_and_success_switches_directory` 通过回环服务核对端点切换、失败保留与目录隔离。读取任务的取消、关闭和队列满另有 Worker 测试。 |
| LP-T02 选择与滚动 | `refresh_restores_nearest_surviving_anchor_and_node_change_clears_it`、`switching_to_cached_query_restores_anchor_before_refresh_or_failure` 和 `refresh_uses_position_in_displayed_cached_query_after_switch` 检查可见列表锚点与选择。正式 Rune 窗口的滚动、焦点及刷新位置仍须原生验证。 |
| 范围边界 | 回环使用本地 HTTP 服务和真实传输适配器，未访问真实来源。正式窗口接入、原生交互和真实服务联调仍待分别验收。 |

固定对照使用 LatestNews `de296df70c427be159539793e03f533a9208a96a`。20 个原有向量均符合上游预期，Siftivra 19 个结果一致，另一个保留未知未来错误码，差异见[来源批量响应对照](#来源批量响应对照)。19 个选择场景中 11 个有效、8 个无效，单独运行 Rust 对照测试通过。脚本不执行远端 HTTP 路由。

针对性复跑命令如下。固定版本对照的样本生成方式见[固定版本来源选择对照](#v1-固定版本来源选择对照)。

```sh
cargo test --locked --offline -p siftivra-contract source_context_tests
cargo test --locked --offline -p siftivra-core --lib vnext::feed::view::tests::
cargo test --locked --offline -p siftivra-api --lib vnext_feed::tests::
cargo test --locked --offline -p siftivra-api --test source_explicit_count_matrix --test source_explicit_diagnostics --test vnext_feed_loopback --test vnext_feed_batched_loopback
```

### 显式重试

`FeedSession::retry` 使用最近一次已接纳的来源、起始时间和数量。无已接纳查询时返回 `NoRefreshToRetry`。重试前按当前连接目录重新核验来源，禁用或移除的来源会在发送请求前被拒绝。

回环测试 `retry_preserves_the_requested_query_after_failure_and_empty` 检查 503、合法空结果和再次成功时请求参数不变。`retry_cannot_cross_endpoint_account_or_profile` 检查切换失败后仅可重试原端点，切换成功或变更账户、配置后清除重试范围。`retry_revalidates_sources_after_same_scope_directory_changes` 检查目录变更后不发送无效请求。`cancelled_retry_cannot_replace_a_new_retry` 使用受控等待检查取消后的迟到结果。核心的 `current_query_tracks_admission_even_without_a_snapshot` 核对接纳、拒绝和清除后的查询状态。

取消测试让旧请求返回空结果，新请求返回文章。客户端只采纳新请求。最终回环测试 13/13、分批回环 1/1 通过。macOS 27.2.1 ARM64、Rust 1.100.1 下，工作区 562 项测试、格式、严格 Clippy、构建和桌面全目标编译检查通过。固定来源对照与单独运行的 Rust 对照测试通过，已记录的未知错误码差异保持不变。桌面目录与 `c789316` 一致。原生窗口验收仍待完成。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-api/src/vnext_feed/session.rs` | `fde55a77c7b809ac82e53b99a42a269292b83459fa66066628e9016e5f2ab5aa` |
| `crates/siftivra-api/tests/vnext_feed_loopback.rs` | `8fd488a9ba53f0c87db5bfdb9feb7c73004e9e906253189afc8673131a5fec2a` |
| `crates/siftivra-api/tests/vnext_feed_loopback/retry.rs` | `981061325f423817ae8a697ffbfe849ab8dc148f65d5975ad1802540a19e9b2a` |
| `crates/siftivra-core/src/vnext/feed.rs` | `a080129b3108a5e688aa20d4cf1f0cbf3592e6a5329401a28bc85d35417f7da6` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --check
```

## 新文章提示与定位

基于 Siftivra `3bf30a1870d970881cb8fb816f820cba405b94df`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。本轮实现位于 Feed 领域状态和会话接口。正式窗口仍使用已批准的桌面基线，提示按钮和滚动操作接入后须另做原生验收。

同一查询和本地筛选范围内，首次完整加载只记录已见文章。后续完整刷新按规范 URL 身份识别新增文章。多来源的同一文章和已见文章重新出现时不重复计数。搜索、栏目和来源类型共同决定提示数量。刷新保留当前选择和滚动锚点，用户明确确认提示后才定位到第一条可见文章，保留原选择。

范围或本地筛选改变时清理提示。失败和过期结果不会生成新提示。陈旧结果和合法空结果重置比较基线。每个范围最多跟踪 10,000 个身份，超过上限后停止增加已见记录，提示显示已知数量下界或跟踪暂停。

`FeedSession::set_notice_filters` 更新本地筛选范围，`FeedSession::acknowledge_new_items` 返回定位锚点。两项操作均不会启动网络请求。核心 93 项测试通过，包含 6 项新增测试。核心严格 Clippy、API 库严格 Clippy 和格式检查通过。本地 HTTP 回环 15 项、分批回环 1 项通过，含 2 项新增测试。

测试覆盖规范 URL 去重、刷新时保留选择和锚点、确认后只定位锚点、文章重新出现、503 和部分失败、陈旧与空结果、本地筛选与来源范围变化，以及 10,000 个身份的跟踪上限。回环还核对服务范围隔离和读取任务回收。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-core/src/vnext/feed.rs` | `1de1a4cb56658c59737e300d9984678e8300fed1855d6b4a280e7bc2f505aa2d` |
| `crates/siftivra-core/src/vnext/feed/new_items.rs` | `4cf968bc87c6b5e7a8733405db24bb77ffe7478ec2972e4045789704e49e35f8` |
| `crates/siftivra-core/src/vnext/feed/view/tests/new_items.rs` | `c458ff5a40069e2e280961e936f8d2ddec7157707d2bc34ed2db370d01552693` |
| `crates/siftivra-api/src/vnext_feed/session.rs` | `c278b7548ad7ae0c63f6193dad9147d57254ac19c554e69f572d61f5e24fdbac` |
| `crates/siftivra-api/tests/vnext_feed_loopback.rs` | `915f3f51221576927cd86a8c461ff5845eb7643ccd239efc3e14d381974688f9` |
| `crates/siftivra-api/tests/vnext_feed_loopback/new_items.rs` | `e23c138c259628a245ee47bd6f4b63456859112cd230b66fc8af6b00e97e33e6` |

```sh
cargo test --locked --offline -p siftivra-core
cargo clippy --locked --offline -p siftivra-core --all-targets -- -D warnings
cargo clippy --locked --offline -p siftivra-api --lib -- -D warnings
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback --test vnext_feed_batched_loopback
```

工作区 570 项测试、格式、严格 Clippy、构建和桌面全目标编译检查通过。固定 LatestNews 对照在禁止网络的沙箱中运行，20/20 个向量符合上游预期。Siftivra 19/20 个结果一致，另一个按已记录的约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效，单独运行 Rust 对照测试通过。桌面目录与 `c789316` 一致。新接口的正式窗口接入和原生交互尚待验收。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --check
```

## Feed 后台分组与排序

基于 Siftivra `5c1572f4e83ead3f3de148af1d04f9b58e7a978e`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。读取任务核验完整响应后，在后台按文章身份分组，保留各来源观测，并按发布时间和规范 URL 确定顺序。准备结果绑定原请求票据，宿主只接纳当前请求的结果。

准备过程每 64 条来源记录、文章观测或分组检查一次取消状态。较大观测组排序前后、最终文章排序前后也检查状态。取消时不发布部分结果，读取任务继续处理已排队的请求。任务异常仍按原规则发布终态并由所有者回收。宿主继续更新快照、选择、滚动锚点和新文章提示，筛选仍按本地视图状态处理。

基线和候选使用相同的 Release 合成数据，包含 512 个来源，每来源 30 条不同文章，共 15,360 条观测和 512 条来源状态。运行 15 轮，丢弃前 2 轮，统计剩余 13 轮。每轮核对输出文章数量。基线首次应用 P50 为 8.410 ms、P95 为 9.556 ms，同查询刷新 P50 为 9.484 ms、P95 为 11.694 ms。该测量仅覆盖软件处理，未测量原生窗口帧耗时。

API 单元测试 42/42、HTTP 回环 15/15、分批回环 1/1 通过。新增的受控测试在旧 Feed 请求阻塞时提交新请求，核对旧请求不发布结果、仅新请求产生通知，随后回收读取任务。

相同合成数据的候选计时分别记录准备和宿主应用。每项统计均为 P50 和 P95，单位为 ms。

| 操作 | 准备 P50 / P95 | 宿主应用 P50 / P95 |
| --- | --- | --- |
| 首次加载 | 6.311 / 6.934 | 1.917 / 1.966 |
| 同查询刷新 | 6.336 / 6.498 | 2.973 / 3.107 |

候选和基线使用相同的 Release 配置、样本与计时方法。候选的准备回调始终返回 `true`。计时排除请求开始、文章观测复制、读取任务的邮箱检查、HTTP、唤醒和原生渲染。刷新时替换旧快照的释放计入宿主应用，可与基线的同步应用时间比较。P95 使用最近秩法。测试程序在独立临时目录运行，命令为 `cargo run --release --offline`。这组结果用于比较软件处理时间，原生帧耗时仍待实测。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-core/src/vnext/feed.rs` | `bcce97955a351c1bf6c31dea8954250330ae67290e8b724eab2cc3bd33c49c7c` |
| `crates/siftivra-core/src/vnext/feed/prepared.rs` | `cc871e490ece0844d022698cd2d74258d18799bbf4e44ff2e18b347fc66fad72` |
| `crates/siftivra-core/src/vnext/feed/prepared/tests.rs` | `a495ab7a55a32b57acdcce122b1e1e8319d2ec3f9b25a0eb71f5f5de177c0814` |
| `crates/siftivra-api/src/vnext_feed/worker.rs` | `490bc2bc110e6ac992c39366e8f5509574abf7280b916aaf68fb78deaeecf1a2` |
| `crates/siftivra-api/src/vnext_feed/worker/tests.rs` | `92619af8ab8da35d5d7e47c584890821af36a83120f835e6cd1c8305a49d0b6a` |
| `crates/siftivra-api/src/vnext_feed/session.rs` | `d9f49a0e3011b696c6a9bcdbb77e435e3da6c3b4795e5c24b7ca4c7aeedf1332` |
| `crates/siftivra-api/tests/vnext_feed_loopback.rs` | `2078f7d900729f4ec571deb3066ecfe6212749e51694f542b8e6f301d5f8cdce` |
| `crates/siftivra-api/tests/vnext_feed_batched_loopback.rs` | `db8c0a83532e5ed02b4814117e4431fa24101ff5b21b495a3c25a2684ae6a0aa` |

准备过程的 3 项新增核心测试覆盖周期性取消检查、不同票据拒绝和无效来源。工作区 574 项测试通过，另有 1 项固定来源对照测试已单独运行并通过。格式、严格 Clippy、构建、桌面全目标编译检查和差异检查通过。固定 LatestNews 对照在禁止网络的沙箱中运行，20/20 个向量符合上游预期，Siftivra 19/20 个结果一致，另一个按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效。桌面目录与 `c789316` 基线一致，正式窗口接入、原生帧耗时及完整 LP-T01/02 仍待验收。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --check
```

## Feed 读取期限与超时处理

基于 Siftivra `8d043c4b4dacd690c51951df37fb480a0fbd4f2f`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。默认每次连接或刷新共有 15 秒。读取任务接纳请求时确定截止时间，队列等待、节点与目录读取、来源分批请求、后台准备和结果发布均使用该时间。超过期限的成功结果不能替换当前快照。

原生 HTTP 传输使用剩余时间与配置超时中较短的值。请求发出前期限已过时返回 `DeadlineElapsed`。已发送请求超时返回网络超时，Feed 会话返回 `Timeout`。尚未发送的来源记为 `NotRequested`，已发送但未取得有效结果的来源记为 `Unverified`。失败或取消时保留同范围已接受的旧列表及其状态。用户可显式重试原查询，读取任务不会自动重试。

读取任务仍由原所有者回收，队列和并发上限保持原值。阻塞的自定义传输若未实现剩余时间限制，可能在截止后继续运行。读取任务会在传输返回后检查期限，退出时仍须等待实际句柄回收或报告超时。

原生传输测试 9/9 通过。回环测试确认过期请求未连接监听端口。受控服务保持响应时，200 ms 期限与 2 秒配置超时的两种组合均在 1.3 秒内返回网络超时。严格 API Clippy、格式和差异检查通过。

本地 HTTP 回环测试 16/16、分批回环 2/2 通过。连接和第二批来源请求分别使用 2 秒操作期限与 5 秒网络超时。测试在服务端等待释放时，于 4 秒内收到超时结果。连接超时保留原连接的文章、选择和滚动锚点。201 个来源的第二批超时后，第三批未发送，原快照保留。显式重试成功后更新快照，读取任务已回收。

API 单元测试 46/46 通过。新增 4 项测试核对节点、目录和三批来源请求共享同一截止时间。零期限时没有发送请求，所有来源标记为 `NotRequested`。节点和目录超时分别返回明确结果。后续批次超时时，当前批次标记为 `Unverified`，后续批次标记为 `NotRequested`。

工作区 582 项测试、格式、严格 Clippy、构建、桌面全目标编译检查和差异检查通过。固定版本来源对照和单独执行的 Rust 对照测试通过。禁止网络的对照运行中，20/20 个向量符合 LatestNews 预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效。桌面目录与 `c789316` 基线一致。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-api/src/errors.rs` | `126ae4bde94d8c9dbbd111d6cc8338be2f13ecba04d04b4b62b481807cbcf8fb` |
| `crates/siftivra-api/src/native.rs` | `cf71de5da178cea7431b87d4e180240b1476d7e76426c25367f4ac757148593a` |
| `crates/siftivra-api/tests/ureq_transport.rs` | `4ade91456e6e01997d363aa8852f40b8a10ac278a2faa4fce1908b0ec27ec638` |
| `crates/siftivra-api/tests/vnext_feed_loopback/deadline.rs` | `744fa3eb62cb7a741622986f02cfdc1a63fb45a4314161450c396299c698965a` |
| `crates/siftivra-api/tests/vnext_feed_batched_loopback/deadline.rs` | `d67d178dfd0269e155ca2fb3ec2dc861306f885630bb3e945ce7c3914c4d39bb` |
| `crates/siftivra-api/src/vnext_feed/worker.rs` | `4e0f11712c16dfba0dabf1ab2d976cb050c1a1807a1317999f5ad1d5454d2b57` |
| `crates/siftivra-api/src/vnext_feed/worker/operation.rs` | `6788572e358ba23ad93da7bd431393025315fe4366f394ef386cfc8f0388b7e2` |
| `crates/siftivra-api/src/vnext_feed/worker/tests/deadline.rs` | `20f5f9f5726dc2f35353cba19c4961ebf4e31802918f2588bf8f8187a3d4f605` |
| `crates/siftivra-api/src/vnext_feed/connection.rs` | `6405e26fe827d8186eb87105e7871bc60247aeed473d510005c6c88d369b2921` |

```sh
cargo test --locked --offline -p siftivra-api --test ureq_transport
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback --test vnext_feed_batched_loopback
cargo clippy --locked --offline -p siftivra-api --all-targets -- -D warnings
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
git diff --check
```

本次使用本地模拟服务。正式 Rune 窗口接入和原生交互仍待验收。完整 LP-T01/02 和真实服务联调的验收状态保持待完成。

## Feed 服务要求的重试等待

基于 Siftivra `bebb6754d8b0355b98bb1753a46d743b033fa3d4`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。连接和 Feed 读取任务只处理请求 ID 匹配的 429、503 响应中的单个 `Retry-After` 字段。字段支持秒数及三种 HTTP 日期格式。日期按收到响应时的系统时间换算为等待时长，随后用单调时钟计算剩余时间。过去的日期和零秒无需等待。无效或重复字段不产生等待。

读取通道按规范服务地址保存等待时间。切换账户或配置不能绕过同一地址的等待。切换到其他地址后仍可连接和刷新。每个通道最多保留 16 个有效地址记录。记录满时，新地址须等到最早的记录到期。已生效的等待不会为新地址提前清除。

服务返回 429 或 503 时，会话保留同范围已接受的文章、选择和滚动位置，并保留原 HTTP 失败状态。等待期间提交连接或刷新会返回 `ReadError::RetryAfter`，原查询和列表保持不变。已排队但尚未发送的请求在发送前再次检查等待时间。即使旧请求已取消，其匹配的响应仍可设置等待时间，迟到结果不能更新列表。读取任务不会休眠等待或自动重试。用户可在到期后显式重试原查询。等待记录仅在当前读取通道生命周期内有效。传输未返回完整 HTTP 响应时无法读取该字段。本次未实现通用失败退避。

本切片使用本地合成 HTTP 服务。固定 LatestNews 对照在禁止网络的环境中运行，20/20 个向量符合上游预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效。桌面目录与批准的 `c789316` 基线一致，根目录和桌面的锁文件保持原样。

解析测试 5/5、读取任务测试 19/19、HTTP 回环重试测试 4/4 通过。完整 Feed 回环 20/20、分批回环 2/2 通过。回环测试检查等待期间没有新请求，到期后按原来源、时间和数量重试。另检查服务切换、重复与无效字段，以及旧响应对已排队请求的影响。严格 API 和契约 Clippy、工作区格式、严格 Clippy 和构建检查通过。

工作区 595 项测试通过，固定来源 Rust 对照测试单独运行 1/1 通过。桌面全目标编译检查、桌面回归测试 498/498、批准目录基线比较和差异检查通过。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-contract/src/retry_after.rs` | `9f56905c2069f3259b5ad5662069008dae5340c750ba6d0a4e15eb83b32acdee` |
| `crates/siftivra-contract/src/retry_after/tests.rs` | `0a0f940a46035d23c71db72032ef8c8ba145f124939db7a82fcddf80c0299f93` |
| `crates/siftivra-api/src/native.rs` | `1111efbb60b4ca171c557e86dea4bbecb831e24c58f0c1074e14baf8352cd9ed` |
| `crates/siftivra-api/src/vnext_feed/worker.rs` | `8c4d6c679c0788ee1f35d2dcfcd0de4b7be7b4bebb7f6407f0e485ba0204be0f` |
| `crates/siftivra-api/src/vnext_feed/worker/retry.rs` | `6fdd27772fffb6444c893fdc7de06dac5a065866c0828b151e7f37155ef884e4` |
| `crates/siftivra-api/src/vnext_feed/worker/transport.rs` | `93d68652eb58857389e35ef6c065a5d4e10cdb3a06a8fb54960789942e72ff57` |
| `crates/siftivra-api/src/vnext_feed/worker/operation.rs` | `1a6875aa28bb8f28e3b0b91993547ba885f897f7abea079c7d2fcd090fbf833c` |
| `crates/siftivra-api/tests/vnext_feed_loopback/retry_after.rs` | `d0eb6e479cab3eb88145148646f4d958a35547ede23b22406cd5ab6ecc633e12` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |
| `apps/desktop/Cargo.lock` | `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e` |

```sh
cargo test --locked --offline -p siftivra-contract retry_after
cargo test --locked --offline -p siftivra-api --lib vnext_feed::worker -- --nocapture
cargo test --locked --offline -p siftivra-api --test vnext_feed_loopback retry_after -- --nocapture
cargo clippy --locked --offline -p siftivra-contract --all-targets -- -D warnings
cargo clippy --locked --offline -p siftivra-api --all-targets -- -D warnings
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --quiet
git diff --exit-code c78931632f6d710d731b67bce1cc636b288240c1 -- apps/desktop
git diff --check
```

固定来源对照使用本机 LatestNews `de296df70c427be159539793e03f533a9208a96a`。在禁止网络的 macOS 环境中生成测试数据并运行 Rust 对照。

```sh
parity_fixture=$(mktemp /tmp/siftivra-retry-after-parity.XXXXXX)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v node)" scripts/check_source_batch_parity.mjs /Users/bruceblink/Project/LatestNews --selection-fixtures "$parity_fixture"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$parity_fixture" cargo test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
rm "$parity_fixture"
```

正式 Rune 窗口接入、原生交互及完整 LP-T01/02 仍待验收。真实服务联调未执行。

## 后续验收

V1 整体仍待验收。临时探针已验证合成 Feed、详情、显式操作和受控关闭。正式产品的 Rune Feed 接入、窗口生命周期和无阻塞输入输出仍须验收。完整 LP-T01/02 矩阵及低频显式只读联调尚未完成。Siftivra 的正式 Rune 固定版本为 `32ca207`。RoamSend 实验使用 Rune `080b627` 和 Rune Components `bc7a529`。Rune Components 的 `0.1.0` 尚未发布。正式接入仍需统一产品依赖并验证各自构建。其他平台原生验收仍待完成。

## 旧分支改动取舍与 Feed 观测元数据

旧 PR #10 的 `a44246b` 增加独立阅读 Outbox。旧配对 Outbox 的恢复行为由现有存储测试覆盖。新 URL 阅读库在同一事务内写入阅读决定和操作回执，支持原操作重试。本次不引入旧队列，也不迁移旧数据。

旧 PR #17 的 `33f1720` 包含独立 Feed crate。本次只提取 JSON 数字与文本 ID 的类型区分，以及批次 `meta.generatedAt`。现有 Feed 模块继续负责处理，不引入独立 crate。

`ArticleObservation.remote_id` 仍为 `String`。新增 `remote_id_kind: RemoteIdKind` 和 `observed_at_ms: Option<u64>`，旧结构体字面量须补充两个字段。观测时间来自服务端批次生成时间，只接受不超过 `MAX_ARTICLE_MILLISECONDS` 的正整数毫秒。无法表示时使用 `None`。该值不表示本机采集时间、文章发布时间或来源更新时间。URL 身份和现有排序优先级保持不变。

复跑范围包括数字与文本同名 ID、时间边界、同 URL 合并与排序、旧配对 Outbox 的恢复、新 URL 阅读库的单事务回执及桌面子进程恢复。以下命令用于验证，实际结果由对应 PR 记录。

```sh
cargo test --locked --offline -p siftivra-storage outbox_integrity_tests
cargo test --locked --offline -p siftivra-storage s2p1_review_tests
cargo test --locked --offline -p siftivra-user-store
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline s2p3_subprocess_tests
cargo test --locked --offline -p siftivra-core
cargo test --locked --offline -p siftivra-api --lib vnext_feed
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline --quiet
git diff --check
```
