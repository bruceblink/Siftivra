# LatestNews `realtime` selector 低频复核

## 范围与边界

本次只复核动态来源目录中的 `column=realtime` selector。请求使用
`latest=true`、`limit=1`，不发送显式 `sources`、`type` 或 `since`。先读取
`/api/v1/node` 和 `/api/v1/sources`，确认服务目录和 `realtime` column，再发送一个
selector-only `SourceBatch` 请求。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在临时
harness 的内存中读取状态和长度；非 2xx 不进入 batch 解码，也没有保存正文。首次
非 2xx 后只等待 2 秒并发送一次相同请求复核，未继续重试。

## 环境与命令

- 仓库提交：`0c9ca64`；运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-realtime-selector-recheck-2026-12-22-2`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-realtime-selector-recheck-2026-12-22-2/target \
    cargo run \
    --manifest-path /tmp/siftivra-realtime-selector-recheck-2026-12-22-2/Cargo.toml \
    --offline --quiet
  ```

## 发现接口结果

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，column_count=`7`，存在 `realtime` column；enabled source 中 `realtime` column 数量为 `0` |

## `realtime` selector 结果

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `column=realtime`, `latest=true`, `limit=1`（首次） | `503` / SKIP | body=`5763` bytes；按非 2xx 状态拒绝，未解析 batch |
| 同请求一次受控复核 | `503` / SKIP | body=`5763` bytes；按非 2xx 状态拒绝，未解析 batch |

本次没有得到有效的 `requested/resolved`、`items/unfiltered`、`partial`、`errors` 或
selector echo，因此不能把 `realtime` 标记为远端兼容通过。两个 `503` 仅证明本次
低频复核没有可解码响应；当前证据不足以把它归因于客户端实现缺陷。目录显示没有
enabled source 属于 `realtime` column，这也是服务端返回可用性错误时需要保留的上下文。

## 验收结论

- **通过**：node/sources 目录发现；`realtime` column 存在；请求按 `latest=true`、
  `limit=1` 构造；非 2xx 按状态拒绝；无认证、无写入、无 event 请求，正文未保存，
  临时 harness 已清理。
- **未通过本轮远端验收**：`realtime` selector 首次和一次复核均返回 HTTP `503`，
  没有 batch contract 或 request echo 证据。
- **剩余边界**：其他 column/type 组合、显式 source、`since`、其他 `limit`、服务端
  故障注入、event endpoint、真实窗口操作和平台层检查仍未执行。本报告补充的是
  `realtime` 的受控失败样本，不代表完整服务矩阵或 S2 完成。
