# LatestNews `limit=101` clamp 低频只读审查

## 范围与边界

本次补充 SourceBatch 的线上 limit clamp 证据。前序报告已验证
`36kr-quick` 的显式 source、`tech/realtime` selector、`since=1700000000000`、
`latest=false` 以及 `limit=1/20`。本次复用同一请求，将调用方原始 `limit` 设为
`101`。当前 Rust request builder 应把正数 limit 规范化为 LatestNews wire 上限
`100`；响应 echo 也必须为 `100`。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在
临时 harness 的内存中读取和解码，没有写入仓库、日志或测试产物。首次请求返回
2xx，因此没有发送复核请求；harness 执行后已清理。

## 环境与执行

- 仓库基线：`55da0ae`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-limit-clamp-101-euO514`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=target \
    rustup run stable cargo run --offline --quiet
  ```

发现接口先于业务请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7`，响应 `12913` bytes |

动态目录确认 enabled source `36kr-quick` 存在，`column=tech`，`type=realtime`。

## SourceBatch 结果

业务请求字段为：

```json
{
  "sources": ["36kr-quick"],
  "column": ["tech"],
  "type": ["realtime"],
  "latest": false,
  "limit": 101,
  "since": 1700000000000
}
```

request builder 生成的 wire body 为 `98` bytes，`limit=100`，`since=1700000000000`。
因此调用方原始值 `101` 已按协议上限规范化为 wire 值 `100`。

| 请求 | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | filters echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `sources=[36kr-quick]`, `column=[tech]`, `type=[realtime]`, `latest=false`, `limit=101`, `since=1700000000000` | `200` / PASS | `23 / 22` | `22 / 1` | `249 / 499` | `true` | `0` | sources=`23`; columns=`[tech]`; types=`[realtime]`; since=`1700000000000`; limit=`100` |

响应 body 为 `86825` bytes。`decode_batch_for_request` 通过来源扩展、selector、since
和 limit 的 request-aware contract 校验。`partial=true` 是服务返回的来源状态，
本次 `errors=0`；客户端保留服务返回的来源数量和诊断字段。

## 验收结论

- **通过**：调用方 `limit=101` 被 request builder 规范化为 wire `limit=100`，响应
  `filters.limit=100` 与 `SourceBatchRequest::effective_limit()` 一致。
- **通过**：HTTP `200`、request-aware decode、来源扩展、计数、partial 状态和
  `sourceIds/columns/types/since/limit` echo 均通过。
- **通过范围约束**：请求只发送一次且为串行只读；无认证、无写入、无 event 请求；
  响应正文只在内存处理；临时 harness 已清理。
- **未执行**：`limit=1000` 的独立线上请求、其他 since 值、更多显式来源、服务端故障
  注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充一次线上 limit clamp 样本，不代表全部服务兼容性或 S2 整体完成。
