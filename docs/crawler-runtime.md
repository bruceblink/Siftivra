# Crawler Runtime 设计

状态：已实现一次 crawl facade，未执行真实来源请求。

## 术语和边界

- `SourceRegistry`：保存来源状态和用户显式 opt-in 的内存策略层。
- `CrawlerScheduler`：按端点 identity 管理最小间隔、单飞 lease 和旧状态保留。
- `CrawlerTransport`：执行有界 GET，返回 `CrawlerHttpResponse`。
- `CrawlerRuntime`：把上述三个边界串成一次有界 crawl。它不创建线程、不写数据库、不更新 UI。

## 执行顺序

1. `CrawlerRuntime::from_registry` 只接受当前 `approved`、未过期、active 且 `OptedIn` 的 endpoint。
2. `start` 重新核验 Source Registry，并从 scheduler 取得 `CrawlLease`、validators 和旧 cursor。
3. `run_once` 使用 lease 调用 `CrawlerTransport::fetch`，只执行 GET。
4. completed response 交给 scheduler 的 `finish`，最终由 crawler `apply_response` 解析和提交状态。
5. transport error 先释放 lease，保留旧 crawler 状态；timeout/cancel response 通过 `apply_response` 更新 `last_attempt`，不推进 `last_success`、cursor 或旧 batch。

`registry_mut` 用于显式 revoke、block 或 opt-out。`start` 和 `finish` 都重新核验 registry；策略撤销后，新任务和旧 lease 写回都会失败，旧状态保持不变。

## 注入 GET 请求与单源 mock 验证

`CrawlerGet` 定义只读 GET 请求入口。`CrawlerRuntime::from_registry_with_getter` 仍先要求 `SourceRegistry` 验证来源已批准、未过期、端点启用且用户已显式 opt-in。请求实现只接收 scheduler 提供的 `CrawlerEndpoint`、请求 ID 和条件请求头，不接收原始 URL、HTTP 方法或凭据。默认 `from_registry` 继续使用原生 `CrawlerTransport`。

返回的 `CrawlerHttpResponse` 继续经过 scheduler 和 crawler policy 检查。解析入口再次检查响应体和条目上限。mock 只在本地测试中使用，测试不得打开 socket。

桌面单源测试用合成 RSS 响应经过 `run_once`、现有 parser、contract 校验和 core Feed 映射。测试还核对请求 URL、请求 ID、条件请求头和失败后的旧状态保留。这证明单源数据可以从 crawler runtime 进入现有 Feed 数据模型，不证明真实来源授权、真实 HTTP、后台 worker、持久化健康状态或原生窗口验收。

## 本地回归

runtime fixture 覆盖：

- 未批准 endpoint 在构造阶段拒绝；
- success、合法空结果、304、503 和 parser error；
- cancellation 通过 bounded `CrawlerHttpResponse` 分类；
- structural `TransportError` 在写回前释放 lease 且不推进旧状态；
- cursor、validators、last_success 和旧 batch 保留；
- revoke 后旧 lease 不能写回。
- 桌面测试还使用合成的已批准 GitHub release endpoint 调用
  `CrawlerRuntime::start/finish`，再把 `CrawlerOutcome` 交给
  `outcome_to_feed_result`，验证 contract、core reducer 和 `FeedItem` 的连续边界。
  该路径只存在于测试，不会改变默认离线启动或创建真实网络任务。

测试不打开网络。真实 HTTPS/TLS、DNS/IP rebinding、持久化健康状态、scheduler worker 和真实来源 UI opt-in 仍按开发计划执行。

验证命令：

```sh
cargo fmt --all -- --check
cargo test -p siftivra-crawler-transport --locked -- --test-threads=1
cargo clippy -p siftivra-crawler-transport --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
```
