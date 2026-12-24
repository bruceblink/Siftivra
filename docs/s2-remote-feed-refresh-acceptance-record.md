# S2 远端 Feed 刷新验收记录

## 候选与范围

- 代码提交 `c851210aa0352646152d1098b9d9ea6417d10c09`，macOS ARM64，Rust `1.100.1`。
- 默认刷新离线样本。显式连接成功后，Refresh 使用当前规范服务地址和选中来源。修改地址后需要重新连接。
- 其他服务的目录在连接成功前不替换当前 Feed 的来源。连接失败时保留原 Feed 和选择。

## 软件与窗口检查

根工作区和 Desktop 的格式、严格 Clippy、锁定构建和串行测试均通过。Desktop 测试为 `346/346`。视觉测试为 `53/53`，UI token 检查通过。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked connected_refresh -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

定向刷新测试覆盖合法空结果后的同源重试、失败重试、地址编辑、工作区切换和两个服务的目录隔离。原来源选择消失时的回退断言保持通过。

真实 macOS 窗口使用本地 mock 服务。发现两个来源并连接后显示四篇文章。选择 Rust Blog 并点击 Refresh 后，HTTP 日志显示请求的 `sources` 仅为 `rust-blog`。窗口候选二进制 SHA-256 为 `c6143e66489c8e40240d7877e081ce7ae66b5d0ce609689ca277d802617ed908`。

本机日志位于 `/tmp/siftivra-validation-20261225/`，临时目录可能随系统清理。`desktop-test.log` 的 SHA-256 为 `453ed0faa8fcc94c56dc159bbe08640495a41222dbb304f55e34db43ab49f2e7`。

## 未完成范围

本次未访问真实来源。空目录和超过 100 个来源时的请求限制保持现状，未实现分批请求。在该历史候选中，桌面将所有来源文章合并为一个 `SourceResult`，合计超过 `30` 条会触发 core 的单来源限制。后续修复见[多来源批次聚合验收](s2-multi-source-batch-acceptance-record.md)。该切片通过不代表 S2 整体验收通过。
