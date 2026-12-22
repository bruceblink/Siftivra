# LatestNews selector 最后两行低频复核

## 范围与边界

前序报告已经完成 31 行 selector-only 矩阵的请求覆盖。上一轮复核后，7 个
column-only、3 个 type-only 和 19 个 column+type 组合已有成功解码证据；本次等待
至少 35 秒后，按串行方式复核最后两个此前只有 HTTP `503` 的组合：

- `column=realtime` + `type=normal`
- `column=hottest` + `type=hottest`

每个请求使用 `latest=true`、`limit=1`，不发送显式 `sources` 或 `since`。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`。
请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、
`clearCache` 或 event endpoint。响应正文只在临时 harness 内存中读取和解码，没有写入
仓库、日志或测试产物。两个请求首次均为 2xx，因此没有发送复核请求。

## 环境与执行

- 仓库基线：`4bb8ea6`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-last-two-recheck-2026-12-22`（执行后已删除）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-selector-last-two-recheck-2026-12-22/target \
    rustup run stable cargo run \
    --manifest-path /tmp/siftivra-selector-last-two-recheck-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

发现接口先于 selector 请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，columns=`7`，types=`hottest,normal,realtime`，响应 `12913` bytes |

动态目录返回的 column 为 `china`、`world`、`tech`、`finance`、`focus`、`realtime`、
`hottest`；source type 为 `hottest`、`normal`、`realtime`。两个组合的 selector 值均
存在于目录中。

## 最后两行结果

`requested/resolved`、`returned/omitted`、`items/unfiltered`、`partial` 和 `errors` 来自
batch `meta`；`echo` 来自 `meta.filters`。成功响应均通过
`decode_batch_for_request` 的 request-aware contract 校验。

| selector | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `column=realtime`, `type=normal` | `200` / PASS | `22 / 22` | `22 / 0` | `19 / 447` | `true` | `5` | sources=`22`; columns=`[realtime]`; types=`[normal]`; limit=`1` |
| `column=hottest`, `type=hottest` | `200` / PASS | `34 / 32` | `32 / 2` | `32 / 690` | `true` | `7` | sources=`34`; columns=`[hottest]`; types=`[hottest]`; limit=`1` |

服务端返回的 `partial=true` 和 `errors` 是来源诊断。客户端保留这些诊断，不把它们
当作 decoder 失败。

## 完整 selector-only 矩阵状态

- 7 个 column-only：`7/7` 有成功解码证据。
- 3 个 type-only：`3/3` 有成功解码证据。
- 21 个 column+type：`21/21` 有成功解码证据。
- 31 行 selector-only、`latest=true`、`limit=1`：`31/31` 已至少执行一次并获得
  成功 batch contract 与 selector echo 证据。

在当前 S2 定义的 selector-only 远端矩阵中，全部请求均通过 HTTP、request-aware
decoder、来源计数、`partial/errors` 诊断和 `column/type/limit` echo 验证。此次结果不
扩展到显式 source 与 selector 混合矩阵、`since`、其他 `limit`、服务端故障注入、event
endpoint、真实窗口操作或平台层检查。公开测试数据的 `event_ids=0` 范围保持不变。
