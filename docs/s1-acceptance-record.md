# S1 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S1 macOS 远端真实 Feed
- 记录时间：2026-12-20
- 代码验证提交：`566ed7f`（`feat: validate LatestNews batch items`）
- 前一项契约提交：`ef251bd`（`feat: add LatestNews discovery contracts`）
- 分支：`main`。代码提交 `566ed7f` 与 `origin/main` 同步
- 根工作区工具链：Rust `1.100.1`，host `aarch64-apple-darwin`

本记录只覆盖 S1 的契约 DTO 和 Batch 验证切片。S1 阶段尚未验收。

## 已完成切片

| 提交 | 范围 | 结果 |
| --- | --- | --- |
| `ef251bd` | 新增 `siftivra-contract` crate。加入 `NodeResponse`、`SourcesResponse`、来源元数据 DTO 和显式验证器。覆盖 camelCase 字段、节点身份、来源 ID、来源名称、来源间隔、HTTP(S) URL、重复来源 ID 和合法空目录。 | 已提交并推送。 |
| `566ed7f` | 增加 `BatchResponse`、`BatchData`、`BatchMeta` 和 `ArticleItem`。覆盖 `publishedAt`、`sourceId` 解码，条目 ID、标题、HTTP(S) URL、发布时间、来源 ID、`limit` 和 100 条上限验证。 | 已提交并推送。 |

## 已执行检查

### `ef251bd`

执行命令：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

结果：通过。契约 crate 的 5 个单元测试和 `siftivra-core` 的 10 个单元测试通过。两个 crate 的文档测试均为 0 个失败。

### `566ed7f`

执行命令：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

结果：通过。契约 crate 的 8 个单元测试和 `siftivra-core` 的 10 个单元测试通过。两个 crate 的文档测试均为 0 个失败。

### 文档和工作区检查

```sh
git diff --check
```

本次文档编辑后的工作区检查通过。验收记录文件尚未提交或推送。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| Feed reducer | 未完成。`siftivra-core` 尚未实现 S1 Feed 来源聚合、稳定去重排序、合法空结果和部分失败保留旧有效记录。 |
| 本地 HTTP 测试适配器（fixture adapter） | 未完成。尚未建立本地 HTTP 测试服务和完整契约测试向量。 |
| 取消和请求 fencing 的 Feed 接入 | 未完成。现有核心测试不等于远端 Feed 接入验收。 |
| 真实 LatestNews 服务联调 | 未执行。没有发起 `https://news.likanug.top` 的 `node`、`sources` 或条目读取请求。 |
| 桌面真实 Feed UI | 未完成。尚未实现并验收来源选择、真实标题/来源/更新时间、刷新、筛选、键盘操作和外链。 |
| 桌面真实窗口 Feed 渲染 | 未执行。S0 的窗口证据只覆盖离线探针状态，不证明真实 Feed UI。 |
| 虚拟行和滚动锚点 | 未完成。 |

## 当前结论

契约 DTO 和 Batch 验证切片已通过本地 Rust 格式、Clippy 和 workspace 测试。S1 仍未通过阶段验收。Feed reducer、本地 HTTP 测试适配器、真实服务只读联调和桌面真实 Feed UI 仍是阻塞项。
