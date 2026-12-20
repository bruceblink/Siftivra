# S2 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S2 档案、一致性和本地数据
- 记录时间：2026-12-20
- 分支：`main`
- 当前代码提交：`fca831d`（`test: integrate history client with native transport`）
- Rust 工具链：Rust `1.100.1`，host `aarch64-apple-darwin`

本记录覆盖 S2 的十二个前置切片：API/contract crate 模块拆分、按 scope 隔离的内存缓存 freshness 策略、按 scope 隔离的阅读状态、历史搜索和注册事件的 DTO、请求构造与统一解码边界、只读 HistoryClient 编排、SQLite/WAL 存储基础层、版本化导出/导入、存储恢复回归覆盖，以及 native `UreqTransport` 的本地 HTTP 集成测试。真实历史接口联调、native desktop flow、完整恢复和崩溃故障验证仍未完成，因此不代表 S2 阶段已经验收通过。

## 已完成切片

| 提交 | 范围 | 结果 |
| --- | --- | --- |
| `736b193` | 拆分 `siftivra-contract`。根文件只保留模块声明和 `pub use`；wire DTO 放入 `types.rs`，验证逻辑放入 `validation.rs`，测试放入 `tests.rs`。 | crate-root 公开导入保持兼容。文件行数为 `lib.rs` 13、`types.rs` 221、`validation.rs` 240、`tests.rs` 297；11 个 contract tests 通过。 |
| `9588d18` | 新增 `siftivra-core::cache`。`CacheScope` 按 node、API scope、account/profile 和 query fingerprint 隔离；`CachePolicy` 使用 fresh 7 天、reload 30 分钟、未来时间容忍 60 秒；`CacheStore` 只接受完整或合法空结果替换，partial/failure 保留旧值。 | 覆盖 Fresh/Stale/Invalid、负时间、整数溢出、scope lookup/remove 和旧值保留。新增 6 个 cache tests。 |
| `e302e86` | 新增 `siftivra-core::reading`。`ReadingScope` 按 node/account/profile 隔离，`ArticleKey` 在入口验证；状态包括 `Unread`、`Read`、`Saved` 和 `Hidden`；提供稳定排序的纯数据导出。 | 覆盖状态转移、重复更新、非法 key/scope、scope 隔离、导出顺序和清理隔离。新增 5 个 reading tests。明确不写 SQLite、不执行 IO、不提供跨进程持久化。 |
| `fcb3140` | 新增 `siftivra-contract::history`。加入文章搜索和注册事件分页 request/response DTO 及验证器。 | 搜索验证 UTF-16 query 长度、request echo、limit、source/since、Unavailable 模式、来源和 URL；事件验证身份、candidate ID、固定 `limit=30`、cursor 前进、行数、重复来源和混合错误边界。新增 4 个 history tests，contract tests 共 15 个。 |
| `d9ba6d7` | 拆分 `siftivra-api`。根文件只保留模块声明和 `pub use`；协议/解码、错误边界、fixture transport 和 native transport 分别放入 `protocol.rs`、`errors.rs`、`fixture.rs` 和 `native.rs`。 | crate-root 公开导入保持兼容。最终文件行数为 `lib.rs` 21、`protocol.rs` 314、`errors.rs` 198、`fixture.rs` 220、`native.rs` 221；API 基础 tests 通过。 |
| `efad646` | 新增 `siftivra-storage` SQLite/WAL 基础层，使用 `rusqlite` 0.44 bundled。`Storage::open` 设置 WAL、foreign keys、busy timeout 和 FULL synchronous，并执行幂等 schema version 1 migration。加入 `schema_version`、scope 完整的 `cache_snapshot`、`reading_state` 表，以及 cache/reading 读写和清理方法。 | 4 个基础 storage tests 通过；后续 export/import 切片使 storage tests 共 8 个。最终 `lib.rs` 537 行，`export.rs` 331 行，所有 Rust 文件小于 600 行。 |
| `1723d83` | 在 API 层增加 `decode_article_search`、`decode_article_event`、`ARTICLE_SEARCH_PATH` 和 `EVENTS_PATH`。统一复用 HTTP 状态、空响应、25 MiB 限制、JSON 和历史契约验证边界。 | 新增 5 个 API history decode tests，API tests 共 25 个；覆盖成功、合法空、非 2xx、空响应、非法 JSON、游标和契约错误。 |
| `6404cb8` | 为 `siftivra-storage` 增加版本化 JSON export/import。导出按 scope 和 key 稳定排序；导入先验证版本、scope、状态、时间、重复键和 payload 大小，再用一个 SQLite 事务替换 cache/reading 表。 | 新增 4 个 storage export/import tests；storage tests 共 8 个，覆盖 round-trip、非法版本/字段、重复记录、超大输入、旧数据保留和原子导入。 |
| `400a968` | 增加 API history request builders。文章搜索和事件分页只构造 HTTP GET，校验请求 ID、HTTP(S) 基础 URL、查询、来源、`since`、事件 ID 和 cursor，并对 query/path 参数执行 percent encoding；请求不包含 body，也不执行网络。 | 新增 5 个 API history request tests；API tests 共 30 个。 |
| `9584d60` | 增加只读 `HistoryClient<T>` 编排。客户端复用 request builders，通过注入的 `HttpTransport` 发送 GET，再进入统一 history decode/contract boundary；不实现重试、调度或写操作，错误显示文本不包含 URL、请求体、响应体或调用方输入。 | 新增 6 个 API history client tests；API tests 共 36 个。覆盖 request ID、GET/无 body、固定事件页大小、fixture transport、decode/contract error 和非法基础 URL。 |
| `53e91b8` | 增加 SQLite 存储恢复回归覆盖。验证失败写事务关闭并重开后没有部分 `reading_state`，导入后关闭并重开仍保持 cache、reading 和稳定 export，非法状态或超大导入失败时保留旧 cache。 | `siftivra-storage` tests 共 9 个；覆盖受控事务回滚、导入重开和旧数据保留。该切片不等同于崩溃注入、磁盘满或生产恢复验收。 |
| `fca831d` | 为 `HistoryClient<UreqTransport>` 增加 loopback 本地 HTTP 集成测试。抽取有界的单请求 `HttpFixture`，记录请求并限制读取大小与超时；覆盖文章搜索 GET、事件 cursor GET 和 503 非 2xx 错误隐私边界，并复用原 `ureq_transport` 测试。 | 新增 3 个 API native history tests；API tests 共 39 个。该切片只证明确定性本地 HTTP adapter 行为，不证明 LatestNews 真实服务兼容或 native desktop UI 证据。 |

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
  - `siftivra-api`：39 个测试通过，其中 20 个既有 API tests、5 个 history decode tests、5 个 history request tests、6 个 history client tests 和 3 个 native history integration tests。
  - `siftivra-contract`：15 个测试通过，其中 11 个既有 contract tests 和 4 个 history tests。
  - `siftivra-core`：41 个测试通过，其中 28 个 unit tests 和 13 个 `crates/siftivra-core/tests/feed.rs` integration tests。
  - `siftivra-storage`：9 个单元测试通过，覆盖 WAL/schema/reopen、scope 隔离、旧完整缓存保留、reading state 重开、事务回滚后重开、export/import round-trip 后重开和非法导入保留旧数据。
  - 文档测试无失败。

本轮没有访问真实服务，没有保存 token、Cookie、响应正文或真实账户数据。新增和拆分后的 Rust 源文件均小于 600 行。API、contract 和 core 的模块拆分均保持 crate-root 公开导入兼容。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| SQLite schema、WAL 单写和事务基础 | 已完成前置范围。`siftivra-storage` 已设置 WAL、foreign keys、busy timeout、FULL synchronous，执行幂等 schema version 1 migration，并通过 9 个本地 SQLite/export/recovery tests。完整生产 migrations、崩溃注入和恢复策略仍未完成。 |
| cache 跨进程恢复和清理 | 未完成。当前只验证 scope、freshness 和旧值保留。 |
| reading state 持久化 | 部分完成。SQLite 基础层可按完整 scope 写入和重开读取 reading state；版本化 JSON export/import 已完成前置验证，但仍未实现加密、跨版本迁移和完整恢复流程。 |
| 历史搜索和事件分页 HTTP 接入 | 部分完成。API 已有 request builders、统一 decode boundary、注入式 `HistoryClient<T>` 编排和 loopback `UreqTransport` 集成 tests；尚未在 native desktop flow 中执行真实请求，也未执行真实服务联调。 |
| TS/Rust 差分 fixtures | 未完成。当前使用自有合成 fixtures，没有完成跨语言差异清单。 |
| 崩溃重开、磁盘写入中断、磁盘满和完整导出恢复 | 未执行。当前只验证受控事务回滚、失败事务关闭/重开后无部分写入，以及导入后的关闭/重开 round-trip。 |
| S2 阶段验收 | 未通过。完整导出/恢复、真实 HTTP history 接入、差分、崩溃重开和存储故障验证仍是必要条件。 |

## 当前结论

`736b193`、`9588d18`、`e302e86`、`fcb3140`、`d9ba6d7`、`efad646`、`1723d83`、`6404cb8`、`400a968`、`9584d60`、`53e91b8` 和 `fca831d` 完成了 S2 的前置切片。当前证据证明 scope 隔离、cache freshness、旧值保留、reading state 转移、稳定导出记录、历史输入验证、历史 request/decode boundary、HistoryClient 只读编排、loopback native HTTP adapter 集成、API 模块边界、SQLite/WAL 基础事务、受控失败后的重开检查和版本化导出/导入在确定性测试中成立。证据不证明完整 SQLite 恢复、崩溃重开、跨进程一致性、LatestNews 真实历史接口兼容、native desktop UI、导出加密/迁移或完整 S2 产品功能。

S2 仍在开发中。下一步应在 native desktop flow 中以低频只读方式接入并联调真实历史 HTTP 端点，完善 export/import 的版本迁移和恢复校验，建立 TS/Rust 差分 fixtures，再执行崩溃重开、写入中断、磁盘满和存储故障测试。未经这些检查，不得标记 S2 通过。

## 文档检查

```sh
git diff --check
```

本次文档编辑后的检查通过。文档文件未提交或推送。
