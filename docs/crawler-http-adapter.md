# Crawler HTTP Adapter 设计

状态：已实现本地响应策略层，未接入真实网络、Source Registry 或 Rune UI。

## 1. 名称与范围

- `CrawlerEndpoint`（爬虫端点）：保存 source、endpoint、URL、parser kind、允许主机和请求限制。不保存凭据，也不执行网络请求。
- `CrawlerHttpResponse`（爬虫 HTTP 响应）：由未来 transport 或本地 fixture 提供的已接收响应。它包含状态码、最终 URL、重定向记录、响应头和响应体。
- `CrawlerState`（爬虫状态）：保存最近一次成功的 `CrawlBatch`、`last_success_at_millis`、`cursor`、`ETag` 和 `Last-Modified`。它不包含 UI 或数据库对象。
- `CrawlerOutcome`（爬虫结果）：表示解析成功、保留旧数据、HTTP 失败、传输失败或策略拒绝。

本模块只处理纯 Rust 值。它不创建 socket，不跟随重定向，不等待定时器，不读取 LatestNews，不访问凭据存储。

## 2. 请求策略

`CrawlerRequestPolicy::default()` 的值如下：

| 字段 | 默认值 | 作用 |
| --- | --- | --- |
| `deadline` | 15 秒 | 供 transport 设置请求截止时间 |
| `max_response_bytes` | 25 MiB | adapter 接受的响应体硬上限 |
| `max_items` | 100 | parser 每次最多保留的条目 |
| `min_interval` | 120 秒 | 供 scheduler 使用的单端点最小间隔元数据 |

端点只接受 HTTPS 公共主机。URL 不得包含 userinfo、控制字符、反斜杠、无效端口或本地/私网 IP。重定向的每一跳和最终 URL 都重新执行同一检查。默认 `RedirectPolicy::SameHost`，跨主机需要显式配置 `AllowedHosts` 并把主机加入审核后的允许列表。

`CrawlerSourceKind` 决定 parser：

- `Rss`、`Atom` 使用现有 RSS/Atom parser，并检查返回的 `FeedFormat`。
- `HackerNews` 使用官方故事元数据 parser。
- `GitHubReleaseApi`、`GitHubCommitApi`、`GitHubReleaseAtom` 和 `GitHubCommitAtom` 使用对应的 GitHub parser，release 和 commit 不互相替代。

## 3. 响应和状态规则

`apply_response` 先记录 `last_attempt_at_millis`，然后按以下顺序处理：

1. `Timeout`、`Cancelled` 和连接失败返回 `Unreachable`。
2. 重定向、HTTPS、主机和私网检查失败返回 `RedirectRejected`。
3. 响应体超过端点上限返回 `BodyTooLarge`。
4. `2xx` 调用选定 parser。只有 parser 成功时才提交 batch、`last_success_at_millis`、新 cursor 和新的 validators。
5. `304` 返回 `NotModified`，保留旧 batch、旧 `last_success_at_millis` 和旧 cursor。响应中的 ETag 或 Last-Modified 可以更新 validators。
6. `401` 为 `AuthRequired`，`403` 为 `Blocked`，`404` 为 `NotFound`。
7. `429` 为 `RateLimited`，保留秒数或 HTTP date 形式的 `Retry-After`。
8. `5xx` 和传输失败为 `Unreachable`。其他状态返回 `UnexpectedStatus`。

解析错误、状态错误、响应体超限、重定向拒绝和取消都不会推进 `last_success_at_millis`、`cursor` 或旧 batch。合法空 feed 是成功结果，解析器的诊断仍保留在 `CrawlBatch` 中。

## 4. 本地 fixture 覆盖

`http_adapter_tests.rs` 使用合成 RSS、Atom、Hacker News 和 GitHub 响应，覆盖：

- parser kind 选择、合法空结果、重复条目诊断和解析错误；
- `200`、`304`、`401`、`403`、`404`、`429`、`5xx`；
- 秒数和 HTTP date 形式的 `Retry-After`；
- 同主机 `301`、跨主机和私网重定向；
- 15 秒/25 MiB 默认策略、较小响应体上限、timeout 和 cancel；
- ETag/Last-Modified 保留，以及失败不改变最近成功状态和 cursor。

这些测试不等同真实服务验收。真实端点必须在 Source Registry 完成 rights review、用户显式 opt-in 和低频只读审批后，才可以由 transport 提供响应。

## 5. 后续接入顺序

1. **Source Registry 与 rights-reviewed opt-in**：为每个端点记录来源状态、允许主机、parser version、最小请求间隔、响应/条目上限和授权 revision。未审核、撤销或未启用的端点不得创建网络任务。
2. **有界 scheduler/transport**：在后台执行 15 秒截止、流式 25 MiB 限制、并发上限、DNS/IP 重定向复核和条件请求头。transport 只返回 `CrawlerHttpResponse`，不把 UI 状态写入 crawler crate。
3. **contract/core 接入**：将成功的 `CrawlBatch` 转换为现有 contract/core 输入，失败保留旧 feed 并显示明确错误。
4. **Rune UI 联调**：最后才把经过 contract/core 校验的数据交给 Feed reducer 和 Rune view model。UI 联调继续使用本地 fixture；真实服务只做明确批准的小样本只读演示。

本切片没有实现 source catalog、rights workflow、scheduler、真实 HTTP transport 或 UI 联调。
