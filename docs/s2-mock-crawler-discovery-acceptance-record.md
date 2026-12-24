# S2 模拟动态采集验收记录

## 候选与范围

代码提交 `3a5c6998dc364ca01b90bfa8440b0dc8a0ea66cc`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录覆盖 Hacker News 专用合成场景。

场景 `--scene crawler-hackernews-discovery` 使用注入内存的 `SyntheticGet`。它读取合成 `topstories`，按首次出现顺序去重，最多请求 5 篇文章。合成来源通过权利审核后，每个端点分别登记并启用。客户端核对响应文章 ID 与请求 ID，通过验证后统一更新 Feed。合法空结果清空列表。无效响应或取消保留旧 Feed，并拒绝迟到结果更新界面。取消不保证已经阻塞的物理 I/O 立即停止。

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

## 未完成范围

该场景仅使用内存合成响应。正常启动后的真实采集、跨刷新调度状态和条件请求持久化尚未验收。真实来源须单独完成权利审核并由用户启用。工作区仍保留两项未通过的文章身份回归。完整 S2 和其他平台尚未验收。
