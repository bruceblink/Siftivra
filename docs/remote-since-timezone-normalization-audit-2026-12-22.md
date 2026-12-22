# LatestNews `since` 显式时区归一化低频只读审查

## 范围与边界

本次审查验证 SourceBatch request builder 对带显式时区的日期字符串 `since` 的归一化。
请求动态读取 `/api/v1/node` 和 `/api/v1/sources`，选择 enabled source `36kr-quick` 及其
`column=tech`、`type=realtime`。业务请求只发送一次：

- `sources=[36kr-quick]`
- `column=[tech]`
- `type=[realtime]`
- `latest=false`
- `limit=1`
- raw `since="2023-11-14T00:00:00+08:00"`

请求使用当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。没有认证头、Cookie 或 token，不调用写入、`refresh`、
`maintenance`、`force`、`clearCache` 或 event endpoint。响应正文只在临时 harness 内存中
读取和解码，没有保存真实内容；harness 执行后已清理。

## 环境与执行

- 仓库基线：`e78af98`
- 运行时代码基线：`b5921b7`
- 平台：macOS arm64，`Darwin 27.2.0 arm64`
- Rust：stable `1.100.1`，`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-since-timezone-audit.*`（执行后已清理）
- 执行命令：

  ```sh
  HARNESS=$(mktemp -d /tmp/siftivra-since-timezone-audit.XXXXXX)
  CARGO_TARGET_DIR="$HARNESS/target" \
    rustup run stable cargo run \
    --manifest-path "$HARNESS/Cargo.toml" \
    --offline --quiet
  ```

发现接口结果：

| 请求 | HTTP / decoder | 结果 |
| --- | --- | --- |
| `GET /api/v1/node` | `200` / PASS | node=`latestnews`，version=`0.9.3`，endpoints=`13` |
| `GET /api/v1/sources` | `200` / PASS | source_count=`56`，enabled=`56`，选中 `36kr-quick` |

## SourceBatch 结果

| 检查项 | 结果 |
| --- | --- |
| raw `since` | `2023-11-14T00:00:00+08:00` |
| wire body `since` | `1699891200000` 毫秒（UTC） |
| HTTP / decoder | `200` / `decode_batch_for_request PASS` |
| response bytes | `6681` |
| requested / resolved | `23 / 22` |
| returned / omitted | `22 / 1` |
| items / unfiltered | `11 / 497` |
| partial / errors | `true / 1` |
| `sourceIds` echo | `23` |
| `columns` / `types` echo | `[tech]` / `[realtime]` |
| `since` / `limit` echo | `1699891200000` / `1` |

带显式时区的日期字符串被 builder 归一化为 UTC 毫秒值，服务端 echo 与 request-aware
contract 校验一致。服务端返回的 `partial=true` 和 `errors=1` 作为诊断保留，不被当作
decoder 失败。

## 验收结论

- **通过**：显式时区 `since` 输入、wire 毫秒归一化、HTTP 200、request-aware decoder、来源扩展、`partial/errors` 及 source/selector/since/limit echo。
- **范围约束**：一次串行只读请求；没有认证、写入、event 或正文保存；临时 harness 已清理。
- **未执行**：其他时区字符串、其他 since 值、其他 limit、服务端故障注入、event endpoint、真实窗口操作及平台层检查。这些范围不由本次一个显式时区样本推断为已完成。

本报告只证明一个带显式时区的 `since` 归一化向量，不代表 S2 整体完成。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
