# LatestNews 单源 `source-only + since` 低频只读审查

## 范围与边界

本次补充真实 SourceBatch 的单源 `source-only + since` 维度。此前的真实请求同时
包含显式 source、column/type selector、`since` 和 `latest`，本次移除 column/type，
验证没有 selector 扩展时的严格来源范围和 since/limit echo。

请求先读取 `/api/v1/node` 和 `/api/v1/sources`，动态确认 enabled source
`36kr-quick`。业务请求只发送一次：

```json
{
  "sources": ["36kr-quick"],
  "latest": false,
  "limit": 20,
  "since": 1700000000000
}
```

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在临时
harness 的内存中读取和解码，没有写入仓库、日志或测试产物。首个请求为 2xx，未发送
复核请求；harness 执行后已清理。

## 环境与执行

- 仓库基线：`652cb3e`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-remote-source-only-since-icxCMB`（执行后已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR="$harness/target" \
    rustup run stable cargo run \
    --manifest-path "$harness/Cargo.toml" \
    --offline --quiet
  ```

发现接口结果：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7`，响应 `12913` bytes |

动态目录确认 `36kr-quick` 为 enabled source，source type=`realtime`，column=`tech`。
本次业务请求不发送这两个 selector。

## SourceBatch 结果

| 请求 | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | filters echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `sources=[36kr-quick]`, `latest=false`, `limit=20`, `since=1700000000000` | `200` / PASS | `1 / 1` | `1 / 0` | `20 / 20` | `false` | `0` | sources=`[36kr-quick]`; columns=`[]`; types=`[]`; since=`1700000000000`; limit=`20` |

响应通过 `decode_batch_for_request`。returned/omitted 保持显式 source 的严格范围，
没有服务端来源扩展；`partial=false`、`errors=0`，since/limit 和空 selector echo
均与请求一致。

## 验收结论

- **通过**：单源 `source-only + since`、`latest=false`、`limit=20` 的 HTTP、request-aware
  decode、严格来源范围、计数、`partial/errors` 以及 `sourceIds/columns/types/since/limit`
  echo。
- **通过范围约束**：请求低频且只发送一次；无认证、无写入、无 event 请求；响应正文只在
  内存处理；临时 harness 已清理。
- **未执行**：多个显式 source、其他 `since` 值、其他 limit、column/type selector、
  服务端故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充单源 `source-only + since` 的真实服务样本，不代表全部服务兼容性或 S2
整体完成。
