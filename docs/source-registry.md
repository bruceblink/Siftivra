# Source Registry 数据规范（提案 v1）

本规范定义 Siftivra 独立来源目录。当前已实现最小的内存 policy boundary：`siftivra-crawler::SourceRegistry` 只负责来源状态、端点身份和用户显式 opt-in 检查，不持久化目录、不执行网络请求，也不替代远端 API。完整的持久化 catalog、RightsReview 存储和迁移仍需通过 [候选研究与指标](information-pipeline-research.md) 的验收条件和独立 ADR。现有 LatestNews SourceMetadataItem 与 wire DTO 不变。Registry 是本地、独立、版本化的目录与权限控制层，不是远端 API 的替代。

## 1. 数据对象及身份

所有持久对象绑定 profile_id；远端还绑定 API origin、node_id、account_scope。公共目录为独立只读包，用户的订阅、授权、私密 URL、阅读状态分开存储。允许跨来源展示关联，不允许跨 profile 混读。UTC 毫秒存储时间；原始时间与解析状态保留，未知时间为 null，不伪造发布时间。

- Publisher：publisher_id（本地稳定分配）、display_name、canonical_home、publisher_group_id（经审核的共同控制/转载链分组，可未知）、language_tags、provenance_ids。名称或域名不能单独成为身份。
- Source：schema_version、source_id（生成一次的不透明 UUID）、publisher_id、label、kind（rss/atom/api/remote_node/manual_clip）、platform、external_key（平台稳定 ID 或 null）、home_url、topic_tags、languages、created_at、updated_at、catalog_origin、status（candidate/reviewed/approved/blocked/revoked）、policy_revision、revision。只允许明确定义的 enum；未知或不支持 kind 不启用。外部自然键唯一约束为 profile + issuer/platform + account_scope + external_key（有值时），不得以列表索引、显示名或全 URL 小写生成身份。
- Endpoint：endpoint_id、source_id、transport（rss/atom/json_api/latestnews）、url_ref、canonical_url、auth_kind（none/oauth/api_key，仅 credential_ref）、scope、allowed_hosts、min_interval_seconds、max_response_bytes、max_items、redirect_policy、parser_id/version、active；每源可有多个端点但不得把 release 与 commit 等语义不同的目标误当 fallback。私有 URL/token 只能在受控存储引用；公开导出删除 secret query。HTTP(S) 仅允许经过策略的 URL；默认 HTTPS。远端 node 的 source_id 与 registry ID 建映射，严禁注册表覆盖所返回的远端身份、列或出错状态。
- Provenance：evidence_id、origin_kind（publisher_site/licensed_catalog/user_input/official_api/remote_node/research）、origin_url、origin_revision、retrieved_at、evidence_digest（若合法可留存）、attribution、catalog_license_spdx 或 unknown、review_note。所有候选至少一个来源证据。目录没有明确许可时仅存来源链接，不复制精选描述。
- RightsReview：review_id、source_id、policy_revision、reviewed_at、reviewer_id、terms_url、terms_version_or_digest、content_license（或 unknown）、access_basis、authorization_ref（私密引用）、jurisdiction_or_unknown、commercial_use（allow/deny/unknown）、expires_at、recheck_at、decision、limitations、revocation_reason。细化每项用途，枚举 allow/deny/unknown：discover_metadata、automated_access、store_metadata、store_excerpt、store_full_text、store_images、display_local、export_metadata、export_content、redistribute_content、external_ai。rights 按内容级更严格的限制计算交集。没有审核或 unknown 就没有相关权限。license 字段不自动推导所有用途；例如 MIT 目录许可仅允许复用相应目录数据。
- Subscription：profile_id、source_id、endpoint_id、enabled、folder、priority、refresh_mode（manual/scheduled）、created_at、muted_until。候选可被关注但不得自动激活网络任务。必须 policy decision=approved 且用途、认证、到期、端点校验、用户 opt-in 均通过。
- SourceHealth：source_id、endpoint_id、last_attempt_at、last_success_at、status（never/ok/empty/stale/partial/rate_limited/auth_required/blocked/unreachable/invalid_payload）、failure_class、consecutive_failures、retry_at、etag、last_modified、cursor_ref、generation、last_result_count、sanitized_error_code。失败不修改 last_success；304 保持原内容；合法空与错误不同；cursor 只在事务提交成功后推进。健康信息可重建，与授权记录和收藏独立。
- ArticleOccurrence：occurrence_id、source_id、endpoint_id、platform_item_id、raw_url、安全归一 URL、title、author（最小必要）、published_at/raw_time、observed_at、revision、payload_digest、rights_revision、provenance_id、quality_state（metadata/excerpt/full/weak/blocked）。每次来源出现独立存档，不用 URL 覆盖用户阅读状态。
- ArticleIdentity：article_id、本地稳定 ID、canonical_url、identity_version、exact_content_hash（授权正文时才计算）、preferred_occurrence、membership、alias/merge history。来源与文章关系为多对多；同 URL 的不同版本保留时间和摘要变化；拆分可恢复。禁止把相似事件当成同一文章 ID。
- Clip：clip_id、profile_id、article_id/URL、captured_at、title、selected_text_ref、body_ref、extractor_version、rights_revision、tags、local_note、assets_manifest、state（pending/ready/failed）、operation_id。用户笔记为独立记录，不因正文删除而静默损失；导出按权利过滤。素材不可执行。
- EventCandidate：candidate_id、cluster_version、algorithm_version、member_article_ids、representative_id、event_time_range、evidence/confidence、status（proposed/reviewed/split/merged）、input_watermark、created_at。仅本地候选，与 LatestNews registered event 类型、ID、分页协议不同。分组不等于事实确认；不生成或伪造远端 registeredAt。
- RankSnapshot：profile_id、scope、ranking_version、input_generation、input_watermark、as_of、ordered_article_ids、feature_breakdown、tie_break、reason_codes。排序会话不可用旧输入覆盖新输入；新资讯保持滚动锚点。禁止存敏感行为日志到公共目录。

## 2. 序列化及存储

公开 catalog JSON 包：schema_version=1、catalog_id、revision、created_at、provenance、publishers、sources、endpoints、reviews（只允许公开摘要）、manifest（文件 SHA-256）。用户数据库中另存授权、订阅、健康、文章、剪藏、事件、排序、用户动作；JSON 不包含 private credentials、个人阅读行为、全文、付费内容、用户查询或账户。公共包导入 idempotent，不自动启用或覆盖用户权限状态。拒绝未知主版本；未知字段处理策略写入版本契约；限制字符串/条目长度及解析深度。迁移事务失败回滚，独立 schema migration 测试后才部署。

以下是合成示例（不可联网；example.invalid 不是实际来源）：

```json
{
  "schema_version": 1,
  "source_id": "11111111-1111-4111-8111-111111111111",
  "publisher_id": "22222222-2222-4222-8222-222222222222",
  "label": "Synthetic Engineering Feed",
  "kind": "rss",
  "platform": "web",
  "external_key": null,
  "home_url": "https://example.invalid/",
  "topic_tags": ["systems"],
  "languages": ["en"],
  "catalog_origin": "fixture",
  "status": "candidate",
  "policy_revision": 0,
  "revision": 1
}
```

初始候选上限：每包 10,000 sources、每源 8 endpoints、每字段及总文档按 schema 限制（JSON 导入 20 MiB、深度 32、label 500 UTF-8 字符、URL 4096 字节，先通过测试校准）；所有超限明确报错、事务不写入。UUID 和平台 ID 严格验证，合法 Unicode URL 使用标准 URL 解析，不改变 path/query 大小写。移除 fragment 仅在确认不承载身份时；只剥离经过白名单确认的跟踪参数，保留功能查询，canonical 声明必须符合信任规则，跨域 canonical 不自动合并。重定向记录本身不改 source_id，迁址需确认并保留 alias。

## 3. 操作及门禁

candidate → reviewed → approved（逐用途、审核证据齐备）→ active（用户明确 opt-in）是两个独立状态机；blocked/revoked/expired 立即关闭读取或相关用途，取消任务并 bump generation。执行前、接收后、持久化前和导出前重新校验，防止已撤销任务写回。旧数据按删除/保存义务执行清理并记结果；私密笔记不作为内容许可的一部分。用户权限、publisher policy 不由远端目录更新覆盖。导出预览可显示被排除条目和原因。发现流程：输入→网络安全与授权检查→发现候选→重复提示→审核→手动订阅→一次预览→用户确认调度。

核查要求：使用合成 fixtures 验证拒绝未知政策/版本、重复导入、改名迁址、同名不同身份、凭据脱敏、撤销竞争、重定向到私网、429、304、合法空、失败回滚、跨 profile 隔离和缓存清理不删笔记。不得为通过测试放开真实网站或修改 LatestNews 协议。

## 4. 当前运行时实现边界（2026-12-22）

`siftivra-crawler::SourceRegistry` 已实现以下最小策略：

- `SourceRightsStatus` 固定为 `candidate`、`reviewed`、`approved`、`blocked`、`revoked`。状态只能按审核顺序推进；进入 `blocked` 或 `revoked` 时，已保存的 endpoint opt-in 会被清除。
- `SourceEndpointPolicy` 保存 source/endpoint identity、URL、parser kind/version、允许主机、重定向策略、请求上限和 active 状态。GitHub release 与 commit 使用不同 endpoint identity，不会互相 fallback。
- `opt_in` 和 `endpoint_for_schedule` 都要求 rights status 为 `approved`、审核未过期、endpoint active，并且同一个 source/endpoint 具有 `OptedIn` 状态。未审核、过期、撤销、停用或 host/parser 不匹配的 policy 不会生成 `CrawlerEndpoint`。
- Registry 只存在于内存中。它不持久化 `RightsReview`、不保存 credential_ref、不创建网络任务，也不代表任何真实来源已经获准。真实端点仍需逐端点审核和独立 opt-in。

本实现的合成回归覆盖状态转换、显式 opt-in、过期与撤销、source/endpoint 隔离、端点 identity 和 GitHub release/commit 独立性。持久化 catalog、用户 profile 绑定、rights evidence、真实 transport、scheduler 和 UI 联调仍按阶段计划执行。

## 5. 尚未完成的目录工作

未逐条核实 894（上游宣称）/375/201 对应的站点授权和健康；未从第三方取得书面许可；没有批准新增连接器。已验证的是独立博客原始目录 MIT、Sip NOTICE、部分平台公开政策及实际源码路径。后续若条款变动，以执行时重新审核为准。所有信息源候选的准入状态在创建真实 Registry 时必须重新验证。
