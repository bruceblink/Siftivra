# S2 Feed 新文章提示验收记录

## 候选与范围

代码提交 `0417fc3b121f9100a1d954f48f5c642a8146c5b9`，环境为 macOS ARM64、仓库 Rust `1.100.1`。本记录只覆盖 Feed 新文章提示。

客户端比较同一节点、来源、已应用时间和本地筛选范围内的完整成功快照。首次加载不提示。刷新无变化时保留待查看提示。文章离开当前可见范围后不再计入提示。提示使用会话内的规范 URL，不改变阅读记录或 Outbox。

客户端最多跟踪 10,000 个已见 URL。超过上限后暂停记录新 URL。已有提示显示数量下界，或显示 `Tracking paused`。切换范围、离线样本或远端目录自动改变来源时清理提示。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-new-items-index.Br5uV5`。暂存文件与已测试候选逐项一致。该候选不包含工作区保留的两项文章身份回归。桌面全量测试未跳过测试项。主会话日志位于 `/tmp/siftivra-new-items-index-test.log`。

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 串行全量测试 | PASS，443/443 |
| 视觉测试与 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --cached --check` | PASS |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --cached --check
```

测试覆盖连续刷新、截断、隐藏文章、范围切换、部分和陈旧结果、容量上限，以及 Rune 视口和键盘焦点。

## 原生窗口验证

使用 macOS ARM64 宽窗口和 `127.0.0.1:51170` 本地模拟服务。二进制 SHA-256 为 `89625294994570a3a53d302b24ae25d5141576968ff45e8ee46eb411c11ba595`。选择 Hacker News，滚动并选中 `hackernews article 09`。模拟服务插入两篇文章后刷新，界面显示 `New · 2`，原位置和选中状态保持。点击提示后，列表顶部显示 100 和 101，原文章仍被选中，刷新按钮获得键盘焦点。模拟服务已停止。

## 紧凑布局软件检查

代码提交 `0417fc3b121f9100a1d954f48f5c642a8146c5b9` 的独立 Rune 无头运行时检查覆盖 `960/1000/1100/1199/1200/1280/1920 × 640`。各尺寸下标题未截断，`New` 与 `Refresh` 位于标题栏内且互不重叠。测试实际点击 `New`，确认提示清零并将焦点恢复至 `Refresh`。日志位于 `/tmp/siftivra-compact-audit.log`。

## 未完成范围

窄窗口原生提示布局尚未验证。快速切换筛选后立即刷新的滚动修复见[滚动锚点验收](s2-filtered-feed-scroll-acceptance-record.md)。工作区保留两项未通过的文章身份回归，分别涉及同 URL 不同 ID 和同 ID 不同 URL。完整 S2 尚未验收。
