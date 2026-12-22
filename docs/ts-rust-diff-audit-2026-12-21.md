# LatestNews TS/Rust 差分审计记录

## 范围

本次审计固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a`，只读上游源码和测试。审计不修改 LatestNews，不复制上游实现、测试或素材，也不发送线上写请求。

## 环境与执行

- Siftivra 基线：`5cc563a65046085bdd2cda5bee7e1b12371f3d36`
- 平台：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- Node：`v24.22.2`；上游 package 要求 `>=24.24.0`，因此 pnpm 显示 engine warning
- pnpm：`12.18.0`（上游 `packageManager` 声明 `12.21.0`）
- Vitest：`3.2.7`
- 上游仓库在临时目录按固定 SHA 检出；离线依赖安装完成，临时目录已删除

执行命令：

```sh
pnpm install --frozen-lockfile --offline
pnpm exec vitest -c vitest.config.ts run \
  test/article-archive.test.ts \
  test/feed-history.test.ts \
  test/offline-feed-snapshot.test.ts \
  test/unified-feed.test.ts \
  shared/article-archive-validation.test.ts \
  shared/source-response-schema.test.ts
```

结果：6 个文件、64 个测试通过，耗时约 `252ms`。

本轮扩展执行 11 个相关 source/history/API/event/url 测试文件：

```sh
pnpm exec vitest -c vitest.config.ts run \
  test/source-batch.test.ts \
  test/source-items.test.ts \
  test/source-feed-query.test.ts \
  test/source-api.test.ts \
  test/source-response-status.test.ts \
  test/news-api-url.test.ts \
  test/news-url-policy.test.ts \
  server/api/v1/sources/batch.test.ts \
  server/api/v1/sources/items.test.ts \
  server/api/v1/articles/search.test.ts \
  server/api/v1/events/event.test.ts
```

结果：11 个文件、45 个测试通过，耗时约 `442ms`。测试输出中的 HTTP 413 和 article event registry warning 都是上游测试主动覆盖的错误/降级向量，测试结果仍为通过。

Siftivra 对应回归：

```sh
cargo test -p siftivra-contract --locked
cargo test -p siftivra-api --locked
```

结果：contract `55/55`、API 测试 `61/61` 通过。

## 差分结论

本次未发现一个同时满足“行为明确、影响范围单一、不会扩大当前主线”的安全修复差异。具体边界如下：

- `archiveErrorLabel` 是 LatestNews UI 文案层；Siftivra 保留结构化 HTTP/contract error，不复制上游文案。
- LatestNews 支持 `clearCache`、可变事件 `limit` 和重复 query key 的服务端拒绝；Siftivra 的只读边界、事件固定 `limit=30` 和 builder 每个 query key 只生成一次都是已记录的设计约束。
- Rust 对 source ID 首字符、URL authority、UTF-16 长度和显式 request echo 的校验更严格。这些边界已有 contract/API 回归，不能改成上游的宽松行为。
- 上游 source selector 可能扩展 returned sources；Rust request-aware decoder 已覆盖 selector-only 扩展，并拒绝显式 source scope 的不一致响应。
- 上游事件分页、历史查询、合法空结果、游标/身份和 offline snapshot key/TTL 已有对应 Rust contract/core/API 回归；真实 event endpoint 因公开样本 `event_ids=0` 按当前范围跳过。

## 未覆盖边界

- 未运行上游完整测试套件；本轮只运行既有 64 个对照测试和新增 45 个相关测试。
- 未验证全部服务来源、全部 partial/error 向量、完整 History/event 线上接口或生产账户。
- 未修改 Siftivra 源码或测试；没有可安全单独提交的差分修复。

审计状态：**通过审查；无安全单一差异待修复**。
