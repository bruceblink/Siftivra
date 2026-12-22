# LatestNews 公开服务扩展只读兼容审查

## 范围

本记录扩展当前 Rust request builder、native transport 和 contract decoder 的公开服务覆盖。所有请求均为低频只读请求。未发送 `refresh`、`maintenance`、`force`、`clearCache`、`insights` 或其他写请求。未设置认证头、Cookie 或 token。响应正文只在临时 harness 进程内解码，没有保存到仓库、日志或测试产物。

真实事件 endpoint 未请求。`q=rust` 的 History 样本没有 `eventId`，按当前用户范围将该限制视为测试数据限制，不作为本次审查失败。

## 环境与工具

- 仓库提交：`5cc563a65046085bdd2cda5bee7e1b12371f3d36`
- 平台：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-service-audit-2026-12-21`
- 临时 harness 使用 `UreqTransport`、`build_source_batch_request`、`decode_node`、`decode_sources`、`decode_batch_for_request`、`build_article_search_request` 和 `decode_article_search`。

执行命令：

```sh
cargo run --manifest-path /tmp/siftivra-service-audit-2026-12-21/Cargo.toml --offline
```

harness 执行后已删除，未发现残留进程或临时目录。

## 请求与结果

| 请求 | HTTP / decoder | 结果摘要 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0` |
| `GET /api/v1/sources` | `200` / PASS | total=`56`，enabled=`56`，disabled=`0`，columns=`7`，errors=`0` |
| `POST /api/v1/sources/batch`，显式 source=`36kr-quick`，`limit=20`、`latest=false` | `200` / request-aware PASS | requested/resolved=`1/1`，items/unfiltered=`20/20`，partial=`false`，omitted=`0`，errors=`0`，status=`StaleCache` |
| `POST /api/v1/sources/batch`，selector-only `column=china`、`type=realtime`、`limit=20` | `200` / request-aware PASS | requested/resolved=`35/32`，items/unfiltered=`577/700`，partial=`true`，omitted=`3`，errors=`2` |
| `POST /api/v1/sources/batch`，显式 source=`36kr-quick` 同时带 `column=china`、`type=realtime`、`limit=20` | `200` / request-aware PASS | requested/resolved=`35/32`，items/unfiltered=`582/707`，partial=`true`，omitted=`3`，errors=`21`；服务端按 selector 扩展来源，当前 decoder 接受合法扩展并保留诊断 |
| `GET /api/v1/articles/search?q=rust&limit=20&source=hackernews` | `200` / PASS | status=`Ok`，mode=`Like`，items/itemCount=`5/5`，errors=`0`，source echo=`hackernews`，since=`None`，limit=`20`，event_ids=`0` |
| `GET /api/v1/articles/search?q=rust&limit=20&since=1700000000000` | `200` / PASS | status=`Ok`，mode=`Like`，items/itemCount=`8/8`，errors=`0`，source=`None`，since echo=`1700000000000`，limit=`20`，event_ids=`0` |

`partial=true` 的两个 selector 请求仍通过 request-aware decoder。该结果证明当前 decoder 能处理服务端按 selector 扩展来源、部分结果、omitted source 和错误诊断的合法响应；它不表示这些请求没有服务端诊断，也不表示完整来源覆盖。

## 验收结论

- **通过**：node、sources、显式 source batch、selector-only batch、source+selector batch 和 History source/since 查询均通过当前 Rust request/response 边界。
- **通过**：source echo、column/type echo、limit/since 及 partial/errors/omitted 诊断均由 request-aware decoder 校验；source+selector 的远端来源扩展被接受。
- **通过**：本次请求未使用认证或写接口，响应正文未保存，临时 harness 已清理。
- **未执行**：真实 event endpoint（公开样本没有 eventId）、完整来源矩阵、所有 column/type 组合、服务端故障注入、真实可见窗口点击。
- **边界**：本记录扩展了公开只读兼容证据，但不代表完整服务兼容性或 S2 完成。剩余差异包括完整来源覆盖、所有 partial/error 向量、跨版本/跨设备 recovery 和更广泛 TS/Rust 差分。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
