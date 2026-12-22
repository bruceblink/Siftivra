# Reviewed 来源目录

状态：已实现纯值目录元数据，未批准来源、未创建调度任务、未执行网络请求。

## 目录边界

`siftivra-crawler::reviewed_source_catalog` 使用现有 source-specific descriptor 生成来源元数据。每项记录 source ID、endpoint ID、HTTPS host/URL、parser version、endpoint kind、`metadata_only`、`rights_status=Reviewed` 和 `approval_required=true`。

目录覆盖：

- Hacker News：`topstories.json` 与 `item/<positive-id>.json` 两个 endpoint identity。topstories 和 item 使用不同 parser version。
- GitHub：release/commit 的 REST API 和 Atom endpoint。release 与 commit 保持独立 source identity，URL 由 `GitHubPageRequest` 生成。
- Rust Blog：主 feed、Inside Rust 和 tag feed。URL 由 `RustBlogFeed` 生成，tag slug 继续使用严格的小写 ASCII 规则。

调用方必须提供 GitHub repository、用于描述 item endpoint 的正整数 Hacker News ID，以及要纳入目录的 Rust Blog feed。item ID 和 tag 只是目录描述参数，不代表已经请求或批准来源。

## 权限和调度边界

目录定义只描述 `reviewed` 来源。`ReviewedEndpointDefinition::schedulable()` 始终返回 `false`，目录模块不转换为 `CrawlerEndpoint`、不调用 `SourceRegistry::opt_in`、不创建 `CrawlerRuntime`，也不执行 I/O。只有独立的逐端点 rights approval、未过期策略和用户显式 opt-in 同时成立后，后续代码才可以构造可调度 endpoint。

## 本地回归

合成测试覆盖：

- 9 个定义的稳定顺序和 `(source_id, endpoint_id)` 唯一性；
- host、URL、parser version 与现有强类型 descriptor 一致；
- HN topstories/item、GitHub release/commit、Rust Blog main/inside/tag identity；
- 所有定义保持 `Reviewed`、`metadata_only`、`approval_required` 且不可调度；
- 零 HN item ID fail-closed。

没有执行真实来源请求、权限批准、TLS/DNS 验证、生产配额或 UI opt-in。
