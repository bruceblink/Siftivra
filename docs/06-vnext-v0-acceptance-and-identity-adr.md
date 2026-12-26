# VNext V0 验收与领域身份 ADR

日期：2026-12-25。状态：V0 设计与独立契约验收通过；允许启动 V1 合成数据垂直切片。不代表正式运行时、存储迁移、生产服务、UI 或跨平台验收通过。

设计基线：[VNext 产品定位、参考架构和开发路线](05-vnext-product-and-architecture.md)。本 ADR 仅适用于 VNext；现有 [阅读状态 Outbox ADR](04-reading-state-durable-outbox-adr.md) 继续约束旧实现，不自动替代或修改其数据。

## 裁决

1. 产品围绕技术工作者和研究者的本地优先信息发现与阅读工作台。LatestNews 为既有只读服务契约；Rune 为目标原生界面。保持现有客户端、服务及数据路径。
2. URL V1 是独立身份域。使用标准 URL 解析器；仅 HTTP(S)，输入和规范化结果最多 4096 字节；拒绝空 authority、用户凭据、控制字符、空白和反斜线。采用解析器规范化的 scheme、host、默认端口等，不进行未经证明的来源别名、语义参数、片段或尾斜线折叠。
3. 身份存储为版本整数 1 和 32 字节 SHA-256 摘要；哈希输入为 ASCII 域分隔符 `siftivra:article:url:v1\0`（最后一个字节为 NUL），再接规范 URL 的 UTF-8 字节。同 digest 时仍比较规范 URL；不一致则拒绝。规范 URL 不能进入日志；摘要不等于加密。远端文章 ID 与来源观测仅用于服务引用，不是阅读状态主键。
4. 已读、收藏、稍后读、隐藏独立 Set/Unset；明确的操作 UUID、期望 revision 与 endpoint/node/account/profile/source namespace 隔离。合成 UUID scope 的编码不是生产鉴权契约；节点自报 ID 不代表身份认证。
5. 推荐独立用户库的一次 SQLite 事务，原子写入用户状态与操作回执。exact UUID/payload/revision/scope 重试返回原结果，不重新执行；冲突或陈旧版本拒绝。COMMIT 未知或确认丢失通过重新打开并核对同一操作解决。不为已验证的情况默认引入第二个持久化 Outbox。用户库不可用时不得宣称已持久保存；生产写任务、回执查询授权、保留与清理策略仍在 V2 验收范围。
6. 旧 key、数据库、配对 Outbox 及服务保持原状。不得自动读取、复制、迁移、重放或清理真实旧数据。缓存与用户库隔离。独立新 profile 的真实接入与迁移另行验收。

## 固定证据

- 设计 PR [#13](https://github.com/bruceblink/Siftivra/pull/13)，合并提交 `42b34cb40cf056d153c3adbce5f17362e417ee69`。
- 身份 PR [#14](https://github.com/bruceblink/Siftivra/pull/14)，候选 `a2fc432f7e874e2a0af7d021e1c33953c59598d7`，合并提交 `9d559907207f6f87898106969bb814e8d6ada54f`。固定候选 [Core](https://github.com/bruceblink/Siftivra/actions/runs/51710035683)、[UI baseline](https://github.com/bruceblink/Siftivra/actions/runs/51710035668)、[macOS](https://github.com/bruceblink/Siftivra/actions/runs/51710035660) 全部通过。
- 事务回执 PR [#15](https://github.com/bruceblink/Siftivra/pull/15)，候选 `aa35796b881c7137c53e421021482a204ab89a45`，合并提交 `a291b1505666cf4127e8551aa24381ee44b95a57`。[Core](https://github.com/bruceblink/Siftivra/actions/runs/51713924273) 全部步骤通过，包括两个独立 SQLite 实验。
- 以合并提交 `a291b1505666cf4127e8551aa24381ee44b95a57` 重新检出，在 Linux 上用固定 Rust 1.100.1 实际复跑：core 68/68、Python SQLite 4/4、独立 Rust SQLite 16/16。具体事务实验边界及先前 100 轮重复、200 次子进程终止证据见 [实验说明](../experiments/vnext-receipts/README.md)。不等同整个平台测试。
- #14 合并后 main 的 Core、macOS 成功；[UI baseline](https://github.com/bruceblink/Siftivra/actions/runs/51713009101) 首次 Runner 无执行步骤即取消，定向重跑另行核查。该未完成平台检查不构成 V0 独立领域证据，亦不能用于声称 V1 原生界面验收通过。

### V0 退出条件逐项映射

- 同 URL 异 ID：`url_identity_is_independent_of_upstream_id`；合成 Feed、History、Event ID 不同，身份相同。
- 同 ID 异 URL：`reused_upstream_id_cannot_transfer_state_between_distinct_urls`；Python 重开数据库验证旧状态未转给新 URL；V1 仍需验证实际 Feed adapter。
- 保守规范化及坏 URL：`potentially_semantic_variations_remain_distinct`、`invalid_and_oversize_urls_are_rejected`；固定摘要向量跨 Rust/Python 一致。输入 `https://EXAMPLE.test:443/release` 与 `https://example.test/release` 规范化为后一 URL。版本 1 摘要为 `8a773d527ab4c400634d48700695aa87f8ab4d03292e850463429244f7932845`。
- 状态独立、作用域隔离：`reading_decisions_are_independent_and_idempotent`、`all_five_scope_components_and_url_identity_are_isolated`、冲突 UUID 与 stale revision 测试；强制 digest 碰撞拒绝。
- 旧域隔离：Python 以与新 digest 拼写相同的旧 text key 构造旧数据库与旧 Outbox；写新库后两旧文件字节摘要不变。Rust 实验不初始化旧数据库或损坏缓存。本结论仅覆盖合成文件与设计命名空间，不能声称已验证真实数据迁移。
- 数据与授权边界：本 ADR 和设计冻结上述约束，实验只在新临时目录使用合成数据；没有真实服务、账号、用户数据、旧路径或生产写入。生产身份绑定和授权检查仍须实现后验证。

## V1 第一项独立切片

以 [产品继承矩阵](latestnews-product-parity.md)、[LatestNews 接口约定](latestnews-contract.md) 与 [LP-T01/02](acceptance-criteria.md) 为输入。在不连接真实服务、不启用新用户库、不替换旧 UI 的前提下，先验收合成 Feed fixture → typed DTO/adapter → application/domain。至少验证：

- 两个来源、同 URL 异 ID 合并且保留全部来源观测；同 ID 异 URL 保持不同文章；相同时间稳定排序。
- 显式来源、时间和请求 echo；有效空结果清空旧列表，503/partial/无效响应不伪装为空，旧可用快照按实际范围标记。
- 切换来源或刷新 generation 后拒绝迟到响应，保留有效选择及滚动锚点。
- 无真实 HTTP、持久写入或账号；与现有运行时隔离。实现测试先通过后再接入 Rune。进入 Rune 阶段前另行固定 Siftivra/RoamSend 的 Rune 与 rune-components 一致版本及实际构建证据；现有依赖 pin 不假定已经统一。
- 整体 V1 尚未验收：原生 Feed/详情、关闭窗口取消及无阻塞 IO、LP-T01/02 完整矩阵、低频显式只读联调须分别完成。

V1 第一项独立合成切片的实现、输入向量及候选验收边界见 [VNext Feed 切片说明](../crates/siftivra-vnext-feed/README.md)。本链接不代表 V1 整体验收。

V2 顺序与原设计保持不变。事务实验是 V2 设计输入，不能用其替代真实新用户库、生命周期、加密、恢复和 UI 验收。
