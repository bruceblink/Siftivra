# LatestNews 兼容契约及真实服务联调

> 2026-12-31：[ADR 08](08-local-collection-adr.md) 已取代远端优先路线。下文 LatestNews 接口及产品对照仅适用于历史路径回归；独立采集以 L1–L4 验收，不得用旧接口成功替代。

## 实际基线

LatestNews main de296df70c427be159539793e03f533a9208a96a。实际为 React / Electron / TypeScript，而非 GPUI。读取既有协议、源代码和测试（见 upstream-evidence.md），独立重实现行为，不机械复制源码；不改变原仓库、API、数据库、定时任务、认证或部署。

## 初期真实数据源

用户指定可使用 LatestNews 已部署 Web 服务。README 公布地址 https://news.likanug.top 。S1 优先连接此地址，先发现节点，不硬编码来源目录。以下为计划复跑命令，当前未实际发起该线上请求；执行时应记录 HTTP 状态、耗时、字段验证及脱敏数量，不存整篇内容：

```sh
curl --fail-with-body --max-time 15 https://news.likanug.top/api/v1/node
curl --fail-with-body --max-time 15 https://news.likanug.top/api/v1/sources
# 从已返回目录选择启用来源，下面 hackernews 是源码示例，必须先确认存在。
curl --fail-with-body --max-time 15 \
  'https://news.likanug.top/api/v1/sources/hackernews/items?limit=20'
```

- 真实服务只进行小规模低频读取，默认不自动连接；显式连接后加载真实资讯。CI 和基准使用本地模拟服务。禁止 refresh、maintenance、force、clearCache、生产压测；不申请/保存服务端维护令牌。正常读取接口可能触发服务端既有缓存行为，因此限制请求频率。
- 默认 15 秒请求截止、流式读取上限 25 MiB（按实际接口限额收紧），拒绝跨 origin 凭据转发，URL 仅 HTTP(S) 并经安全策略适配；默认 HTTPS，回环 HTTP 仅测试例外。生产响应可失败或契约变化，保留旧数据，不伪造成功。
- /api/v1/node 为首个请求；验证 node identity/version/capabilities；/sources 目录后 GET /sources/{id}/items 或 POST /sources/batch（读查询）。历史 GET /articles/search 与 /events/{eventId}?limit=30&after=...；POST /insights 后续按现有契约。健康 /health/deployment、/health/sources 供诊断。/auth/capability 不等于登录实现。
- 固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的 `/api/v1/articles/search` 使用 `source` 查询参数。Siftivra request builder 已将原 `sourceId` 参数修正为 `source`，API 请求 URL 断言覆盖该参数名称。

## 契约与覆盖

- batch 验证 data、meta、errors；响应来源严格分区为 returned/omitted；selected 唯一；计数一致、limit/since/columns/types echo，响应范围不越界。显式 source/sources 且无 column/type 时，每个规范请求 ID 必须被选中或有来源专属诊断；当请求同时包含 source 与 column/type selector 时，LatestNews 可以按远端目录扩展 returned/omitted source IDs，但客户端仍必须核验 column/type、since 和 limit echo。通用错误不能解释静默遗漏。保留合法空、重定向、未知远端 ID 和未知未来错误码兼容；不由本地目录推断远端 column/type 展开。
- 来源状态 success/cache/degraded-cache/stale-cache/empty；empty 无条目；每来源最多 30，批量最多 100，错误最多 512，字段/时间/URL 限制按 upstream schema，不能仅 serde 成功就采纳。规范 URL 同条合并且保留来源；非法 URL 行不得进入阅读状态。
- 历史检索 q 1–256 UTF-16 code units，上游 `source` 查询先 trim 首尾空白并最多 128 个字符；Rust request builder 使用同一 trim 结果构造 URL，contract validator 使用 trim 后值校验 echo；空白值和内部空格拒绝，Rust 另外要求 source ID 首字符为 ASCII 字母或数字，archive item 的 `sourceIds` 保留 160 字符边界。返回 query/source/since/limit/count 必须匹配。fts/like/unavailable 区分，503 与空结果不同；不回退本地采集。`since` 接受数字或字符串：小于 `100_000_000_000` 的数值按秒转换为毫秒，日期字符串按 UTC 或显式时区解析，结果必须是正整数毫秒且不超过 `8_640_000_000_000_000`；Rust request builder 使用同一归一化值构造请求并校验响应 echo。独立行投影保留合法兄弟，不将损坏行混入已读。
- 事件注册身份只接收非 candidate- 的合法 key；data.eventId 保留请求；canonicalEventId 缺省为 eventId；registeredAt 首写 UTC 毫秒。分页 raw itemCount 匹配、limit=30、nextCursor 严格前进且不早于任何合法原始 row key，空可见页合法。只对已验证行去重。alias/registeredAt 变化保留旧页并提示完整重载。初始 b,d,f,h；首屏 b,d 后插入 c 删除 f，下一页 h 合法但并非初始快照；客户端不可检测所有变动。
- 缓存按照 scope、since、排序去重来源、apiScope/node/account 隔离；7 天 / 60 秒未来界限 / reload 30 分钟；partial 不覆盖完整历史；失败旧数据标降级。阅读状态独立于缓存。
- 保留现有服务端和 API，无新服务端；local/auto、Node collector sidecar、SyncHub、索引和自动事件归属不在初次交付。需要严格快照或新服务契约时另立 proposal，不修改 LatestNews。

## 验证方式

维护自有合成 fixtures 与 oracle 清单，运行 upstream 的 source-response-schema / article-archive-validation / unified-feed / offline-feed-snapshot 测试作为行为对照（只读副本；不直接复制测试代码，许可未决）。差分比较请求、合法/非法、空/降级、聚合顺序、游标和 cache scope。所有明确差异有 ADR；未对齐不可声称兼容。线上只用有限真实读取演示 UI，不承担正确性或性能门禁。
