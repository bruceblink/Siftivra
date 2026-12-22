# LatestNews selector 组合第五批低频只读审查

## 范围与边界

本次继续补齐 S2 的完整远端 selector 矩阵。已有报告覆盖
`column=china/finance/hottest`、`type=hottest/normal/realtime`、一个
`column=china + type=hottest` 组合、剩余 column-only 的
`world/tech/focus/realtime`，以及前四批组合。本次按低频串行方式补充最后四个
未覆盖的 `column+type` 组合：

- `column=hottest` + `type=normal`
- `column=hottest` + `type=realtime`
- `column=china` + `type=normal`
- `column=china` + `type=realtime`

每个请求使用 `latest=true`、`limit=1`，不发送显式 `sources` 或 `since`。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`。
请求没有认证头、Cookie 或 token，不调用写入、`refresh`、`maintenance`、`force`、
`clearCache` 或 event endpoint。响应正文只在临时 harness 的内存中读取和解码，没有
写入仓库、日志或测试产物。所有请求返回 2xx，因此没有触发非 2xx 复核。临时 harness
执行后已清理。

## 环境与执行

- 仓库提交：`acec71b`（第四批 selector 组合报告）；运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：`1.100.1`，`aarch64-apple-darwin`（`rustup run stable rustc -Vv`）
- 服务：`https://news.likanug.top`
- 临时 harness：`mktemp -d /tmp/siftivra-selector-combo-batch5-XXXXXX`（实际目录已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR="$harness/target" \
    cargo run \
    --manifest-path "$harness/Cargo.toml" \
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
| `column=hottest`, `type=normal` | `200` / PASS | `42 / 40` | `40 / 2` | `40 / 899` | `true` | `21` | sources=`42`; columns=`[hottest]`; types=`[normal]`; limit=`1` |
| `column=hottest`, `type=realtime` | `200` / PASS | `48 / 45` | `45 / 3` | `43 / 928` | `true` | `44` | sources=`48`; columns=`[hottest]`; types=`[realtime]`; limit=`1` |
| `column=china`, `type=normal` | `200` / PASS | `33 / 31` | `31 / 2` | `29 / 660` | `true` | `25` | sources=`33`; columns=`[china]`; types=`[normal]`; limit=`1` |
| `column=china`, `type=realtime` | `200` / PASS | `35 / 33` | `33 / 2` | `31 / 683` | `true` | `27` | sources=`35`; columns=`[china]`; types=`[realtime]`; limit=`1` |

所有组合均通过当前 request-aware decoder。`partial=true` 和 `errors>0` 是服务端
返回的来源诊断；客户端保留这些诊断，本次不把它们当作 decoder 失败。

## 验收结论

- **通过**：四个组合的 HTTP `200`、request-aware decode、`latest=true`、`limit=1`、来源数量、条目计数、`partial/error` 诊断以及 `column/type/limit` echo。
- **通过范围约束**：请求串行发送；无认证、无写入、无 event 请求；正文只在内存处理；临时 harness 已清理。
- **矩阵覆盖状态**：本批补齐了 21 个 `column×type` 组合中此前未执行的最后 4 行。结合前四批，21 行均已至少执行一次；其中 16 行已有成功解码证据，5 行仍只有 HTTP `503`（`tech+realtime`、`finance+hottest`、`finance+normal`、`realtime+normal`、`hottest+hottest`）并缺少 batch contract/echo 证据。7 个 column-only 中 `realtime` 也仍为 HTTP `503`；3 个 type-only 均已有成功证据。因此完整远端矩阵的执行覆盖已完成，但 S2 远端硬门槛仍未通过。
- **未执行**：显式 source 与 selector 混合矩阵、`since`、其他 `limit`、服务端故障注入、event endpoint、真实窗口操作和平台层检查。event endpoint 按公开测试数据 `event_ids=0` 范围跳过。

本报告只补充第五批组合样本。它不把服务端 `503` 归因于客户端实现缺陷，也不代表 S2 完成；服务可用性缺口仍需按 S2 远端硬门槛处理。
