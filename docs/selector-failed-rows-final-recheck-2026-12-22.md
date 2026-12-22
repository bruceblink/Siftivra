# LatestNews selector 失败行最终低频复核

## 范围与边界

前五批报告已经执行完整的 selector-only 矩阵：7 个 column-only、3 个 type-only
和 21 个 column+type 组合，参数均为 `latest=true`、`limit=1`。其中
`column=realtime` 以及 5 个 column+type 组合只得到 HTTP `503`，没有 batch
contract 或 selector echo 证据。本次只对这 6 行各发起一次主请求；非 2xx 只等待约
2 秒后发送一次相同请求复核，不继续重试。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在
临时 harness 的内存中读取状态、长度和成功响应的解码结果；HTTP `503` 不进入
batch 解码。harness 执行后已删除。

## 环境与执行

- 仓库提交：`fd105c6`；运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-failed-rows-final-recheck-2026-12-22-v2`（已删除）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-selector-failed-rows-final-recheck-2026-12-22-v2/target \
    cargo run \
    --manifest-path /tmp/siftivra-selector-failed-rows-final-recheck-2026-12-22-v2/Cargo.toml \
    --offline --quiet
  ```

发现接口先于 selector 请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7`，types=`hottest,normal,realtime`，响应 `12913` bytes |

## 失败行复核结果

成功响应均使用 `decode_batch_for_request` 校验。`requested/resolved`、`returned/omitted`、
`items/unfiltered`、`partial` 和 `errors` 来自 batch `meta`；`echo` 来自
`meta.filters`。非 2xx 响应只记录 HTTP 状态和正文长度，没有保存或解析正文。

| selector | 首次请求 | 受控复核 | 解码与结果 |
| --- | --- | --- | --- |
| `column=realtime` | `200`，`6335` bytes | 不适用 | `PASS`；requested/resolved=`14/14`，returned/omitted=`14/0`，items/unfiltered=`11/237`，partial=`true`，errors=`3`，echo sources=`14`、columns=`[realtime]`、types=`[]`、limit=`1` |
| `column=tech`, `type=realtime` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |
| `column=finance`, `type=hottest` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |
| `column=finance`, `type=normal` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |
| `column=realtime`, `type=normal` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |
| `column=hottest`, `type=hottest` | `503`，`5763` bytes | `503`，`5763` bytes | 未进入 batch 解码；没有 contract 或 echo 证据 |

本次 `column=realtime` 成功响应表明该行此前的 `503` 不是稳定结果。其他五行在本次
主请求和一次复核中仍未得到可解码响应。现有证据不足以把这些 `503` 归因于客户端
实现缺陷；它们只证明服务端在本轮请求窗口没有提供可用的 batch 响应。

## 完整 selector-only 矩阵状态

- 7 个 column-only：现在 7/7 有成功解码证据；`column=realtime` 由本次复核补齐。
- 3 个 type-only：3/3 有成功解码证据。
- 21 个 column+type：16/21 有成功解码证据；5/21 仍只有 HTTP `503`：
  `tech+realtime`、`finance+hottest`、`finance+normal`、`realtime+normal`、
  `hottest+hottest`。
- 31 行 selector-only、`latest=true`、`limit=1` 已全部至少执行一次。完整执行覆盖
  已完成，但远端成功证据仍缺 5 行。因此按照 S2 远端硬门槛，当前 S2 仍未通过。

未执行显式 source 与 selector 混合矩阵、`since`、其他 `limit`、服务端故障注入、
event endpoint、真实窗口操作和平台层检查。公开测试数据中的 `event_ids=0` 范围
仍保持不变。
