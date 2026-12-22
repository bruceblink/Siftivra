# LatestNews selector 剩余 column 低频只读审查

## 范围与边界

已有报告 [`docs/full-selector-matrix-audit-2026-12-22.md`](full-selector-matrix-audit-2026-12-22.md) 已覆盖 `column=china`、`column=finance`、`column=hottest`，以及 `type=hottest`、`type=normal`、`type=realtime` 和一个 `column+type` 组合。本次只补充剩余的 column-only 请求。

本次先读取 `/api/v1/node` 和 `/api/v1/sources`。`/api/v1/sources` 动态返回 7 个 column：`china`、`world`、`tech`、`finance`、`focus`、`realtime`、`hottest`。排除已有报告的 3 个 column 后，按服务返回顺序选择剩余 4 个：`world`、`tech`、`focus`、`realtime`。每个 selector 只发送一个串行的 `SourceBatch` 请求，参数为 `latest=true`、`limit=1`，不发送 `sources`、`type` 或 `since`。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在临时 harness 的内存中读取和解码，没有写入仓库、日志或测试产物。harness 执行完成后已清理。

如果 HTTP 状态不是 2xx，只执行一次受控复核，不继续重试。`realtime` 请求首次和复核均返回 HTTP `503`，因此没有保存或解析正文，也没有继续发送请求。

## 环境与执行

- 仓库：`/Users/bruceblink/Project/Siftivra`
- 运行时代码基线：`7c1237f`（当前 API/contract 源码与该基线一致）
- 平台：macOS arm64（`Darwin 27.2.0 arm64`）
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-remaining-columns-audit-2026-12-22`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-remaining-columns-audit-2026-12-22/target \
    cargo run \
    --manifest-path /tmp/siftivra-remaining-columns-audit-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

发现接口结果：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，column_count=`7` |

## 剩余 column-only 结果

`requested/resolved`、`items/unfiltered`、`partial` 和 `errors` 来自已验证的 batch `meta`。`echo` 来自 `meta.filters`；`echo_sources` 是响应来源 ID 数量，`echo_columns`、`echo_types` 和 `echo_limit` 是服务返回的筛选条件。`returned` 和 `omitted` 也记录在表中，便于检查来源扩展范围。

| selector | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `column=world` | `200` / PASS | `7 / 7` | `7 / 0` | `7 / 162` | `true` | `1` | sources=`7`; columns=`[world]`; types=`[]`; limit=`1` |
| `column=tech` | `200` / PASS | `12 / 12` | `12 / 0` | `11 / 273` | `true` | `3` | sources=`12`; columns=`[tech]`; types=`[]`; limit=`1` |
| `column=focus` | `200` / PASS | `0 / 0` | `0 / 0` | `0 / 0` | `false` | `0` | sources=`0`; columns=`[focus]`; types=`[]`; limit=`1` |
| `column=realtime`（首次） | `503` / FAIL | — | — | — | — | — | — |
| `column=realtime`（一次复核） | `503` / FAIL | — | — | — | — | — | — |

`realtime` 的 decoder 结果为 `decode_batch_for_request` 的 HTTP 状态拒绝（`UnexpectedStatus`）。没有将该响应视为有效的 selector echo 或 batch 数据。

## 验收结论

- **通过**：node/sources 目录发现；`world`、`tech`、`focus` 三个剩余 column-only selector 的 HTTP `200`、request-aware decoder、`latest=true`、`limit=1`、来源数量、`partial/error` 诊断和筛选条件 echo。
- **未通过本轮远端验收**：`realtime` 首次和一次复核均为 HTTP `503`，没有可解码的 `requested/resolved`、计数、诊断或 echo 证据。本记录不把该状态归因于客户端实现缺陷；需要后续单独的低频复核才能补充该 selector 的成功证据。
- **通过范围约束**：4 个 selector 按顺序串行发送；没有认证、写入、正文保存或 event 请求；非 2xx 只复核一次；临时 harness 已清理。
- **未执行**：新的 type 或 column+type 组合、显式 source、`since`、其他 `limit`、服务端故障注入、event endpoint、真实窗口操作和平台层检查。已有三列、三种 type 及一个组合的结果仍以 `31972df` 报告为准。

本报告只补充剩余 column-only 的低频服务样本，不代表完整 LatestNews 兼容性或 S2 完成。按本次结果，7 个动态 column 中新增 3 个可解码通过，`realtime` 仍缺少成功响应证据。
