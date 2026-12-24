# S2 Discover 本地模拟采集入口验收记录

## 候选与范围

代码提交 `39c73b8fc4cfdbe7d7523267ceb4b553972a900a`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录覆盖普通启动后在 Discover 打开的本地模拟采集预览。

用户选择 `Load local mock sources` 后，客户端通过 Worker 和内存模拟获取函数加载文章。用户可选择来源并点击 `Refresh`。`Return to Feed` 恢复原 Feed 的来源、连接和阅读范围。模拟预览使用独立阅读范围，不访问真实网络。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-discover-index.wTBEdT`。候选不包含工作区保留的两项文章身份失败回归。根与桌面工作区的格式、严格 Clippy、构建和串行全量测试均通过。桌面测试通过 473/473，视觉测试通过 53/53，UI token 检查通过。日志位于 `/tmp/siftivra-discover-index-root-test.log` 和 `/tmp/siftivra-discover-index-desktop-test.log`。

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

自动回归覆盖默认未加载、合法空结果、本地与远端 Feed 及原采集场景恢复。测试还覆盖 History、Reading、Hidden、Connect、取消、排队后到达的旧结果及失败保留。测试使用合成数据，不访问真实网络。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口。候选二进制 SHA-256 为 `dd937c96bd516be55a56522be7eddf64da759c81a452391729583d501cee9ae0`。普通启动后进入 Discover，点击 `Load local mock sources`。窗口显示模拟来源提示。选择 `hackernews` 并点击 `Refresh` 后显示两篇文章。点击 `Return to Feed` 后恢复四篇本地样本。

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked --offline
```

## 未完成范围

原生窗口尚未验证远端返回和故障场景。真实来源须单独完成权利审核并由用户启用。其他平台尚未验收。工作区仍保留两项未通过的文章身份回归，完整 S2 尚未通过。
