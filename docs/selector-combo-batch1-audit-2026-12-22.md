# LatestNews selector 组合第一批低频只读审查

## 范围与边界

本次继续补齐 S2 的完整远端 selector 矩阵。已有报告覆盖
`column=china/finance/hottest`、`type=hottest/normal/realtime`、一个
`column=china + type=hottest` 组合，以及剩余 column-only 的
`world/tech/focus/realtime`。本次按低频串行方式补充四个未覆盖的
`column+type` 组合：

- `column=world` + `type=hottest`
- `column=world` + `type=normal`
- `column=world` + `type=realtime`
- `column=tech` + `type=hottest`

每个请求使用 `latest=true`、`limit=1`，不发送显式 `sources` 或 `since`。请求使用
当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求没有认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在
临时 harness 的内存中读取和解码，没有写入仓库、日志或测试产物。所有请求返回
2xx，因此没有触发非 2xx 复核。临时 harness 执行后已清理。

## 环境与执行

- 仓库提交：`bb8f89a`（文档提交）；运行时代码基线：`b5921b7`
- 平台：macOS arm64
- Rust：`1.100.1`，`aarch64-apple-darwin`（`rustup run stable rustc -Vv`）
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-selector-combo-batch1-2026-12-22`（已清理）
- 执行命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-selector-combo-batch1-2026-12-22/target \
    cargo run \
    --manifest-path /tmp/siftivra-selector-combo-batch1-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

发现接口先于组合请求执行：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，disabled=`0`，columns=`7`，types=`hottest,normal,realtime` |

动态目录返回的 column 为 `china`、`finance`、`focus`、`hottest`、`realtime`、`tech`、`world`，四个请求组合均存在于目录值中。

## 组合结果

`requested/resolved`、`items/unfiltered`、`partial` 和 `errors` 来自 batch `meta`。
`returned` 是响应 `data` 的来源数量，`omitted` 是 `omittedSourceIds` 的数量。
`echo` 来自 `meta.filters`，用于核验服务端返回的 selector 和 limit。

| selector | HTTP / decoder | requested / resolved | returned / omitted | items / unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- |
| `column=world`, `type=hottest` | `200` / PASS | `38 / 36` | `36 / 2` | `36 / 796` | `true` | `16` | sources=`38`; columns=`[world]`; types=`[hottest]`; limit=`1` |
| `column=world`, `type=normal` | `200` / PASS | `12 / 12` | `12 / 0` | `12 / 292` | `true` | `9` | sources=`12`; columns=`[world]`; types=`[normal]`; limit=`1` |
| `column=world`, `type=realtime` | `200` / PASS | `20 / 20` | `20 / 0` | `19 / 405` | `true` | `16` | sources=`20`; columns=`[world]`; types=`[realtime]`; limit=`1` |
| `column=tech`, `type=hottest` | `200` / PASS | `39 / 37` | `37 / 2` | `34 / 750` | `true` | `31` | sources=`39`; columns=`[tech]`; types=`[hottest]`; limit=`1` |

所有组合均通过当前 request-aware decoder。`partial=true` 和 `errors>0` 是服务端
返回的来源诊断；客户端保留这些诊断，本次不把它们当作 decoder 失败。

## 验收结论

- **通过**：四个组合的 HTTP `200`、request-aware decode、`latest=true`、`limit=1`、来源数量、条目计数、`partial/error` 诊断以及 `column/type/limit` echo。
- **通过范围约束**：请求串行发送；无认证、无写入、无 event 请求；正文只在内存处理；临时 harness 已清理。
- **未执行**：其余未覆盖的 `column+type` 组合、显式 source、`since`、其他 limit、服务端故障注入、event endpoint、真实窗口操作和平台层检查。

本报告只补充四个组合样本，不代表完整 selector 矩阵或 S2 完成。`realtime` column-only 的 HTTP `503` 缺口仍以 `docs/realtime-selector-recheck-2026-12-22.md` 为准。
