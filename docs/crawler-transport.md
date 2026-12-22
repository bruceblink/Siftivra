# Crawler HTTP Transport

状态：已实现最小的 native `ureq` transport，未执行真实来源请求，未接入
Source Registry 调度器或 Rune UI。

## 术语和边界

- `CrawlerEndpoint`（爬虫端点）：由 `siftivra-crawler::SourceRegistry` 在 rights
  approved、review 未过期、endpoint active 且用户显式 opt-in 后生成的端点策略。
- `CrawlerTransport`（爬虫传输）：只执行 GET，返回
  `CrawlerHttpResponse`，不解析文章、不写入状态、不访问数据库。
- `CrawlerHttpResponse`（爬虫响应）：包含 HTTP 状态、最终 URL、重定向记录、受限响应头和受限响应体，交给 `apply_response` 做 parser 和状态提交。

transport 不保存凭据，不发送认证头，不执行刷新或维护请求，不修改 LatestNews。

## 请求规则

- 使用 `ureq 3.6`、rustls 和 gzip。
- 使用端点配置的全局截止时间，默认 15 秒。
- 使用 `max_redirects(0)`，由 transport 手动处理最多 10 跳重定向。
- 每一跳先解析绝对或相对 `Location`，再调用 `CrawlerEndpoint::validate_redirect_url`。只允许 HTTPS、公开主机、端点允许的主机集合和显式重定向策略。
- 发送已有的 `ETag` 和 `Last-Modified` 作为条件请求头。响应中的 `ETag`、`Last-Modified` 和 `Retry-After` 只保留有界且无控制字符的值。
- 响应体采用流式读取，默认上限 25 MiB；`Content-Length` 或实际读取超限直接返回 `TransportError::BodyTooLarge`。
- 仅使用 GET。`401`、`403`、`404`、`429` 和 `5xx` 保持为普通 `CrawlerHttpResponse`，由 policy adapter 分类。

transport 不声称防止 DNS rebinding。当前 `ureq` 稳定 API 没有适合本项目的解析器/IP pinning 接口；DNS/IP 复核仍是后续平台层工作。端点 URL 的主机和私网字面量检查由 crawler policy 负责。

## 取消和 fencing

调用方可以用 `CrawlerRequestId` 标记取消或旧请求 fencing。transport 在发起请求前、每一跳前、收到响应后和读完响应体后检查标记。命中后返回
`CrawlerHttpResponse::transport_failure(TransportStatus::Cancelled)`，调用方不得推进 `last_success`、cursor 或旧 batch。

阻塞 socket 期间不能由当前同步 `ureq` API 立即中断。全局 15 秒截止仍然限制最长等待时间；响应返回后会再次检查标记。

## 本地验证

当前测试不打开网络，使用合成端点和纯策略向量覆盖：

- 默认边界和无 I/O 构造；
- 请求前 cancellation/fencing；
- 非法 validator header；
- 相对重定向解析与同主机校验；
- 跨主机重定向在后续连接前被拒绝。

验证命令：

```sh
cargo fmt --all -- --check
cargo test -p siftivra-crawler-transport --locked -- --test-threads=1
cargo clippy -p siftivra-crawler-transport --all-targets --locked -- -D warnings
```

真实 HTTPS、证书、DNS/IP rebinding、服务端状态矩阵和跨平台 socket 行为尚未验收。后续必须先通过 Source Registry 的逐端点 rights review 和显式 opt-in，再进行低频只读手工请求。
