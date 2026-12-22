# LatestNews 全来源 `limit=20` 软件层只读审查

## 范围

本记录验证已发现的全部 enabled source 在一次低频 `SourceBatch` 内容请求中的软件层行为。请求只使用当前 Rust `UreqTransport`、request builder 和 request-aware contract decoder。未发送认证头、Cookie、token、`refresh`、`maintenance`、`force`、`clearCache` 或其他写请求。响应正文只在临时 harness 内存中处理，没有保存到仓库、日志或测试产物。

本记录不执行 selector、`latest=true`、event endpoint、服务端故障注入或真实窗口点击。平台层 kernel panic、断电、完整主机恢复和设备操作不属于本次软件层检查。

## 环境与命令

- 仓库提交：`a3231895ff5089b7f519bb9b3484fe60f0660ec9`
- 系统：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 服务：`https://news.likanug.top`
- 临时 harness：`/tmp/siftivra-full-source-content-limit20.f3LnpN`，执行后已删除

临时 harness 先请求 node 和 sources，从目录读取全部 `56` 个 enabled source ID，再发送唯一一次：

```text
POST /api/v1/sources/batch
body: sources=<all 56 enabled IDs>, limit=20, latest=false
```

## 结果

- `GET /api/v1/node`：HTTP `200`，node=`latestnews`，version=`0.9.3`，endpoints=`13`，errors=`0`，decoder PASS。
- `GET /api/v1/sources`：HTTP `200`，total=`56`，enabled=`56`，disabled=`0`，columns=`7`，errors=`0`，decoder PASS。
- 全目录 batch：HTTP `200`，request-aware decoder PASS。
- requested/resolved=`56/53`，returned/omitted=`53/3`。
- items/unfiltered=`925/1144`，`partial=true`，errors=`3`。
- `filters.sourceIds`=`56`，columns/types=`0/0`，limit=`20`。
- 返回来源状态：`Cache=41`、`StaleCache=12`。
- 每个返回 source 的条目数量已在内存中聚合；未保存 source 内容或错误消息。3 条错误消息的 UTF-16 长度均为 `25`。

## 结论与边界

- **通过**：软件层全目录 `limit=20` 内容请求通过当前 request-aware decoder，来源回显、计数、partial、omitted、errors、limit echo 和来源状态均可验证。
- **通过**：请求没有认证或写入行为，响应正文未保存，临时 harness 已清理。
- **未执行**：selector 组合、`latest=true`、服务端故障注入、event endpoint、真实窗口点击，以及平台层恢复检查。
- **边界**：该单次请求扩展了软件层全目录内容证据，不代表全部 selector/error 向量或 S2 完成。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
