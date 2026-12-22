# LatestNews selector 组合第二批低频只读审查

## 范围与边界

本次继续补齐 S2 的完整远端 selector 矩阵。已有报告覆盖
`column=china/finance/hottest`、`type=hottest/normal/realtime`、一个
`column=china + type=hottest` 组合、剩余 column-only 的
`world/tech/focus/realtime`，以及第一批组合。此次按低频串行方式补充四个未覆盖的
`column+type` 组合：

- `column=tech` + `type=normal`
- `column=tech` + `type=realtime`
- `column=finance` + `type=hottest`
- `column=finance` + `type=normal`

每个请求使用 `latest=true`、`limit=1`，不发送显式 `sources` 或 `since`。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在
临时 harness 的内存中读取和解码，没有写入仓库、日志或测试产物。临时 harness
执行后已清理。非 2xx 状态只执行一次同请求复核。

## 环境与执行

- 仓库提交：`7d91934`（第一批 selector 组合报告）；运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`（`rustup run stable rustc -Vv`）
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-combo-batch2-2026-12-22`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-selector-combo-batch2-2026-12-22/target \
    cargo run \
    --manifest-path /tmp/siftivra-selector-combo-batch2-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

发现接口先于组合请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，columns=`7`，types=`hottest,normal,realtime` |

动态目录返回的 column 为 `china`、`world`、`tech`、`finance`、`focus`、`realtime`、
`hottest`。四个组合的 selector 值均存在于目录中。

## 组合结果

`requested/resolved`、`items/unfiltered`、`partial` 和 `errors` 来自 batch `meta`。
`returned` 是响应 `data` 的来源数量，`omitted` 是 `omittedSourceIds` 的数量。
`echo` 来自 `meta.filters`，用于核验服务端返回的 selector 和 limit。

| selector | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `column=tech`, `type=normal` | `200` / PASS | `18 / 18` | `18 / 0` | `17 / 431` | `true` | `4` | sources=`18`; columns=`[tech]`; types=`[normal]`; limit=`1` |
| `column=tech`, `type=realtime`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=tech`, `type=realtime`（一次复核） | `503` / SKIP | — | — | — | — | — | — |
| `column=finance`, `type=hottest`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=finance`, `type=hottest`（一次复核） | `503` / SKIP | — | — | — | — | — | — |
| `column=finance`, `type=normal`（首次） | `503` / SKIP | — | — | — | — | — | — |
| `column=finance`, `type=normal`（一次复核） | `503` / SKIP | — | — | — | — | — | — |

`tech+normal` 通过当前 request-aware decoder，且服务端返回的 `partial=true`、
`errors=4` 和 `requested/resolved=18/18` 等诊断均保留。其他三个组合两次均为
HTTP `503`，没有有效 batch 响应，因此没有解析 `requested/resolved`、计数、诊断或
echo。

## 验收结论

- **通过**：`tech+normal` 的 HTTP `200`、request-aware decode、`latest=true`、
  `limit=1`、来源数量、条目计数、`partial/error` 诊断以及 `column/type/limit`
  echo。
- **未通过本轮远端验收**：`tech+realtime`、`finance+hottest` 和
  `finance+normal` 首次及一次复核均为 HTTP `503`，没有 batch contract 或 request
  echo 证据。本记录不把这些状态归因于客户端实现缺陷；它们只表示本轮服务可用性
  证据不足。
- **通过范围约束**：请求串行发送；无认证、无写入、无 event 请求；正文只在内存
  处理；非 2xx 只复核一次；临时 harness 已清理。
- **未执行**：其余未覆盖的 `column+type` 组合、显式 source、`since`、其他
  `limit`、服务端故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充第二批组合样本，不代表完整 selector 矩阵或 S2 完成。`realtime`
column-only 的 HTTP `503` 缺口仍以 `docs/realtime-selector-recheck-2026-12-22.md`
为准。
