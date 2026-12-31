# LatestNews 产品继承、三方源码证据及功能取舍

> 2026-12-31：[ADR 08](08-local-collection-adr.md) 已取代远端优先路线。下文 LatestNews 接口及产品对照仅适用于历史路径回归；独立采集以 L1–L4 验收，不得用旧接口成功替代。

状态：设计基线，新增用例均 NOT_RUN，不改变既有专项验收结果。固定提交：

- LatestNews `de296df70c427be159539793e03f533a9208a96a`（main）
- Siftivra `44bd9290c298afc1d508d7a7bb28410a3b1aa964`（main）
- Sip `fda4f525e05f3e1b7f56208b54a994ee07e8ea49`（main）

源码事实与已有验收分开。现有上游服务、Web/PWA 和客户端保持不变。本文件以正式代码和既有记录为证据，不重跑生产请求、不把实验当成发布。Sip 为技术参考，不是目标架构。

## 继承矩阵

| ID | LatestNews 产品能力 | Siftivra 当前范围 | 目标与阶段 |
| --- | --- | --- | --- |
| LP-01 | node / sources、Feed / batch、栏目/类型/时间 | 已有 contract/API/Feed、S1 记录与显式远端；S2 仍有范围缺口 | S2 收口既有契约及来源完整性；S6 核对全部核心使用流程 |
| LP-02 | unified-feed、规范 URL、来源归属及筛选 | core reducer、选择/状态已实现；完整等价未证明 | S2 差分与 scope；S6 UI 等价 |
| LP-03 | archive/search、FTS/LIKE、已登记事件详情 | History client 与 event paging 已有；动态页非严格快照 | S2 核验 echo、空/503、alias/cursor；不新增服务端索引 |
| LP-04 | later/favorite/hidden、阅读历史、同步 | Saved/Read/Hidden 与本地 persistence；映射未批准 | S2 保持现语义；S6 比较独立状态和历史时间、导入冲突、迁移/同步 ADR |
| LP-05 | insights 热榜、主题事件、词云、趋势、活动 | 未确认同等 API/视图 | S6 首个产品增强：复用服务端，先 contract/fixture 再 Rune |
| LP-06 | health、settings、RSS/JSON export、更新 | 部分 UI 与本地导出路径；全量未验证 | S6 按核心使用率逐个补齐；健康诊断优先 |
| LP-07 | Electron local/auto、插件与缓存回退 | Rust parser/registry/transport 合成联调；真实来源未批准 | S6 可选独立 ADR；复用远端为默认，不复制所有插件 |
| LP-08 | PWA 与 desktop 包 | Rune desktop 独立 workspace；无正式 Release | S3 macOS/Win/Linux，S4 iOS/Android，S5 Web 探索；S6 正式发行 |
| LP-09 | SyncHub、认证能力与联邦 | 未确认同等实现 | S6 另立 ADR，按必要性启用；不改旧数据、未批准不双写 |

证据：

- LP-01/02：[server/api/v1/sources/batch.post.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/api/v1/sources/batch.post.ts)；[shared/unified-feed.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/shared/unified-feed.ts)；[shared/news-item-aggregation.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/shared/news-item-aggregation.ts)；[现有契约](latestnews-contract.md)。
- LP-03：[server/api/v1/articles/search.get.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/api/v1/articles/search.get.ts)；[server/api/v1/events/[eventId].get.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/api/v1/events/[eventId].get.ts)；[server/database/article-index.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/database/article-index.ts)；[现有 History 契约](latestnews-contract.md)。
- LP-04：[shared/reading-state.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/shared/reading-state.ts)；[src/services/offline-reading-state.service.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/src/services/offline-reading-state.service.ts)；[src/services/synchub.service.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/src/services/synchub.service.ts)；[P2](s2-p2-reading-worker-acceptance-record.md)；[P3](s2-p3-subprocess-acceptance-record.md)。
- LP-05：[server/api/v1/insights.post.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/api/v1/insights.post.ts)；[shared/news-insights.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/shared/news-insights.ts)；[server/database/article-event-registry.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/database/article-event-registry.ts)；[server/database/article-event-governance.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/server/database/article-event-governance.ts)；[src/routes/insights.tsx](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/src/routes/insights.tsx)。
- LP-06/07：[shared/source-api.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/shared/source-api.ts)；[src/services/source.service.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/src/services/source.service.ts)；[crawler-platform/core/registry.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/crawler-platform/core/registry.ts)；[electron/crawler-cache.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/electron/crawler-cache.ts)；[合成联调](crawler-ui-integration.md)。
- LP-08/09：[README.md](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/README.md)；[electron-builder.yml](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/electron-builder.yml)；[pwa.config.ts](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/pwa.config.ts)；[docs/node-federation-contract.md](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/docs/node-federation-contract.md)。

## Sip 技术参考映射

| 能力与实际证据 | Siftivra 独立设计方向 | 进入条件 |
| --- | --- | --- |
| [ext/sip-native/src/discovery.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/discovery.rs)、[ext/sip-native/src/rss_api.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/rss_api.rs) | 目录发现、标准 RSS/Atom、来源可追溯；复用远端目录优先 | S6 独立审批、真实来源缺口、许可和 opt-in |
| [ext/sip-native/src/readability.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/readability.rs)、[ext/sip-native/src/web_clipper.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/web_clipper.rs) | 授权正文提取、失败回退、可选剪藏；不重发全文 | S6 真实需求、安全边界、保留期限独立 ADR |
| [ext/sip-native/src/stream_ranker.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/stream_ranker.rs)、[ext/sip-native/src/recommendation_tests.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/recommendation_tests.rs) | 研究 BM25/RRF/相似度、时效、曝光反馈，以合法样本独立实现可解释排序 | 先使用 LatestNews 洞察，标注集对照后才引入 |
| [ext/sip-native/src/rss_fts.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/rss_fts.rs)、[ext/sip-native/src/knowledge_search.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/knowledge_search.rs) | 查询体验；现有远端 FTS/LIKE 优先，本地索引候选 | 证明离线全文检索缺口，审核数据权利 |
| [ext/sip-native/src/app_sync.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/sip-native/src/app_sync.rs)、[ext/subcast-core/src/sync.rs](https://github.com/joeseesun/sip/blob/fda4f525e05f3e1b7f56208b54a994ee07e8ea49/ext/subcast-core/src/sync.rs) | 学习 tombstone、增量摘要、冲突处理 | 不替换 SyncHub；独立同步 ADR 和故障实测 |

信息处理实验不得将规则匹配或文章去重冒称持久事件注册； LatestNews 的已登记事件 identity 与审核流程保留。Sip 许可证与数据许可分别识别，不复制源码、测试、目录集合或素材；参见 [许可](licensing.md)、[权利](source-rights-and-catalog.md)。

## 交接门禁

维护本矩阵时，为每项记录固定候选 SHA、上游 SHA、fixture/原始对照、PASS/FAIL/NOT_RUN/NOT_APPLICABLE（理由）、差异 ADR 及回退方案。产品级等价不能以局部 PASS 推断。LP-01–04 的 S2 软件切片按原门禁推进；S6 完整产品交接前 LP-01–06/08 对承诺平台和范围均通过或由维护者明确批准缩减；LP-07/09 的未实现能力需明确提示，不默认激活。不进行真实数据迁移或旧客户端退出；正式替换另行批准。

具体验收条件见 [验收标准](acceptance-criteria.md)，S0–S6 顺序见 [主线开发计划与产品设计](01-development-and-design-plan.md)。
