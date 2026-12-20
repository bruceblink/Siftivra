# S2 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S2 档案、一致性和本地数据
- 记录时间：2026-12-20
- 分支：`main`
- 当前代码提交：`d9ba6d7`（`refactor: split api transport modules`）
- Rust 工具链：Rust `1.100.1`，host `aarch64-apple-darwin`

本记录覆盖 S2 的五个前置切片：API/contract crate 模块拆分、按 scope 隔离的内存缓存 freshness 策略、按 scope 隔离的阅读状态，以及历史搜索和注册事件分页的只读 DTO 验证。所有切片都使用合成数据和纯内存状态。它们不实现 SQLite 持久化，不执行 HTTP 历史接口联调，也不代表 S2 阶段已经验收通过。

## 已完成切片

| 提交 | 范围 | 结果 |
| --- | --- | --- |
| `736b193` | 拆分 `siftivra-contract`。根文件只保留模块声明和 `pub use`；wire DTO 放入 `types.rs`，验证逻辑放入 `validation.rs`，测试放入 `tests.rs`。 | crate-root 公开导入保持兼容。文件行数为 `lib.rs` 13、`types.rs` 221、`validation.rs` 240、`tests.rs` 297；11 个 contract tests 通过。 |
| `9588d18` | 新增 `siftivra-core::cache`。`CacheScope` 按 node、API scope、account/profile 和 query fingerprint 隔离；`CachePolicy` 使用 fresh 7 天、reload 30 分钟、未来时间容忍 60 秒；`CacheStore` 只接受完整或合法空结果替换，partial/failure 保留旧值。 | 覆盖 Fresh/Stale/Invalid、负时间、整数溢出、scope lookup/remove 和旧值保留。新增 6 个 cache tests。 |
| `e302e86` | 新增 `siftivra-core::reading`。`ReadingScope` 按 node/account/profile 隔离，`ArticleKey` 在入口验证；状态包括 `Unread`、`Read`、`Saved` 和 `Hidden`；提供稳定排序的纯数据导出。 | 覆盖状态转移、重复更新、非法 key/scope、scope 隔离、导出顺序和清理隔离。新增 5 个 reading tests。明确不写 SQLite、不执行 IO、不提供跨进程持久化。 |
| `fcb3140` | 新增 `siftivra-contract::history`。加入文章搜索和注册事件分页 request/response DTO 及验证器。 | 搜索验证 UTF-16 query 长度、request echo、limit、source/since、Unavailable 模式、来源和 URL；事件验证身份、candidate ID、固定 `limit=30`、cursor 前进、行数、重复来源和混合错误边界。新增 4 个 history tests，contract tests 共 15 个。 |
| `d9ba6d7` | 拆分 `siftivra-api`。根文件只保留模块声明和 `pub use`；协议/解码、错误边界、fixture transport 和 native transport 分别放入 `protocol.rs`、`errors.rs`、`fixture.rs` 和 `native.rs`。 | crate-root 公开导入保持兼容。文件行数为 `lib.rs` 20、`protocol.rs` 263、`errors.rs` 198、`fixture.rs` 220、`native.rs` 221；20 个 API tests 通过。 |

## 已执行检查

```sh
rustup run stable rustc -Vv
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

结果：全部通过。

- `cargo fmt --all -- --check`：退出码 0。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：退出码 0，无 warning。
- `cargo test --workspace --locked`：退出码 0。
  - `siftivra-api`：20 个测试通过。
  - `siftivra-contract`：15 个测试通过，其中 11 个既有 contract tests 和 4 个 history tests。
  - `siftivra-core`：41 个测试通过，其中 28 个 unit tests 和 13 个 `crates/siftivra-core/tests/feed.rs` integration tests。
  - 文档测试无失败。

本轮没有访问真实服务，没有保存 token、Cookie、响应正文或真实账户数据。新增和拆分后的 Rust 源文件均小于 600 行。API、contract 和 core 的模块拆分均保持 crate-root 公开导入兼容。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| SQLite schema、WAL 单写和事务恢复 | 未完成。当前 cache/reading 只在内存中运行。 |
| cache 跨进程恢复和清理 | 未完成。当前只验证 scope、freshness 和旧值保留。 |
| reading state 持久化 | 未完成。当前只提供稳定排序的纯数据导出记录，没有导入、版本校验或磁盘提交。 |
| 历史搜索和事件分页 HTTP 接入 | 未完成。当前只有 DTO、请求回显和输入验证，没有 native adapter 路由或真实服务联调。 |
| TS/Rust 差分 fixtures | 未完成。当前使用自有合成 fixtures，没有完成跨语言差异清单。 |
| 崩溃重开、磁盘写入中断、磁盘满和导出恢复 | 未执行。 |
| S2 阶段验收 | 未通过。上述存储、恢复、真实 HTTP 和差分验证仍是必要条件。 |

## 当前结论

`736b193`、`9588d18`、`e302e86`、`fcb3140` 和 `d9ba6d7` 完成了 S2 的纯内存前置切片。当前证据证明 scope 隔离、cache freshness、旧值保留、reading state 转移、稳定导出记录、历史输入验证和 API 模块边界在确定性测试中成立。证据不证明 SQLite 持久化、崩溃恢复、跨进程一致性、真实历史接口兼容或完整 S2 产品功能。

S2 仍在开发中。下一步应实现受 scope 约束的 SQLite schema/WAL 存储、reading state 持久化和导出/导入校验，再执行崩溃重开和存储故障测试。未经这些检查，不得标记 S2 通过。

## 文档检查

```sh
git diff --check
```

本次文档编辑后的检查通过。文档文件未提交或推送。
