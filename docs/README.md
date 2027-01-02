# Siftivra 文档索引

**唯一开发基准：[Siftivra 产品设计与需求分析](09-topic-and-event-tracking.md)**

立项、排期、实现和验收一律从该文档开始。第 7 节给出开发顺序，第 8 节定义验收与反例，第 10 节规定变更边界。只有该文档可以调整产品目标和优先级。更新时直接修改原文件，不另建并行计划。

首发进度见[第 7 节](09-topic-and-event-tracking.md#7-功能优先级与实施切片)。网络来源的验收从空状态添加订阅开始，文件导入仅保留历史记录。

## 技术约束（按变更范围查阅）

- [工程规范](../AGENTS.md)、[架构与数据边界](architecture.md)、[后台任务生命周期](background-task-lifecycle.md)。
- [URL V1 身份](06-vnext-v0-acceptance-and-identity-adr.md)、[自主采集与旧依赖退役](08-local-collection-adr.md)、[来源准入](source-registry.md)、[来源许可](source-rights-and-catalog.md)。
- [阅读状态与 Outbox 恢复](04-reading-state-durable-outbox-adr.md)、[回归与平台验收](acceptance-criteria.md)、[许可证](licensing.md)。
- [P0 本地简报验收记录](p0-local-briefing-acceptance.md)说明本地回放、输入约定、进度恢复以及界面和任务边界。该记录不改变唯一开发基准的顺序。
- [存储加密](02-storage-encryption-adr.md)与[账户密钥](03-account-session-keychain-lifecycle-adr.md)只在相关改动时参考，提案不等于已批准启用。

## 历史证据（不排期）

S、U、V、LP 和 R 编号用于还原旧版实现、对照试验及回归范围，不是当前的产品任务。历史记录中的“下一步”“已批准”“当前”只指记录当时的版本。[U2 三栏布局](ui/44-u2-reference-layout-spec.md)只用于验证原阅读器，不约束新简报和事件页。旧原型和 UI 截图不能自行覆盖新需求，也不能自动更新视觉基线。

- [旧排期与当时的测试记录（固定提交）](https://github.com/bruceblink/Siftivra/blob/dd682d0baf1125f7daae86fd05ec18225488b0e0/docs/development-history-2026-12-24.md)、[S2 软件验收](s2-acceptance-record.md)、[S3 采样记录](s3-measurement-record.md)、[早期 Feed 验收](07-vnext-feed-acceptance-record.md)。
- [界面回归矩阵](ui/acceptance-matrix-v1.json)、[既有视觉证据](ui/00-baseline.md)、[旧服务兼容记录](latestnews-contract.md)、[Sip 研究](sip-source-research.md)。

旧主计划、VNext 路线、原产品继承矩阵、旧界面排期和 S0–S6 工期表已退出工作树。需要考证时查看[清理前固定版本](https://github.com/bruceblink/Siftivra/tree/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs)，不以其为新工作入口。
