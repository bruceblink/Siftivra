# LatestNews 显式 source、selector 与 since 低频只读审查

## 范围与边界

selector-only `latest=true`、`limit=1` 的 31 行远端矩阵已经通过。本次补充真实
`SourceBatch` 中同时使用显式 `sources`、`column/type` selector 和 `since` 的未覆盖
维度。请求先读取 node 和 sources 目录，再动态选择一个 enabled source 及其目录中的
column/type。业务请求只发送一次；本次返回 2xx，没有发送复核请求。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求字段为 `sources=[36kr-quick]`、`column=[tech]`、
`type=[realtime]`、`latest=true`、`limit=20`、`since=1700000000000`。请求没有认证头、
Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、`clearCache` 或 event
endpoint。响应正文只在临时 harness 内存中读取和解码，没有写入仓库、日志或测试产物。

## 环境与执行

- 仓库基线：`79bccb0`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-source-selector-since-*`（执行后已清理）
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

动态选择的来源为 `36kr-quick`，其 `column=tech`、`type=realtime` 均存在于已验证的
目录中。

## SourceBatch 结果

| 请求 | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | filters echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `sources=[36kr-quick]`, `column=[tech]`, `type=[realtime]`, `latest=true`, `limit=20`, `since=1700000000000` | `200` / PASS | `23 / 23` | `23 / 0` | `159 / 459` | `true` | `9` | sources=`23`; columns=`[tech]`; types=`[realtime]`; since=`1700000000000`; limit=`20` |

服务端按 selector 扩展来源目录，响应的 `returned=23` 与 `filters.sourceIds=23` 均通过
当前 request-aware contract。显式来源没有被静默遗漏；`partial=true` 和 `errors=9`
作为服务端来源诊断保留，未被当作 decoder 失败。

## 验收结论

- **通过**：显式 source、column/type selector、`since`、`latest` 和 `limit` 同时出现时，HTTP、request-aware decode、来源扩展、returned/omitted、条目计数、`partial/errors` 以及 `sourceIds/columns/types/since/limit` echo 均通过。
- **通过范围约束**：请求低频且串行；无认证、无写入、无 event 请求；响应正文只在内存处理；临时 harness 已清理。
- **未执行**：多个显式 source、其他 `since` 值、`latest=false`、其他 limit、故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充一个真实 SourceBatch 组合维度，不代表全部服务兼容性或 S2 整体完成。
