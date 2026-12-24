# Crawler Runtime 设计

状态：单次采集运行时和合成 RSS 到 Feed 的后台路径已实现。未执行真实来源请求。

## 术语和边界

- `SourceRegistry`：保存来源状态和用户显式 opt-in 的内存策略层。
- `CrawlerScheduler`：按端点 identity 管理最小间隔、单飞 lease 和旧状态保留。
- `CrawlerTransport`：执行有界 GET，返回 `CrawlerHttpResponse`。
- `CrawlerRuntime`：把上述三个边界串成一次有界 crawl。它不创建线程、不写数据库、不更新 UI。
- `CrawlerWorker`：由桌面 `State` 持有的专用后台线程。它执行 `run_once`、解析和 Feed 数据映射，不在 UI poll 中等待或 join。

## 执行顺序

1. `CrawlerRuntime::from_registry` 只接受当前 `approved`、未过期、active 且 `OptedIn` 的 endpoint。
2. `start` 重新核验 Source Registry，并从 scheduler 取得 `CrawlLease`、validators 和旧 cursor。
3. `run_once` 使用 lease 调用 `CrawlerTransport::fetch`，只执行 GET。
4. completed response 交给 scheduler 的 `finish`，最终由 crawler `apply_response` 解析和提交状态。
5. transport error 先释放 lease，保留旧 crawler 状态；timeout/cancel response 通过 `apply_response` 更新 `last_attempt`，不推进 `last_success`、cursor 或旧 batch。

`registry_mut` 用于显式 revoke、block 或 opt-out。`start` 和 `finish` 都重新核验 registry；策略撤销后，新任务和旧 lease 写回都会失败，旧状态保持不变。

## 注入 GET 请求与单源合成数据

`CrawlerGet` 定义只读 GET 请求入口。`CrawlerRuntime::from_registry_with_getter` 仍先要求 `SourceRegistry` 验证来源已批准、未过期、端点启用且用户已显式 opt-in。请求实现只接收 scheduler 提供的 `CrawlerEndpoint`、请求 ID 和条件请求头，不接收原始 URL、HTTP 方法或凭据。默认 `from_registry` 继续使用原生 `CrawlerTransport`。

返回的 `CrawlerHttpResponse` 继续经过 scheduler 和 crawler policy 检查。解析入口再次检查响应体和条目上限。mock 只在本地测试中使用，测试不得打开 socket。

桌面单源测试用合成 RSS 响应经过 `run_once`、现有 parser、contract 校验和 core Feed 映射。测试还核对请求 URL、请求 ID、条件请求头和失败后的旧状态保留。这证明单源数据可以从 crawler runtime 进入现有 Feed 数据模型，不证明真实来源授权、真实 HTTP、持久化健康状态或原生窗口验收。

## 桌面后台路径

`crawler-opt-in-fixture` 建立 `synthetic-rss` 来源。它依次通过 `Reviewed`、`Approved` 和显式 opt-in 检查，再用 `CrawlerRuntime::from_registry_with_getter` 注入只返回本地 RSS 字节的只读 GET。该 getter 不打开 socket。真实来源目录和 rights 状态不变。默认 `refreshed` 场景仍只使用现有离线 Feed fixture。

`State` 拥有一个 `CrawlerWorker`、其 `JoinHandle` 和当前请求控制。worker 的命令通道和结果通道各有一个槽位。请求控制最多保留三项，容量由一个执行中请求、一个待处理结果和一个排队命令构成。队列满时显示错误，并保留当前 Feed。

worker 在线程中运行 `CrawlerRuntime::run_once`，再调用 `outcome_to_feed_result`。接口响应校验、core reducer 和 `FeedItem` 映射都在该线程完成。Rune poll 只执行非阻塞的 `try_recv` 和状态更新。每次刷新使用独立 request ID，并通过 `RefreshGate` 检查结果是否仍属于当前刷新。mock 忽略取消时，过期成功仍会被拒收。测试不把取消标记说成 transport 已停止。

合法 RSS 结果替换 Feed。合法空结果清空 Feed。HTTP 或解析错误保留旧 Feed 并显示降级状态。结构错误也保留旧 Feed 并显示错误。

交互式退出由 `on_quit_cleanup` 把 worker 句柄交给后台清理线程。清理线程等待终态通道最多两秒，再调用 `join` 并完成 Rune cleanup token。超时会记录 `Unreaped`，句柄进入固定两槽的进程级 supervisor。`SessionEnd` 不等待 UI，直接取消请求并把句柄转入同一 supervisor。系统会话结束后由进程退出；测试可以在模拟环境中取回并 join 该句柄。容量满时，新 worker 会在启动前失败，不创建额外线程。

## 后台路径回归

- 合成场景先显示加载状态，再接收 RSS 文章。测试核对 `synthetic-rss` 来源身份、请求 URL 和一次 GET。
- 合法空结果清空旧 Feed。HTTP 503 和坏 XML 保留旧 Feed。
- 被取消或 superseded 的迟到结果不能改写 Feed。mock GET 不实现中断，测试只验证 ticket fencing。
- command 队列满时返回可见错误。worker 仍然只有一个执行线程、一个待命令槽位和一个待结果槽位。
- 首次 poll 前 SessionEnd 不等待正在阻塞的 mock GET。新 State 的 worker 使用不同 TaskId。
- Rune `App::headless_runtime` 实际运行正常和超时的 `on_quit_cleanup`。正常报告在 worker join 后标记 `Reaped`。超时报告 `Unreaped`，随后测试释放 mock 并实际 join。
- 本地合成 GET 不创建 socket。真实 TLS、DNS、来源授权、生产配额和真实窗口退出仍未验证。

## 本候选验证记录

运行环境为 macOS ARM64 和 Rust `1.100.1`。完整 workspace 测试为 `454/454`。desktop 测试为 `285/285`。格式检查、workspace strict Clippy 和 desktop strict Clippy 均通过。crawler opt-in 定向测试为 `6/6`，Rune headless 退出 hook 定向测试为 `3/3`。

本阶段只验收单源合成 RSS 采集和 Feed 显示。其他来源采集策略、真实来源授权、持久化健康状态、Outbox、真实 TLS/DNS、生产配额和原生窗口退出不在本阶段范围。候选 commit SHA 为 `400ffeffc04891e263dd6b1543b3377640788a2d`。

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
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --test-threads=1
cargo test -p siftivra-crawler-transport --locked -- --test-threads=1
cargo clippy -p siftivra-crawler-transport --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
```
