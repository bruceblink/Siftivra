# Crawler Scheduler 设计

状态：已实现纯值调度状态机，未执行网络 I/O、持久化或真实来源请求。

## 术语和边界

- `SourceRegistry`：检查 rights 状态、审核期限、端点 active 和用户显式 opt-in 的内存策略层。
- `CrawlerEndpoint`：`SourceRegistry` 生成的单个来源端点配置。Release 和 commit 使用不同 endpoint identity。
- `CrawlerScheduler`：为已批准端点保留单端点状态、调度间隔和 in-flight 互斥。它不创建线程，不打开 socket，不保存凭据。
- `CrawlLease`：一次 transport 请求的短期任务凭据。完成或取消后失效，旧 lease 不能写回新状态。

## 调度规则

1. 只能通过 `from_registry` 或 `add_from_registry` 加入端点。未 opt-in、审核过期、blocked/revoked 或 inactive 端点在加入前被拒绝。每次 `try_start` 和 `finish` 都重新向 `SourceRegistry` 核验；撤销、停用、过期或 opt-out 后不能启动新任务，也不能把旧响应写回。
2. 每个 `(source_id, endpoint_id)` 独立保存 `CrawlerState`。Release 和 commit 不共享 cursor、validators 或最近成功 batch。
3. 一个端点最多一个 in-flight lease。`try_start` 在首次请求时允许启动，后续请求必须等待 `request_policy.min_interval`，默认 120 秒。
4. 失败和取消都保留下一次最早尝试时间。调度器不猜测指数退避；`429` 的 `Retry-After` 诊断原样保留在 `CrawlerOutcome` 中，由更高层决定后续展示或调度策略。
5. `finish` 统一调用 `apply_response`。只有成功解析的 2xx 响应推进 `last_success`、cursor、validators 和 batch；304 只保留 batch/cursor 并更新 validators；解析失败、HTTP 失败和取消不覆盖旧成功状态。
6. `cancel` 释放 in-flight，但不清除旧状态，也不绕过已预留的最小间隔。旧 lease 的 `finish` 返回 `StaleLease`。

## 本地回归

合成测试覆盖：

- 首次调度、最小间隔和单端点 in-flight 互斥；
- 成功、合法空结果、304、解析错误、503 和取消；
- cursor、last_success、validators 和旧 batch 的保留规则；
- source/endpoint 隔离、GitHub release/commit identity 隔离；
- 未 opt-in 端点无法加入 scheduler。

验证命令：

```sh
cargo fmt --all -- --check
cargo test -p siftivra-crawler --locked -- --test-threads=1
cargo clippy -p siftivra-crawler --all-targets --locked -- -D warnings
```

真实 scheduler worker、持久化健康状态、DNS/IP rebinding、TLS 矩阵和真实来源 UI 联调仍按开发计划执行。
