# LatestNews 全来源目录低频只读审查

## 范围

本记录使用已验证的 `/api/v1/sources` 目录，把全部 enabled source ID 放入一次 `POST /api/v1/sources/batch` 请求。请求使用 `limit=1`、`latest=false`，只验证全来源 ID 回显、来源分区、计数、partial/errors/omitted 和每源状态边界。`limit=1` 只返回每个来源至多一条可见条目，不替代每来源完整内容验证。

本次未发送认证头、Cookie、token、`refresh`、`maintenance`、`force`、`clearCache` 或其他写请求。响应正文只在临时 harness 内存中解码和聚合，没有保存到仓库、日志或测试产物。事件 endpoint、column/type selector、服务端故障注入和真实窗口点击未执行。

## 环境与命令

- 仓库提交：`ce22ffc6bf59e652fed700f5ebb0f4abe8ce2c6b`
- 系统：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-full-source-matrix-2026-12-21`，执行后已删除

临时 harness 使用当前仓库的 `siftivra-api` `UreqTransport`、`build_source_batch_request`、`decode_node`、`decode_sources` 和 `decode_batch_for_request`。执行命令为：

```sh
CARGO_TARGET_DIR=/tmp/siftivra-full-source-matrix-2026-12-21/target \
  cargo run --manifest-path /tmp/siftivra-full-source-matrix-2026-12-21/Cargo.toml \
  --offline --quiet
```

实际命令先读取 node 和 sources，再发送一次全目录 batch。harness、target 和临时文件已删除；未发现残留 harness 进程。

## 请求与结果

### node 与 sources

- `GET /api/v1/node`：HTTP `200`，node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0`，decoder PASS。
- `GET /api/v1/sources`：HTTP `200`，目录 `56` 个 source，`56` 个 enabled，`0` 个 disabled，`7` 个 columns，errors=`0`，decoder PASS。

### 全目录 batch

本次从目录读取全部 `56` 个 enabled source ID，只发送一次 batch 请求。请求 body 为 `765` bytes，只包含 `sources`、`limit=1` 和 `latest=false`；未保存 body 内容。

- HTTP `200`，request-aware decoder PASS。
- requested/resolved=`56/53`。
- returned/omitted=`53/3`。
- items/unfiltered=`53/1154`。
- `partial=true`，errors=`4`。
- response `filters.sourceIds` 数量=`56`，`columns`=`0`，`types`=`0`，`limit=1`。
- 返回来源状态聚合：`cache=28`、`stale-cache=25`。
- 4 条错误均保留 source ID 和 error code；错误消息仅记录 UTF-16 长度 `25/25/25/8`，未记录文本。

## 验收结论与边界

- **通过**：全目录 56 个 enabled source ID 的单次低频 batch 请求通过当前 request-aware decoder；returned/omitted、计数、partial、errors、source echo、limit echo 和每源状态均可验证。
- **通过**：请求没有认证或写入行为，响应正文没有保存，临时 harness 已清理。
- **未执行**：每来源完整 `limit=20` 内容、所有 column/type 组合、`latest=true`、服务端故障注入、事件 endpoint、真实可见窗口点击、跨版本/跨设备恢复和 kernel panic/断电边界。
- **边界**：`limit=1` 的全目录请求扩大了来源 ID 覆盖，但不代表完整服务兼容性或 S2 完成。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
