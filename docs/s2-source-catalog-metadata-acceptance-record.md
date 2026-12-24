# S2 来源代表与目录元数据验收记录

## 候选与范围

- 核心候选 `6304c96949904739be4a5f88617cd2fa9b0fb23b`，桌面候选 `e9b9d97e7acee9921fb3e9f8d35631de943f35b3`。环境为 macOS ARM64、Rust `1.100.1`。
- `FeedItem` 使用规范 ID 记录显示文章的代表来源。多来源且无法确定代表来源时记录 `None`。去重保留全部来源集合，发布时间相同时按代表来源比较。目录保留别名 ID。
- 新增公开字段 `representative_source_id`。仓库外直接使用 `FeedItem` 结构体字面量的代码需要补充该字段，存在源码兼容风险。
- 桌面按 endpoint 和 node 保存来源与栏目快照。来源条目保留 ID、name、title、disabled、column 和 columnName，另保存栏目字段。快照不保留 type、redirectTo 等其他来源元数据。显示中的 Feed 保留独立快照。入口先核对固定上游规定的计数、重定向、栏目 ID 和引用，再过滤禁用来源。未知来源与已知但没有栏目的来源保持区分。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 根工作区格式、严格 Clippy、锁定构建和串行测试 | PASS，测试输出合计 480，包含嵌套运行。根全量在桌面最后一次测试 helper 调整前运行，核心候选未变 |
| Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，413/413 |
| 视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --check` | PASS |

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

测试覆盖多来源去重与等时刻排序、别名目录 ID、节点和目录切换、部分响应与失败、空目录，以及从 Discover 和 History 返回后的目录快照。桌面并行测试未验证。

## 未完成范围

本次未访问真实服务。目录元数据尚未用于栏目筛选。此次没有界面改动，原生窗口验收不适用。其他平台和完整 S2 仍未验收。
