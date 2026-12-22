# LatestNews selector-only `latest=true` 低频只读审查

## 范围与限制

本次审查补充 selector-only SourceBatch 的 `latest=true` 软件证据。请求使用当前
Siftivra Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request`。请求不携带认证头、Cookie 或 token，不调用写入、
`refresh`、`maintenance`、`force` 或 `clearCache`。响应正文只在临时 harness
内存中解码和聚合，没有写入仓库、日志或测试产物。

先读取 `/api/v1/node` 和 `/api/v1/sources`，从已验证目录选择 `column=tech` 和
enabled source type `realtime`。业务请求不发送 `sources`，只发送 selector、
`latest=true` 和 `limit=1`。公开样本的 `event_ids=0` 仍按当前范围跳过 event
endpoint；硬件和真实窗口操作不属于本次软件审查。

## 环境与命令

- Siftivra 提交：`893b4b9`
- 平台：macOS arm64
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 工具：临时 Rust harness、`UreqTransport`、request-aware decoder
- 执行：`cargo run --manifest-path <temporary-harness>/Cargo.toml --offline --quiet`

临时 harness 和构建产物在每次执行后删除。没有保存响应正文、错误消息文本或
账户数据。

## 结果

### 发现接口

- `GET /api/v1/node`：HTTP `200`，decoder PASS，node=`latestnews`，version=`0.9.3`，errors=`0`。
- `GET /api/v1/sources`：HTTP `200`，decoder PASS，total=`56`，enabled=`56`，columns=`7`，errors=`0`。

### selector-only 请求

| 请求 | HTTP / decoder | 结果摘要 |
| --- | --- | --- |
| `column=["tech"]`, `latest=true`, `limit=1` | `200` / PASS | requested/resolved=`12/12`，returned=`12`，items/unfiltered=`11/275`，partial=`true`，omitted=`0`，errors=`3`，source echo=`12`，column echo=`1`，type echo=`0`，limit=`1` |
| `type=["realtime"]`, `latest=true`, `limit=1` | `200` / PASS | requested/resolved=`14/14`，returned=`14`，items/unfiltered=`11/219`，partial=`true`，omitted=`0`，errors=`3`，source echo=`14`，column echo=`0`，type echo=`1`，limit=`1` |
| `column=["tech"]`, `type=["realtime"]`, `latest=true`, `limit=1` | 首次 `503` / 按状态拒绝；一次受控复核 `200` / PASS | 首次响应只记录状态和正文长度，不保存正文；复核通过当前 request-aware decoder。 |

两种单 selector 请求证明客户端可以处理 selector-only、`latest=true`、服务端
来源扩展、`partial=true` 和错误诊断，同时保持 `sourceIds`、selector 和 `limit`
回显检查。`partial=true` 不代表客户端应丢弃结果或重试。

组合 selector 首次返回 HTTP `503`，当前 decoder 正确按非成功状态拒绝；一次受控
复核返回 HTTP `200` 并通过 decoder。因此本次没有形成稳定的服务端组合 selector
故障结论，也没有继续重试。

## 验收结论与边界

- **通过**：node/sources 发现、selector-only column、selector-only type、
  `latest=true`、partial/error 诊断和 request echo 的软件验证。
- **通过**：请求无认证、无写入，响应正文未保存，临时 harness 已清理。
- **观察**：组合 column/type 请求出现一次 HTTP `503`，复核为 `200`；记录为
  远端瞬时可用性差异，不作为当前 decoder 缺陷。
- **未执行**：其他 column/type 组合、完整 `latest=true` 来源矩阵、服务端故障注入、
  event endpoint、真实窗口点击和平台层检查。
- **边界**：本报告增加 selector-only latest 软件证据，不代表完整 LatestNews
  兼容性或 S2 完成。剩余完整服务矩阵和更广泛 TS/Rust 差分仍需独立验收。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
