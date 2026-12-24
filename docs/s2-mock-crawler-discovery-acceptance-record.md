# S2 模拟动态采集验收记录

## 候选与范围

代码提交 `3a5c6998dc364ca01b90bfa8440b0dc8a0ea66cc`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录覆盖 Hacker News 专用合成场景。

场景 `--scene crawler-hackernews-discovery` 使用注入内存的 `SyntheticGet`。它读取合成 `topstories`，按首次出现顺序去重，最多请求 5 篇文章。合成来源通过权利审核后，每个端点分别登记并启用。客户端核对响应文章 ID 与请求 ID，通过验证后统一更新 Feed。合法空的 `topstories` 列表清空 Feed。无效响应或取消保留旧 Feed，并拒绝迟到结果更新界面。取消不保证已经阻塞的物理 I/O 立即停止。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-dynamic-index.F8nkXI`。候选不包含工作区保留的两项文章身份回归。根与桌面工作区的格式、严格 Clippy、构建和串行全量测试均通过。桌面测试通过 457/457，视觉测试通过 53/53，UI token 检查通过。日志位于 `/tmp/siftivra-dynamic-index-root-test.log` 和 `/tmp/siftivra-dynamic-index-desktop-test.log`。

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

后台 Worker 测试覆盖列表变化、重复、数量上限、ID 不匹配、HTTP 503、坏 JSON、响应超限、重定向、撤销授权、在途取消、重试和合法空结果。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口。融合候选二进制 SHA-256 为 `459924189fcb389f4b18babb3b71dbfdc13c4b59be590f9738ac68a06e0626c0`。启动合成场景后，点击刷新显示 `Synthetic story 301` 和 `Synthetic story 302`。选择 301 后，详情显示该文章。

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked --offline -- --scene crawler-hackernews-discovery
```

## 跨刷新状态修复

后续代码提交 `1dbf7f03b91b48fb7bf44c4c48fc8c816d820799` 修复同一次合成场景安装中的重复请求和条件请求。环境为 macOS ARM64、Rust `1.100.1`。Worker 保存已接受的 `topstories` ID 列表、各端点的响应验证信息和已启动请求的间隔。304 复用已接受的列表或对应端点快照。已验证的空 `topstories` 列表也可复用。文章端点只接受非空且 ID 匹配的结果；空、`null`、`deleted` 和其他无法核验的响应按原有规则拒绝。

合成场景只选择已分别批准并启用的端点，最多请求 5 篇。Worker 先获取 `topstories`，再检查本次选中的文章端点。若文章端点尚未到期，已发出的 `topstories` 请求仍保留间隔；Worker 不发送该文章请求，也不接受本轮候选。失败、取消和迟到结果不能提交新快照。已启动的请求仍保留间隔。重新安装场景后不复用旧状态。

精确暂存索引树 `04a596a71ad195d0232f963c3b77565dd3745e94` 与独立候选 `/tmp/siftivra-dynamic-candidate.Ol9YA0` 一致。候选不包含工作区保留的两项文章身份失败回归。根与桌面工作区的格式、严格 Clippy、构建和串行全量测试通过。桌面测试 490/490，视觉测试 53/53，UI token 检查通过。日志位于 `/tmp/siftivra-dynamic-{root,desktop}-{fmt,clippy,build,test}.log`。检查命令见上方软件验证。

Worker 测试使用注入的获取函数和可控时钟，覆盖列表 200/304、ID 变化与去重、空列表、无缓存的 304、错误 ID、`null` 和被跳过的文章、文章端点 304、撤销授权、不同到期时间、失败与取消、结果入队后取消及重新安装场景。文章端点未接受空结果。

原生复验使用二进制 SHA-256 `ff88b3704f04b032185e42bd05d238f6050b4a1516e1e3d75fed60aca4a5351c`。启动 `--scene crawler-hackernews-discovery` 后显示两篇模拟文章。立即刷新显示尚未到刷新时间的提示，原文章保留。原生窗口未验证 304、故障恢复或真实网络。

## 未完成范围

该场景仅使用内存合成响应。跨进程持久化和正常启动后的真实采集尚未验收。真实来源须单独完成权利审核并由用户启用。工作区仍保留两项未通过的文章身份回归。完整 S2 和其他平台尚未验收。
