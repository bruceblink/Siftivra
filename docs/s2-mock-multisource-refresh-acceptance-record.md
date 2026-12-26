# S2 多来源模拟采集刷新验收记录

## 候选与范围

代码提交 `222e2f3a22b69f2ae6d34cf7ae2c75107fa1def2`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录覆盖同一次 Discover 模拟预览中的多来源刷新。模拟获取函数和时钟由测试注入，预览不访问真实来源。

Worker 按来源和端点保存已启动请求的间隔、响应验证信息（`ETag`、`Last-Modified`）和已接受的快照。发送请求前，Worker 检查全部所选端点的刷新时间。任一端点未到期时，客户端保留当前列表并显示提示，本批不发送请求。304 响应使用该端点自己的已接受快照，合法空快照保持为空。

失败、取消和过期结果不能覆盖已接受的快照。只有实际启动请求的端点保留请求间隔。取消请求不保证已阻塞的物理 I/O 立即结束。切换来源保留同一预览内其他端点的状态。退出并重新进入预览或更改端点 URL 后，旧状态不能用于新范围。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-multi-refresh-index.CWFYqn`。候选不包含工作区保留的两项文章身份失败回归。根与桌面工作区的格式、严格 Clippy、构建和串行全量测试均通过。桌面测试通过 482/482，视觉测试通过 53/53，UI token 检查通过。日志位于 `/tmp/siftivra-multi-index-root-test.log` 和 `/tmp/siftivra-multi-index-desktop-test.log`。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

真实桌面 Worker 测试使用注入的获取函数和可控时钟。测试覆盖首次 200、各端点独立的条件请求和 304、同一来源的两个端点、合法空快照及不同到期时间。测试还覆盖部分失败、在途取消、结果入队后取消、切换来源、重新进入预览和端点 URL 变更。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口。候选二进制 SHA-256 为 `6ea9bebcf1421bf96bdfc8721626a10a8218f1d40d97b162cc06ab88fa7329a1`。普通启动后进入 Discover，点击 `Load local mock sources`，选择 `hackernews`，在刷新间隔到期前点击 Refresh。窗口显示未到期的 Info 提示，原来的两篇文章仍显示。原生窗口未验证 304 或故障恢复。

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked --offline
```

## 后续候选的来源限流处理

本节基于 Siftivra `3d2f811122452b09d09c2e628f43586cfa8e1f07`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。范围为采集调度器和传输适配器，使用本地合成响应。已批准的桌面目录和两份锁文件保持原样。

采集调度器对通过响应检查的 429 和 503 读取单个 `Retry-After` 字段。字段支持秒数和 HTTP 日期。无效或重复字段不延长等待。每个来源端点保留自己的请求间隔。服务要求的等待与原有间隔取较晚的时间。到期后，用户可再次刷新该端点。

运行时以调用方提供的请求时间为起点，按单调时钟记录传输耗时。限流响应使用加上该耗时的接收时间。已接受的快照、游标和响应验证信息在失败时保留。批次未被采用时，已启动请求的调度时间仍可保留。其他端点继续按各自的时间处理。

采集器 85/85 项测试通过，其中新增调度测试 4/4 通过。修复前复现时，4 项新增测试有 3 项失败。传输层定向测试 5/5 通过，覆盖模拟请求的接收时间、304 复用和原生响应头解析。原生响应头测试使用构造的响应。测试未连接真实来源。

```sh
cargo test --locked --offline -p siftivra-crawler --quiet
cargo test --locked --offline -p siftivra-crawler-transport retry_after -- --nocapture
cargo clippy --locked --offline -p siftivra-crawler --all-targets -- -D warnings
cargo clippy --locked --offline -p siftivra-crawler-transport --all-targets -- -D warnings
```

来源对照在禁止网络的环境中运行。固定 LatestNews 的 20/20 个向量符合预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。11 个来源选择场景被接受，8 个被拒绝。桌面视觉测试 53/53 和 UI 令牌检查通过。批准的桌面目录与 `c789316` 一致。

工作区 604 项、桌面 498 项测试通过。两处格式、严格 Clippy 和构建检查通过。固定来源 Rust 对照单独运行 1/1 通过。差异检查通过。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --quiet
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --exit-code c78931632f6d710d731b67bce1cc636b288240c1 -- apps/desktop
git diff --check
```

固定来源对照使用禁止网络的 macOS 沙箱。`latestnews_checkout` 指向固定版本的本机 LatestNews 目录。

```sh
parity_fixture=$(mktemp /tmp/siftivra-crawler-parity.XXXXXX)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v node)" scripts/check_source_batch_parity.mjs "$latestnews_checkout" --selection-fixtures "$parity_fixture"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$parity_fixture" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v cargo)" test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
rm "$parity_fixture"
```

本节未验证通用失败退避、跨进程保留等待时间或原生窗口交互。真实来源和完整 S2 仍待验收。

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-crawler/src/http_adapter.rs` | `daad8f15a2a02e02b11dab60685407d1cb6ac5dd918becd60b0ea9126043ee75` |
| `crates/siftivra-crawler/src/retry_after.rs` | `92dd905587e5030b068366c9a333064f8ffd6cfdbead5ce9aec1d6d7c5ad0373` |
| `crates/siftivra-crawler/src/scheduler.rs` | `3195b0347df594d177710729923102473a89eda94c733f9d8878f0f7891f5b4f` |
| `crates/siftivra-crawler/src/scheduler_tests/retry_after.rs` | `f83e7c23dc470056fc34996a974dcd8b17f0657308e2619b9b45731aa539a80c` |
| `crates/siftivra-crawler-transport/src/lib.rs` | `8931a2a3b9d042b1c934915e05dd9e5fe1b9900e7f6679afe9ede0a34542e817` |
| `crates/siftivra-crawler-transport/src/runtime.rs` | `5631ecf95ee9b3cb6c27b86d80d55277183b3a2bdabb9a7c9fdeb694bc914764` |
| `crates/siftivra-crawler-transport/src/runtime_tests/retry_after.rs` | `543a0c15a3a54641e419bf958af065eda1eea4aebe18ebbe73b93759eeb0d195` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |
| `apps/desktop/Cargo.lock` | `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e` |

## 后续候选的采集失败退避

本节基于 Siftivra `7b6d24a21a3c216c91bdefc5caa4662cff85510d`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。前一候选处理服务提供的 `Retry-After`。本候选为采集端的连续失败增加按端点计算的等待时间。

429、5xx、超时和连接失败增加对应端点的连续失败次数。有效的解析结果、已有快照对应的 304 和通过验证的 Hacker News ID 列表会重置次数。取消、权限错误和无效响应保留次数。首次失败使用配置的最小间隔，默认 120 秒。后续失败将计划等待时间逐次翻倍，并在计划值的 75% 至 100% 之间加入随机差异，实际等待不低于最小间隔。计划值上限为最小间隔与 30 分钟中的较大值。已有间隔、本地等待和服务要求的等待取最晚时间。

每个调度器使用独立的随机种子，根据端点和请求代际计算随机差异。克隆调度器后，同一次请求使用相同的计算结果。批次未被采用时，较新的失败次数或成功重置仍可保留，原快照保持不变。用户在到期后手动刷新。当前验证使用模拟响应和可控时间。真实来源、跨进程保留等待时间、远端 Feed 的通用退避和本次原生窗口交互仍待验证。本次修改仅影响内存中的采集调度，无需迁移存储数据。

调度器定向测试 8/8、传输运行时定向测试 3/3 通过。修复前运行的 6 项新增调度回归中，5 项失败、1 项通过。测试覆盖等待到期前不发送请求、成功后重置、端点隔离、快照保留及服务要求的等待时间。两个采集包的严格 Clippy 检查通过。

```sh
cargo test --locked --offline -p siftivra-crawler scheduler_tests::failure_backoff -- --nocapture
cargo test --locked --offline -p siftivra-crawler-transport failure_backoff -- --nocapture
cargo clippy --locked --offline -p siftivra-crawler --all-targets -- -D warnings
cargo clippy --locked --offline -p siftivra-crawler-transport --all-targets -- -D warnings
```

工作区 615 项、桌面 498 项测试通过。两处格式、严格 Clippy 和构建检查通过。桌面目录与 `c789316` 基线一致。视觉测试 53/53 和 UI 令牌检查通过。固定 LatestNews 对照在禁止网络的环境中运行，20/20 个向量符合上游预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。11 个来源选择场景被接受，8 个被拒绝。固定来源 Rust 对照单独运行 1/1 通过。差异检查通过。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --quiet
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --exit-code c78931632f6d710d731b67bce1cc636b288240c1 -- apps/desktop
git diff --check
```

固定来源对照使用禁止网络的 macOS 沙箱。`latestnews_checkout` 指向固定版本的本机 LatestNews 目录。

```sh
parity_fixture=$(mktemp /tmp/siftivra-backoff-parity.XXXXXX)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v node)" scripts/check_source_batch_parity.mjs "$latestnews_checkout" --selection-fixtures "$parity_fixture"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$parity_fixture" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v cargo)" test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
rm "$parity_fixture"
```

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-crawler/src/backoff.rs` | `7b61e29fc7ac2c9fa02d76acd53d4c5c516490120f5b066e6fc044f3faba8cae` |
| `crates/siftivra-crawler/src/scheduler.rs` | `68c95d07d4cd30315e0e5176c85ff1583f32ebeddc5c7480754a096ae7921517` |
| `crates/siftivra-crawler/src/scheduler_tests/failure_backoff.rs` | `32a653e7c32bd083a7b2db64b7911a1a63d53ba2581d2e82e6ad00fc0215fefd` |
| `crates/siftivra-crawler-transport/src/runtime_tests/failure_backoff.rs` | `82c52a92119d169e9fa8f0e8601d7a4bad60065fed4190fae7c681f953c7049c` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |
| `apps/desktop/Cargo.lock` | `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e` |

## 历史候选的未完成范围

状态仅保存在同一次模拟预览的内存中。跨进程持久化、动态 `topstories` 的跨刷新状态、真实来源和网络、其他平台尚未验收。工作区仍保留两项未通过的文章身份回归。完整 S2 尚未通过。
