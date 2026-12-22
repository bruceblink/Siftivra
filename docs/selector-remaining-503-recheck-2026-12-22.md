# LatestNews selector 剩余 503 行低频复核

## 范围与边界

前五批审查和最终失败行复核已经覆盖 31 行 selector-only 矩阵，参数均为
`latest=true`、`limit=1`。本次等待至少 35 秒后，按串行方式复核此前仍只得到
HTTP `503` 的四个 column+type 组合：

- `column=tech` + `type=realtime`
- `column=finance` + `type=hottest`
- `column=realtime` + `type=normal`
- `column=hottest` + `type=hottest`

每个请求只发送一次主请求；非 2xx 状态等待约 2 秒后只发送一次同请求复核。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`。
请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、
`clearCache` 或 event endpoint。响应正文只在临时 harness 内存中读取状态、长度和
成功响应的解码结果；HTTP `503` 不进入 batch 解码。harness 执行后已清理。

## 环境与执行

- 仓库基线：`4bb8ea6`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-remaining-503-recheck-2026-12-22-*`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR="$harness/target" \
    cargo run \
    --manifest-path "$harness/Cargo.toml" \
    --offline --quiet
  ```

发现接口先于 selector 请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，columns=`7`，响应 `12913` bytes |

## 复核结果

成功响应均通过 `decode_batch_for_request`。`requested/resolved`、`returned/omitted`、
`items/unfiltered`、`partial` 和 `errors` 来自 batch `meta`；`echo` 来自
`meta.filters`。非 2xx 响应只记录 HTTP 状态和正文长度，没有保存或解析正文。

| selector | 首次请求 | 受控复核 | 解码与结果 |
| --- | --- | --- | --- |
| `column=tech`, `type=realtime` | `200` | 不适用 | `PASS`；requested/resolved=`23/23`，returned/omitted=`23/0`，items/unfiltered=`20/460`，partial=`true`，errors=`4`，echo=`tech`/`realtime`/`1` |
| `column=finance`, `type=hottest` | `200` | 不适用 | `PASS`；requested/resolved=`41/39`，returned/omitted=`39/2`，items/unfiltered=`38/852`，partial=`true`，errors=`11`，echo=`finance`/`hottest`/`1` |
| `column=realtime`, `type=normal` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |
| `column=hottest`, `type=hottest` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |

此前失败的 `column=finance,type=normal` 在同一低频窗口等待 35 秒后的独立一次元数据
诊断中也返回 HTTP `200` 并通过解码：requested/resolved=`17/17`、returned/omitted=`17/0`、
items/unfiltered=`16/366`、partial=`true`、errors=`5`、echo=`finance`/`normal`/`1`。
这条结果不改变本次四行请求的边界，但补充了该失败行已恢复的成功证据。

## 完整 selector-only 矩阵状态

- 7 个 column-only：`7/7` 有成功解码证据。
- 3 个 type-only：`3/3` 有成功解码证据。
- 21 个 column+type：`19/21` 有成功解码证据；`realtime+normal` 和
  `hottest+hottest` 仍只有 HTTP `503`。
- 31 行 selector-only、`latest=true`、`limit=1` 已全部至少执行一次。此前的 503 行中
  `finance+normal`、`tech+realtime` 和 `finance+hottest` 已在后续低频窗口恢复为可解码
  `200`；当前仍缺少两个组合的成功 batch contract/echo 证据。

因此完整执行覆盖已完成，但远端成功硬门槛仍未通过。现有证据表明这些 `503` 会随服务
窗口变化，不能把它们归因于客户端实现缺陷，也不能把 `503` 转换为空结果或 partial
成功。公开测试数据的 `event_ids=0` 范围、显式 source/`since`/其他 limit、故障注入、
真实窗口操作和平台层检查仍未执行。
