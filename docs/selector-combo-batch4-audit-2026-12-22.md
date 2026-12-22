# LatestNews selector 组合第四批低频只读审查

## 范围与边界

本次继续补齐 S2 的完整远端 selector 矩阵。已有报告覆盖
`column=china/finance/hottest`、`type=hottest/normal/realtime`、一个
`column=china + type=hottest` 组合、剩余 column-only 的
`world/tech/focus/realtime`，以及前三批组合。本次按低频串行方式补充四个未覆盖的
`column+type` 组合：

- `column=realtime` + `type=hottest`
- `column=realtime` + `type=normal`
- `column=realtime` + `type=realtime`
- `column=hottest` + `type=hottest`

每个请求使用 `latest=true`、`limit=1`，不发送显式 `sources` 或 `since`。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在
临时 harness 的内存中读取和解码，没有写入仓库、日志或测试产物。非 2xx 状态只
执行一次同请求复核。临时 harness 执行后已清理。

## 环境与执行

- 仓库提交：`ec0b8d5`（第三批 selector 组合报告）；运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`（`rustup run stable rustc -Vv`）
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-combo-batch4-2026-12-22`（执行后已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-selector-combo-batch4-2026-12-22/target \
    cargo run \
    --manifest-path /tmp/siftivra-selector-combo-batch4-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

发现接口先于组合请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，响应 `13701` bytes |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7`，types=`hottest,normal,realtime`，响应 `12913` bytes |

动态目录返回的 column 为 `china`、`world`、`tech`、`finance`、`focus`、`realtime`、
`hottest`；source type 为 `hottest`、`normal`、`realtime`。四个组合的 selector 值
均存在于目录中。

## 组合结果

`requested/resolved`、`items/unfiltered`、`partial` 和 `errors` 来自 batch `meta`。
`returned` 是响应 `data` 的来源数量，`omitted` 是 `omittedSourceIds` 的数量。
`echo` 来自 `meta.filters`，用于核验服务端返回的 selector 和 limit。

| selector | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `column=realtime`, `type=hottest` | `200` / PASS | `48 / 46` | `46 / 2` | `43 / 924` | `true` | `25` | sources=`48`; columns=`[realtime]`; types=`[hottest]`; limit=`1` |
| `column=realtime`, `type=normal`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=realtime`, `type=normal`（一次复核） | `503` / SKIP | — | — | — | — | — | — |
| `column=realtime`, `type=realtime`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=realtime`, `type=realtime`（一次复核） | `200` / PASS | `14 / 13` | `13 / 1` | `13 / 275` | `true` | `14` | sources=`14`; columns=`[realtime]`; types=`[realtime]`; limit=`1` |
| `column=hottest`, `type=hottest`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=hottest`, `type=hottest`（一次复核） | `503` / SKIP | — | — | — | — | — | — |

`realtime+hottest` 和 `realtime+realtime` 的成功响应均通过当前 request-aware decoder。
服务端返回的 `partial=true`、`errors`、来源数量和 selector echo 均被保留。
`realtime+normal` 与 `hottest+hottest` 两次均为 HTTP `503`，没有有效 batch 响应，
因此没有解析 `requested/resolved`、计数、诊断或 echo。`realtime+realtime` 首次为
`503`，受控复核为 `200`，说明该组合的非 2xx 状态在本轮表现为瞬时服务可用性问题。

## 验收结论

- **通过**：`realtime+hottest` 的 HTTP `200`、request-aware decode、`latest=true`、
  `limit=1`、来源数量、条目计数、`partial/error` 诊断以及 `column/type/limit`
  echo。
- **通过**：`realtime+realtime` 的受控复核 HTTP `200`、request-aware decode 和
  同样的响应字段检查；首次 `503` 已按规则记录，没有把失败响应当作 batch 数据。
- **未通过本轮远端验收**：`realtime+normal`、`hottest+hottest` 首次和一次复核均
  返回 HTTP `503`，没有 batch contract 或 request echo 证据。本记录不把这些状态
  归因于客户端实现缺陷；它们只表示本轮服务可用性证据不足。
- **通过范围约束**：请求串行发送；无认证、无写入、无 event 请求；正文只在内存
  处理；非 2xx 只复核一次；临时 harness 已清理。
- **未执行**：其余未覆盖的 `column+type` 组合、显式 source、`since`、其他
  `limit`、服务端故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充第四批组合样本，不代表完整 selector 矩阵或 S2 完成。此前
`realtime` column-only、`tech+realtime`、`finance+hottest`、`finance+normal`、
本批 `realtime+normal` 和 `hottest+hottest` 的 HTTP `503` 缺口仍需按 S2 远端硬门槛
处理。
