# LatestNews TS/Rust 软件差分审查记录

## 范围与限制

本次审查固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a`，并核对 Siftivra 当前提交 `cd02ea7`（运行时代码切片基线为 `696f684`）。审查只读取上游 schema、测试和 Siftivra 当前实现，不修改 LatestNews，不复制上游实现或测试，不发送线上写请求。

本次只检查软件行为。真实硬件窗口、账户、Keychain、本机加密和跨设备恢复不属于本审查。公开测试样本没有 `eventId`，因此不请求 event endpoint。

## 对照范围

上游固定 revision 的对照范围包括：

- `shared/source-response-schema.ts`
- `shared/source-items.ts`
- `shared/source-batch-response.ts`
- `shared/news-item-schema.ts`
- `shared/source-response-schema.test.ts`
- `shared/news-item-schema.test.ts`
- `shared/article-archive-validation.ts`
- `test/article-archive.test.ts`
- `test/source-batch.test.ts`
- `test/source-items.test.ts`

Siftivra 对照范围包括 `siftivra-contract` 的 source/history validation、`siftivra-api` 的 request-aware decoder，以及 desktop source item mapping、core feed reduction 和 remote worker 回归。

## 环境与本地验证

- 平台：macOS arm64
- Rust：`1.100.1`，host `aarch64-apple-darwin`
- Siftivra：`cd02ea7`
- workspace tests：API `68/68`、contract `61/61`、core `43/43`、storage `61/61`
- desktop tests：`100/100`
- `cargo fmt --all -- --check`：通过
- workspace 和 desktop 严格 Clippy：通过
- desktop build：通过

本次验证没有保存线上响应正文、Cookie、token、账户数据或临时 harness 产物。

## 已对齐的软件差异

| 行为 | Siftivra 处理 | 证据 |
| --- | --- | --- |
| URL authority | 拒绝缺少主机、userinfo、非法端口、反斜杠和控制字符。 | `04a1e41`，contract/API 回归 |
| 相同规范 URL 的代表选择 | 按 `sourceId → item.id → title → url` 稳定选择，并在合并来源前比较。 | `3e44798`，输入顺序反转回归 |
| source item 时间 | 按 `pubDate → extra.date → source.updatedTime` 回退；无效 `extra.date` 不污染排序。 | `981be67`、`e984e46`，desktop 回归 |
| `NewsItem.extra` | 非空值必须为对象；已知 `hover/date/info/diff/icon` 字段按类型、范围和 UTF-16 长度校验；未知字段保持接受。 | `703be14`、`696f684`，contract/API 回归 |
| History search/event envelope | `errors` 数组为必需字段；缺失字段在 JSON/contract 边界失败，显式空数组合法。 | `54604ea`，contract/API 回归 |
| SourceBatch 诊断范围 | 带 `sourceId` 的 error 必须属于调用方显式来源或响应 `filters.sourceIds`；generic error 保持允许。 | `173c290`、`7478bd1`，contract/API/desktop 回归 |

## 仍保留的有意差异

- 上游 event endpoint 支持 `limit=1..100`，Siftivra 固定使用 `ARCHIVE_EVENT_PAGE_LIMIT=30`。这是当前 History API 设计约束，扩大范围需要独立 ADR 和回归，不在本轮改变。
- 上游会 trim/transform source ID、item ID、title，并允许空 source name；Siftivra 保留原始输入并使用更严格的 source ID、标题和名称校验。现有文档将该行为作为 Rust contract 边界，不能在没有 ADR 的情况下放宽。
- 上游 Zod schema 会 strip 未知 `extra` 字段；Siftivra 保留未知字段以支持 forward-compatible 诊断和后续字段使用。本轮只校验已知字段，不删除未知字段。

## 未覆盖边界

- 未运行 LatestNews 完整测试套件；本记录只依赖固定 revision 的相关 schema/test 读取和 Siftivra 本地回归。
- 未证明全部服务来源、全部 selector/latest 组合、服务端故障注入或完整 request echo 矩阵。已有低频只读报告 [`docs/live-selector-only-latest-audit-2026-12-22.md`](live-selector-only-latest-audit-2026-12-22.md) 覆盖 `column=tech`、`type=realtime` 的 selector-only `latest=true` 请求。
- event endpoint 因公开样本没有 `eventId` 按当前范围跳过。
- 生产账户、写入接口、真实硬件操作和平台故障不属于本软件差分审查。

审查结论：当前已发现且适合主线的单一 schema/行为差异已完成最小修复并通过本地回归；剩余完整服务矩阵和完整上游差分仍是 S2 的未完成软件证据，不应标记为整体完成。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
