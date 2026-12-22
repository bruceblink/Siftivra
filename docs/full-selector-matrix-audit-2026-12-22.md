# LatestNews selector 有界矩阵低频只读审查

## 范围与边界

本次审查补充 selector-only `SourceBatch` 的低频软件证据。审查先读取
`/api/v1/node` 和 `/api/v1/sources`，再从目录中选择与 enabled source 关联的 3
个不同 column，以及 enabled source 中出现的 3 个不同 source type。随后串行发送
7 个 `latest=true, limit=1` 请求：3 个 column-only、3 个 type-only 和 1 个
column+type 组合。选择的值为：

- column：`china`、`finance`、`hottest`
- type：`hottest`、`normal`、`realtime`
- 组合：`column=china` + `type=hottest`

这是一个**有界矩阵**，不是完整 selector 矩阵。它没有遍历全部 column/type 组合，
也没有覆盖显式 source、`since`、不同 `limit`、服务端故障注入或响应边界变体。

请求使用当前 Rust `UreqTransport`、`build_source_batch_request`、`decode_node`、
`decode_sources` 和 `decode_batch_for_request`。请求不携带认证头、Cookie 或 token，
不调用写入、`refresh`、`maintenance`、`force` 或 `clearCache`。响应正文只在临时
harness 内存中处理，未写入仓库、日志或测试产物。公开样本的 event endpoint 本次
按范围跳过。

## 环境与执行

- 执行前运行时代码基线：`7c1237f`（`docs` 指针同步提交 `22d6370` 未修改 API
  或 contract 代码）
- 平台：macOS arm64
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-bounded-selector-matrix-2026-12-22`
- 命令：

  ```sh
  CARGO_TARGET_DIR=/tmp/siftivra-bounded-selector-matrix-2026-12-22/target \
    cargo run \
    --manifest-path /tmp/siftivra-bounded-selector-matrix-2026-12-22/Cargo.toml \
    --offline --quiet
  ```

临时 harness 使用本地 `siftivra-api` 和 `siftivra-contract` 路径依赖。harness
执行完成后删除；没有保留响应正文或生成物。

## 发现接口

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0` |
| `GET /api/v1/sources` | `200` / PASS | total=`56`，enabled=`56`，disabled=`0`，columns=`7`，errors=`0` |

## selector-only 结果

`requested/resolved`、`items/unfiltered`、`partial` 和 `errors` 来自已验证的 batch
`meta`；`echo` 来自 `meta.filters`。`echo_sources` 是响应 source ID echo 的数量，
不是正文保存或来源名称列表。

| 请求 | HTTP / decoder | requested/resolved | items/unfiltered | partial | errors | echo |
| --- | --- | ---: | ---: | --- | ---: | --- |
| `column=china` | `200` / PASS | `26/24` | `23/471` | `true` | `6` | sources=`26`; columns=`china`; types=`-`; limit=`1` |
| `column=finance` | `200` / PASS | `11/11` | `10/216` | `true` | `4` | sources=`11`; columns=`finance`; types=`-`; limit=`1` |
| `column=hottest` | `200` / PASS | `34/32` | `32/686` | `true` | `6` | sources=`34`; columns=`hottest`; types=`-`; limit=`1` |
| `type=hottest` | `200` / PASS | `34/32` | `30/650` | `true` | `26` | sources=`34`; columns=`-`; types=`hottest`; limit=`1` |
| `type=normal` | `200` / PASS | `8/8` | `8/210` | `true` | `4` | sources=`8`; columns=`-`; types=`normal`; limit=`1` |
| `type=realtime` | `200` / PASS | `14/14` | `12/247` | `true` | `9` | sources=`14`; columns=`-`; types=`realtime`; limit=`1` |
| `column=china`, `type=hottest` | `200` / PASS | `40/38` | `36/742` | `true` | `32` | sources=`40`; columns=`china`; types=`hottest`; limit=`1` |

所有请求均为 HTTP `200`，没有触发非 200 复核。所有响应均通过
`decode_batch_for_request` 的 request-aware contract 校验。`partial=true` 和
`errors>0` 是服务返回的诊断，客户端保留这些结果；它们不表示 decoder 失败。

## 验收结论

- **通过**：node/sources 发现、3 个 column-only selector、3 个 type-only selector、
  1 个 column+type selector、`latest=true`、`limit=1`、partial/error 诊断和
  request echo。
- **通过**：请求无认证、无写入，响应正文只在内存中处理，临时 harness 已清理。
- **未执行**：其余 column/type 组合、全部 selector 矩阵、显式 source 与 selector
  混合请求、`since` 和其他 limit、非 200 复核路径、服务端故障注入、event endpoint、
  真实窗口操作和平台层检查。
- **边界**：本报告只增加一个有界低频 selector 矩阵样本，不代表完整 LatestNews
  兼容性或 S2 完成。后续若需要完整矩阵，应单独计划请求数量、频率和服务端负载预算。
