# LatestNews 多源只读采样记录

## 范围

本记录扩展已验证来源目录的低频只读覆盖。请求使用当前 Rust `UreqTransport`、request builder 和 contract decoder。未发送认证头、Cookie、token、`refresh`、`maintenance`、`force`、`clearCache` 或其他写请求。响应正文只在临时 harness 内存中处理，没有保存到仓库、日志或测试产物。

本次只选择八个 enabled source。它不是完整来源矩阵，也不覆盖所有 column/type、故障注入或事件 endpoint。

## 环境与命令

- 仓库提交：`7cf723ab6313223f336744fa45b9f73f0096359e`
- 系统：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-source-matrix.*`，执行后已删除

临时 harness 使用 `UreqTransport`、`decode_node`、`decode_sources`、`build_source_batch_request` 和 `decode_batch_for_request`。等价命令为：

```sh
cargo run --manifest-path /tmp/siftivra-source-matrix-*/Cargo.toml --offline --quiet
```

实际 harness 由 `mktemp` 创建，路径后缀每次不同。执行结束后已清理 harness，未发现残留进程。

## 请求与结果

### node 与 sources

- `GET /api/v1/node`：HTTP `200`，node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0`，decoder PASS。
- `GET /api/v1/sources`：HTTP `200`，total=`56`，enabled=`56`，disabled=`0`，columns=`7`，errors=`0`，decoder PASS。

从已验证目录选择八个 enabled source：

`36kr-quick`、`36kr-renqi`、`agedm`、`epic-free-game`、`github-trending-today`、`hackernews`、`ithome`、`producthunt`。

### 多源 batch

请求为 `POST /api/v1/sources/batch`，body 只包含 `sources`、`limit=20` 和 `latest=false`。请求 body 为 `135` bytes。结果如下：

- HTTP `200`，request-aware decoder PASS。
- requested/resolved=`8/7`。
- items/unfiltered=`115/145`。
- `partial=true`，omitted=`1`，errors=`1`。
- returned source 状态和条目数：
  - `36kr-quick`: `StaleCache`, `20`
  - `36kr-renqi`: `StaleCache`, `20`
  - `epic-free-game`: `Success`, `2`
  - `github-trending-today`: `StaleCache`, `13`
  - `hackernews`: `StaleCache`, `20`
  - `ithome`: `Cache`, `20`
  - `producthunt`: `StaleCache`, `20`

`partial`、omitted source 和 error 诊断均被当前 request-aware decoder 接受。该结果证明八源请求的来源 echo、计数边界、部分响应和来源状态能够通过当前 contract 边界；它不表示服务端没有诊断，也不表示全部来源均可用。

## 验收结论与边界

- **通过**：node、sources 和八源 batch 的低频只读请求通过当前 decoder。
- **通过**：来源数量、items/unfiltered 计数、partial、omitted、errors 和每源状态均已记录；未提交任何远端写操作。
- **未执行**：完整 `56` 源矩阵、所有 column/type 组合、服务端故障注入、真实可见窗口点击和 event endpoint。公开 History 样本没有 `eventId`，事件 endpoint 按当前范围跳过。
- **边界**：本采样扩展了公开服务证据，不代表完整服务兼容性、跨版本/跨设备恢复或 S2 完成。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
