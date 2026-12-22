# LatestNews latest 与 selector 低频只读审查

## 范围与限制

本次审查验证当前 Rust `UreqTransport`、`build_source_batch_request` 和
`decode_batch_for_request` 对公开 LatestNews `latest=true` 请求的处理。
先读取 `node` 和 `sources` 目录，再发送两次业务 batch 请求：一次显式来源请求，
一次同时带来源和 `column/type` selector 的请求。发现阶段使用两个 GET，业务阶段
使用两个 POST，共 4 次 HTTP 请求；未重试或继续发送其他请求。

请求均为低频只读请求。未设置认证头，未发送 Cookie 或 token，未调用
`refresh`、`maintenance`、`force`、`clearCache` 或其他写入接口。响应正文只在
临时 harness 进程内解析和聚合，没有保存到仓库、日志或测试产物。

事件 endpoint 和真实窗口点击按当前范围跳过。公开测试数据的 `event_ids=0` 限制
不改变本次 latest/selector 结论。

## 环境与命令

- 仓库提交：`58bbd7f6680ad5aacc941a3cf0d3f192a63bdfba`
- 平台：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-live-latest-selector-2026-12-21`
- harness 使用 `UreqTransport`、`build_source_batch_request`、`decode_node`、
  `decode_sources` 和 `decode_batch_for_request`。

执行命令：

```sh
cargo run --manifest-path /tmp/siftivra-live-latest-selector-2026-12-21/Cargo.toml --offline
```

执行结束后已删除临时 harness 及其构建产物。未发现残留进程。

## 发现结果

- `GET /api/v1/node`：HTTP `200`，响应 `13,701` bytes，decoder PASS；
  node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0`。
- `GET /api/v1/sources`：HTTP `200`，响应 `12,913` bytes，decoder PASS；
  total=`56`，enabled=`56`，disabled=`0`，columns=`7`，errors=`0`。
- 从已验证目录选择 enabled source `36kr-quick`，其 type 为 `realtime`；
  选择与该 source 关联的 column `tech`（目录记录 12 个 source ID）。

## latest 请求结果

### 1. 显式 source

请求 body 为：

```json
{"latest":true,"limit":1,"sources":["36kr-quick"]}
```

- HTTP `200`，响应 `348` bytes，`decode_batch_for_request` PASS。
- requested/resolved=`1/1`。
- items/unfiltered=`0/0`。
- `partial=false`，omitted=`0`，errors=`0`。
- 返回来源：`36kr-quick`。
- response echo：`filters.sourceIds=36kr-quick`，`columns=[]`，`types=[]`，
  `since` 缺失，`limit=1`；调用方请求 `latest=true`。

该响应没有可见条目，但 envelope、来源范围和 limit echo 均通过验证。没有把空结果
当作服务拒绝，也没有因此重试。

### 2. source + selector

请求 body 为：

```json
{"column":["tech"],"latest":true,"limit":1,"sources":["36kr-quick"],"type":["realtime"]}
```

- HTTP `200`，响应 `9,609` bytes，`decode_batch_for_request` PASS。
- requested/resolved=`23/23`。
- items/unfiltered=`19/427`。
- `partial=true`，omitted=`0`，errors=`4`。
- 返回 `23` 个来源，包含 `36kr-quick`；服务端按 `column/type` 扩展来源范围。
- response echo：`filters.sourceIds` 返回 23 个来源 ID，`columns=["tech"]`，
  `types=["realtime"]`，`since` 缺失，`limit=1`；调用方请求 `latest=true`。

`partial=true` 和 4 条 errors 是服务端返回的合法诊断。request-aware decoder 保留
这些诊断并接受 selector 引起的合法来源扩展，因此本次请求通过软件层协议验证；本次
不再发送额外请求。

## 验收结论与边界

- **通过**：node/sources 发现、enabled source 与 column/type 选择、显式 source
  latest batch、source+selector latest batch 的 HTTP 和 Rust decoder 验证。
- **通过**：两次 batch 的 request echo、requested/resolved、items/unfiltered、
  partial、omitted、errors 和返回来源范围均已记录。
- **通过**：没有认证或写入行为，响应正文未保存，临时 harness 已清理。
- **未执行**：其他 column/type 组合、完整来源矩阵、服务端故障注入、event endpoint、
  真实可见窗口点击，以及平台层硬件/窗口操作。
- **边界**：本报告只增加两次 `latest=true` 低频服务证据，不代表全部 LatestNews
  兼容性或 S2 完成。`partial=true` 的 4 条服务诊断仍应在产品界面中保持可见。

检查：`git diff --check`、UTF-8 和 LF 行尾检查在报告写入后执行。
