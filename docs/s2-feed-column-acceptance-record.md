# S2 Feed 栏目筛选验收记录

## 候选与范围

- 候选代码 `5c40c52b6d6377265a5dbf918f777161305f132e`，环境为 macOS ARM64、Rust `1.100.1`。
- 栏目筛选仅作用于当前已加载的 Feed。文章按代表来源归入栏目。跨来源同 URL 的文章只显示一次，使用代表来源的栏目。别名来源的栏目冲突时归入 Unknown。
- 栏目选择不请求网络。单源模式只筛该来源已加载的文章。选择 All sources 并刷新时，若已发现的启用来源数量不超过刷新上限，客户端会分批请求这些来源。各批次完整成功后才更新 Feed。每个来源仍受请求数量和时间范围限制，结果不包含所有历史文章。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，423/423 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --check` | PASS |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

自动测试覆盖跨来源同 URL 的代表栏目、别名冲突归入 Unknown、无栏目和未知或空白 ID。测试也覆盖来源与搜索组合、Tab 和 Enter 操作及方向键、节点与工作区切换、部分失败和空目录。刷新或重选后，测试核对不可见的选中项已清除。

## 原生窗口验证

真实 macOS Rune 窗口连接隔离的 `http://127.0.0.1:50960` 测试服务。二进制 SHA-256 为 `b8bf88050fb6134f2ef80a53dcaf1422d665b986cd4b5da91751730d5fb165f4`。

All 显示 3 篇，Engineering 显示 1 篇，Languages 显示 2 篇，其中包括 B 较新的共享文章。Empty 显示 0 篇并展示空态。栏目选择未产生额外 HTTP 请求。日志位于 `/tmp/siftivra-column-acceptance-20261225/requests.log`，测试服务已关闭。

## 未完成范围

本次只使用合成数据。真实来源、其他平台、桌面并行测试和完整 S2 未验收。窗口验证覆盖上述栏目选择和空态，其他边界由自动测试验证。
