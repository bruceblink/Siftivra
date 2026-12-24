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

## 未完成范围

状态仅保存在同一次模拟预览的内存中。跨进程持久化、动态 `topstories` 的跨刷新状态、真实来源和网络、其他平台尚未验收。工作区仍保留两项未通过的文章身份回归。完整 S2 尚未通过。
