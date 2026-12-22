# LatestNews 显式 source、selector、since 与 `latest=false` 低频只读审查

## 范围与边界

前一份报告 [`docs/remote-source-selector-since-audit-2026-12-22.md`](remote-source-selector-since-audit-2026-12-22.md)
已验证显式 `sources`、`column/type`、`since`、`latest=true` 和 `limit=20` 同时出现的
SourceBatch 请求。本次只将同一请求的 `latest` 改为 `false`，补充真实服务的历史/缓存
读取语义；不扩展来源、selector、since 或 limit 的其他维度。

请求先读取 `/api/v1/node` 和 `/api/v1/sources`，动态确认 enabled source
`36kr-quick` 及其 `column=tech`、`type=realtime`。业务请求使用当前 Rust
`UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`，字段为
`sources=[36kr-quick]`、`column=[tech]`、`type=[realtime]`、`latest=false`、`limit=20`、
`since=1700000000000`。

请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、
`clearCache` 或 event endpoint。响应正文只在临时 harness 的内存中读取和解码，没有
写入仓库、日志或测试产物。本次返回 2xx，没有发送复核请求；harness 执行后已清理。

## 环境与执行

- 仓库基线：`5201523`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-remote-latest-false-20261222`（执行后已清理）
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
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7` |

## SourceBatch 结果

| 请求 | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | filters echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `sources=[36kr-quick]`, `column=[tech]`, `type=[realtime]`, `latest=false`, `limit=20`, `since=1700000000000` | `200` / PASS | `23 / 22` | `22 / 1` | `199 / 499` | `true` | `1` | sources=`23`; columns=`[tech]`; types=`[realtime]`; since=`1700000000000`; limit=`20` |

服务端按 selector 扩展来源目录。`returned`、`omitted`、`partial` 和 `errors` 均通过
当前 contract 校验；显式来源仍出现在 response `filters.sourceIds` 中，未发生静默遗漏。
`latest=false` 不改变 selector、since 和 limit 的 request echo 规则。

## 验收结论

- **通过**：显式 source、column/type selector、`since`、`latest=false` 和 `limit=20`
  同时出现时，HTTP、request-aware decode、来源扩展、returned/omitted、条目计数、
  `partial/errors` 以及 `sourceIds/columns/types/since/limit` echo 均通过。
- **通过范围约束**：请求低频且串行；无认证、无写入、无 event 请求；响应正文只在内存
  处理；临时 harness 已清理。
- **未执行**：多个显式 source、其他 `since` 值、其他 limit、服务端故障注入、event
  endpoint、真实窗口操作和平台层检查。

本报告只补充一个 `latest=false` 的真实 SourceBatch 组合，不代表全部服务兼容性或 S2
整体完成。
