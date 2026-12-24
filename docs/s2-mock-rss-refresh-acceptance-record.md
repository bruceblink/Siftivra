# S2 模拟单源 RSS 刷新验收记录

## 候选与范围

代码提交 `56f3ff6e1455abb56cf4591652e4f32f18b83883`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录仅覆盖单次安装的合成单源 RSS 场景。场景使用注入的获取函数和可控时钟。

Worker 分别保留已启动请求的间隔和已接受的快照。快照包含 `ETag` 和 `Last-Modified`。未到刷新时间时不发请求，界面保留当前文章并显示提示。到期后，304 复用已接受的快照，合法空快照也保持为空。失败、取消和迟到结果不能覆盖快照。已启动请求的间隔仍然保留。替换场景或改变端点定义时不复用旧状态。取消不保证已阻塞的物理 I/O 立即结束。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-rss-refresh-index.DnTSRo`。候选不包含工作区保留的两项文章身份失败回归。根与桌面工作区的格式、严格 Clippy、构建和串行全量测试均通过。桌面测试通过 463/463，视觉测试通过 53/53，UI token 检查通过。日志位于 `/tmp/siftivra-rss-index-root-test.log` 和 `/tmp/siftivra-rss-index-desktop-test.log`。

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

真实桌面 Worker 测试使用注入的获取函数和可控时钟，覆盖首次响应、未到期不请求、条件请求与 304、合法空结果、失败恢复、取消、迟到结果及场景替换。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口。候选二进制 SHA-256 为 `8c824bfc0cb687d7a8ac22bd9b7dcb0c562d986185f85a2732c235d8c281acf9`。启动合成场景后，在刷新间隔到期前点击 Refresh。窗口显示 `Refresh is not due yet. Keeping the current articles.`，原文章仍显示。原生窗口未验证 304、到期恢复或真实网络请求。

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked --offline -- --scene crawler-opt-in-fixture
```

## 未完成范围

跨进程持久化、多来源、动态 `topstories` 的跨刷新状态、真实来源和其他平台尚未验收。真实来源须单独完成权利审核并由用户启用。工作区仍保留两项未通过的文章身份回归。完整 S2 尚未通过。
