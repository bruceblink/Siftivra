# LatestNews 多显式来源 selector + since + limit=1 低频只读审查

## 范围与边界

本次补充 S2 的多显式来源真实服务维度。先动态读取 `/api/v1/node` 和
`/api/v1/sources`，从 enabled source 中选择两个具有相同 `column/type` 的来源，
然后发送一次低负载 SourceBatch 请求。选择的来源为 `4hou` 和 `anquanke`，共同
属于 `column=china`、`type=hottest`。

请求上下文为 `sources=[4hou,anquanke]`、`column=[china]`、`type=[hottest]`、
`latest=false`、`limit=1`、`since=1700000000000`。请求使用当前 Rust
`UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`。
请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、
`clearCache` 或 event endpoint。响应正文只在临时 harness 的内存中读取和解码，
没有写入仓库、日志或测试产物。首次请求为 2xx，因此没有发送复核请求。

## 环境与执行

- 仓库提交：`04f66cc`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-multi-source-selector-since-limit1-audit-v1`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-multi-source-selector-since-limit1-audit-v1/target \
    rustup run stable cargo run \
    --manifest-path /tmp/siftivra-multi-source-selector-since-limit1-audit-v1/Cargo.toml \
    --offline --quiet
  ```

发现接口结果：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7` |

## SourceBatch 结果

| 请求 | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `sources=[4hou,anquanke]`, `column=[china]`, `type=[hottest]`, `latest=false`, `limit=1`, `since=1700000000000` | `200` / PASS | `40 / 37` | `37 / 3` | `12 / 772` | `true` | `2` | sources=`40`; columns=`[china]`; types=`[hottest]`; since=`1700000000000`; limit=`1` |

`decode_batch_for_request` 通过了显式来源扩展、selector、since 和 limit 的 request-aware
contract 校验。服务端将两个显式来源扩展到 40 个来源，返回 37 个来源并省略 3 个；
`partial=true` 和 `errors=2` 是服务端来源诊断，客户端保留这些诊断。

## 验收结论

- **通过**：多显式来源 + `column/type` + `since` + `latest=false` + `limit=1` 的真实只读请求；HTTP、request-aware decode、来源扩展、计数、partial/error 诊断和全部 selector/since/limit echo 均通过。
- **通过范围约束**：请求只发送一次且为串行低负载；无认证、无写入、无 event 请求；响应正文只在内存处理；临时 harness 已清理。
- **未执行**：三个或更多显式来源、其他 since、`limit=101` 的线上 clamp、服务端故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充多显式来源低负载样本，不代表完整服务兼容性或 S2 完成。现有本地
builder 已覆盖 limit clamp 和 request-aware contract；线上高负载 limit 与故障注入
继续保持独立验收边界。
