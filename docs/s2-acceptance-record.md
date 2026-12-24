# S2 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S2 档案、一致性和本地数据
- 记录时间：2026-12-22
- 分支：`main`
- 当前文档基线：`652f5f3`（`docs: prioritize software acceptance`；前置运行时代码基线为 `29592d4`，URL 安全校验实现为 `04a1e41`）
- 历史文档基线：`3ab550b`（`docs: propose storage encryption ADR`；提案形成时记录加密方向，不改变运行时代码）
- 历史运行时代码基线：`b262327`（`fix(desktop): make key identities collision safe`；前置 `d1cbe98`（`fix(storage): reject symlink restore sources`）；前置 `90b6990`、`60a534d`、`3def26e`、`de862eb`；已实现 SQLCipher encrypted Storage、整库 encrypted restore、explicit key rotation，并补充 restore schema v3 fail-closed、symlink source 拒绝和 collision-safe profile/account KeyProvider identity 回归。）
- 当前验收基线：`652f5f3`（运行时代码基线为 `b5921b7`，桌面数据映射切片为 `e984e46`，最新真实服务复核报告为 [`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md)，前一份真实服务复核报告为 [`docs/remote-source-only-since-audit-2026-12-22.md`](remote-source-only-since-audit-2026-12-22.md)、[`docs/remote-latest-false-source-selector-audit-2026-12-22.md`](remote-latest-false-source-selector-audit-2026-12-22.md) 和 [`docs/remote-source-selector-since-audit-2026-12-22.md`](remote-source-selector-since-audit-2026-12-22.md)，最新 selector 矩阵最终复核报告为 [`docs/selector-last-two-recheck-2026-12-22.md`](selector-last-two-recheck-2026-12-22.md)；失败行复核见 [`docs/selector-failed-rows-final-recheck-2026-12-22.md`](selector-failed-rows-final-recheck-2026-12-22.md)，前序完整执行报告为 [`docs/selector-combo-batch5-audit-2026-12-22.md`](selector-combo-batch5-audit-2026-12-22.md)、[`docs/selector-combo-batch4-audit-2026-12-22.md`](selector-combo-batch4-audit-2026-12-22.md)、[`docs/selector-combo-batch3-audit-2026-12-22.md`](selector-combo-batch3-audit-2026-12-22.md)、[`docs/selector-combo-batch2-audit-2026-12-22.md`](selector-combo-batch2-audit-2026-12-22.md) 和 [`docs/selector-combo-batch1-audit-2026-12-22.md`](selector-combo-batch1-audit-2026-12-22.md)，`realtime` 初次复核报告为 [`docs/realtime-selector-recheck-2026-12-22.md`](realtime-selector-recheck-2026-12-22.md)，剩余 column 报告为 `0c9ca64 / docs/full-selector-remaining-columns-audit-2026-12-22.md`，有界矩阵报告为 `31972df / docs/full-selector-matrix-audit-2026-12-22.md`，最新差分审查报告为 `c566a7d / docs/ts-rust-diff-audit-2026-12-22.md`，URL 安全校验实现为 `04a1e41`；前置 `0d0726c`、`efb2e96`、`d6ca40f`、`d091409`、`8372771`、`3017ec9`、`f96345b`、`87d82bb` 和 `820fcf5`）。显式 `SIFTIVRA_STORAGE_PATH` 的 reading/history worker 使用 plain SQLite，不依赖 KeyProvider、Keychain 或 StorageKey；`PersistenceState` 为 `SessionOnly/Starting/Ready/Unavailable`，主线 Lock/Unlock 控件和未使用的 account/session 骨架已移除。

最新真实服务复核指针已追加到 [`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md)。
- 最新真实服务复核指针：[`docs/remote-limit-clamp-101-audit-2026-12-22.md`](remote-limit-clamp-101-audit-2026-12-22.md)。该报告补充 raw `limit=101` 被 builder 规范化为 wire/echo `limit=100` 的成功证据。
- 最新 since 归一化真实服务报告：[`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md)。raw 显式时区 `since=2023-11-14T00:00:00+08:00` 已归一化为 `1699891200000` UTC 毫秒 wire/echo，HTTP200/request-aware PASS；前序日期-only 报告见 [`docs/remote-since-date-normalization-audit-2026-12-22.md`](remote-since-date-normalization-audit-2026-12-22.md)，秒级报告见 [`docs/remote-since-seconds-normalization-audit-2026-12-22.md`](remote-since-seconds-normalization-audit-2026-12-22.md)。
- 最新完整 TS/Rust 差分套件报告：[`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md)。固定上游 revision 的完整 Vitest 套件通过 `147` 个文件、`1288` 个测试。
- 当前验证计数：API 69、contract 61、core 43、storage 61、crawler 80、crawler transport 12、desktop 118。
- 范围调整（2026-12-21）：正式 account/login、Keychain 生命周期、桌面 app lock/unlock 和本机存储加密不属于当前 S2 必需功能。默认路径保持 `SessionOnly`；显式 `SIFTIVRA_STORAGE_PATH` 已使用有界 plain SQLite worker。SQLCipher/Keychain/加密导出恢复代码和历史证据保留为可选兼容能力，不作为 S2 退出条件。

## 2026-12-23 本地服务矩阵回归

- 测试候选提交为 `07810c7222c142c6c82dc4dae9482014f2a06e44`。运行环境使用 macOS `27.2.1`、ARM64 和 Rust `1.100.1`。根 lockfile SHA-256 为 `4cc461cb2ecf0cef12806282c48d51a344e2c838a7466b34aca9877fb31ea2c0`；desktop lockfile SHA-256 为 `2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754`。
- 本地 HTTP fixture 先返回两次 `503`，再由第三次显式刷新返回成功响应。测试记录三次真实 POST body 并逐字节比较，确认请求均发送 `sources=["hackernews"]`、`limit=20`，省略 `latest`、`column` 和 `type`。两次失败后旧 Feed 保留，`RemoteError` 可见，receiver 清空；第三次成功后新 Feed 替换旧 Feed、错误消失，receiver 再次清空。
- API 的 `source_roundtrip` 为 `9/9`，API 总数为 `78/78`。desktop 的 `remote_feed_tests` 为 `9/9`，desktop 总数为 `176/176`。额外回归用两项显式来源、`china`/`hottest` selector 和带时区 `since` 核验 normalized wire body 与 response echo，并拒绝错误的 `since` echo。
- 已记录通过的命令如下。

  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`
  - `cargo build --workspace --locked`
  - `cargo test --workspace --locked -- --test-threads=1`
  - `cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check`
  - `cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets`
  - `cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings`
  - `cargo build --manifest-path apps/desktop/Cargo.toml --locked`
  - `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`
  - `python3 -m unittest discover -s apps/desktop/tests/visual -q`，`32/32`
  - `python3 apps/desktop/tests/visual/test_ui_token_audit.py`

- 这些检查只覆盖本地合成数据和 loopback HTTP fixture。逐端点 rights approval、真实来源请求、完整 S2 数据恢复和 S2 整体验收仍未完成。

## 软件层与平台层验收分层

2026-12-22 selector-only 远端矩阵最终验收：报告见 [`docs/selector-last-two-recheck-2026-12-22.md`](selector-last-two-recheck-2026-12-22.md)。7 个 column-only、3 个 type-only 和 21 个 column+type 组合全部 HTTP `200`，均通过 `decode_batch_for_request`，并核验来源计数、`partial/errors` 和 `column/type/limit` echo；31/31 行的 selector-only 硬门槛已通过。显式 source 与 selector 混合、`since`、其他 limit 和服务端故障注入仍按计划记录，完整上游套件已在 [`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md) 通过；S2 仍未整体完成。

2026-12-22 显式 source、selector 与 since 真实服务验收：报告见 [`docs/remote-source-selector-since-audit-2026-12-22.md`](remote-source-selector-since-audit-2026-12-22.md)。动态选择 `36kr-quick`、`tech`、`realtime`，请求同时包含 `sources`、`column`、`type`、`latest=true`、`limit=20` 和 `since=1700000000000`；HTTP `200`，request-aware decode PASS，requested/resolved=`23/23`、returned/omitted=`23/0`、items/unfiltered=`159/459`、partial=`true`、errors=`9`，`sourceIds/columns/types/since/limit` echo 全部匹配。该真实远端维度已通过；多个显式 source、其他 since、`latest=false`、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 显式 source、selector、since 与 `latest=false` 真实服务验收：报告见 [`docs/remote-latest-false-source-selector-audit-2026-12-22.md`](remote-latest-false-source-selector-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，请求同时包含 `sources`、`column`、`type`、`latest=false`、`limit=20` 和 `since=1700000000000`；HTTP `200`，request-aware decode PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`199/499`、partial=`true`、errors=`1`，`sourceIds/columns/types/since/limit` echo 全部匹配。该 `latest=false` 真实远端维度已通过；多个显式 source、其他 since、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 单源 `source-only + since` 真实服务验收：报告见 [`docs/remote-source-only-since-audit-2026-12-22.md`](remote-source-only-since-audit-2026-12-22.md)。动态选择 enabled source `36kr-quick`，业务请求不发送 column/type，使用 `sources=[36kr-quick]`、`latest=false`、`limit=20`、`since=1700000000000`；HTTP `200`，request-aware decode PASS，requested/resolved=`1/1`、returned/omitted=`1/0`、items/unfiltered=`20/20`、partial=`false`、errors=`0`，`sourceIds`、空 `columns/types`、`since` 和 `limit` echo 全部匹配。该 source-only+since 维度已通过；多个显式 source、其他 since/limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 显式 source、selector、since 与 `latest=false`/`limit=1` 真实服务验收：报告见 [`docs/remote-source-selector-since-limit1-audit-2026-12-22.md`](remote-source-selector-since-limit1-audit-2026-12-22.md)。复用 `36kr-quick`、`tech`、`realtime`，请求为 `sources=[36kr-quick]`、`column=[tech]`、`type=[realtime]`、`latest=false`、`limit=1`、`since=1700000000000`；HTTP `200`，request-aware decode PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/499`、partial=`true`、errors=`1`，`sourceIds/columns/types/since/limit` echo 全部匹配。该低负载 `limit=1` 维度已通过；多个显式 source、其他 limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 多显式来源、selector、since 与 `latest=false`/`limit=1` 真实服务验收：报告见 [`docs/remote-multi-source-selector-since-limit1-audit-2026-12-22.md`](remote-multi-source-selector-since-limit1-audit-2026-12-22.md)。选择 `4hou`、`anquanke`，共同使用 `column=china`、`type=hottest`；请求为 `sources=[4hou,anquanke]`、`column=[china]`、`type=[hottest]`、`latest=false`、`limit=1`、`since=1700000000000`；HTTP `200`，request-aware decode PASS，requested/resolved=`40/37`、returned/omitted=`37/3`、items/unfiltered=`12/772`、partial=`true`、errors=`2`，所有 source/selector/since/limit echo 匹配。该多显式来源维度已通过；其他 since/limit、故障注入和 event endpoint 仍未执行，S2 仍未整体完成。

2026-12-22 远端 limit clamp 真实服务验收：[`docs/remote-limit-clamp-101-audit-2026-12-22.md`](remote-limit-clamp-101-audit-2026-12-22.md) 记录 raw `limit=101`、wire/echo `limit=100` 的 HTTP200/request-aware PASS；该维度已通过。其他 since、故障注入和完整上游测试仍未执行，S2 仍未整体完成。

2026-12-22 秒级 `since` 归一化真实服务验收：[`docs/remote-since-seconds-normalization-audit-2026-12-22.md`](remote-since-seconds-normalization-audit-2026-12-22.md) 记录 raw `since=1700000000` 秒被 builder 归一化为 wire/echo `1700000000000` 毫秒；HTTP200、request-aware PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/498`、partial=`true`、errors=`2`，所有 source/selector/since/limit echo 正确。日期-only 复核见下一条。

2026-12-22 日期-only `since` 归一化真实服务验收：[`docs/remote-since-date-normalization-audit-2026-12-22.md`](remote-since-date-normalization-audit-2026-12-22.md) 记录 raw `since=2023-11-14` 日期字符串被 builder 归一化为 wire/echo `1699920000000` UTC 毫秒；HTTP200、request-aware PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/498`、partial=`true`、errors=`0`，所有 source/selector/since/limit echo 正确。其他日期/時区字符串、故障注入和 event endpoint 未执行，S2 仍未整体完成。
2026-12-22 显式时区 `since` 归一化真实服务验收：[`docs/remote-since-timezone-normalization-audit-2026-12-22.md`](remote-since-timezone-normalization-audit-2026-12-22.md) 记录 raw `since=2023-11-14T00:00:00+08:00` 被 builder 归一化为 wire/echo `1699891200000` UTC 毫秒；HTTP200、request-aware PASS，requested/resolved=`23/22`、returned/omitted=`22/1`、items/unfiltered=`11/497`、partial=`true`、errors=`1`，所有 source/selector/since/limit echo 正确。时钟回拨语义、故障注入和 event endpoint 未执行，S2 仍未整体完成。

2026-12-22 Desktop 连续刷新恢复回归：`explicit_remote_retry_after_http_error_replaces_old_feed` 使用本地有界 HTTP fixture，第一次显式刷新返回 HTTP `503`，验证旧 Feed 保留、`RemoteError` 可见和 receiver 清空；第二次显式刷新返回成功 fixture，验证 `RemoteRefreshed`、新 Feed 替换、旧错误清除、来源列表更新和 receiver 清空。`cargo fmt --all -- --check`、desktop tests `101/101`、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过。该切片不改变真实服务、账户、加密或硬件验收范围。

当前 S2 软件门槛包括 contract/API/core/desktop worker 的确定性测试、local fixture、低频只读服务兼容、plain SQLite 的确定性与隔离故障检查，以及软件 `partial/error`、selector 和 request echo 向量。`04a1e41` 的 URL authority 安全校验、`29592d4` 的 selector-only latest partial/error 回归、`ca9c044` 的 generic partial error 回归、`3e44798` 的确定性重复 URL 代表选择、`e984e46` 的日期回退、`173c290` 的 unrelated source error fail-closed、`7478bd1` 的桌面错误边界、`54604ea` 的 History errors 必需字段、`703be14` 的 NewsItem.extra object 校验、`696f684` 的 known extra 字段边界校验、`b5921b7` 的 7×3 selector cartesian regression、秒级和日期-only since 归一化及连续远端失败后成功刷新回归已纳入当前软件证据；`59a3dd6` 补充了 selector-only column/type latest 只读证据。固定 LatestNews revision 的完整 TS/Rust 上游套件也已通过 `147` 个文件、`1288` 个测试。`652f5f3` 已将验收标准调整为软件优先：kernel panic、断电、完整主机恢复、真实硬件窗口拖动和跨设备实机操作属于非阻塞平台后续证据；这些检查保留未执行事实和风险，不写成通过。跨版本和跨设备恢复在缺少旧格式、密钥包装、身份绑定、冲突处理或恢复协议时属于未定义的软件产品范围，必须先有独立 ADR 和协议输入，不实现猜测性迁移。selector-only `latest=true、limit=1`、显式 source+selector+since 的 `latest=true/false` `limit=20`、单源 source-only+since 的 `latest=false、limit=20`、显式 source+selector+since 的 `latest=false、limit=1`、两个显式来源加 selector+since 的 `latest=false、limit=1`、raw `limit=101` 的线上 clamp、秒级和日期-only since 归一化、完整上游 TS/Rust 套件和连续远端失败后成功刷新回归已通过；当前 S2 仍要求故障注入、时钟回拨语义和其他未覆盖的软件错误向量。
- 历史加密与 worker 生命周期证据：`27b221c` 的 key cache 清理、`0992ad5` 的有序 Stop/Stopped、`7d2498f` 的 generation fence、`6aabd16`/`495335b` 的旧加密 persistence 状态机和 `82de646` 的 Lock/Unlock UI 均保留在历史提交中。当前 `aff6612` 已切换到 plain SQLite；主线只保留 SessionOnly/Starting/Ready/Unavailable、worker stop、generation fence、错误可见和关闭重开。
- **Storage 导出边界**：`Storage::export_snapshot`/`import_snapshot` 的 v1/v2 JSON 只用于 Storage、显式迁移和内部测试。它是受字段、大小和事务校验保护的内部 plaintext compatibility snapshot，不是用户安全导出、加密备份或跨设备恢复包。安全导出和恢复使用 SQLCipher database-file export/restore。仓库没有可追溯的旧版 encrypted JSON 协议、样本或发布文件，因此 encrypted JSON envelope 当前不适用、未批准，不作为当前 S2 的安全导出门槛；若未来需要便携式加密备份，必须先建立独立 ADR。
- 历史运行时代码基线：`dad687d`（`fix(desktop): preserve feed on partial remote responses`；已覆盖 partial/errors fail-visible、旧 Feed 保留和 `remote_feed_tests.rs` 两项回归，desktop tests 达到 58 个；包含前置 `3808b2c` 的 request builder；已推送；新增 `SourceItemsRequest`/`SourceBatchRequest` 和 request-aware `decode_source_items_for_request`/`decode_batch_for_request`，在既有响应校验后检查 expected source ID、`since`、`limit`、显式 source scope 和 selector echo；旧 decoder 保留。contract tests 达到 39 个，API `response_decode` tests 达到 10 个。前置 `3808b2c` 切片未接入 LatestNews 或 desktop，未引入 dedicated error；显式 `null` optional 字段、unknown error code、完整 request echo/完整语义和真实服务兼容性仍未完成。 包含 `5c73efa` 的 canonical source timestamp 语义、`32d262c` 的 SourceBatch/SourceItems 过滤窗口校验、`1500572` 的 legacy v1 export 重开回归、`6c11c85` 的 v2 export fail-closed 和 import `SQLITE_FULL` 回滚、`d203437` 的显式 History snapshot 过期边界、`a44221b` 的 schema 迁移失败保护、`4adbdec` 的 History 导入回滚、`f319b2f` 的 export v1/v2 版本边界、`d9b5231` 的显式 opt-in History worker、`e64d83b` 的 bounded History archive storage foundation、`2cd5c84` 的 Storage export/recovery 边界、`06bff90` 的 Rune 响应式窗口修复、`201afcb` 的 LatestNews UI 对齐、`184377b` 的 hydration override limit、`47151be` 的 opt-in reading persistence worker、`3258faa` 的 query builder 单键边界、`2690333` 的显式 `ReadingPersistence` SQLite adapter、`58e04d5` 的 History archive workspace 和 `e253574` 的 export replacement reopen）。`8314cc8` 保留为 PR #1 的 R0 文档研究历史基线，不改变运行时代码。
- Rust 工具链：Rust `1.100.1`，host `aarch64-apple-darwin`

本记录覆盖 S2 的一百三十一个前置切片：前 89 个切片保持不变；本轮将未使用的 account/session 骨架移除，完成桌面显式 plain SQLite persistence 主线切换，并补充远端显式 opt-in、plain SQLite 磁盘故障组合验收、公开服务兼容性扩展审查、TS/Rust 差分扩展审计、恢复边界审计、URL authority 安全校验、selector-only latest partial/error 回归、generic partial error 回归、重复 URL 代表选择回归、undated source item 日期回退回归、unrelated source error fail-closed 回归、selector-only latest 只读审查、History errors 必需字段回归、NewsItem.extra object 回归和 known extra 字段边界回归；`b5921b7` 新增本地 7×3 selector cartesian regression，覆盖所有 column/type 组合、request-aware echo、partial/generic error 和错误 echo fail-closed。`aff6612` 保留 SessionOnly 默认路径、显式 `SIFTIVRA_STORAGE_PATH`、有界后台 IO、worker stop、generation fence、scope/query 隔离、错误可见和关闭重开；主线不接入 KeyProvider、Keychain、账户 UI 或 Lock/Unlock 控件。随后 `fafe2b5` 对齐 History archive 行字段映射的 `source_id` 校验边界，`86d99a4` 保留远端刷新前的来源筛选并在来源消失时回退到 `All sources`；`118f067` 要求显式来源出现在 SourceBatch 的 returned/omitted `filters.sourceIds` 中；`1313178` 验证相同 query 在不同 `base_url` 下的 History worker 缓存隔离；`04a1e41` 收紧来源和文章 URL 的 authority 安全边界；`29592d4` 补齐 selector-only latest partial/error 的 request-aware 回归；`ca9c044` 保留没有 `sourceId` 的 generic partial error 并继续拒绝错误的 `limit` echo；`3e44798` 对齐重复 URL 的 sourceId 优先代表选择并锁定输入顺序无关性；`981be67` 让缺少 `pubDate` 的 SourceBatch 条目回退 `source.updatedTime` 并保持输入顺序稳定；`e984e46` 优先使用合法 `extra.date` 并对无效值回退 `updatedTime`；`173c290` 拒绝响应范围外的 source-specific error；`59a3dd6` 补充 selector-only column/type latest 只读证据；`7478bd1` 锁定桌面 unrelated source error 的旧 Feed 保留；`54604ea` 要求 History response 的 errors 数组存在；`703be14` 要求 NewsItem.extra 为 JSON object；`696f684` 对齐 hover/date/info/diff/icon 的已知字段类型、范围和 UTF-16 边界，并保留未知字段。headless `960x640`、`1200x820` 和边界尺寸检查已通过；真实 Rune AX 已覆盖 Feed 文章选择、Save/Read/Hide、Hidden/Unhide、详情和合成外链。用户选择不要求手工改变尺寸，该项不属于当前验收。正式 account/login、Keychain 生命周期和本机加密不属于当前 S2 必需范围。

## 2026-12-22 软件优先增量

`docs/remote-source-selector-since-audit-2026-12-22.md` 补充真实 SourceBatch 的显式 source、column/type selector、since、latest 和 limit 同时出现的组合；该维度 HTTP200/request-aware PASS，S2 仍需完成其他软件维度。

`04a1e41` 在 contract 入口收紧 URL authority：来源 home、node homepage、文章主 URL 和 `mobileUrl` 继续只接受 HTTP(S)，并拒绝缺少主机、userinfo、非法端口、反斜杠和控制字符。`cargo test -p siftivra-contract --locked` 通过 `57/57`。

`29592d4` 在 API request-aware decoder 增加 selector-only `latest=true` 回归。测试验证 `partial=true`、omitted source、source-specific error 和 selector echo；错误 selector echo 返回带 request ID 的 `ContractViolation`。`cargo test -p siftivra-api --locked --test response_decode` 通过 `21/21`，完整 `cargo test -p siftivra-api --locked` 通过 `63/63`。

`652f5f3` 更新 `docs/acceptance-criteria.md`，将当前 S2 明确限定为软件层；平台/硬件检查保留未执行事实与风险，不阻塞软件开发。默认 `1920x1080`、最小 `960x640` 和响应式 headless tree 可作为当前桌面软件证据；用户不要求手工改变窗口尺寸，公开测试数据无 `eventId` 时不发送 event GET。该文档切片不改变 S2 状态，S2 仍未完成。

`ca9c044` 在 API request-aware decoder 增加 generic `partial` error 回归。`errors[]` 缺少 `sourceId` 时仍保留通用诊断；错误的 `limit` request echo 继续返回带 request ID 的 `ContractViolation`。API tests 计数更新为 `64/64`。该切片不改变硬件平台边界，S2 仍未完成；公开样本没有 `eventId` 时继续不发送 event GET。

`3e44798` 修复 core 的重复 URL 代表选择顺序。相同规范 URL、相同发布时间时按 `sourceId → item.id → title → url` 稳定选择代表，并在合并 `source_ids` 前比较，反转输入来源顺序仍得到相同代表。`cargo test -p siftivra-core --locked` 通过 `28` 个单元测试、`14` 个 feed 测试和 `1` 个代表选择回归，严格 Clippy 通过。该切片不改变硬件平台边界，S2 仍未完成。

`e984e46` 修复桌面 source item 日期映射。有效 `pubDate` 优先，其次使用可归一化的 `extra.date`，最后回退到 source `updatedTime`；无效 `extra.date` 不会污染排序时间。desktop tests 为 `99/99`，workspace 测试和严格 Clippy 通过。该切片不改变硬件平台边界，S2 仍未完成。

`173c290` 收紧 request-aware SourceBatch 错误范围。有 `sourceId` 的错误必须属于请求显式来源或响应 `filters.sourceIds`；没有 `sourceId` 的 generic error 继续保留。contract tests 为 `58/58`，API tests 为 `65/65`，严格 Clippy 通过。该切片不改变硬件平台边界，S2 仍未完成。

`59a3dd6` 记录 selector-only `latest=true, limit=1` 只读审查。`column=tech` 和 `type=realtime` 请求均通过 node/sources 发现、request-aware decoder、partial/error 和 echo 检查；column+type 首次 HTTP `503`，受控复核 HTTP `200`，没有形成稳定服务故障结论。请求无认证、无写入、正文未保存，event endpoint 因公开 `event_ids=0` 跳过。该报告不代表完整服务矩阵或 S2 完成。

`981be67` 统一 fixture 和 remote SourceBatch 的 source→FeedItem 映射。缺少 `pubDate` 时使用 source `updatedTime`，合法 undated item 保留在 Feed 中；回归验证反转输入顺序仍得到相同排序。desktop tests 为 `97/97`，workspace 测试、严格 Clippy 和桌面构建均通过。该切片不改变硬件平台边界，S2 仍未完成。

`e64d83b` 增加 bounded History archive storage foundation：schema v1 幂等迁移到 v2 并保留已有 cache/reading；`HistorySearchScopeInput` 经 `HistorySearchScope::new` 形成 scope identity，`HistorySearchSnapshot` 保存已验证 article-search payload 的有界 opaque bytes；`history_search_snapshot` 以 scope、query、source、since、limit 组合键隔离记录。export v2 包含 history snapshot，并显式兼容 v1 import；稳定排序、atomic replacement 和 reopen 回归覆盖旧数据保留及新行恢复。

`d9b5231` 在 `SIFTIVRA_STORAGE_PATH` 非空时接入显式 History archive 后台 worker。worker 只保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，按 scope、query、source、since、limit 隔离；默认无 opt-in 时仍保持 session-only，不打开 SQLite，也不在 UI 线程执行 IO；dynamic event pages 不持久化。desktop tests 达到 57 个；workspace/desktop fmt、测试和严格 Clippy 通过，所有 Rust 文件小于 600 行。retention/TTL、encryption、完整 export/import 迁移与恢复、真实故障和更广差分仍未完成，S2 仍未通过。

`f319b2f` 收紧 export 版本边界：legacy v1 缺失 `history_search_snapshots` 字段时兼容导入，显式包含该字段或 `null` 时 fail-closed；v2 始终输出该字段。schema v1→v2 migration 测试覆盖关闭重开、再次写入 history snapshot 和 `schema_version` 版本行幂等性。storage tests 达到 29 个；完整跨版本迁移、完整恢复、TTL/encryption 和真实主机故障仍未完成。

`4adbdec` 补充 `history_search_snapshot` 导入失败恢复回归：在 history 表写入阶段注入 SQLite abort 后，cache、reading_state 和 history_search_snapshot 的旧数据在当前连接和关闭重开后均保留，导入新行不存在。该确定性测试不等同真实磁盘写入中断、内核崩溃、完整恢复或跨版本迁移验收。storage tests 达到 30 个。
`a44221b` 修复 Storage::open 的迁移顺序：schema v1→v2 migration 在启用 WAL 前执行；冲突 legacy history 表导致迁移失败时，主文件字节、schema_version、cache/reading 旧行和 legacy 表保持，重复打开继续 fail-closed。该确定性回归不等同真实磁盘写入中断、内核崩溃或完整恢复验收。storage tests 达到 31 个。
`d203437` 增加显式按 scope 的 History snapshot 过期删除边界：调用方提供 cutoff，删除 `fetched_at_ms < cutoff`，相等时间保留，负 cutoff 拒绝；操作使用有界原子写事务，覆盖 scope 隔离和关闭重开。该切片不设置自动 TTL 或默认保留期限。storage tests 达到 32 个。

`6c11c85` 收紧 export v2 版本边界：缺少 `history_search_snapshots` 字段时 fail-closed，避免导入时静默清空已有 history 数据；新增 import 事务 `SQLITE_FULL` 回滚和关闭重开回归，验证旧 cache、reading_state、history_search_snapshot 保留且新记录未发布。storage tests 达到 34 个。该确定性回归不等同真实主机磁盘满、主机写入中断、内核崩溃、加密或完整 S2 验收。
`1500572` 补充 legacy v1 export 的关闭重开回归：导入后的 cache/reading 状态在重开后保留，并可重新导出为 version=2 且 `history_search_snapshots=[]`。storage tests 达到 35 个。该切片不改变协议版本，不等同完整跨版本迁移或完整恢复。

`32d262c` 增加 SourceBatch/SourceItems 响应的过滤窗口校验：响应 `since` 必须是正整数毫秒且不超过 `MAX_ARTICLE_MILLISECONDS`，每条 item 使用 `pubDate` 或 `extra.date` 归一化后不得早于 `since`，`limit` 必须在 1–100，合法空过滤结果仍可接受。该切片不改变请求构造，不完成请求 echo 或完整 envelope count 校验。
`5c73efa` 保留响应 `since` 的 canonical 正整数毫秒语义，并补充早期 canonical 毫秒、边界时间戳、缺少时间戳、limit=100/101 和字符串/日期/小数输入回归。contract tests 达到 33 个。request echo、SourceBatch/SourceItems 的完整 envelope count bounds 和更广泛 TS/Rust 差分仍未完成。

`4d2c318` 在 `32d262c`/`5c73efa` 的过滤窗口记录基础上增加 source envelope bounds：每源 `items`≤30，SourceItems `unfiltered_item_count`≤30，batch `unfiltered_item_count`≤3000，requested sources≤512，`source_ids`/`omitted_source_ids`/`columns`/`types` selector arrays 各≤100；`columns`、`types` 和 error `source_id` 按 UTF-16 units≤160，`errors`≤512，error `message` 按 UTF-16 units≤1024。contract tests 达到 35 个。unknown error code、缺失数组默认、request echo、selector scope、真实服务兼容性和更广泛 TS 差分仍未完成，S2 仍未通过。

`b722c37`（`fix(contract): require source response arrays`）移除 SourceItems/SourceBatch 必需 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 的 `serde(default)`；这些字段缺失时 fail-closed，`since`/`limit` 仍可缺失。新增 `required_fields_tests`，contract tests 达到 37 个。显式 `null` optional 字段语义、unknown error code、request echo、selector scope、真实服务兼容性和更广泛的 TS/Rust 差分仍未完成，S2 仍未通过。

`f554fa3`（`feat(api): validate source request echoes`）新增 `SourceItemsRequest`/`SourceBatchRequest` 和 request-aware `decode_source_items_for_request`/`decode_batch_for_request`。解码器先运行既有响应契约检查，再核验 expected source ID、`since`、`limit`、显式 source scope 和 selector echo；旧 `decode_source_items`/`decode_batch` 保留。contract tests 达到 39 个，API `response_decode` tests 达到 10 个。该切片未接入 SourceItems/SourceBatch HTTP request builder、LatestNews 或 desktop，未引入 dedicated error；显式 `null` optional 字段语义、unknown error code、完整 request echo/完整语义和真实服务兼容性仍未完成，S2 仍未通过。

`3808b2c` 新增只读 SourceItems/SourceBatch HTTP request builder：构造 GET/POST 请求，使用 LatestNews 的 `sources`、`column`、`type`、`limit`、`since`、`latest` 字段，复用 canonical `since`、percent encoding 和有界 selector/path/body。`clearCache` 有服务端副作用，项目只读边界不支持，且 SourceBatch 没有该字段；当时服务端会 clamp `limit>100` 而 builder 拒绝该值，后续 `74cfd81` 已对齐正数 limit 的 wire 和 echo 语义；builder 尚未接入 desktop 或真实服务，S2 仍未通过。

`1c18025` 将 SourceBatch request context 接入 desktop remote feed：`load_remote_items_for_source` 构造 `SourceBatchRequest`，使用 `build_source_batch_request` 发送请求，并用 `decode_batch_for_request` 校验 expected source context；选中的 source ID 现在同时决定请求和响应映射。desktop 本地 HTTP fixture 回显选中的 source，测试覆盖 `rust-blog` 请求和 `RemoteRefreshed` 完成状态。该切片未证明 LatestNews 真实服务兼容性或真实窗口 UI 验收。

`dad687d` 收紧 desktop remote Feed 的降级边界：request-aware SourceBatch 解码成功后，`meta.partial=true` 或非空 `errors` 会返回 `RemoteError`，沿用现有状态路径保留旧 Feed，并阻止不完整响应进入 `RemoteRefreshed`。新增 `apps/desktop/src/remote_feed_tests.rs`，覆盖 source-specific 和 generic error。desktop tests 达到 58 个；该历史切片只验证错误可见和旧 Feed 保留，transport cancel/fence、source ID builder bounds、`clearCache`、真实服务兼容性和更广泛 TS/Rust 差分仍未完成；正数 limit clamp 由后续 `74cfd81` 对齐。

2026-12-22 TS/Rust 差分审查报告：`c566a7d / docs/ts-rust-diff-audit-2026-12-22.md`；已对齐行为；event limit=30、严格 source/name、未知 extra 字段是有意差异。完整套件报告见 [`docs/ts-rust-full-suite-audit-2026-12-22.md`](ts-rust-full-suite-audit-2026-12-22.md)：固定 revision 的 `pnpm exec vitest -c vitest.config.ts run` 通过 `147` 个文件、`1288` 个测试；完整上游测试证据已补齐，S2 仍未整体完成。

2026-12-22 selector 有界矩阵只读审查：`31972df` 报告 [`docs/full-selector-matrix-audit-2026-12-22.md`](full-selector-matrix-audit-2026-12-22.md)，覆盖 3 个 column-only、3 个 type-only 和 1 个 column+type 请求；全部 HTTP `200`、request-aware decode PASS，`latest=true, limit=1`，并记录 `partial`、`error` 和 request echo。这是有界矩阵，完整 selector、显式 source/since 和故障注入仍未执行。

`b5921b7` 增加本地 7×3 selector cartesian regression，覆盖所有 column/type 组合、request-aware echo、partial/generic error 和错误 echo fail-closed；`cargo test -p siftivra-api --locked --test response_decode` 通过 `26/26`，API tests 达到 `69/69`。完整远端矩阵仍未完成，S2 仍未通过。

`0c9ca64` 的 [`docs/full-selector-remaining-columns-audit-2026-12-22.md`](full-selector-remaining-columns-audit-2026-12-22.md) 记录剩余 column-only 低频审查：`world`、`tech`、`focus` 通过 HTTP `200` 和 request-aware decode；`realtime` 首次和一次复核均为 HTTP `503`，没有 batch contract 或 echo 证据。

[`docs/realtime-selector-recheck-2026-12-22.md`](realtime-selector-recheck-2026-12-22.md) 进一步复核同一 `realtime` selector。node/sources 通过，服务目录存在 `realtime` column 但 enabled source 数量为 `0`；`column=realtime, latest=true, limit=1` 首次和复核均为 HTTP `503`，非 2xx 按状态拒绝，未解析 batch。该结果保留服务可用性证据缺口，不归因于客户端缺陷；请求无认证、无写入、无 event，S2 仍未通过。

[`docs/selector-combo-batch1-audit-2026-12-22.md`](selector-combo-batch1-audit-2026-12-22.md) 补充四个 column+type 组合，均为 HTTP `200` 且 request-aware decode PASS：`world+hottest` requested/resolved=`38/36`、returned/omitted=`36/2`、items/unfiltered=`36/796`、partial=`true`、errors=`16`、echo=`world`/`hottest`/`1`；`world+normal`=`12/12`、`12/0`、`12/292`、partial=`true`、errors=`9`、echo=`world`/`normal`/`1`；`world+realtime`=`20/20`、`20/0`、`19/405`、partial=`true`、errors=`16`、echo=`world`/`realtime`/`1`；`tech+hottest`=`39/37`、`37/2`、`34/750`、partial=`true`、errors=`31`、echo=`tech`/`hottest`/`1`。这些服务端诊断已保留，完整矩阵仍未完成，S2 仍未通过。

[`docs/selector-combo-batch2-audit-2026-12-22.md`](selector-combo-batch2-audit-2026-12-22.md) 补充四个 column+type 组合：`tech+normal` 为 HTTP `200`/PASS，requested/resolved=`18/18`、returned/omitted=`18/0`、items/unfiltered=`17/431`、partial=`true`、errors=`4`、echo=`tech`/`normal`/`1`；`tech+realtime`、`finance+hottest` 和 `finance+normal` 的首次及一次复核均为 HTTP `503`，未解析 batch，没有 requested/resolved、计数、partial/errors 或 echo 证据。该服务可用性缺口不归因于客户端缺陷，完整矩阵仍未完成，S2 仍未通过。

[`docs/selector-combo-batch3-audit-2026-12-22.md`](selector-combo-batch3-audit-2026-12-22.md) 补充四个 column+type 组合，均为 HTTP `200` 且 request-aware decode PASS：`finance+realtime` requested/resolved=`20/20`、returned/omitted=`20/0`、items/unfiltered=`17/357`、partial=`true`、errors=`6`、echo=`finance`/`realtime`/`1`；`focus+hottest`=`34/32`、`32/2`、`30/660`、partial=`true`、errors=`26`、echo=`focus`/`hottest`/`1`；`focus+normal`=`8/8`、`8/0`、`8/210`、partial=`true`、errors=`2`、echo=`focus`/`normal`/`1`；`focus+realtime`=`14/14`、`14/0`、`11/236`、partial=`true`、errors=`3`、echo=`focus`/`realtime`/`1`。这些服务端诊断已保留，完整矩阵仍未完成，S2 仍未通过。

[`docs/selector-combo-batch4-audit-2026-12-22.md`](selector-combo-batch4-audit-2026-12-22.md) 补充四个 column+type 组合：`realtime+hottest` 为 HTTP `200`/PASS，requested/resolved=`48/46`、returned/omitted=`46/2`、items/unfiltered=`43/924`、partial=`true`、errors=`25`、echo=`realtime`/`hottest`/`1`；`realtime+realtime` 首次 HTTP `503`，受控复核为 HTTP `200`/PASS，requested/resolved=`14/13`、returned/omitted=`13/1`、items/unfiltered=`13/275`、partial=`true`、errors=`14`、echo=`realtime`/`realtime`/`1`；`realtime+normal` 与 `hottest+hottest` 首次及一次复核均为 HTTP `503`，非 2xx 未解析 batch。受控复核成功按 PASS 记录，其他服务可用性缺口不归因于客户端缺陷，完整矩阵仍未完成，S2 仍未通过。

[`docs/selector-combo-batch5-audit-2026-12-22.md`](selector-combo-batch5-audit-2026-12-22.md) 补充四个 column+type 组合，均为 HTTP `200` 且 request-aware decode PASS：`hottest+normal` requested/resolved=`42/40`、returned/omitted=`40/2`、items/unfiltered=`40/899`、partial=`true`、errors=`21`、echo=`hottest`/`normal`/`1`；`hottest+realtime`=`48/45`、`45/3`、`43/928`、partial=`true`、errors=`44`、echo=`hottest`/`realtime`/`1`；`china+normal`=`33/31`、`31/2`、`29/660`、partial=`true`、errors=`25`、echo=`china`/`normal`/`1`；`china+realtime`=`35/33`、`33/2`、`31/683`、partial=`true`、errors=`27`、echo=`china`/`realtime`/`1`。此前 503 行已在后续低频窗口恢复；完整 31/31 selector-only 矩阵的最终通过状态见最后两行复核报告。
[`docs/selector-failed-rows-final-recheck-2026-12-22.md`](selector-failed-rows-final-recheck-2026-12-22.md) 记录最终失败行复核；后续 [`docs/selector-remaining-503-recheck-2026-12-22.md`](selector-remaining-503-recheck-2026-12-22.md) 和 [`docs/selector-last-two-recheck-2026-12-22.md`](selector-last-two-recheck-2026-12-22.md) 已将 503 行复核为成功响应。当前 7/7 column-only、3/3 type-only、21/21 column+type、31/31 selector-only 均有成功 batch contract 和 selector echo 证据；selector-only 远端硬门槛已通过，S2 仍需完成其他软件维度。

## 已完成切片

| 提交 | 范围 | 结果 |
| --- | --- | --- |
| `736b193` | 拆分 `siftivra-contract`。根文件只保留模块声明和 `pub use`；wire DTO 放入 `types.rs`，验证逻辑放入 `validation.rs`，测试放入 `tests.rs`。 | crate-root 公开导入保持兼容。文件行数为 `lib.rs` 13、`types.rs` 221、`validation.rs` 240、`tests.rs` 297；11 个 contract tests 通过。 |
| `9588d18` | 新增 `siftivra-core::cache`。`CacheScope` 按 node、API scope、account/profile 和 query fingerprint 隔离；`CachePolicy` 使用 fresh 7 天、reload 30 分钟、未来时间容忍 60 秒；`CacheStore` 只接受完整或合法空结果替换，partial/failure 保留旧值。 | 覆盖 Fresh/Stale/Invalid、负时间、整数溢出、scope lookup/remove 和旧值保留。新增 6 个 cache tests。 |
| `e302e86` | 新增 `siftivra-core::reading`。`ReadingScope` 按 node/account/profile 隔离，`ArticleKey` 在入口验证；状态包括 `Unread`、`Read`、`Saved` 和 `Hidden`；提供稳定排序的纯数据导出。 | 覆盖状态转移、重复更新、非法 key/scope、scope 隔离、导出顺序和清理隔离。新增 5 个 reading tests。明确不写 SQLite、不执行 IO、不提供跨进程持久化。 |
| `fcb3140` | 新增 `siftivra-contract::history`。加入文章搜索和注册事件分页 request/response DTO 及验证器。 | 搜索验证 UTF-16 query 长度、request echo、limit、source/since、Unavailable 模式、来源和 URL；事件验证身份、candidate ID、固定 `limit=30`、cursor 前进、行数、重复来源和混合错误边界。新增 4 个 history tests，contract tests 共 15 个。 |
| `d9ba6d7` | 拆分 `siftivra-api`。根文件只保留模块声明和 `pub use`；协议/解码、错误边界、fixture transport 和 native transport 分别放入 `protocol.rs`、`errors.rs`、`fixture.rs` 和 `native.rs`。 | crate-root 公开导入保持兼容。最终文件行数为 `lib.rs` 21、`protocol.rs` 314、`errors.rs` 198、`fixture.rs` 220、`native.rs` 221；API 基础 tests 通过。 |
| `efad646` | 新增 `siftivra-storage` SQLite/WAL 基础层，使用 `rusqlite` 0.44 bundled。`Storage::open` 设置 WAL、foreign keys、busy timeout 和 FULL synchronous，并执行幂等 schema version 1 migration。加入 `schema_version`、scope 完整的 `cache_snapshot`、`reading_state` 表，以及 cache/reading 读写和清理方法。 | 4 个基础 storage tests 通过；后续 export/import 切片使 storage tests 共 8 个。最终 `lib.rs` 537 行，`export.rs` 331 行，所有 Rust 文件小于 600 行。 |
| `1723d83` | 在 API 层增加 `decode_article_search`、`decode_article_event`、`ARTICLE_SEARCH_PATH` 和 `EVENTS_PATH`。统一复用 HTTP 状态、空响应、25 MiB 限制、JSON 和历史契约验证边界。 | 新增 5 个 API history decode tests，API tests 共 25 个；覆盖成功、合法空、非 2xx、空响应、非法 JSON、游标和契约错误。 |
| `6404cb8` | 为 `siftivra-storage` 增加版本化 JSON export/import。导出按 scope 和 key 稳定排序；导入先验证版本、scope、状态、时间、重复键和 payload 大小，再用一个 SQLite 事务替换 cache/reading 表。 | 新增 4 个 storage export/import tests；storage tests 共 8 个，覆盖 round-trip、非法版本/字段、重复记录、超大输入、旧数据保留和原子导入。 |
| `400a968` | 增加 API history request builders。文章搜索和事件分页只构造 HTTP GET，校验请求 ID、HTTP(S) 基础 URL、查询、来源、`since`、事件 ID 和 cursor，并对 query/path 参数执行 percent encoding；请求不包含 body，也不执行网络。 | 新增 5 个 API history request tests；API tests 共 30 个。 |
| `9584d60` | 增加只读 `HistoryClient<T>` 编排。客户端复用 request builders，通过注入的 `HttpTransport` 发送 GET，再进入统一 history decode/contract boundary；不实现重试、调度或写操作，错误显示文本不包含 URL、请求体、响应体或调用方输入。 | 新增 6 个 API history client tests；API tests 共 36 个。覆盖 request ID、GET/无 body、固定事件页大小、fixture transport、decode/contract error 和非法基础 URL。 |
| `53e91b8` | 增加 SQLite 存储恢复回归覆盖。验证失败写事务关闭并重开后没有部分 `reading_state`，导入后关闭并重开仍保持 cache、reading 和稳定 export，非法状态或超大导入失败时保留旧 cache。 | `siftivra-storage` tests 共 9 个；覆盖受控事务回滚、导入重开和旧数据保留。该切片不等同于崩溃注入、磁盘满或生产恢复验收。 |
| `fca831d` | 为 `HistoryClient<UreqTransport>` 增加 loopback 本地 HTTP 集成测试。抽取有界的单请求 `HttpFixture`，记录请求并限制读取大小与超时；覆盖文章搜索 GET、事件 cursor GET 和 503 非 2xx 错误隐私边界，并复用原 `ureq_transport` 测试。 | 新增 3 个 API native history tests；API tests 共 39 个。该切片只证明确定性本地 HTTP adapter 行为，不证明 LatestNews 真实服务兼容或 native desktop UI 证据。 |
| `2e9e8d1` | 增加显式 opt-in 的桌面 `history` scene。场景要求 `SIFTIVRA_REMOTE_BASE_URL`，可由 `SIFTIVRA_HISTORY_QUERY` 提供查询；显式场景缺少查询时使用 `rust`，空查询拒绝。后台通过 `HistoryClient<UreqTransport>` 执行只读搜索，复用统一 decode、`RefreshGate`、`Waker`/`poll` 和旧结果 fencing，再把验证后的条目映射到现有 `FeedItem`。默认启动、fixture scene 和既有 remote feed scene 保持离线行为。 | 新增 5 个桌面 history tests，desktop tests 共 32 个；覆盖默认无任务、缺少 base/空查询、成功状态、loopback loader 映射和旧历史结果不能覆盖新结果。真实 history headless 联调和原生窗口部分验收证据见下文；原生完成态和系统交互仍未验收。 |
| `4aa6c54` | 增加 wire-level 合法空事件页回归。验证事件页在 `items=[]`、`itemCount=0`、`limit=30` 时仍可接受严格前进的 `nextCursor`。 | 新增 1 个 contract history test；contract tests 共 16 个。补足空可见页可以推进分页游标的契约证据，不声称固定历史快照。 |
| `d90e15f` | 将 storage 单元测试拆到 `src/tests.rs`，保持 `lib.rs` 和测试文件均小于 600 行；增加隔离临时 SQLite 子进程的受控异常退出重开测试。子进程在未提交 cache/reading 事务中调用 `exit(101)`，父进程重开后确认已提交 baseline 不变且新 reading 行不存在。 | storage tests 共 11 个。该测试证明受控异常退出后的 WAL 重开边界，不等同于内核崩溃、磁盘满、写入中断或完整生产恢复验收。 |
| `ff735a5` | 修复 Rune scene 启动时序导致的 worker 唤醒缺口。`App::try_into_parts` 先应用 scene，再运行 `setup`；worker 可能在安装 Waker 前捕获空值，原生静止窗口收到响应后不能继续 `poll`。现在 `State.remote_waker` 使用共享 `Arc<Mutex<Option<Waker>>>`，Feed、Sources 和 History worker 在完成时读取最新 Waker，`set_waker` 安装后对已有请求立即唤醒。 | 新增 `scene_started_worker_wakes_after_setup_installs_waker` 回归测试；desktop tests 共 33 个。修复后的真实 native history 完成态和条目渲染证据见下文；系统键盘和外链本次未验证。 |
| `9c17883` | 确认仓库没有真实旧版 export 格式或迁移基线，因此不定义虚构的版本迁移协议；为 export envelope、cache 记录和 reading 记录增加 `serde(deny_unknown_fields)`，让未知字段在版本 1 边界明确失败。 | 新增未知 envelope/record 字段拒绝测试；失败返回 `ExportDecode`，已有 cache 保持不变。该切片强化当前版本边界，不等同跨版本迁移。 |
| `755c955` | 增加存储打开故障边界测试。目录路径打开失败且目录保持不变；损坏 SQLite 文件打开失败且原始字节保持不变。 | storage tests 共 14 个；未加入跨平台不稳定的只读权限测试。该切片不等同磁盘满、写入中断或内核崩溃恢复。 |
| `48fff7f` | 增加导入事务原子恢复回归。测试专用 SQLite trigger 在 reading 写入阶段注入 SQL abort，确认 cache、reading 旧数据在当前连接和关闭重开后均保持不变。 | storage tests 共 15 个；未改变生产接口，也不伪造磁盘满或内核崩溃证据。 |
| `b03d3e1` | 增加独立 `history_projection`。严格 history page decoder 保持不变；显式调用的 row projection 会丢弃损坏行、保留合法兄弟、去重 sourceIds，并省略损坏 optional mobileUrl/pubDate/publishedAt/eventId/score。 | contract tests 共 19 个；新增 3 个 projection tests。该 API 是降级投影边界，不等同严格页验证通过。 |
| `982c86e` | 对齐 history wire 的明确安全边界：source ID 首字符必须为 ASCII 字母或数字；HTTP(S) URL 必须包含安全 authority、拒绝 userinfo、坏端口和缺失主机。另以回归向量记录 TS 的空 errors/time 边界与 Rust 现有宽松兼容差异。 | contract tests 共 21 个，API tests 仍为 39 个。没有声称 errors 空 tuple 或 articleMilliseconds 时间边界已经完全对齐。 |
| `4260500` | 将 `siftivra-contract` history tests 拆到独立 `history_tests.rs`，避免 `history.rs` 超过 600 行；通过 `#[path = "history_tests.rs"] mod tests` 保持公共 API 和测试行为不变。 | `history.rs` 404 行、`history_tests.rs` 300 行；contract tests 共 21 个，API tests 共 39 个。 |
| `df74e9d` | 按固定 TS archive 规则收紧 `generatedAt`、`registeredAt` 为安全整数毫秒 `1..=8_640_000_000_000_000`，并要求 search/event `errors` 为空数组；新增 `InvalidHistoryErrors` 与边界测试。`since` 行为保持不变。 | contract tests 共 24 个；`history.rs` 418 行、`history_tests.rs` 248 行、`history_timestamp_tests.rs` 175 行。 |
| `000ec28` | 增加共享 `normalize_history_since`，按 LatestNews `articleTimestamp` 规则将数字、数字字符串、日期和显式时区字符串归一化为 UTC 毫秒；request builder 使用归一化值构造 `since`，response validator 比较归一化后的 echo。`siftivra-contract` 直接依赖 `time 0.3.55`，根工作区 lockfile 同步更新。 | 新增 `history_since` 归一化测试和 API/contract echo 回归；当前 contract tests 共 28 个、API tests 共 40 个。 |
| `8ab282a` | 按 Node `Date.parse` 实际边界收紧 `since` 字符串：`T/t` 形式只接受 `Z`、`+HH:MM` 或 `+HHMM`，无 `T` 的 `GMT`/`UTC` 与紧凑时区继续支持，空格加 `+HH:MM`、无时区和不完整数字拒绝；同步 `apps/desktop/Cargo.lock` 的 `time 0.3.55` 依赖。 | 增加边界回归向量；`cargo fmt`、workspace/desktop tests、strict Clippy 均通过，所有相关 Rust 文件小于 600 行。 |
| `731f0ed` | 增加两个独立 SQLite `Storage::open` 连接的真实临时文件回归。验证已提交 cache/reading 在另一连接可见、scope 隔离、partial 不覆盖完整 cache，删除 cache 不删除 reading state 或其他 scope。 | storage tests 增至 16 个；targeted fmt、测试和严格 Clippy 通过。该切片证明跨连接可见性，不等同跨进程崩溃恢复或完整清理策略。 |
| `b3cef26` | 对齐 LatestNews article search 的 `source` 长度边界：搜索请求最大 128 个字符；Rust 保留既有 source ID 首字符 ASCII 字母/数字的安全边界，archive item `sourceIds` 的 160 字符边界保持不变。 | contract tests 增至 29 个，API tests 为 41 个；覆盖 128/129 字符和 `.rss` 拒绝向量，workspace/desktop 验证通过。 |
| `739a446` | 增加独立进程提交可见性回归。子进程在真实临时 SQLite 文件中提交 cache 和 reading state，父进程随后读取并确认另一 scope 保持不变；父进程删除 cache 后 reading state 和其他 scope 仍保留。 | storage tests 增至 18 个；该切片证明已提交跨进程可见性与仅缓存清理，不等同完整跨进程恢复或崩溃恢复。 |
| `47f1e64` | 增加 bounded SQLite `SQLITE_FULL` 写满模拟。测试在临时数据库设置 `PRAGMA max_page_count`，触发受控写入失败，并检查当前连接与关闭重开后的旧 cache/reading 保留以及失败 scope 没有发布。 | storage tests 增至 19 个；这是 SQLite 写满模拟，不等同真实主机磁盘满、写入中断或内核崩溃。 |
| `d23564d` | 对齐搜索 `source` 的空白行为：request builder trim 首尾空白后构造 URL，contract validator 使用 trim 后值校验 response echo；空白值、内部空格和不安全首字符拒绝。 | contract tests 增至 30 个，API tests 保持 41 个；覆盖 trim、echo、空白和内部空格向量，workspace/desktop 验证通过。 |
| `9869a81` | 增加独立 LatestNews 参考 UI 原型。原型使用 Vite/React，包含 Feed、历史档案、阅读列表、scope/source/category/time/query 筛选、文章详情、已读/收藏/隐藏、刷新加载、错误和空结果状态、主题切换、方向键选择及窄窗口布局。 | `npm run build` 通过，`npm run test:sites` 的 4 个检查通过。真实 Chrome 窗口检查了 Feed 工作台、左侧导航、顶部搜索、筛选、文章列表、详情栏、来源和分类统计。原型使用合成数据，不连接 LatestNews 服务。 |
| `79c2cb0` | 将 LatestNews 参考结构映射到 Rune Feed 桌面窗口。增加左侧工作区、Feed active 状态、历史档案和阅读列表规划入口、Feed 工具栏、状态/搜索/remote opt-in 控件、右侧文章详情、安全打开文章按钮和来源分布摘要。保留现有 virtual rows、scroll anchor、键盘选择、外链和旧响应 fencing。 | desktop tests 增至 34 个，workspace/desktop fmt、测试和严格 Clippy 通过。真实 Rune 窗口检查了 Feed、左侧工作区、工具栏、虚拟列表、Down 选中后的详情栏和来源摘要。历史档案和阅读列表入口保持规划状态。 |
| `708844a` | 对齐固定 LatestNews revision 的 article search 请求参数。LatestNews 使用 `source`，Siftivra request builder 已修正原 `sourceId` 错误，并同步 fixture/native 请求 URL 断言。 | API tests 保持 41 个；当前 contract 30、storage 19、desktop 34。请求 URL 断言锁定 `source` 参数名称，workspace/desktop 验证计数保持不变。 |
| `90b0f3e` | 为 SQLite `Storage::open` 增加 schema version fail-closed 边界。在连接配置可能改变数据库前检查已声明的 `schema_version`；不支持的版本返回 `UnsupportedSchemaVersion`，不执行当前表假设下的迁移。 | 新增不支持 schema version 且数据库字节保持不变的回归；storage tests 增至 20 个，storage fmt、测试和严格 Clippy 通过。该切片不实现真实版本迁移。 |
| `0b77736` | 对齐固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的 `articleTimestamp` 日期输入：支持带空格的 `+HH:MM` 时区、`T` 形式的 `UTC/GMT`、RFC/RSS 日期、可选 weekday、两位年份和 `+HHMM` 偏移；同时拒绝无效日期、无效时间和超范围偏移。 | `siftivra-contract` tests 增至 31 个，API tests 保持 41 个；contract/API targeted fmt、测试和严格 Clippy 通过。未修改 LatestNews 或复制上游测试源码。 |
| `1f04f41` | 对齐固定 LatestNews revision 的 article search `source` 长度边界。LatestNews Zod `.max(128)` 按 UTF-16 code units 计数；Rust request builder 和 contract validator 改用 `encode_utf16().count()`，拒绝 `a` 加 64 个 astral 字符的 129 UTF-16 units 输入。 | API tests 保持 41 个，contract tests 保持 31 个；新增 API/contract 回归并通过 targeted fmt、测试和严格 Clippy。 |
| `8c2e97e` | 为 SQLite 写事务增加确定性 operation interruption 回归。启用 rusqlite `hooks`，使用 progress handler 中断大批量 INSERT，验证事务回滚、baseline cache/reading 保留、关闭重开后无部分记录。 | storage tests 增至 21 个；该证据只覆盖 SQLite operation interruption rollback/reopen，不代表主机磁盘写入中断、内核崩溃或磁盘损坏恢复。 |
| `3cff319` | 细化 SQLite interruption 测试的长 SQL、阈值常量和事务回滚责任注释，保持同一确定性故障边界。 | storage 21 个测试顺序通过，未改变生产接口。 |
| `8fac00d` | 将 Rune Reading list 规划入口推进为 session-only ReadingList/Hidden 工作区。Feed 行提供 Save、Read、Hide/Unhide，工作区过滤复用 `ReadingStore`；SQLite 持久化、跨进程恢复和 export 集成保留为后续边界。 | desktop tests 增至 36 个，workspace/desktop fmt、测试和严格 Clippy 通过；真实 Rune 窗口可见工作区和控件。AX/系统交互不可用，交互行为未记为通过。 |
| `e253574` | 增加 export replacement reopen 回归。导出替换后关闭并重新打开 SQLite，验证 cache/reading 的新快照完整保留，旧记录没有残留。 | storage tests 增至 22 个；通过 targeted fmt、storage tests 和严格 Clippy。该切片不实现跨版本迁移或完整恢复。 |
| `58e04d5` | 增加显式 History archive workspace。入口要求显式 `SIFTIVRA_REMOTE_BASE_URL` 和非空 query，空输入在发起网络请求前拒绝；workspace 切换会取消旧请求，旧结果不能覆盖新 query，复用 HistoryClient 和旧结果 fencing。 | desktop tests 增至 39 个；workspace/desktop fmt、测试和严格 Clippy 通过。History archive 的真实 AX/系统交互仍未验收。 |
| `2690333` | 增加公开 `ReadingPersistence` SQLite adapter。调用方显式提供数据库路径和 `StorageScope`；adapter 提供 reading status/set 与 versioned export/import。默认 Rune `State` 仍使用 session-only `ReadingStore`，不在启动或 UI 线程打开 SQLite。 | 新增 3 个 desktop adapter recovery tests；desktop tests 增至 42 个，覆盖 status 重开、import replacement 重开和结构化非法 key 错误。该切片不等同默认应用已完成持久化。 |
| `3258faa` | 锁定 article search request builder 的单值 query 边界。结构化 builder 对 `q`、`limit`、`source`、`since` 各生成一次；固定 LatestNews 服务端对重复 `q` 返回 400 的原始 query 解析行为不由客户端模拟。 | API tests 增至 42 个；新增 query key 顺序和每个键恰好一次的回归，API fmt、测试和严格 Clippy 通过。 |
| `47151be` | 增加显式 `SIFTIVRA_STORAGE_PATH` reading persistence worker。worker 在后台打开 SQLite，使用容量 32 的有界写入队列，hydration 最多读取 100000 条记录；Ready 前的用户状态使用最多 256 个覆盖项保护，队列满和存储错误显示在 UI 状态。未设置环境变量时默认 State 不启动 worker、不打开数据库。 | 新增 worker hydration、后台写入、打开错误和 Ready 前覆盖回归；desktop tests 增至 46 个，workspace/desktop fmt、测试和严格 Clippy 通过。该切片不实现跨版本迁移或主机故障恢复。 |
| `184377b` | 增加 hydration override limit 回归。验证 Ready 前最多 256 个用户状态覆盖项，超出上限时拒绝新状态且不改变 session store。 | desktop tests 增至 47 个；fmt、desktop tests 和严格 Clippy 通过。该切片不改变默认 session-only 和 opt-in worker 边界。 |
| `201afcb` | 按 LatestNews 参考原型调整 Rune Feed。将品牌侧栏、工作区导航、顶部标题/来源搜索、hero 状态区、来源选择、详情元数据、reading state 和 source summary 拆分到 `ui_layout.rs` 与 `ui_components.rs`；文章行只负责本地选择，外链仅由详情按钮或键盘 Enter 触发，并增加 source ID 搜索回归。 | desktop tests 增至 48 个；workspace/desktop fmt、测试和严格 Clippy 通过。真实 Rune 窗口确认品牌侧栏、hero、详情和摘要可见，Down 选择后详情栏显示来源、标题、发布时间、文章 ID、状态和安全打开按钮。未执行外链打开和完整 AX/点击交互。 |
| `06bff90` | 修复 Rune 小窗口布局。AppSpec 设置 `1200x820` 最小内容尺寸和 `1280x860` 初始尺寸；根布局预留 44pt 标题栏安全区，sidebar 固定最小宽度 220；`Cx::window_width/height` 在窄宽度下将 Feed 与详情改为纵向滚动、缩窄搜索框并纵排 Scope/Filters，在矮窗口下滚动侧栏；新增 `window_tests.rs`。 | desktop tests 增至 49 个；workspace/desktop fmt、测试和严格 Clippy 通过。`--chrome --tree` 在 `1200x820`、`960x640`、`720x480` 均无交通灯重叠且 tree warnings 为空。真实 Rune 窗口内容尺寸为 `1280x860`，交通灯与品牌/搜索分离；AX 不可用，未执行原生拖动缩放到最小值。 |
| `2cd5c84` | 强化 Storage export/recovery 边界。导出查询限制为 `MAX_EXPORT_RECORDS + 1`，导出 envelope 在序列化前复用完整 `validate_envelope`，导出和导入共用 `MAX_EXPORT_BYTES`；非法已存 reading status 在导出时返回 `ExportInvalid`，超过记录上限返回 `ExportTooLarge`。 | 该历史切片当时 storage tests 增至 24 个；workspace/storage fmt、测试和严格 Clippy 通过。当前计数已由后续 `e64d83b` 更新为 28 个。该切片强化恢复边界，不实现版本迁移、History archive 持久化、加密或主机故障恢复。 |
| `e64d83b` | 建立 bounded History archive storage foundation。schema v1 幂等迁移到 v2 并保留已有 cache/reading；`HistorySearchScopeInput` 经 `HistorySearchScope::new` 校验为 scope identity，`HistorySearchSnapshot` 保存已验证 article-search payload 的有界 opaque bytes；新增 `history_search_snapshot` 表和有界 `put/get/remove` API，scope、query、source、since、limit 组成记录身份。 | storage tests 增至 28 个；export v2 包含 history snapshot，并显式兼容 v1 import。稳定排序、atomic replacement 和 reopen 回归覆盖旧 cache/reading 保留与 history rows 恢复。在 `e64d83b` 时该基础层尚未接入 desktop worker/UI，也不持久化 dynamic event pages；retention/TTL、encryption 和完整 recovery 仍未完成。 |
| `d9b5231` | 接入显式 `SIFTIVRA_STORAGE_PATH` History archive 后台 worker。只保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，并按 scope、query、source、since、limit 隔离；无 opt-in 时保持 session-only，不在 UI 线程执行 IO；dynamic event pages 不持久化。 | desktop tests 增至 57 个；workspace/desktop fmt、测试和严格 Clippy 通过，所有 Rust 文件小于 600 行。retention/TTL、encryption、完整 export/import 迁移与恢复、真实故障和更广差分仍未完成。 |
| `f319b2f` | 收紧 export v1/v2 版本边界：legacy v1 缺失 `history_search_snapshots` 字段时兼容导入，显式包含该字段或 `null` 时 fail-closed；v2 始终输出该字段。扩展 schema v1→v2 migration 回归，覆盖关闭重开、再次写入 history snapshot 和 `schema_version` 版本行幂等性。 | storage tests 增至 29 个；workspace/storage fmt、测试和严格 Clippy 通过。该切片不等同完整跨版本迁移、完整恢复、TTL/encryption 或真实主机故障验收。 |
| `4adbdec` | 补充 `history_search_snapshot` 导入失败恢复回归。在 history 表写入阶段注入 SQLite abort，验证 cache、reading_state 和 history_search_snapshot 三类旧数据在当前连接和关闭重开后均保留，导入新行不存在。 | storage tests 增至 30 个；workspace/storage fmt、测试和严格 Clippy 通过。该确定性回归不等同真实磁盘写入中断、内核崩溃、完整恢复或跨版本迁移验收。 |
| `a44221b` | 修复 `Storage::open` 的迁移顺序。schema v1→v2 migration 在启用 WAL 前执行；冲突 legacy `history_search_snapshot` 表导致迁移失败时，主文件字节、`schema_version`、cache/reading 旧行和 legacy 表保持，重复打开继续 fail-closed。 | storage tests 增至 31 个；workspace/storage fmt、测试和严格 Clippy 通过。该确定性回归不等同真实磁盘写入中断、内核崩溃或完整恢复验收。 |
| `d203437` | 增加显式按单个 scope 的 `Storage::expire_history_search_snapshot` 过期删除边界，由调用方提供 cutoff；严格删除 `fetched_at_ms < cutoff`，相等时间保留，负 cutoff 拒绝；操作使用有界原子删除并覆盖 scope 隔离和关闭重开。 | storage tests 增至 32 个；workspace/storage fmt、测试和严格 Clippy 通过。该切片不设置自动 TTL 或默认保留期限，也不等同完整 retention policy、encryption、完整恢复或真实故障验收。 |
| `6c11c85` | 收紧 export v2：缺少 `history_search_snapshots` 时 fail-closed；新增 import 事务 `SQLITE_FULL` 回滚和关闭重开回归，验证 cache、reading_state、history_search_snapshot 旧数据保留且新记录不存在。 | storage tests 增至 34 个；workspace、desktop、storage fmt、测试和严格 Clippy 通过。该切片不等同真实主机磁盘故障、写入中断、内核崩溃、加密或完整 S2 验收。 |
| `1500572` | 补充 legacy v1 export 的关闭重开回归：导入后的 cache/reading 状态保留，重新导出为 version=2 且 `history_search_snapshots=[]`。 | storage tests 增至 35 个；storage fmt、测试和严格 Clippy 通过。该切片不等同完整跨版本迁移或完整恢复。 |
| `32d262c` | 增加 SourceBatch/SourceItems 响应的过滤窗口校验。响应 `since` 为正整数毫秒且不超过 `MAX_ARTICLE_MILLISECONDS`；每条 item 使用 `pubDate` 或 `extra.date` 归一化后不得早于 `since`；`limit` 限制为 1–100，合法空过滤结果可接受。 | contract tests 保持 33 个；workspace/desktop fmt、测试和严格 Clippy 通过。该切片不完成请求 echo、完整 envelope count bounds 或更广泛差分。 |
| `5c73efa` | 保留 canonical source timestamp 语义，补充早期毫秒、相等时间、缺少时间戳、limit 上下界和非 canonical since 输入回归。 | contract tests 增至 33 个；contract/API、workspace/desktop 测试和严格 Clippy 通过。request echo 和完整 SourceBatch/SourceItems envelope 校验仍未完成。 |
| `4d2c318` | 强化 SourceBatch/SourceItems source envelope bounds。每源 `items`≤30，SourceItems `unfiltered_item_count`≤30，batch `unfiltered_item_count`≤3000，requested sources≤512，`source_ids`/`omitted_source_ids`/`columns`/`types` selector arrays 各≤100；`columns`、`types` 和 error `source_id` 按 UTF-16 units≤160，`errors`≤512，error `message` 按 UTF-16 units≤1024。 | contract tests 增至 35 个。unknown error code、显式 `null` optional 字段语义、request echo、selector scope、真实服务兼容性和更广泛 TS 差分仍未完成；必需字段缺失行为由后续 `b722c37` 收紧，S2 仍未通过。 |
| `b722c37` | 收紧 SourceItems/SourceBatch 必需响应字段。移除 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 的 `serde(default)`；这些字段缺失时 fail-closed，`since`/`limit` 仍可缺失。 | 新增 `required_fields_tests`，contract tests 增至 37 个。显式 `null` optional 字段语义、unknown error code、request echo、selector scope、真实服务兼容性和更广泛 TS/Rust 差分仍未完成，S2 仍未通过。 |
| `f554fa3` | 新增 `SourceItemsRequest`/`SourceBatchRequest` 和 request-aware `decode_source_items_for_request`/`decode_batch_for_request`；在保留旧 decoder 的前提下，检查 expected source ID、`since`、`limit`、显式 source scope 和 selector echo。 | contract tests 增至 39 个，API `response_decode` tests 达到 10 个。该切片未接入 HTTP request builder、LatestNews 或 desktop，未引入 dedicated error；显式 `null` optional 字段语义、unknown error code、完整 request echo/完整语义和真实服务兼容性仍未完成，S2 仍未通过。 |
| `3808b2c` | 新增 SourceItems/SourceBatch 只读 HTTP request builder，构造 GET/POST、LatestNews wire keys、canonical `since`、`latest` 和有界 selector/path/body。`clearCache` 有服务端副作用，项目只读边界不支持，且 SourceBatch 没有该字段；服务端会 clamp `limit>100`，builder 拒绝该值。 | contract tests 保持 39 个；API source request tests 增至 6 个、`response_decode` 保持 10 个；workspace/desktop fmt、测试和严格 Clippy 通过。builder 尚未接入 desktop/真实服务，S2 仍未通过。 |
| `1c18025` | 将 `SourceBatchRequest`、`build_source_batch_request` 和 `decode_batch_for_request` 接入 desktop remote feed；选中的 source ID 进入请求上下文，并用于校验响应和映射 FeedItem；移除手写 JSON body。 | desktop fixture 测试覆盖选中 `rust-blog` 请求、请求完成状态和 source 映射；该切片未证明 LatestNews 真实服务兼容性、真实窗口 UI 或完整 S2 验收。 |
| `dad687d` | 收紧 desktop remote Feed 的 partial/error 边界。request-aware decode 后拒绝 `meta.partial=true` 或非空 batch `errors`，复用 `RemoteError` 路径保留旧 Feed；新增 `remote_feed_tests.rs` 覆盖 source-specific 和 generic error。 | desktop tests 达到 58 个；验证不完整响应不会替换旧 Feed。该切片不提供完整 partial/degraded 状态传播，也不证明 transport cancel/fence、真实服务兼容性或完整 S2 验收。 |
| `cba04e5` | 对齐 SourceItems/SourceBatch source builder 边界：source ID、`column`、`type` selector 均按 UTF-16 units 限制为 `160`；增加 `160/161` 和 astral 字符边界测试。 | API tests 增至 51 个；contract tests 保持 39 个，storage/desktop 计数不变。 |
| `3810c66` | 为 desktop remote Feed、source discovery 和 History refresh 接入 transport cancel/fence；新增 3 个回归测试，覆盖旧请求取消、workspace 切换取消和显式取消后的旧结果丢弃。 | desktop tests 增至 61 个。`cancel/fence` 不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，但旧结果不会写回；该切片不等同真实服务兼容性或完整 S2 验收。 |
| `fff0b3e` | 新增 `RemoteFeedResult::{Complete,Degraded}`。`partial`/`errors` 响应进入显式 `RemoteDegraded`，`RemoteDegradedState` 保留 partial items、errors 和 omitted source IDs 诊断，旧 Feed 不替换；完整响应进入 `RemoteRefreshed`，非 partial 错误仍进入 `RemoteError`。 | `remote_feed_tests.rs` 共 6 个回归测试，desktop tests 增至 65 个；公开 `load_remote_items` 签名和旧错误边界保持。`cancel/fence` 不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，但旧结果不会写回。 |
| `1289681` | 收紧 SourceItems/SourceBatch response decoder：显式 `null` 的 `since`/`limit` fail-closed，缺失 optional 字段继续兼容。 | 新增显式 `null` 与缺失字段的 contract/API 回归测试；contract tests 增至 43 个，API tests 增至 55 个。 |
| `74cfd81` | 对齐 SourceItems/SourceBatch 的 LatestNews `limit` 语义。`effective_limit` 保留调用方的 raw `limit`；正数大于 `100` 在 wire 请求和 request-aware response echo 中使用 `100`，`0` 与 malformed limit fail-closed。 | builder 使用 `effective_limit` 构造 URL/body，request-aware decoder 使用相同值校验 response echo；API tests 增至 58 个，contract tests 增至 44 个。`clearCache`、unknown error code、完整真实服务兼容性和完整恢复边界仍未完成，S2 仍未通过。 |
| `96fe1c2` | 对齐固定 LatestNews revision 的无秒时间输入。带时区的 `HH:MM` 时间（含时区前可选空格）补齐隐式 `:00` 后归一化为 UTC 毫秒；无时区、无秒小数和畸形输入继续拒绝。 | contract tests 增至 45 个，覆盖 4 个正向向量和 3 个拒绝/防回归向量。 |
| `cae460b` | 为 Storage export 增加 `ExportSizeTracker`/`JsonSizeCounter`，按每条 JSON 序列化长度提前累计，超过 `MAX_EXPORT_BYTES` 时返回 `ExportTooLarge`，并保留最终检查及原有导出格式。 | storage tests 增至 36 个，覆盖记录数未超限但序列化体积超限的回归；storage Clippy 无 warning。 |
| `02436ac` | 对齐固定 LatestNews revision 的 500 UTF-16 code unit 标题和来源名称边界。SourceResponse、SourceMetadataItem、NewsItem、History archive item 和独立 projection 使用 UTF-16 units 校验，保留现有 500 边界。 | 新增 500/501 astral 字符回归，contract tests 增至 48 个；contract fmt、测试和严格 Clippy 通过。 |

| `f978b93` | 覆盖 selector-only SourceBatch 的来源扩展边界。响应可包含多个 returned source、omitted source、partial 和 source-specific error，只要 column/type echo 匹配；显式 source 请求遇到扩大后的 source echo 时 fail-closed。 | 新增 selector expansion scope 回归；contract tests 增至 49 个，fmt、测试和严格 Clippy 通过。 |
| `8133bba` | 对齐固定 LatestNews revision 的剩余 UTF-16 code unit 边界。SourceResponse、History archive item、独立 projection 和 core Feed 的 ID/source ID、date、URL 使用 160/128/4096 units 校验。 | 新增 astral boundary 回归；contract tests 增至 52 个，core tests 与严格 Clippy 通过。 |
| `9a23254` | 修正日期字符串边界检查，先 trim 再按 UTF-16 units 计数，保持既有拒绝行为。 | contract targeted tests、fmt 和严格 Clippy 通过。 |
| `4058cd7` | 增加 `Storage::restore_encrypted_from` 整库 SQLCipher 文件恢复。源文件必须已关闭且 quiescent；使用 `fs::copy` 只读复制整个源文件；目标已存在时返回 `DestinationExists`；在目标所在目录创建临时文件，用提供的 key 打开临时文件并导出 snapshot，关闭后重开并再次校验，再执行同目录内原子 `rename`；失败时清理临时文件及 SQLite sidecar 并保持源/目标不变。 | restore、错误 key、已有目标、关闭重开、snapshot 校验和失败清理回归已通过；当前工作树还覆盖源文件 sidecar 存在时的 `RestoreSourceNotQuiescent` 边界；`siftivra-storage` tests 为 54 个。 |
| `8bf8453` | 增加实际 SQLCipher schema fixture 迁移和版本拒绝回归。v1 fixture 写入 cache 与 reading 行，v3 fixture 用于验证不支持版本的 fail-closed 行为。 | `encrypted_schema_v1_migrates_to_v2_and_reopens_with_data` 证明 v1 fixture 迁移到 v2 后首次读取和关闭重开仍保留 cache/reading；`encrypted_unsupported_schema_preserves_file_bytes` 证明 encrypted schema v3 被拒绝且数据库文件字节不变；`siftivra-storage` tests 达到 53 个。 |
| `6e1b880` | 增加 `encrypted_restore_migrates_schema_v1_and_reopens_with_data` 组合回归：使用 schema v1 的加密 fixture，经 `Storage::restore_encrypted_from` 恢复到目标并迁移到 schema v2，验证 cache/reading 保留、关闭重开后的数据保留、源文件字节不变和目标文件不以明文 SQLite 头开头。 | `siftivra-storage` tests 达到 54 个。 |

| `de862eb` | 修复 SourceBatch request-aware decoder：请求同时包含显式 source 与 `column/type` selector 时，允许 LatestNews 返回扩展后的 source catalog；没有 selector 时仍严格校验 returned/omitted source IDs。新增 contract/API 正反向回归。 | contract tests 53 个，API `response_decode` tests 19 个；真实服务复验仍单独记录。 |
| `3def26e` | 扩展独立进程恢复回归：子进程提交 HistorySearchSnapshot，父进程验证跨进程可见、不同 query scope 不串读，以及仅删除 cache 不影响 reading/history。 | storage tests 54 个；该确定性回归不等同完整跨进程崩溃恢复。 |
| `60a534d` | 增加 `encrypted_restore_rejects_unsupported_schema_without_mutation`，验证 schema v3 restore fail-closed、源文件字节不变、目标不存在且无临时文件残留。 | storage tests 达到 55 个；该回归不等同完整跨版本迁移或主机故障恢复。 |
| `90b6990` | 修复 `PlatformKeyProvider` 的 profile/account 缓存隔离，同一 identity 复用密钥，不同 identity 不复用旧密钥，并新增纯单元回归。 | desktop tests 达到 73 个；真实应用账户和登录 Keychain 生命周期仍未验收。 |
| `d1cbe98` | 拒绝 symlink 作为 encrypted restore source，避免绕过真实数据库 sidecar 检查；新增 source/sidecar/target/临时文件不变回归。 | storage tests 达到 56 个；完整主机故障恢复仍未完成。 |
| `b262327` | 将 KeyProvider identity 改为无碰撞的长度前缀编码，并在读取时回退到旧 identity，保持已有 Keychain 条目可用；新增冒号碰撞和 legacy fallback 回归。 | desktop tests 达到 75 个；真实账户和登录 Keychain 生命周期仍未验收。 |
| `d1809f9` | 修复 encrypted database-file export、plaintext migration 和 `Storage::restore_encrypted_from` 的发布竞争：完成 close/reopen 与 snapshot 校验后，在同一目录通过 `hard_link` no-replace 发布。hard link 是提交点；目标在预检查后出现时返回 `AlreadyExists`、已有目标不被覆盖；临时链接清理为 best-effort，清理失败不再把已发布结果报告为失败。该路径要求临时文件和目标位于支持 hard link 的同一文件系统；底层拒绝 hard link 时返回错误并保持目标不变。 | `cargo test -p siftivra-storage --locked --offline -- --test-threads=1`：57/57 通过；`cargo fmt --all -- --check`：通过；`cargo clippy -p siftivra-storage --all-targets --locked --offline -- -D warnings`：通过。该切片不完成跨版本迁移、跨设备 recovery 或完整主机故障恢复。 |
| `1ce6cc9` | 修复 SQLCipher rekey 错误分类。`CORRUPT`/`NOTADB` 继续映射为 `EncryptedDatabaseRejected`；`DiskFull`、`Busy` 和 I/O 错误保留为可操作的 SQLite 错误。 | storage tests 达到 59 个；该切片不声称完成 rekey 后关闭重开和 KeyProvider 原子切换全流程。 |
| `ed0b1f1` | 增加 Unix-only 进程 SIGKILL recovery 回归：子进程在未提交事务内写入 marker，父进程以 `Child::kill` 取得 signal 9，重开临时数据库并确认 baseline 保留、partial cache/reading rows 未发布。 | storage tests 达到 60 个；该证据覆盖进程 SIGKILL，不等同 kernel panic、断电、真实内核崩溃或完整主机故障恢复。 |
| `05e8b2e` | 增加 `encrypted_export_can_be_restored_and_reopened`：从 source encrypted DB 调用 `export_encrypted_to` 生成 backup，再调用 `restore_encrypted_from` 恢复到 destination。 | source/backup 文件字节保持不变；backup 不以明文 SQLite 头开头；destination snapshot 与关闭重开后的 snapshot 相等；source/destination 临时路径已清理。storage tests 达到 61 个。该回归不等同 kernel panic、断电、跨设备或完整主机 recovery。 |

## 真实 LatestNews 单源只读联调（SHA `36a3adc`）

本次只执行一次低频、真实、只读的单源请求：`GET /api/v1/sources/hackernews/items?limit=20`。

响应为 HTTP `200`，大小约 `4577` bytes。Siftivra request-aware decode 成功；来源状态为 `StaleCache`；返回 `20` 条 items，`unfiltered` 为 `30`，`errors` 为 `0`，`pubDate` 和 `extra` 在 `20/20` 条中存在。

未保存响应正文、token 或 Cookie。已完成单源 batch，仍不是完整服务覆盖；不能据此声称完整服务兼容。

## 真实 LatestNews 单源 batch 只读联调（HEAD `3810c661947fcb96de`）

环境为 stable Rust `1.100.1`、host `aarch64-apple-darwin`。本次只执行一次低频、真实、只读的 POST：`POST /api/v1/sources/batch`。请求 body keys 为 `limit`、`sources`；`sources` 只有 1 个 `hackernews`，`limit=20`，body 大小为 `37` bytes；`latest=false` 时省略 `latest`。

响应为 HTTP `200`，大小约 `4629` bytes。`decode_batch_for_request` PASS；source echo 为 `hackernews`，`match=true`；`requested=1`、`resolved=1`、`item_count=20`、`unfiltered=30`、`partial=false`、`error_count=0`、`returned_sources=1`；status 为 `Cache`；`pubDate` 在 20 条中为 number，`extra` 在 20 条中为 object。

请求没有 token、Cookie，也没有调用服务写入接口；未保存响应正文。该证据完成单源 batch 检查，仍不是完整服务覆盖。

## 真实 history headless 联调

本次联调基于代码提交 `2e9e8d1`，环境为 macOS arm64，Rust `1.100.1`。只执行一次低频、只读请求。命令如下：

```sh
cd apps/desktop
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top SIFTIVRA_HISTORY_QUERY=rust \
  cargo run --locked -- --scene history --frames 2400 --realtime \
  --out /tmp/siftivra-real-history-run-20261220 \
  --every 300 --tree /tmp/siftivra-real-history-tree-20261220.json
```

命令退出码为 `0`，输出无 linker warning。脱敏摘要 `/tmp/siftivra-real-history-summary-20261220.json` 显示状态 `Remote history search refreshed.`、`16` 条结果和 `feed-rows` 节点。请求没有认证头或 Cookie，也没有调用写入接口。原始 tree 和输出目录已清理，未保存真实条目标题、URL、ID 或响应正文。

该证据证明显式 history scene 可以通过真实 HTTPS 服务完成一次搜索并更新 headless Feed。headless tree 不能证明实际原生窗口、系统键盘、外链或可见 UI 行为；这些检查仍未执行。

## 真实 history 原生窗口部分验收

本次检查基于代码提交 `2e9e8d1`，环境为 macOS arm64，Rust `1.100.1`。Computer Use 和 Quartz connector 在当前环境不可用，因此使用 CoreGraphics 和 `screencapture` 作为有界 fallback。命令如下：

```sh
cd apps/desktop
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top SIFTIVRA_HISTORY_QUERY=rust \
  cargo run --locked -- --scene history
```

实际窗口的 owner 为 `siftivra-desktop`，窗口 PID 为 `69314`，window id 为 `39742`，逻辑尺寸为 `720x480`。窗口显示真实 URL、`Searching remote history…` 和 `0` 条当前 Feed。等待约 `110` 秒后，窗口仍未显示 `Remote history search refreshed.`，因此没有取得真实 history 完成态或条目渲染证据。检查结束后使用 Ctrl-C 结束进程，确认没有残留 Siftivra 或 Cargo 进程；截图和临时脚本已清理。

这次检查证明显式 opt-in 的原生窗口可以启动并显示加载状态。它不能证明真实请求已经完成，也不能证明服务、网络或代码的具体失败原因。系统键盘、外链和其他原生交互未执行。headless 联调得到的 16 条结果不能替代本次原生窗口完成态证据。

`ff735a5` 修复后的一次 PTY 启动没有取得可见窗口，进程随后已清理。之后使用 CoreGraphics 和 `screencapture` fallback 重新取得了实际窗口，见下文。

## 修复后真实 history 原生窗口验收

本次检查基于代码提交 `ff735a5`，环境为 macOS arm64，Rust `1.100.1`。Computer Use 和 Quartz connector 在当前环境不可用，因此使用 CoreGraphics 和 `screencapture` 作为 fallback。命令如下：

```sh
cd apps/desktop
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top SIFTIVRA_HISTORY_QUERY=rust \
  cargo run --locked -- --scene history
```

实际窗口的 owner 为 `siftivra-desktop`，窗口 PID 为 `72732`，window id 为 `39778`，逻辑尺寸为 `720x480`。约 `19` 秒后，窗口显示 `Remote history search refreshed.`、真实 URL、`Showing 16 item(s)`、`feed-rows` 首行和来源按钮。截图只用于即时检查，包含的真实条目内容随后已删除。请求没有 token、认证头、Cookie，也没有调用写入接口；检查结束后使用 Ctrl-C，确认没有残留 Siftivra 或 Cargo 进程。

该证据证明 `ff735a5` 修复后的真实 native history 请求完成，并且窗口显示了 16 条历史结果。系统键盘和外链本次未验证；headless 结果仍不能替代系统交互验收。

## 当前提交严格 archive 边界真实 history headless 回归

本次回归基于代码提交 `8ab282a`，使用低频、只读 history scene。命令如下：

```sh
cd apps/desktop
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top SIFTIVRA_HISTORY_QUERY=rust \
  cargo run --locked -- --scene history --frames 2400 --realtime \
  --out /tmp/siftivra-real-history-current-8ab282a \
  --every 300 --tree /tmp/siftivra-real-history-current-8ab282a-tree.json
```

命令退出码为 `0`，输出无 linker warning；脱敏摘要 `/tmp/siftivra-real-history-8ab282a-summary-20261220.json` 显示状态 `Remote history search refreshed.`、`16` 条结果和 `feed-rows` 节点。请求没有 token、认证头、Cookie，也没有调用写入接口。原始 tree、截图和输出目录已在生成摘要后删除。由于命令未设置 `since` 参数，本次证据验证当前提交的严格 archive 解码、真实请求和窗口树更新，不单独证明线上服务对每一种 `since` 输入的响应。

## Remote degraded native live-tree 部分证据

本次部分检查基于 SHA `e7b5ced`，使用 loopback HTTP fixture 发送 POST，并返回带 `partial`/`errors` 的响应。CGWindow 识别的 `siftivra-desktop` 窗口 PID 为 `65539`。实时窗口树显示 `Remote degraded` 文本；旧 Feed 仍保留，没有被 partial items 替换。

检查期间 macOS 会话已锁定，无法取得有效截图。该证据只记录 loopback POST、窗口树和旧 Feed 保留结果；`e7b5ced` 不是当前运行时代码基线 `74cfd81`，因此不作为当前提交的完整 native/UI 验收。

## TS/Rust 差分基线与当前差异

差分审计使用固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的临时只读 clone。执行了以下 Vitest 对照命令：

```sh
pnpm exec vitest run --config vitest.config.ts \
  test/article-archive.test.ts \
  test/feed-history.test.ts \
  test/offline-feed-snapshot.test.ts \
  test/unified-feed.test.ts \
  shared/article-archive-validation.test.ts \
  shared/source-response-schema.test.ts
```

6 个文件、64 个测试通过，退出码为 `0`。本次没有修改 `/Users/bruceblink/Project/LatestNews`，没有复制上游测试源码或素材。

当前已对齐的行为包括：独立 archive row projection、损坏行丢弃并保留合法兄弟、`sourceIds` 去重、source ID 起始字符边界、URL authority 边界、archive `generatedAt`/`registeredAt` 的 `articleMilliseconds` 范围和空 `errors` 数组，以及选定的 `since` 数字、数字字符串、日期、GMT/UTC、显式时区和 RFC/RSS 日期边界。固定 LatestNews revision 的 article search 使用 `source` 查询参数，`708844a` 已让 Siftivra request builder 使用该参数并移除原 `sourceId` 写法；本轮差分切片补充了 `articleTimestamp` 的空格时区、命名时区、weekday、两位年份和 `+HHMM` 向量。`3258faa` 锁定 request builder 对 `q`、`limit`、`source`、`since` 各生成一次；LatestNews 服务端对重复 query key 的 400 解析行为没有在客户端模拟。Rust 的严格 page decoder 仍拒绝整页中的坏行；降级 projection 必须由调用方显式选择。

本次对齐已消除 archive `errors`、`articleMilliseconds` 和上述 `since` 边界差异。`32d262c`/`5c73efa` 进一步覆盖 SourceBatch/SourceItems 的 canonical `since`、item 时间窗口和 `limit` 边界；`4d2c318`/`b722c37` 覆盖 envelope count bounds 与必需字段缺失时的 fail-closed 行为，`since`/`limit` 仍可缺失。`f554fa3` 增加 request-aware decoder，检查 expected source ID、`since`、`limit`、显式 source scope 和 selector echo，并保留旧 decoder；`3808b2c` 增加 HTTP request builder。`1c18025` 已将 builder 接入 desktop selected-source path；`fff0b3e` 使用 `RemoteFeedResult::{Complete,Degraded}` 显式呈现 remote feed：partial/errors 响应进入 `RemoteDegraded`，保留 partial items、errors 和 omitted source IDs 诊断且旧 Feed 不替换；完整响应进入 `RemoteRefreshed`，非 partial 错误仍为 `RemoteError`；公开 loader 签名和旧错误边界保持。

尚未完成完整真实服务兼容性。`clearCache` 有服务端副作用，项目只读边界不支持，且 SourceBatch 没有该字段；`74cfd81` 已对齐正数 `limit` 的 wire 和 request-aware echo，builder 使用 `effective_limit` clamp 到 `100`，保留 raw limit，`0` 和 malformed limit fail-closed。`1289681` 已使 Rust response decoder 对显式 `null` 的 `since`/`limit` fail-closed，并保留缺失字段的兼容行为；`e07baaf` 已覆盖普通 decoder 对未知 `error code` 的 opaque forward-compatible 保留，`13ac752` 覆盖 request-aware source/batch 两条路径。`de862eb` 修复显式 source 与 `column/type` selector 同发时的远端来源目录扩展，并保留无 selector 时的严格 source scope 校验；当前真实 selector expansion 只读复验已通过。完整 request echo/完整语义、dedicated error、真实服务完整覆盖和更广泛的 TS 兼容向量仍未完成，当前仍不声称 TS/Rust 100% 匹配。

`36a3adc` 的真实证据只覆盖单源 GET：HTTP `200`、约 `4577` bytes、request-aware decode 成功、`StaleCache`、20 items、unfiltered 30、errors 0，以及 `pubDate`/`extra` 的 20/20 字段存在；已完成单源 batch，仍不是完整服务覆盖；不能声称完整兼容。`3810c66` 的 cancel/fence 可阻止旧结果写回，但不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout。

## LatestNews 参考原型真实浏览器验收

本次检查基于提交 `9869a81`，环境为 macOS arm64。启动命令为：

```sh
cd design-prototype/latestnews-reference
npm run dev -- --host 127.0.0.1
```

实际 Chrome 窗口打开 `http://127.0.0.1:5173/`。窗口显示 Feed 工作台、左侧工作区导航、顶部搜索、scope 和筛选控件、文章列表、文章详情栏、来源分布和分类分布。原型使用合成文章数据，未连接 LatestNews 服务，也没有把原型结果当作真实服务兼容证据。`npm run build` 通过，`npm run test:sites` 的 4 个检查通过。

补充响应式验收使用 Chrome headless 真实渲染检查原型 CSS 三档尺寸：`320x480`、`600x480` 和 `900x640`。三档均未发现挤压或错位；截图分别为 `/tmp/siftivra-prototype-320x480.png`、`/tmp/siftivra-prototype-600x480.png` 和 `/tmp/siftivra-prototype-900x640.png`。`npm run build` 已通过，Vite 版本为 `6.4.6`。

## LatestNews 参考结构的 Rune 窗口验收

本次检查基于提交 `79c2cb0`，环境为 macOS arm64、Rust `1.100.1`。使用：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed
```

实际 Rune 窗口显示左侧工作区、Feed active 状态、来源列表、Feed 工具栏、远端 opt-in 控件、虚拟 Feed 列表、文章详情栏和来源分布。发送 Down 后，首条文章高亮，详情栏显示标题、来源、时间和安全打开文章按钮。历史档案和阅读列表入口显示为规划入口，没有执行未实现的业务操作。窗口检查结束后已停止进程并清理临时截图。

## 最新 UI 对齐后的 Rune 窗口验收

本次检查基于提交 `201afcb`，环境为 macOS arm64、Rust `1.100.1`。Computer Use 和 Quartz connector 不可用，因此使用 CoreGraphics 和 `screencapture` 作为 fallback。命令如下：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed
```

实际窗口 owner 为 `siftivra-desktop`，window id 为 `40434`，逻辑尺寸约为 `1073x817`。截图 `/tmp/siftivra-rune-ui-final.png` 显示品牌侧栏、工作区导航、顶部标题/来源搜索、Feed hero、只读状态、来源选择、详情元数据、reading state、source summary 和 Save/Read/Hide glyph 操作。激活窗口后发送 Down，首条文章高亮；详情栏显示来源、标题、发布时间、文章 ID、状态和安全打开按钮。该检查未执行外链打开和完整 AX/点击交互，因此这些行为不记为通过。检查结束后使用 Ctrl-C，确认没有残留 Siftivra/Cargo 进程。

## Storage export/recovery 边界

`2cd5c84` 强化 Storage export/import 的恢复边界。`export_snapshot` 在读取时最多取 `MAX_EXPORT_RECORDS + 1` 条，超过 100000 条记录返回 `ExportTooLarge`；导出 envelope 在序列化前复用完整字段、scope、状态、时间和重复键校验；导出结果和导入输入共用 `MAX_EXPORT_BYTES = 100000 * 1024` 上限。测试还验证禁用 SQLite CHECK 约束后写入的非法 reading status 不会被导出，以及超记录数导出不会无界收集。

该切片只强化当前 schema/export 版本的边界。它不实现旧版本迁移、History archive 持久化、导出加密、完整崩溃恢复或真实主机故障恢复。

## 2026-12-21 整库 encrypted database-file restore 回归

`4058cd7` 新增 `Storage::restore_encrypted_from`。该接口恢复整个 SQLCipher 数据库文件，不把源文件解码为 JSON，也不在源文件上执行写入。源文件必须已关闭且 quiescent；实现用 `fs::copy` 只读复制源文件，目标已存在时返回 `DestinationExists`。目标所在目录先创建同目录临时文件，复制后使用提供的 key 打开临时文件并导出 snapshot，关闭后重开并再次比较 snapshot，只有两次 key/snapshot 校验通过才执行同目录内的原子 `rename`。源文件存在 `-wal`、`-shm` 或 `-journal` sidecar 时返回 `RestoreSourceNotQuiescent`。任一步失败都会删除临时主文件及 sidecar，保持源文件和目标路径不变。

restore 回归覆盖源字节保持、目标数据重开、错误 key、已有目标、同目录临时文件、snapshot 校验和失败清理；当前工作树另有 non-quiescent source 回归。`siftivra-storage` tests 为 54 个。该证据证明历史提交的整库导出与 restore 确定性回归，不代表未来 encrypted JSON envelope、正式应用 account/登录 Keychain 生命周期、内核崩溃、跨版本迁移或跨设备 recovery 已完成。

## `d1809f9` no-replace 发布边界

`d1809f9` 保留 `4058cd7` 的历史验收记录不变，并修正当前发布竞争：恢复、明文迁移和 encrypted database-file export 在 close/reopen 与 snapshot 校验通过后，通过同一目录的 `hard_link` no-replace 发布。hard link 成功是提交点；目标在预检查后出现时返回 `AlreadyExists`，已有目标不会被覆盖。临时链接清理只执行 best-effort；清理失败不再返回失败，因为目标已经发布。临时文件和目标必须位于支持 hard link 的同一文件系统；如果底层拒绝 hard link，操作返回错误，目标不被覆盖。

当前切片验证命令：

```sh
cargo test -p siftivra-storage --locked --offline -- --test-threads=1
cargo fmt --all -- --check
cargo clippy -p siftivra-storage --all-targets --locked --offline -- -D warnings
```

结果：storage 57/57 通过，格式检查通过，storage Clippy 无 warning。该切片不实现 encrypted JSON envelope；现有 JSON 仍是内部 plaintext compatibility snapshot，不是用户安全导出、加密备份或跨设备恢复包。安全导出和恢复继续使用 SQLCipher database-file export/restore。

## `1ce6cc9` rekey 错误分类

`Storage::rotate_encryption_key` 现在只把 SQLCipher `CORRUPT`/`NOTADB` 错误映射为 `EncryptedDatabaseRejected`。`DiskFull`、`Busy` 和 I/O 错误保留为可操作的 SQLite 错误，调用方可以按故障类别执行恢复处理。该切片只覆盖错误分类回归，不声称已完成 rekey 后关闭重开、KeyProvider 原子切换或完整轮换恢复流程。

## `ed0b1f1` 进程 SIGKILL recovery 回归

Unix-only 回归使用隔离临时数据库。子进程在未提交事务内写入三个变更和 ready marker，父进程确认 marker 后通过 `Child::kill` 发送 signal 9；子进程被终止后，父进程重开数据库并确认 baseline cache/reading 保留，未提交的 cache 替换和 reading row 没有发布。测试在超时路径清理子进程和 marker，未触碰系统磁盘或生产数据。

该证据覆盖进程 SIGKILL 后的 SQLite 重开和事务回滚，不等同 kernel panic、断电、真实内核崩溃、主机文件系统损坏或完整主机故障恢复。

## 2026-12-21 加密 schema fixture 迁移回归

`8bf8453` 使用实际 SQLCipher key 创建 schema version=1 fixture，并写入 cache 与 reading 行。`Storage::open_encrypted` 迁移到 v2 后，首次读取和关闭重开后的读取均保留原 cache payload 与 `ReadingStatus::Saved`。schema version=3 的 encrypted fixture 打开返回 `UnsupportedSchemaVersion { version: 3 }`，打开前后的数据库主文件字节完全相同；该版本不被当作可迁移版本。

`6e1b880` 新增 `encrypted_restore_migrates_schema_v1_and_reopens_with_data`：使用 SQLCipher key 创建 schema version=1 的加密 fixture，再经 `Storage::restore_encrypted_from` 恢复到目标文件并迁移到 `SCHEMA_VERSION=2`；目标首次读取和关闭重开后的读取均保留 cache 与 `ReadingStatus::Saved`，恢复前后源文件字节完全相同，目标主文件不以明文 SQLite 头 `SQLite format 3\0` 开头。

## bounded History archive storage foundation

`e64d83b`（`feat: add bounded history archive storage foundation`）将当前 schema v1 幂等迁移到 schema v2，并保留已有 v1 `cache`/`reading` 数据；更高或未知 schema version 仍 fail-closed。`HistorySearchScopeInput` 由 `HistorySearchScope::new` 验证为 scope identity，`HistorySearchSnapshot` 保存已经验证的 article-search payload 有界 opaque bytes。`history_search_snapshot` 表按 scope、query、source、since 和 limit 的组合键隔离记录，并提供有界 `put/get/remove` API。

export v2 包含 history snapshot 行，并显式兼容 v1 export import。稳定排序、atomic replacement 和关闭重开回归覆盖 v1 cache/reading 保留、v2 history rows 替换和 reopen 恢复。`e64d83b` 的 foundation 在当时尚未接入 desktop worker/UI，也不持久化 dynamic event pages；`d9b5231` 已补充显式 opt-in worker。retention/TTL、encryption、跨进程恢复和完整 recovery 仍未完成，S2 不通过。

## 最小窗口与响应式 Rune 窗口验收

本次检查基于提交 `06bff90`，环境为 macOS arm64、Rust `1.100.1`。先使用 Rune headless 工具检查多个尺寸：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-min-main-1200.png --size 1200x820 --chrome --tree /tmp/siftivra-min-main-1200.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-min-main-960.png --size 960x640 --chrome --tree /tmp/siftivra-min-main-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-min-main-720.png --size 720x480 --chrome --tree /tmp/siftivra-min-main-720.json
```

三个尺寸的 `--chrome` 输出均为交通灯重叠 `0`，tree `warnings` 均为空。`1200x820` 保持三栏布局；`960x640` 和 `720x480` 进入窄宽度响应式分支，Feed 与详情纵向滚动，Scope/Filters 纵排，矮窗口侧栏可滚动。真实 Rune 窗口启动后内容尺寸为 `1280x860`，截图 `/tmp/siftivra-rune-min-window.png` 显示标题栏安全区、品牌侧栏、搜索、Feed、详情和来源摘要均可见。系统 AX 不可用，因此未执行拖动窗口到最小尺寸的原生缩放操作；该边界由 AppSpec 最小尺寸和 headless 多尺寸检查覆盖。

`314c525` 将 `WINDOW_MIN_SIZE` 作为原生最小尺寸和响应式阈值的单一来源，并新增 `responsive_thresholds_match_the_native_minimum`、`initial_window_uses_the_full_workbench_layout` 回归；desktop tests 达到 72 个。该变更未执行原生拖动缩放，不把 headless 分支当作真实缩放证据。

## ReadingList/Hidden Rune 窗口验收

本次检查基于提交 `8fac00d`，环境为 macOS arm64、Rust `1.100.1`。使用：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed
```

通过 CoreGraphics 窗口捕获确认真实 Rune 窗口可见左侧 Feed、Reading list、Hidden 工作区、Feed 列表和 Save、Read、Hide 控件。当前环境没有可用的 AX/系统交互连接，无法可靠执行并核验点击后的 Save、Hide/Unhide 和工作区切换状态，因此本次只记录窗口和控件可见，交互行为不记为通过。session-only ReadingStore 的状态转移由 desktop tests 覆盖；公开 ReadingPersistence 已提供显式 SQLite adapter；`47151be` 增加 `SIFTIVRA_STORAGE_PATH` opt-in 后台 worker，默认未设置环境变量时 State 仍为 session-only。

## History archive workspace 边界

`58e04d5` 的 desktop tests 覆盖显式 `SIFTIVRA_REMOTE_BASE_URL` 和非空 query 要求、空输入在网络 IO 前拒绝、workspace 切换取消旧请求，以及旧 query 结果不能覆盖新 query。该 workspace 复用已验证的 HistoryClient、decode boundary 和 request fencing。`d9b5231` 进一步在 `SIFTIVRA_STORAGE_PATH` 显式 opt-in 下接入 HistoryPersistence/worker：只保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，并按 scope/query/source/since/limit 隔离；无 opt-in 时仍保持 session-only，不在 UI 线程执行 IO，dynamic event pages 不持久化。当前没有把 History archive 的点击、键盘或真实 AX 窗口交互记为通过；retention/TTL、encryption、完整 export/import 迁移与恢复和真实故障验证仍未完成。

## ReadingPersistence SQLite adapter 边界

本轮新增公开 `ReadingPersistence`。调用方必须显式提供 SQLite 路径和 `StorageScope`；adapter 提供 reading status/set 与 versioned export/import。3 个 desktop tests 验证 Saved/Read/Hidden 状态关闭重开后保留、导入替换后关闭重开仍保持新快照、非法 article key 返回结构化 `StorageError`。默认 Rune `State` 没有构造 adapter，不打开数据库，不在 UI 线程执行文件 IO。该切片证明可复用的 SQLite 接入边界，不证明默认桌面已经完成持久化、自动恢复或跨进程策略。

## ReadingPersistence 后台 worker 边界

`47151be` 仅在 `SIFTIVRA_STORAGE_PATH` 非空时由 `setup` 启动后台 worker。`184377b` 增加 hydration override limit 回归，桌面测试总数达到 47 个。worker 通过容量 32 的 `sync_channel` 接收状态写入命令，使用 `Storage::list_reading_states` 以最多 100000 条记录执行 hydration，并通过 Rune `Waker` 将 `Hydrated`、`Ready`、`WriteApplied` 和结构化错误送回状态。hydration 完成前的用户更新保存在最多 256 个 key 的覆盖表中，旧 hydration 不会覆盖新状态；队列满、worker 停止和 SQLite 错误会显示在 UI 状态。未设置 `SIFTIVRA_STORAGE_PATH` 时，默认 State 保持 session-only，不打开 SQLite，也不在 UI 线程执行文件 IO。

该切片证明显式 opt-in 的后台写入和恢复边界。完整跨版本迁移、加密、主机故障恢复和正式发布配置仍未完成。

## S2 系统键盘和外链验收

本次检查基于当前提交 `b3cef26`，环境为 macOS arm64、Rust `1.100.1`。Computer Use 和 Quartz connector 不可用，因此使用 CoreGraphics/screencapture fallback 操作一个真实可见窗口。窗口 PID 为 `17775`，window id 为 `40008`，逻辑尺寸为 `720x480`。窗口显示 `Remote history search refreshed.`、真实 URL 和 `Showing 16 item(s)`。

在真实窗口中发送 Down 后，首条结果高亮；再次发送 Down 后，第二条 `Rust Needs to Decentralize` 高亮并滚动；发送 Escape 后选中样式清除。无选中项发送 Enter 不打开链接。再次 Down 后发送 Enter，Chrome 切换到真实外链，active tab 标题为 `在 Steam 上购买 Rust 立省 50%`，URL 为 `https://store.steampowered.com/app/252490/Rust/`。这证明当前 history scene 的系统键盘选择、取消选择和安全外链行为在实际窗口中成立。

检查使用 Ctrl-C 结束进程，确认没有残留 Siftivra/Cargo history 进程；截图、日志和临时目录已清理。另有无关的 Keylo cargo 进程，未停止或修改。

## 2026-12-21 Rune Feed 原生 AX 交互复验

本次复验基于运行时代码 `4532593`，环境为 macOS arm64、Rust `1.100.1`。使用隔离临时 app `Siftivra Native Acceptance` 和合成测试数据，未设置 `SIFTIVRA_REMOTE_BASE_URL`，未发真实 LatestNews 请求。

AX 选择 Feed 文章后，详情显示 source、title、published、article ID、status 和 `Open article`。点击 Save 后 saved=1 且状态为 Saved；点击 Read 后状态为 Read；点击 Hide 后 Feed 显示 3 条。进入 Hidden workspace 后显示 1 条，点击 Unhide 后显示 0 条，返回 Feed 后恢复 4 条。上述状态变化均由真实窗口的 AX 树返回值确认。

点击 `Open article` 后，Chrome 打开临时标签 `https://example.test/articles/rust-offline`；该合成测试链接返回 `ERR_CONNECTION_CLOSED`，随后关闭标签。该结果证明详情外链动作已从真实窗口发出，不证明外部站点可用，也不代表真实 LatestNews 服务联调。

本次没有完成手工拖动窗口到最小尺寸。该项仍保持未验收状态；正式账户、系统 Keychain 锁定/解锁、应用重启和账户切换也未通过本次复验。

## 已执行检查

```sh
rustup run stable rustc -Vv
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
```

结果：全部通过。

- `cargo fmt --all -- --check`：退出码 0。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：退出码 0，无 warning。
- `cargo test --workspace --locked`：退出码 0。
  - `siftivra-api`：61 个测试通过，其中 `source_requests` 为 8 个、`response_decode` 为 19 个；其余 fixture、history decode、request、client、native integration 和 transport tests 均保持通过。
  - `siftivra-contract`：53 个测试通过，包含 history wire、严格时间/errors、`since` 归一化、source query whitespace/echo、projection、RFC/RSS `articleTimestamp` 向量、SourceBatch/SourceItems 过滤窗口、source envelope bounds 和必需字段缺失 fail-closed 边界；新增 `required_fields_tests`、`source_context_tests`。
  - `siftivra-core`：42 个测试通过，其中 28 个 unit tests 和 14 个 `crates/siftivra-core/tests/feed.rs` integration tests。
  - `siftivra-storage`：56 个单元测试通过，覆盖 WAL/schema/reopen、schema v1→v2 migration、实际 encrypted schema v1 fixture 迁移与关闭重开 cache/reading 保留、encrypted restore 后 schema v1 fixture 迁移与关闭重开 cache/reading 保留、源文件字节不变和目标不以明文 SQLite 头开头、unsupported encrypted schema v3 fail-closed 且文件字节不变、scope 隔离、独立连接与独立进程可见性、旧完整缓存保留、仅缓存清理、bounded `SQLITE_FULL` 写满模拟、import 事务 `SQLITE_FULL` 回滚、unsupported schema version fail-closed、SQLite operation interruption rollback/reopen、export replacement reopen、reading state 重开、`history_search_snapshot` 的 scope/query/source/since/limit 隔离与有界读写、稳定排序、export v2/v1 import 兼容、v2 缺失 history 字段 fail-closed、history rows 原子替换和关闭重开恢复、未知字段/非法导入保留旧数据、导入 SQL 失败后的两表原子回滚、受控异常退出后的 baseline 保留和新行丢弃、SQLCipher encrypted Storage、DELETE rollback journal、explicit key rotation、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore、错误 key/已有目标/non-quiescent source 拒绝、关闭重开 snapshot 校验、失败清理、encrypted open error mapping 以及目录/损坏 SQLite 打开故障边界。
  - `apps/desktop`：75 个测试通过，其中包含 Rune UI source summary、source ID 全局搜索、window minimum regression、reading workspace、History archive、history/Waker、reading persistence worker、HistoryPersistence worker、invalid payload、scope isolation、State 接线和 `RemoteFeedResult`/degraded remote feed 6 个回归 tests；独立 lockfile 已包含 `time 0.3.55` 及其依赖。
  - 文档测试无失败。

- `cargo test --manifest-path apps/desktop/Cargo.toml --locked`：退出码 0，75 个测试通过。
- `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings`：退出码 0，无 warning。

最新存储边界切片另执行了 `cargo fmt --all -- --check`、`cargo test -p siftivra-storage --locked --offline -- --test-threads=1` 和 `cargo clippy -p siftivra-storage --all-targets --locked --offline -- -D warnings`；56 个 storage tests 全部通过，Clippy 无 warning。该次 targeted 检查覆盖 `9c17883`、`755c955`、`48fff7f`、`731f0ed`、`739a446`、`47f1e64`、`8c2e97e`、`3cff319`、`e253574`、`90b0f3e`、`2cd5c84`、`e64d83b`、`f319b2f`、`4adbdec`、`a44221b`、`d203437`、`6c11c85`、`1500572`、`cae460b`、`21500ee`、`c2f515b`、`4058cd7`、`8bf8453`、`6e1b880` 以及当前工作树的 `RestoreSourceNotQuiescent` 回归、本轮加密 rollback journal、真实故障恢复和 encrypted open error mapping 回归。

本轮真实联调只访问一次真实服务，没有保存 token、Cookie、响应正文或真实账户数据。新增和拆分后的 Rust 源文件均小于 600 行；`history.rs` 418 行、`history_tests.rs` 248 行、`history_timestamp_tests.rs` 175 行。API、contract 和 core 的模块拆分均保持 crate-root 公开导入兼容。

## 当前已批准决策

- **未知 error code**：使用不透明字符串向前兼容。未知 code 保留诊断，不单独拒绝整份响应；仍按 `partial`、`errors`、scope 和 request echo 规则处理。`e07baaf` 已覆盖普通 decoder，本次新增 request-aware source/batch decoder 回归；真实服务兼容性仍未完成。
- **本地加密**：采用 macOS Keychain 和可移植 `KeyProvider`，目标是整库保护。SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore 和 explicit key rotation 已实现；实际 schema v1→v2 fixture migration、关闭重开 cache/reading 保留和 unsupported encrypted schema v3 字节不变回归已通过。`apps/desktop/src/key_provider.rs` 的 `PlatformKeyProvider` 通过 `StorageKeyProvider::get_or_create` 在正式 service `com.bruceblink.siftivra.storage`、唯一临时 profile/account 和临时 Keychain 上完成独立进程写入 `write-ok`、关闭重开读取 `read-ok`、锁定 `locked-rejected`、解锁 `read-ok`、删除 `delete-no-entry`，并恢复 login keychain/default、清理无残留。内部 plaintext compatibility snapshot 不属于安全导出；未来 encrypted JSON envelope 需独立 ADR 批准。真实账户和登录会话、内核崩溃、跨版本迁移和跨设备 recovery 尚未完成。
- **加密文件发布（`d1809f9`）**：恢复、明文迁移和 encrypted database-file export 在 close/reopen 与 snapshot 校验成功后，通过同目录 `hard_link` no-replace 发布。hard link 成功是提交点；目标在预检查后出现时返回 `AlreadyExists`，已有目标不被覆盖。临时链接清理为 best-effort，清理失败不再返回失败；临时文件和目标必须位于支持 hard link 的同一文件系统，底层 hard-link 失败返回错误且目标不被覆盖。该切片的 storage tests 为 `57/57`。
- **本轮加密边界**：`60a534d` 验证 encrypted restore 对 unsupported schema v3 fail-closed；`90b6990` 绑定 `PlatformKeyProvider` 缓存到 profile/account identity；`d1cbe98` 拒绝 symlink restore source；`b262327` 使用 collision-safe identity 并兼容 legacy identity。真实账户、登录 Keychain、完整恢复和 S2 仍未完成。
- **保留策略**：不启用自动 TTL。History 和 reading state 由用户显式删除；保留现有 caller-supplied cutoff 过期删除和 cache freshness 规则。
- **恢复验收**：软件层的隔离磁盘满、写入中断、受控崩溃重开、进程 SIGKILL recovery 和 encrypted database-file export/restore 检查已通过或已有回归。kernel panic、断电、完整主机恢复、跨版本和跨设备实机恢复属于非阻塞平台后续证据；跨版本/跨设备软件协议未定义前不实现猜测性迁移。不得触碰系统磁盘或生产数据，确定性软件故障测试继续保留。

### 本次密钥缓存清理边界

`27b221c` 已证明 `StorageKeyProvider::clear_cached_key()` 清除的是进程内缓存句柄，secure-store backing secret 仍可在后续读取中提供密钥。Memory/Platform provider 回归通过；reading/history worker 在初始化、打开或 hydration 错误以及 sender 正常断开时清理缓存。该回归不证明 app/session lock、worker quiesce/Stopped 握手或 session generation。下一项应先实现有界 Stop/Stopped 生命周期，再将缓存清理绑定到确认的 quiesce 边界。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| SQLite schema、WAL 单写和事务基础 | 已完成前置范围。明文 `siftivra-storage` 保持 WAL；加密 Storage 使用 SQLCipher 和 DELETE rollback journal。`siftivra-storage` 已设置 foreign keys、busy timeout、FULL synchronous，执行 schema v1→v2 幂等 migration，并通过 60 个本地 SQLite/export/recovery/fault tests。`history_search_snapshot` 的 scope/query/source/since/limit 隔离、有界 opaque payload、稳定排序、export v2/v1 import 兼容、v2 缺失 history 字段 fail-closed、atomic replacement/reopen、history import 失败三表回滚和 import `SQLITE_FULL` 回滚、SQLCipher encrypted Storage、explicit key rotation、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore 及 v1 fixture restore→schema v2 migration、cache/reading 保留、关闭重开、源文件字节不变和目标不以明文 SQLite 头开头的组合回归、encrypted open error mapping、同目录 no-replace hard-link 发布、rekey 错误分类、进程 SIGKILL recovery 和真实隔离磁盘满、写入中断、受控崩溃重开已有回归；正式 service 字符串隔离验收已通过；内部 plaintext compatibility snapshot 不属于安全导出，未来 encrypted JSON envelope 需独立 ADR 批准；正式应用 account/登录 Keychain 生命周期、内核崩溃、跨版本迁移、跨设备 recovery 和完整 recovery 策略仍未完成。 |
| cache 跨进程恢复和清理 | 部分完成。`739a446` 使用独立子进程验证已提交 cache/reading 可见、scope 隔离和仅删除 cache；仍未完成完整跨进程恢复、崩溃恢复和完整清理策略。 |
| reading state 持久化 | 部分完成。SQLite 基础层、公开 `ReadingPersistence` adapter 和 `SIFTIVRA_STORAGE_PATH` 后台 worker 可按完整 scope 写入、hydration、导出和重开读取 reading state；无环境变量时默认 Rune `State` 仍保持 session-only，不自动打开数据库；版本化 JSON export/import 已完成前置验证，未知字段会拒绝且保留旧数据；真实隔离磁盘满、写入中断和受控崩溃重开已通过，但内部 plaintext compatibility snapshot 不属于安全导出，未来 encrypted JSON envelope 需独立 ADR 批准；Keychain system lock/unlock/app restart lifecycle、跨设备 recovery、跨版本迁移和完整恢复流程仍未完成。 |
| 历史搜索和事件分页 HTTP 接入 | 部分完成。API 已有 request builders、统一 decode boundary、注入式 `HistoryClient<T>` 编排和 loopback `UreqTransport` 集成 tests；desktop 已有显式 opt-in `history` scene，并在 `8ab282a` 上完成一次严格 archive 边界真实 HTTPS headless 搜索；`b3cef26` 的真实窗口已通过 Down/Down/Escape 选择流程和 Down+Enter 安全外链打开，Escape 后无选中 Enter 不打开链接；`58e04d5` 已增加显式 History archive workspace，要求 query/base opt-in、拒绝空输入并保留旧结果 fencing；`e64d83b` 建立 bounded History archive storage foundation；`d9b5231` 已接入 `SIFTIVRA_STORAGE_PATH` 显式 opt-in HistoryPersistence/worker，保存已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，并隔离 scope/query/source/since/limit；默认无 opt-in 时保持 session-only，不在 UI 线程执行 IO，dynamic event pages 不持久化。`36a3adc` 仅记录单源 GET 的真实只读证据；已完成单源 batch，仍不是完整服务覆盖；不能声称完整兼容。`3810c66` 已接入 cancel/fence，但不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，旧结果不会写回。retention/TTL、内部 plaintext compatibility snapshot 的安全导出用途、未来 encrypted JSON envelope（需独立 ADR 批准）、跨设备 recovery、跨进程恢复、完整 export/import 迁移与恢复、真实故障和更广差分仍未实现。 |
| SourceBatch/SourceItems envelope bounds | 部分完成。`4d2c318` 已覆盖每源 `items`、`unfiltered_item_count`、requested sources、selector arrays、UTF-16 字段长度、`errors` 数量和 error message 长度边界；`b722c37` 移除 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 的 `serde(default)`，缺失字段 fail-closed，`since`/`limit` 仍可缺失，并新增 `required_fields_tests`；`f554fa3` 增加 request-aware decoder，`3808b2c` 增加 GET/POST request builder。`1c18025` 已将 builder 接入 desktop selected-source path；`dad687d` 在其基础上处理 partial/errors，并沿用 `RemoteError` 路径保留旧 Feed；`cba04e5` 已将 source ID/column/type builder 的 UTF-16 上限对齐为 160；`fff0b3e` 已将 partial/errors 响应传播为显式 `RemoteDegraded`，保留诊断且旧 Feed 不替换。`3810c66` 已增加 cancel/fence 和 3 个 desktop tests，但不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，旧结果不会写回。`36a3adc` 仅证明单源 GET 的真实只读请求；已完成单源 batch，仍不是完整服务覆盖；不能声称完整兼容。`clearCache` 保持禁止、dedicated error、完整 request echo/完整语义和真实服务兼容性仍未完成；`e07baaf` 及本次 request-aware 回归已覆盖未知 `error code` 的 opaque forward-compatible 保留，S2 仍未通过。 |
| TS/Rust 差分 fixtures | 部分完成。固定 revision 的 6 个 Vitest 文件、64 个测试已通过；projection、source ID 起始、URL authority、搜索 `source` 长度、首尾 trim 和 echo 行为已对齐；本轮新增 Rust `articleTimestamp` 的空格时区、`UTC/GMT`、RFC/RSS 日期、weekday、两位年份和偏移向量，并将 `source` 长度按 UTF-16 units 对齐 astral 字符边界；`96fe1c2` 补充无秒 `HH:MM` 时区时间（含时区前可选空格）归一化和拒绝向量；`8133bba` 补充 ID/source ID/date/URL 的 UTF-16 160/128/4096 边界，`9a23254` 修正 trim 后日期计数；`3258faa` 锁定 request builder 对 `q`、`limit`、`source`、`since` 各生成一次，LatestNews 服务端重复 query key 的 400 解析边界未由客户端模拟；首字符规则是 Rust 的既有安全边界；archive errors、articleMilliseconds 和选定的 `since` 规则已对齐。`36a3adc` 补充了真实单源 GET 的 HTTP 200、request-aware decode、StaleCache、20 items、unfiltered 30、errors 0 和 `pubDate`/`extra` 20/20 证据；已完成单源 batch，仍不是完整服务覆盖；不能声称完整兼容。`3810c66` 的 cancel/fence 不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，但旧结果不会写回。更广泛的兼容向量仍未完成，不能声称 100% 差分。 |
| 崩溃重开、磁盘写入中断、磁盘满和完整导出恢复 | 部分完成。已用隔离子进程验证未提交 cache/reading 事务在 `exit(101)` 后重开不发布部分写入，使用 SQLite `PRAGMA max_page_count` 完成 bounded `SQLITE_FULL` 写满模拟和 import 事务 `SQLITE_FULL` 回滚，验证导入 SQL 失败的两表原子回滚，并验证 SQLite operation interruption rollback/reopen、export replacement reopen、目录/损坏 SQLite 打开失败不替换原数据。仓库已有 `sigkill_recovery_tests::sigkill_process_does_not_publish_partial_transaction` 的确定性 plain SQLite SIGKILL 事务回归，验证未提交 cache/reading 事务不发布且关闭重开后 baseline 保留。2026-12-21 在隔离 16 MiB APFS image 中完成真实磁盘满复验：约 4 MiB reserve、`disk_full_attempt=62`，使用原 32-byte key 关闭重开成功，baseline cache/reading 保留；数据库、filler 和 image 已清理并 eject。同日完成真实写入中断和受控崩溃重开复验：写入中断进程以 `SIGKILL (137)` 结束后，释放 filler 并用原 key 重开成功，interrupted row 不存在；受控崩溃 marker 为 `error:0/DiskFull`、abort 状态 `134`，释放 filler 后原 key 重开成功，失败 row 不存在。无 filler 的 `in_write:0` kill 只记录为已提交边界。另在当前 plain SQLite WAL 上使用 16 MiB 隔离 APFS image 完成真实写满复验：第 8 次 512 KiB cache row 写入返回 `ErrorCode::DiskFull`，释放 filler 后关闭重开成功，baseline cache/reading 保留，`fault-8` 不存在，约 4.4 MiB WAL 恢复并清空；image 已 eject，临时 harness/image 已清理。同一 `64 MiB` APFS 镜像的 DiskFull→SIGKILL 组合证据已通过，详见 [`docs/storage-fault-combo-acceptance-2026-12-21.md`](storage-fault-combo-acceptance-2026-12-21.md)；该证据不覆盖内核崩溃、断电或完整主机恢复。跨版本迁移和完整导出恢复仍未执行。 |
| S2 阶段验收 | 未通过。软件层仍需完整来源矩阵、未覆盖的 partial/error/selector/request echo 向量和完整服务兼容性审查；cancel/fence 不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，但旧结果不会写回。kernel panic、断电、真实硬件窗口操作、跨设备实机恢复和完整主机恢复属于非阻塞平台后续证据。 |

## 历史结论（截至 `74cfd81`）

以下两段保留 `74cfd81` 时点的历史快照；当前基线和计数见下方“当前结论”。

`736b193`、`9588d18`、`e302e86`、`fcb3140`、`d9ba6d7`、`efad646`、`1723d83`、`6404cb8`、`400a968`、`9584d60`、`53e91b8`、`fca831d`、`2e9e8d1`、`4aa6c54`、`d90e15f`、`ff735a5`、`9c17883`、`755c955`、`48fff7f`、`b03d3e1`、`982c86e`、`4260500`、`df74e9d`、`000ec28`、`8ab282a`、`731f0ed`、`b3cef26`、`739a446`、`d23564d`、`9869a81`、`79c2cb0`、`47f1e64`、`708844a`、`90b0f3e`、`0b77736`、`1f04f41`、`8c2e97e`、`3cff319`、`8fac00d`、`e253574` 和 `58e04d5`、`2690333`、`3258faa`、`47151be`、`184377b`、`201afcb`、`06bff90`、`2cd5c84`、`e64d83b`、`d9b5231`、`f319b2f`、`4adbdec`、`d203437`、`6c11c85`、`1500572`、`4d2c318`、`b722c37`、`f554fa3`、`3808b2c`、`1c18025`、`dad687d`、`cba04e5`、`3810c66`、`fff0b3e`、`1289681`、`74cfd81` 完成了 S2 的前置切片。当时文档基线为 `3ab550b`（只新增待批准的 Storage encryption ADR）；当时运行时代码基线为 `74cfd81`；`6c11c85` 为上一项 v2 export/SQLITE_FULL 边界，`d203437` 为更早的过期边界切片；`e64d83b` 是 Storage foundation，`8314cc8` 保留为 PR #1 的 R0 文档研究历史基线。该基线新增 schema v1→v2 幂等迁移、`HistorySearchScopeInput`/`HistorySearchScope`/`HistorySearchSnapshot`、`history_search_snapshot` 表和有界 `put/get/remove` API；export v2 显式兼容 v1 import，稳定排序、atomic replacement/reopen 回归覆盖旧 cache/reading 保留和 history rows 恢复。当前证据证明 scope 隔离、cache freshness、旧值保留、reading state 转移、稳定导出记录、历史输入验证、独立 archive projection、合法空事件页的游标推进、history source ID/URL 边界、archive 时间/errors 边界、选定的 `since` 归一化边界、搜索 `source` 长度、UTF-16 astral source 边界、首尾 trim 和 echo 查询边界、固定 LatestNews revision 的 article search `source` 查询参数、历史 request/decode boundary、HistoryClient 只读编排、loopback native HTTP adapter 集成、显式 opt-in 桌面 history scene 的后台状态流程和旧结果 fencing、scene worker Waker 唤醒修复、当前提交上的一次真实 HTTPS history headless 搜索、修复后的真实 native history 完成态和 16 条结果渲染、跨连接和独立进程 cache 可见性与仅缓存清理、LatestNews 参考原型的真实 Chrome 窗口检查、`06bff90` 的 Rune UI 对齐、最小窗口与响应式真实窗口检查、session-only ReadingList/Hidden 工作区代码、显式 History archive workspace、export replacement reopen、API58、contract44、storage35、desktop65、opt-in reading persistence worker、HistoryPersistence worker；ReadingList/Hidden Rune 窗口控件可见（AX/系统交互未验收），`06bff90` 的 Down 选择和详情栏可见性、最小尺寸与响应式布局通过 CoreGraphics/screencapture fallback 和 headless tree 检查；未执行该切片的外链打开和完整 AX/点击交互。bounded SQLite `SQLITE_FULL` 写满模拟、schema version fail-closed、SQLite operation interruption rollback/reopen、export replacement reopen、日期/时区差分、API 模块边界、SQLite/WAL 基础事务、受控失败和受控异常退出后的重开检查、未知导出字段拒绝、导入 SQL 失败后的原子恢复、目录/损坏 SQLite 打开故障边界、版本化导出/导入、固定 revision 的 TS Vitest 对照、history contract 测试模块边界、schema v1→v2 migration、history snapshot 的稳定排序和 atomic replacement/reopen、SourceBatch/SourceItems source envelope bounds 和必需字段缺失 fail-closed 在确定性测试中成立。`4adbdec` 还证明 history 导入写入失败时三表原子回滚并在关闭重开后保留旧数据；该测试不等同真实磁盘写入中断或内核崩溃恢复。证据已证明 `a44221b` 的 schema 迁移失败保护保持数据库字节和旧数据；证据已证明 `d203437` 的显式过期删除按单个 scope 和 caller cutoff 工作，严格删除早于 cutoff 的快照、保留相等时间，拒绝负 cutoff，不设置自动 TTL 或默认保留期限；该显式 TTL 边界不等同完整 retention policy、encryption、完整恢复或真实故障验收；证据已证明 `d9b5231` 的 HistoryPersistence/worker 在显式 opt-in 下执行 validated `ArticleSearchResponse` opaque payload 的有界 write-through 和 reopen hydration，覆盖 scope/query/source/since/limit 隔离、invalid payload fail-closed、默认关闭和非 UI 线程 IO；`f319b2f` 已验证 legacy v1 缺失字段兼容、显式 history 字段和 `null` fail-closed、v2 字段输出，以及 schema v1→v2 关闭重开后的再次写入与版本行幂等性；6c11c85 已证明 v2 缺失 history 字段 fail-closed 和 import SQLITE_FULL 事务回滚/关闭重开保留旧数据；1500572 已证明 legacy v1 import 关闭重开后可重新导出 v2；4d2c318 已覆盖 SourceBatch/SourceItems 的 source envelope bounds，b722c37 已覆盖 `errors`、`omittedSourceIds`、`filters.sourceIds`/`columns`/`types` 缺失时 fail-closed，`since`/`limit` 仍可缺失；`f554fa3` 的 request-aware decode 检查 expected source ID、`since`、`limit`、显式 source scope 和 selector echo，旧 decoder 保留；`3808b2c` 提供 HTTP request builder，`1c18025` 已接入 desktop selected-source path；LatestNews/真实服务接线和 dedicated error 尚未加入；unknown error code、完整 request echo/完整语义和真实服务兼容性仍未完成；证据不证明 dynamic event pages 持久化、retention/TTL、encryption、真实跨版本迁移以外的完整 SQLite recovery、内核崩溃重开、完整跨进程恢复、真实主机磁盘满、真实写入中断、更广泛的 TS 兼容性、真实历史接口的完整兼容性、导出加密、磁盘故障或完整 S2 产品功能。

`fff0b3e` 已证明 `RemoteFeedResult::{Complete,Degraded}` 的边界：partial/errors 响应进入显式 `RemoteDegraded`，保留 partial items、errors 和 omitted source IDs 诊断且旧 Feed 不替换；完整响应进入 `RemoteRefreshed`，非 partial 错误仍进入 `RemoteError`。S2 仍在开发中。下一步应完善 export/import 的版本迁移和恢复校验，评审完整 retention policy，完成 encryption、真实故障和更广泛的 TS/Rust 差分检查，再执行崩溃重开、主机写入中断、磁盘满和存储故障测试。未经这些检查，不得标记 S2 通过。

`cba04e5` 已将 source builder 的 source ID/column/type UTF-16 上限对齐为 160；`3810c66` 已接入 remote worker cancel/fence 并新增 3 个 desktop tests；`fff0b3e` 已增加 `RemoteFeedResult`/degraded remote feed 的 6 个回归 tests。真实单源只读联调（SHA `36a3adc`）访问 `GET /api/v1/sources/hackernews/items?limit=20`，HTTP `200`、约 `4577` bytes、request-aware decode 成功、`StaleCache`、20 items、unfiltered 30、errors 0，`pubDate`/`extra` 为 20/20；未保存响应正文、token 或 Cookie。已完成单源 batch，仍不是完整服务覆盖；不能声称完整兼容。cancel/fence 不能物理中断阻塞的 `ureq` socket，worker 可能运行到 response/timeout，但旧结果不会写回。当前验证计数为 API 58、contract 44、storage 35、desktop 65；S2 仍未通过。

## 2026-12-21 离线 History fixture 响应式验收

本次验收基于代码提交 `8372771`，环境为 macOS arm64、Rust `1.100.1`。`history-fixture` 是离线合成场景，预置 article、event、source 和事件详情；场景不请求网络，也不写 SQLite。Feed 标题/元数据和事件详情文本使用按任意位置换行，保留完整 ID 和时间戳。

验证命令及结果：

- `cargo fmt --all -- --check`：通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`：92/92 通过。
- `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings`：通过。
- `cargo build --manifest-path apps/desktop/Cargo.toml --locked`：通过。
- `cargo test --workspace --locked`：通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- `history-fixture` 的 `1200x820`、`960x640`、`720x480` headless tree：均为 `warnings=[]`，交通灯重叠为 `0`；每个尺寸均包含 `history-query`、`history-event-detail`、`history-event-load` 和 `history-event-next`。

该场景只用于离线原生窗口和渲染树检查，不替代真实 LatestNews 兼容性、真实原生拖动缩放或事件 endpoint 验收。S2 仍未通过。

## 2026-12-21 当前 HEAD `7eede76` 的原生窗口和真实事件只读验收

本次验收均基于当前 HEAD `7eede76`（运行时代码基线 `8372771`），环境为 macOS arm64、Rust `1.100.1`。

- **原生窗口最小尺寸**：使用 `cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene history-fixture --size ...` 启动真实窗口。请求 `720x480` 和 `960x640` 均被约束为相同的 CGWindow bounds `864x577`（显示缩放约 `0.9`，对应逻辑 `960x640`）；请求 `1200x820` 得到 `1080x739`。该结果证明初始最小尺寸约束生效。`osascript` 返回 `-25211` 辅助访问权限错误；CGEvent 拖动未改变尺寸，黑色 `screencapture` 未作为证据；手工拖动仍未验收。进程和临时文件已清理。
- **当前 HEAD `5d01072` 的拖动复验**：启动 `cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene history-fixture --size 1200x820`。CGWindowList 识别 `Siftivra · prototype` bounds `1080x739`（逻辑约 `1200x820`，显示缩放约 `0.9`）。一次 CGEvent 将右下角拖到物理坐标 `1044x582`（低于逻辑 `960x640` 目标）后，bounds 仍为 `1080x739`，尺寸未改变；System Events 窗口数为 `0`，辅助访问权限仍不可用。检查结束后使用 Ctrl-C，`pgrep` 无 Siftivra/Cargo 残留。该结果补充了初始最小尺寸证据，但手工拖动仍未验收。
- **真实服务事件只读审查**：临时 harness 复用 `UreqTransport`/`decode_article_search`，只请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`。HTTP `200`、响应 `7928` bytes、decoder PASS、`16` items、`event_ids=0`。请求未携带认证头或 Cookie，未发事件 GET、写入、`maintenance`、`refresh`、`force` 或 `clearCache`；响应只在内存中解析，harness 已清理。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。

上述证据覆盖真实窗口启动尺寸约束和一次真实 article-search 只读请求。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。本地 contract/fixture 事件分页测试已完成，真实事件 endpoint 仅保留为可选后续审查。S2 仍未通过。

## 2026-12-21 plain SQLite worker 重试验收

本次验收基于代码提交 `d091409`，环境为 macOS arm64、Rust `1.100.1`。显式设置 `SIFTIVRA_STORAGE_PATH` 后，worker 在 `Unavailable` 且旧 generation 完全 quiesced 时提供用户触发的 `retry-persistence` 控件，并由 `State::retry_persistence()` 重新启动有界 worker。默认 `SessionOnly` 或没有显式路径时不显示控件，也不执行重试。错误摘要限制为 24 个字符并使用省略号，以避免响应式布局溢出。

验证命令及结果：

- `cargo fmt --all -- --check`：通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`：94/94 通过。
- `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings`：通过。
- `cargo build --manifest-path apps/desktop/Cargo.toml --locked`：通过。
- `cargo test --workspace --locked`：通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- 测试覆盖失败路径修复、Ready、写入、关闭重开和无路径拒绝；`SIFTIVRA_STORAGE_PATH=/tmp` 的 invalid-path headless tree 为 `warnings=[]`，并包含 `retry-persistence`。

该切片只验证有界 worker 的用户触发重试和错误显示边界，不替代真实 event endpoint 或完整服务兼容性验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。S2 仍未通过。

## 2026-12-21 History 分页可用性验收

本次验收基于代码提交 `d6ca40f`，环境为 macOS arm64、Rust `1.100.1`。`State::history_event_can_load_next()` 只有在存在活动 event session、事件未完成且当前不在 loading 状态时返回 `true`。离线 `history-fixture` 预置 rows 没有 session，因此不再显示无操作的 `history-event-next`；真实事件首屏存在 cursor 时仍显示，完成页隐藏。

验证命令及结果：

- `cargo fmt --all -- --check`：通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`：94/94 通过。
- `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings`：通过。
- `cargo build --manifest-path apps/desktop/Cargo.toml --locked`：通过。
- `cargo test --workspace --locked`：通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过。
- 三档 `history-fixture` headless tree：均为 `warnings=[]`、交通灯重叠为 `0`；保留 `history-query`、`history-event-detail`、`history-event-load`，且不包含 `history-event-next`。

该切片只验证事件分页控件的状态边界，不替代真实 event endpoint 或完整服务兼容性验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。S2 仍未通过。

## 2026-12-21 当前 HEAD `4b8a150` 的 History 只读回归

本次回归基于当前 HEAD `4b8a150`（代码基线 `efb2e96`），环境为 macOS arm64、Rust stable `1.100.1`。临时 harness 复用 `UreqTransport`、`build_article_search_request` 和 `decode_article_search`，仅请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`。

结果为 HTTP `200`、响应 `7928` bytes、decoder PASS、`16` items、`event_ids=0`，输出 `EVENT_STATUS=NOT_REQUESTED/NO_EVENT_ID`，因此未发送 event GET。请求未携带认证头或 Cookie，未发送写入、`maintenance`、`refresh`、`force` 或 `clearCache`；正文仅在内存解析，临时 harness 已清理。

该回归证明当前 article-search 只读路径可用。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。完整服务兼容性仍未完成。S2 仍未通过。

## 2026-12-21 当前 HEAD 的 History 来源筛选只读回归

本次审查基于当前 HEAD `4b8a150`（代码基线 `efb2e96`），环境为 macOS arm64、Rust stable `1.100.1`。临时 harness 复用 `UreqTransport`、`build_article_search_request` 和 `decode_article_search`，仅请求 `GET https://news.likanug.top/api/v1/articles/search?q=rust&source=hackernews&limit=20`。

结果为 HTTP `200`、响应 `2526` bytes、decoder PASS、`5` items、`searchMode=Like`、`event_ids=0`，输出 `EVENT=NOT_REQUESTED/REASON=NO_EVENT_ID`，因此未发送 event GET。请求未携带认证头或 Cookie，未发送写入、`maintenance`、`refresh`、`force` 或 `clearCache`；正文仅在内存解析，临时 harness 已清理。

来源筛选未得到事件 ID。公开样本没有 eventId，事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。完整服务兼容性仍未完成。S2 仍未通过。

## 2026-12-21 固定 LatestNews revision 只读 TS/Rust 差分

固定 revision 为 `de296df70c427be159539793e03f533a9208a96a`。临时 archive 和 `pnpm install --frozen-lockfile --offline` 均成功；环境为 Node `v24.22.2`（上游 package 要求 `>=24.24.0`，有 engine warning）、pnpm `12.21.0`、Vitest `3.2.7`。

运行六个既有对照文件：`test/article-archive.test.ts`、`test/feed-history.test.ts`、`test/offline-feed-snapshot.test.ts`、`test/unified-feed.test.ts`、`shared/article-archive-validation.test.ts`、`shared/source-response-schema.test.ts`。结果为 `6` 个文件、`64` 个测试全部通过，耗时约 `244ms`。覆盖 archive/event key 校验、分页 cursor/identity、SourceBatch partial/selector/source scope、unified feed 去重/过滤和 offline snapshot key/TTL。

未发现当前 S2 可直接安全修复的单一差异。`archiveErrorLabel` 属于 LatestNews UI 文案层，Siftivra 当前保留结构化 HTTP/contract errors，不复制上游文案。上游目录和 Siftivra 均未修改，临时目录已清理。该差分证据不代表完整服务兼容，S2 仍未通过。

## 2026-12-21 History worker 重试回归

本次验收基于代码提交 `efb2e96`，环境为 macOS arm64、Rust `1.100.1`。回归确认 `retry_persistence()` 在修正显式存储路径后同时启动 reading/history worker；两个 worker 达到 Ready，History persistence 处于 enabled 状态，合法 History snapshot 写入成功，generation rollover 后关闭重开仍可 hydration 原 payload。

验证结果：`cargo fmt --all -- --check`、desktop tests `95/95`、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过。该切片不替代真实 plain SQLite 故障恢复、真实 event endpoint 或完整服务兼容性验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。

## 2026-12-21 plain SQLite 真实磁盘写满复验

本次复验无代码变更，记录当前 HEAD `73526df` 的主线 plain SQLite 证据。环境为 macOS arm64、Rust `1.100.1`，使用 16 MiB 隔离 APFS image。`Storage::open` 使用 plain SQLite WAL；baseline cache 和 reading state 写入成功。填充 8 MiB 后循环写入 512 KiB cache rows，第 8 次返回 SQLite `ErrorCode::DiskFull`。释放 filler 后关闭重开成功，baseline cache=`baseline-cache`、reading=`Read`，失败 row `fault-8` 不存在；约 4.4 MiB WAL 恢复并清空。image 已 eject，临时 harness/image 已删除，系统盘恢复且无残留进程。

仓库已有确定性 plain SQLite SIGKILL 事务回归，验证未提交 cache/reading 事务不发布且关闭重开后 baseline 保留。本次真实 APFS DiskFull 复验没有把 SIGKILL 与 ENOSPC 放在同一场景，因此不替代磁盘故障下独立写入中断、内核崩溃或完整故障恢复证据。S2 仍未通过。

## 2026-12-21 History 缺失事件状态修复

本次验收基于代码提交 `0d0726c`，环境为 macOS arm64、Rust `1.100.1`。History 文章没有 `eventId` 时，详情栏显示稳定 key `history-event-unavailable` 和非交互文案 `No registered event detail`，不发送网络请求；有 `eventId` 时保留 `history-event-load`。

新增回归验证无事件 ID 时没有加载目标。`cargo fmt --all -- --check`、desktop tests `96/96`、desktop strict Clippy、desktop build、workspace tests 和 workspace strict Clippy 均通过。该切片不替代完整服务兼容性验收。用户选择不要求手工改变尺寸；该项未执行且不属于当前验收，最小尺寸和响应式 headless 检查已作为证据。事件 endpoint 因公开样本没有 eventId 未执行，仅保留为可选后续审查。S2 仍未通过。

## 2026-12-21 远端 opt-in 与 plain SQLite 故障组合验收

远端显式 opt-in 记录见 [`docs/remote-optin-acceptance-2026-12-21.md`](remote-optin-acceptance-2026-12-21.md)。在 `SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top` 下运行 `remote` scene，进程退出码为 `0`，viewport 为 `[1920.0,1080.0]`，tree `warnings=[]`，交通灯重叠为 `0`；tree 包含 `remote-base-url`、`remote-refresh` 和 `remote-discover`，按钮标签明确为 `explicit opt-in`。`node`、`sources`、选定 `36kr-quick` 的 SourceBatch 和 History `q=rust` 均通过当前 Rust decoder。请求只读，未携带认证或 Cookie，响应正文未保存；真实可见窗口点击未执行。公开样本 `event_ids=0`，event GET 按测试数据限制跳过，不作为当前 S2 必需验收。

plain SQLite 组合记录见 [`docs/storage-fault-combo-acceptance-2026-12-21.md`](storage-fault-combo-acceptance-2026-12-21.md)。同一 `64 MiB` 隔离 APFS 镜像中的同一数据库先返回 `ErrorCode::DiskFull`，随后事务写入进程收到 `SIGKILL` signal `9`；重开后 baseline cache/reading 保留，未提交 `sigkill-combo` 行不存在，镜像和 harness 已清理。该组合证据已通过；kernel panic、断电、跨版本/跨设备 recovery 和完整主机恢复仍未执行。

## 2026-12-21 公开服务兼容性与 TS/Rust 差分扩展审查

公开服务扩展记录见 [`docs/service-compatibility-audit-2026-12-21.md`](service-compatibility-audit-2026-12-21.md)。node、sources、显式 source batch、selector-only batch、source+selector batch 和 History source/since 查询均通过当前 Rust request/response decoder；selector-only 为 `partial=true`、`omitted=3`、`errors=2`，source+selector 为 `partial=true`、`omitted=3`、`errors=21`，远端来源扩展被正确接受。请求未认证、未写入且未保存正文；完整来源矩阵、全部 selector、服务端故障注入、真实点击和 event endpoint 未执行。

TS/Rust 差分扩展记录见 [`docs/ts-rust-diff-audit-2026-12-21.md`](ts-rust-diff-audit-2026-12-21.md)。固定 revision 的既有 6 个文件、64 个测试，以及新增 11 个 source/history/API/event/url 文件、45 个测试全部通过；contract `55/55`、API `61/61` 通过。未发现行为明确、影响单一且适合当前主线的安全差异；完整测试套件和全部服务向量仍未执行。

## 2026-12-21 8-source batch 只读采样

采样记录见 [docs/source-matrix-sample-2026-12-21.md](source-matrix-sample-2026-12-21.md)。`node` 和 `sources` PASS；8 source request-aware batch PASS。请求结果为 `requested/resolved=8/7`、`items/unfiltered=115/145`、`partial=true`、`omitted=1`、`errors=1`。请求未使用认证，未执行写入，也未保存响应正文；完整来源矩阵未执行。公开样本的 `event_ids=0`，因此未发送 event endpoint 请求。用户选择不要求手工改变尺寸，该项不属于当前验收。S2 仍未通过。

## 2026-12-21 恢复边界审计

恢复边界记录见 [`docs/recovery-boundary-audit-2026-12-21.md`](recovery-boundary-audit-2026-12-21.md)。`siftivra-storage` 测试 `61/61` 通过；schema v1→v2、legacy export v1→v2、rollback、encrypted restore 和 unsupported version 均通过。外部旧版/跨版本迁移未执行，因为没有可追溯旧格式、样本和迁移协议；跨设备恢复未执行，因为没有 key wrapping、身份绑定、冲突处理和 recovery protocol；kernel panic、断电和完整主机恢复未执行。后续需要独立 ADR 和明确协议输入，不能新增猜测性迁移代码。S2 仍未通过。

## 2026-12-21 全来源 limit=20 软件层只读审查

报告见 [`docs/full-source-content-limit20-2026-12-21.md`](full-source-content-limit20-2026-12-21.md)。使用已验证目录的 `56` 个 enabled source，单次 SourceBatch `limit=20` 返回 HTTP `200`，request-aware decoder PASS，`requested/resolved=56/53`、`returned/omitted=53/3`、`items/unfiltered=925/1144`、`partial=true`、`errors=3`，状态为 `Cache=41/StaleCache=12`。请求无认证、无写入，未保存响应正文。

本段只记录软件层只读审查。selector、latest、event 和故障注入属于软件层未执行项；窗口点击属于平台层未执行项。S2 仍未通过。

## 当前结论

报告见 [live-latest-selector-audit-2026-12-21.md](live-latest-selector-audit-2026-12-21.md)：latest=true source PASS 1/1 0/0；source+selector PASS 23/23 19/427，partial=true，errors=4，echo PASS；无认证、无写入、正文未保存；event/UI 未执行，平台项 nonblocking；S2 未通过。

报告见 [software-s2-gate-audit-2026-12-21.md](software-s2-gate-audit-2026-12-21.md)。软件层 gate 审计完成，未覆盖软件 vectors 仍 partial；平台项 nonblocking；S2 未通过。

## 2026-12-21 完整来源矩阵低负载只读审查

报告见 [`docs/full-source-matrix-audit-2026-12-21.md`](full-source-matrix-audit-2026-12-21.md)。使用已验证目录的 56 个 enabled source，单次 SourceBatch `limit=1` 返回 HTTP `200`，request-aware decoder PASS，requested/resolved=`56/53`、returned/omitted=`53/3`、items/unfiltered=`53/1154`、`partial=true`、`errors=4`。请求无认证、无写入，正文只在内存处理，harness 已清理；该低负载检查不覆盖所有 selector、故障注入或 event endpoint。软件层完整服务兼容性仍未完成，S2 仍未通过。

当前验收基线为 `7c41cbf`（运行时代码基线为 `62e7b2e`，最新文档基线为 `1baa166`）；API tests 61/61、contract tests 55/55、storage tests 61/61、desktop tests 96/96。显式 `SIFTIVRA_STORAGE_PATH` 已切换到 plain SQLite worker；默认无环境变量保持 `SessionOnly`。`PersistenceState` 只表示 `SessionOnly/Starting/Ready/Unavailable`，worker stop、generation fence、scope/query 隔离、错误可见和关闭重开边界保留；在 `Unavailable` 且旧 generation 完全 quiesced 时，用户可通过 `retry-persistence` 和 `State::retry_persistence()` 重新启动有界 worker，默认 SessionOnly 或无显式路径不显示控件。错误摘要限制为 24 个字符并使用省略号。`efb2e96` 还验证 History worker 在 retry 后达到 Ready、保存 snapshot 并在关闭重开后恢复。`d6ca40f` 进一步让 `State::history_event_can_load_next()` 只在活动 event session 未完成且非 loading 时允许下一页；离线 fixture 无 session，不显示 `history-event-next`，真实首屏有 cursor 时显示，完成页隐藏。`fafe2b5` 对齐 History archive 行字段映射的 `source_id` 校验与 History 请求边界；`86d99a4` 保留远端刷新前的来源筛选，来源消失时才回退到 `All sources`；`118f067` 拒绝遗漏显式来源的 SourceBatch 回显；`1313178` 验证不同 `base_url` 的 History worker 缓存隔离；`c95ce72` 接入 registered History event 详情首屏和下一页；`8d7bf9a` 接通事件状态、旧结果 fencing，并在离开 History 时清理动态事件数据；`87d82bb` 修复 named History scene workspace；`820fcf5` 验证 hydration 保留 eventId；`f96345b` 和 `3017ec9` 完善紧凑 History 响应式布局；`8372771` 注册离线合成 `history-fixture` 场景，预置 article/event/source 和事件详情，并为 Feed 与事件详情文本启用按任意位置换行。事件行只保存在 State 内存，不写入 plain SQLite。主线不依赖 KeyProvider/Keychain，不显示 Lock/Unlock 控件，不接入正式账户。SQLCipher/Keychain/加密导出恢复只作为可选兼容能力和历史证据保留。真实 Rune AX 交互已通过；真实窗口初始尺寸约束已在 `7eede76` 验收；用户选择不要求手工改变尺寸，该项不属于当前验收；真实 `article-search` 只读请求已通过，`q=rust` 与 `q=rust&source=hackernews` 的公开样本均为 `event_ids=0`，因此未发送事件 GET。该结果属于公开测试数据限制；事件 endpoint 未执行，仅保留为可选后续审查，不作为当前 S2 必需验收。本地 contract/fixture 事件分页测试已完成。远端显式 opt-in 与 plain SQLite DiskFull→SIGKILL 组合验收已通过；后续聚焦完整服务兼容性、跨版本/跨设备 recovery、kernel panic/断电边界和更广泛 TS/Rust 差分。S2 仍未通过。

历史运行时代码基线为 `05e8b2e`（`test(storage): cover encrypted export restore roundtrip`；前置 `ed0b1f1`、`1ce6cc9`、`d1809f9`、`b262327`、`d1cbe98`、`90b6990`、`60a534d`、`3def26e`、`de862eb`、`314c525`）；S2 已完成 83 个前置切片，当前计数为 API 61、contract 53、storage 61、desktop 75。`8133bba` 对齐 ID、source ID、date 和 URL 的 160/128/4096 UTF-16 units 边界，`9a23254` 修正 trim 后日期计数；`f978b93` 的 selector-only expansion 与显式 source scope fail-closed、`02436ac`、`96fe1c2` 和 `cae460b` 的已完成边界保持不变。`13ac752` 已补充 request-aware unknown `error code` 回归；`314c525` 已统一 `WINDOW_MIN_SIZE` 与响应式阈值并补充窗口边界测试；`de862eb` 已允许显式 source 与 `column/type` selector 同发时的远端来源目录扩展，source-only 请求仍严格校验 returned/omitted source IDs；`3def26e` 已补充跨进程 History snapshot 可见性、scope 隔离和仅缓存清理回归。SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库 restore 和 explicit key rotation 已实现；实际 SQLCipher schema v1→v2 fixture 迁移和 restore 后 schema v1→v2 组合回归均通过，后者验证 cache/reading 保留、关闭重开、源文件字节不变和目标不以明文 SQLite 头开头；`05e8b2e` 进一步验证从 source encrypted DB 生成 backup、恢复到新 destination、destination snapshot 与关闭重开后的 snapshot 相等、source 与 backup 文件字节不变，以及临时路径清理。该确定性 encrypted export/restore/reopen 组合证据不等同 kernel panic、断电、跨设备 recovery 或完整主机故障恢复。加密 Storage 使用 DELETE rollback journal，真实隔离磁盘满恢复、d1809f9 的同目录 no-replace hard-link 发布、1ce6cc9 的 rekey 错误分类和 ed0b1f1 的进程 SIGKILL recovery 已通过，目标后来出现时不覆盖已有目标，hard link 是提交点，临时链接清理为 best-effort，同文件系统 hard-link 失败返回错误且目标不变；正式 service 常量 `com.bruceblink.siftivra.storage` 配合唯一临时 account 的隔离验收已通过。内部 plaintext compatibility snapshot 不属于安全导出，未来 encrypted JSON envelope 需独立 ADR 批准；正式应用 account、当前登录 Keychain/用户会话锁定与应用重启生命周期、kernel panic/断电、跨版本迁移和跨设备 recovery 尚未完成。2026-12-21 首次隔离磁盘满验收的失败证据仍保留：SQLCipher WAL 留下约 3.1 MiB 的部分内容，原 key 关闭重开返回 `EncryptedDatabaseRejected`；修复后真实复验已通过（16 MiB APFS、约 4 MiB reserve、`disk_full_attempt=62`，baseline cache/reading 保留）。2026-12-20 的多源和 selector 真实服务审查仍是低频只读证据，不代表全部来源或完整服务兼容。`clearCache` 保持禁止，unknown error code 已确定为 opaque forward-compatible、完整真实服务兼容性、export/import 跨版本迁移与完整 recovery、retention、内核崩溃、跨设备 recovery 和更广泛 TS/Rust 差分仍未完成；完整跨进程崩溃恢复、完整 History/事件兼容和 S2 仍未通过。

本轮公开服务兼容性扩展与 TS/Rust 差分审计已完成，但不等同完整兼容性。后续仍需完整来源矩阵、未覆盖 partial/error 向量、跨版本/跨设备 recovery、kernel panic/断电边界和完整测试套件；event endpoint 因公开样本没有 `eventId` 按当前范围跳过，手工改变尺寸不属于当前验收。S2 仍未通过。

## 2026-12-20 多源真实服务兼容审查

审查基于 HEAD `3d4bee0`（运行时代码基线 `74cfd81`），环境为 Rust `1.100.1`、`aarch64-apple-darwin`。使用临时 Rust audit harness、`UreqTransport`、`build_source_batch_request`、`decode_node`、`decode_sources` 和 `decode_batch_for_request`，请求均为低频只读；响应只在进程内解析，没有保存正文、token、Cookie 或真实账户数据。

| 请求 | 结果 |
| --- | --- |
| `GET /api/v1/node` | HTTP `200`，约 `13,701` bytes；`decode_node` PASS；`errors=0`；node identity/version 存在；endpoints `13`。 |
| `GET /api/v1/sources` | HTTP `200`，约 `12,913` bytes；`decode_sources` PASS；`errors=0`；来源 `56` 个，其中 enabled `56`、disabled `0`；columns `7` 个。 |
| `POST /api/v1/sources/batch` | 从已验证目录选择 `2` 个 enabled source，body 使用 `limit=20`、`latest=false`；HTTP `200`，约 `9,422` bytes；`decode_batch_for_request` PASS；`errors=0`；`requested/resolved=2/2`；返回 `2` 个 source、`40` 条 items、`unfiltered=50`、`partial=false`、`omitted=0`；两个 source 状态均为 `StaleCache`。 |

本次未携带认证头或 Cookie，未调用 refresh、maintenance、force、clearCache 或其他写入接口。该证据扩展到一次两源 batch 读取，但不代表完整来源兼容性；selector-only column/type expansion、显式 source scope 与 selector 同发时的 fail-closed 已在后续 selector 审查中验证，partial/error 响应、完整事件/历史接口和全部服务兼容向量仍未验证。S2 仍未通过。

## 2026-12-21 公开服务 node/sources/两源 batch 只读复验

复验基于当前 HEAD `83db5c0`，环境为 macOS arm64、Rust `1.100.1`、`aarch64-apple-darwin`。临时 harness 使用 `UreqTransport`、`decode_node`、`decode_sources`、`build_source_batch_request` 和 `decode_batch_for_request`。请求未携带认证头、Cookie 或 token，未调用写入、refresh、maintenance、force、clearCache 等接口；响应正文未保存，临时 harness 已删除。

| 请求 | 结果 |
| --- | --- |
| `GET /api/v1/node` | HTTP `200`，`13,701` bytes；`decode_node` PASS；id=`latestnews`、version=`0.9.3`、`errors=0`。 |
| `GET /api/v1/sources` | HTTP `200`，`12,913` bytes；`decode_sources` PASS；`56` 个 source、`disabled=0`、`errors=0`。 |
| `POST /api/v1/sources/batch` | 选择 `36kr-quick`、`36kr-renqi`，`limit=20`、`latest=false`；HTTP `200`，`14,206` bytes；`decode_batch_for_request` PASS；`requested/resolved=2/2`、`items=40`、`unfiltered=50`、`partial=false`、`omitted=0`、`errors=0`、`returned=2`。 |

该证据只证明 node、sources 和两源 batch 的公开只读路径兼容，不代表完整来源、事件、History、partial/error 或全部服务兼容性。S2 仍未通过。

## 2026-12-21 当前代码基线的单源 latest 与 History source/since 只读复验

复验基于代码基线 `1313178`（文档提交前的 HEAD `74f22a7`），环境为 macOS arm64、Rust `1.100.1`、`aarch64-apple-darwin`。两次临时 harness 均使用现有 request builder 和 request-aware decoder，未携带认证头、Cookie 或 token，未调用写入、refresh、maintenance、force、clearCache 等接口；响应正文只在内存解析，harness 已删除。

| 请求 | 结果 |
| --- | --- |
| 单源 SourceBatch `latest=true` | 先读取 `/api/v1/sources`，HTTP `200`、`12,913` bytes、`decode_sources` PASS；选择 enabled `hackernews` 后发送 `limit=20, latest=true`，HTTP `200`、`4,434` bytes、`decode_batch_for_request` PASS；`requested/resolved=1/1`、`items/unfiltered=20/30`、`partial=false`、`omitted=0`、`errors=0`、source status=`Success`。 |
| History `article-search` source+since | `/api/v1/node` HTTP `200`、`13,701` bytes、`decode_node` PASS、id=`latestnews`、version=`0.9.3`、`errors=0`；`/api/v1/sources` HTTP `200`、`12,913` bytes、`decode_sources` PASS、`56` 个 source、`56` 个 enabled、`errors=0`；使用动态 enabled source、`q=rust`、`since=1700000000000`、`limit=20` 请求，HTTP `200`、`190` bytes、`decode_article_search` PASS，`status=Ok`、`searchMode=Like`、`items/itemCount=0/0`、`errors=0`，source/since/limit 回显匹配，`event_ids=0`，未发送事件 GET。 |

该证据只覆盖单源 `latest=true` 和 History `source+since` 合法空结果，不代表完整来源、完整服务或 History/事件兼容。两次审查均未保存响应正文或真实账户数据。S2 仍未通过。


## 2026-12-20 selector 真实服务兼容审查

审查基于 HEAD `a30f7e1`（运行时代码基线 `cae460b`），使用 `UreqTransport`、`build_source_batch_request` 和 `decode_batch_for_request`，全部请求为低频只读。目录审查选择 enabled source `36kr-quick`、column `tech` 和 type `realtime`。响应只在进程内解析，没有保存正文、token、Cookie 或账户数据。

| 请求 | 结果 |
| --- | --- |
| explicit source + `latest=true` | HTTP `200`，约 `349` bytes；request-aware decode PASS；`errors=0`；`requested/resolved=1/1`；items/unfiltered `0/0`；`partial=false`；状态 `Empty`。 |
| explicit source + column/type | HTTP `200`，约 `110,285` bytes；服务把请求扩展为 `23` 个 source，`requested/resolved=23/22`、`partial=true`、`omitted=1`、`errors=5`；request-aware decode 因显式 source scope 与响应 source echo 不一致而 fail-closed。 |
| selector-only column/type | 不发送 `sources`，只发送 column/type、`limit=20`、`latest=false`；HTTP `200`，约 `109,983` bytes；`decode_batch_for_request` PASS；`errors=1`；`requested/resolved=23/22`；items/unfiltered `387/466`；`partial=true`、`omitted=1`；column/type echo 为 `tech`/`realtime`。 |

## 2026-12-21 当前 selector expansion 只读复验

复验基于当前运行时代码 `3def26e`（selector expansion 修复为 `de862eb`），环境为 macOS arm64、Rust stable `1.100.1`、`aarch64-apple-darwin`。临时 harness 使用 `build_source_batch_request`、`UreqTransport`、`decode_node`、`decode_sources` 和 `decode_batch_for_request`；未携带认证头、Cookie 或 token，响应只在进程内解析，harness 已清理。

`GET /api/v1/node` 返回 HTTP `200`，`decode_node` PASS；`GET /api/v1/sources` 返回 HTTP `200`，`decode_sources` PASS，目录有 `56` 个来源和 `7` 个 columns。选择 enabled source `36kr-quick`、column `tech` 和 type `realtime` 后，显式 source+selector 的 batch 请求返回 HTTP `200`、约 `113,215` bytes，`decode_batch_for_request` PASS；`requested/resolved=23/22`、`items/unfiltered=393/482`、`partial=true`、`omitted=1`、`errors=5`，column/type echo 为 `tech`/`realtime`，返回 `22` 个 source。该证据证明当前 decoder 接受合法的远端来源扩展；不代表完整服务兼容或完整 partial/error 向量。

该审查证明服务端会按 column/type 展开来源。客户端必须核验 column/type、since 和 limit echo；当请求同时包含显式 source 与 column/type selector 时，必须接受合法的远端来源目录扩展；source-only 请求仍必须严格校验 returned/omitted source IDs。该证据不代表完整服务兼容性；其他 column/type、完整来源目录、事件/历史接口和全部 partial/error 向量仍未验证。

## 2026-12-21 当前 HEAD 的 History 只读验收

审查基于当前 HEAD `9373a9a`，环境为 Rust stable `1.100.1`、`aarch64-apple-darwin`。临时 harness 使用 `build_article_search_request`、`UreqTransport` 和 `decode_article_search`，只发出一次低频只读请求：`GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`。请求未携带认证头或 Cookie，未调用 refresh、maintenance、force、clearCache 或其他写入接口。

| 项目 | 结果 |
| --- | --- |
| HTTP 状态 / 响应大小 | `200` / `7,928` bytes |
| 解码与契约校验 | `decode_article_search` PASS |
| 搜索状态 | `status=Ok`、`searchMode=Like` |
| 请求回显摘要 | query `4` 个 UTF-16 units；`limit=20`；`source`/`since` 未设置 |
| 结果摘要 | `items=16`、`itemCount=16`、`errors=0` |
| 事件请求 | 16 条结果均无 `eventId`，未发送事件 GET |

响应只在进程内解析，没有保存正文、token、Cookie 或账户数据。该证据只证明当前 article-search 只读路径通过，不代表完整 History/事件接口或完整服务兼容性；事件分页、其他查询条件、服务端 partial/error 向量和全部来源仍未验证。

## 2026-12-21 当前 HEAD `6debf3d` 的 History article-search 只读验收

审查基于当前 HEAD `6debf3d`（前置运行时代码基线 `8bf8453`），使用 macOS 上的 Rust 临时 harness。请求未认证且无 Cookie；harness 使用 `UreqTransport`、`build_article_search_request` 和 `decode_article_search`，只发出一次低频只读请求：`GET https://news.likanug.top/api/v1/articles/search?q=rust&limit=20`。

| 项目 | 结果 |
| --- | --- |
| HTTP 状态 | `200` |
| 解码与契约校验 | `decode_article_search` PASS |
| 搜索状态 | `status=Ok`、`searchMode=Like` |
| 结果摘要 | `items=16`、`itemCount=16`、`errors=0` |
| 事件请求 | `event_ids=0`，因此未发事件 GET |

响应只在进程内解析，未保存响应正文、token 或账户数据；未发写入、`maintenance`、`refresh`、`force`、`clearCache` 请求，harness 和 `/tmp` 临时文件已清理。该证据只覆盖 `article-search`；事件分页、其他查询条件、`partial`/`error` 响应和完整 History 兼容均未验证。S2 仍未通过。

## 2026-12-21 当前代码基线 `3017ec9` 的 `q=ai` History 只读复验

复验基于运行时代码基线 `3017ec9`，使用临时 Rust harness、`UreqTransport`、现有 request builder 和 request-aware decoder。请求均未携带认证头、Cookie 或 token，未调用写入、`refresh`、`maintenance`、`force`、`clearCache` 等接口；响应正文只在进程内解析，harness 已清理。

| 请求 | 结果 |
| --- | --- |
| `GET /api/v1/node` | HTTP `200`，`13,701` bytes；`decode_node` PASS；id=`latestnews`、version=`0.9.3`、`errors=0`。 |
| `GET /api/v1/sources` | HTTP `200`，`12,913` bytes；`decode_sources` PASS；`56` 个 source、`56` 个 enabled、`errors=0`。 |
| `GET /api/v1/articles/search?q=ai&limit=20` | HTTP `200`，`12,367` bytes；`decode_article_search` PASS；`status=Ok`、`mode=Like`（`searchMode=Like`）、`items=20`、`itemCount=20`、`errors=0`、`source`/`since` 未设置、`limit=20`、`valid_event_ids=0`。 |

本次未发事件 GET，因此不能据此验收真实事件 endpoint。该证据只覆盖 node、sources 和 `q=ai` 的 article-search 公开只读路径，不代表完整 History/事件兼容或完整服务兼容。S2 仍未通过。

## 2026-12-21 真实 macOS Keychain 验收

环境为 Rust stable `1.100.1`、`aarch64-apple-darwin`、macOS `27.2.1 arm64`，`keyring` `3.6.3` 使用 `apple-native`。临时 harness 使用唯一的临时 `service`/`account`，不接触正式 Siftivra 条目。

| 项目 | 结果 |
| --- | --- |
| `set_secret` | 32-byte OS-random secret 设置成功。 |
| `get_secret` | 连续两次读取逐字节匹配，结果稳定。 |
| `delete_secret` | 删除成功；删除后读取返回 `NoEntry`。 |
| harness 与 secret | harness 仅在 `/tmp` 使用；secret 未保存，执行后已清理。 |
| 未执行 | 系统锁定/解锁、应用重启、正式 `service`/`account`。 |

该证据只证明临时 Keychain 条目的设置、稳定读取和删除边界，不代表系统锁定/解锁、应用重启或正式 Siftivra Keychain 生命周期已经验收。

## 2026-12-21 临时 Keychain 锁定、解锁和进程重启复验

在同一环境中创建临时 Keychain `/tmp/siftivra-acceptance-<pid>.keychain-db`，将其临时加入用户搜索列表并设为默认条目。测试结束后恢复原来的 login Keychain 搜索列表和默认设置。

| 项目 | 结果 |
| --- | --- |
| 独立进程 set/get | 通过；`set_secret` 后由独立 cargo 进程读取两次，均为逐字节匹配。 |
| 临时 Keychain 锁定 | 通过；锁定临时 Keychain 后，新的 cargo 进程读取以非零状态失败。 |
| 临时 Keychain 解锁 | 通过；解锁后新的 cargo 进程读取恢复并逐字节匹配。 |
| 删除和清理 | 通过；凭据删除成功，临时 Keychain、harness 和残留凭据均已清理，原用户 Keychain 设置已恢复。 |
| 未执行 | 真实应用 account、当前登录 Keychain 的锁定/解锁和用户会话锁定。 |

该复验只证明临时 Keychain 的跨进程读取、锁定拒绝和解锁恢复边界。正式 service 字符串和唯一临时 account 的单独复验见下节；真实应用 account 或系统登录 Keychain 生命周期仍未验收，S2 仍未通过。

## 2026-12-21 正式 Keychain service 与实际 KeyProvider 隔离复验

环境为 Rust stable `1.100.1`、`aarch64-apple-darwin`、macOS `27.2.1 arm64`，`keyring` `3.6.3` 使用 `apple-native`。本次直接引用 `apps/desktop/src/key_provider.rs` 的 `PlatformKeyProvider`，通过 `StorageKeyProvider::get_or_create(profile, account_scope)` 使用仓库正式 service 常量 `com.bruceblink.siftivra.storage`、唯一临时 profile/account 和临时 Keychain；未接触真实应用 account 或用户凭据。

| 项目 | 结果 |
| --- | --- |
| 独立进程写入 | 通过；独立进程写入 encrypted DB 和 reading state，返回 `write-ok`。 |
| 关闭重开读取 | 通过；另一独立进程关闭后重开并读取，返回 `read-ok`。 |
| 临时 Keychain 锁定 | 通过；锁定临时 Keychain 后返回 `locked-rejected`。 |
| 临时 Keychain 解锁 | 通过；解锁后读取恢复并返回 `read-ok`。 |
| 删除和 NoEntry | 通过；删除后读取返回 `delete-no-entry`。 |
| 登录 Keychain 恢复和清理 | 通过；原 `login.keychain-db` 搜索列表和默认设置已恢复，临时 Keychain、harness、凭据和 `/tmp` 均无残留。 |
| 未执行 | 真实账户和登录会话。 |

该证据证明实际 `PlatformKeyProvider`/`StorageKeyProvider` 路径在正式 service、临时 profile/account/keychain 和独立进程边界上的隔离行为；真实账户和登录会话仍未测试。

## 2026-12-21 当前 Cargo desktop 的多 profile/account Keychain 验收

在当前运行时代码基线 `b262327` 上，使用 desktop Cargo 测试上下文直接调用实际 `PlatformKeyProvider`/`StorageKeyProvider` 路径。测试使用临时隔离 Keychain、正式 service `com.bruceblink.siftivra.storage` 和两个独立的 profile/account 身份；Cargo 测试结果为 `1 passed, 75 filtered`。

| 项目 | 结果 |
| --- | --- |
| 同一 identity 的新 provider | 通过；同一 profile/account 创建密钥后，由新的 provider 实例读取，密钥逐字节复用。 |
| 不同 identity 的密钥隔离 | 通过；两个 profile/account 取得的密钥不同。 |
| 临时 Keychain 锁定 | 通过；锁定后新的 provider 返回 `SecureStore`。 |
| 临时 Keychain 解锁 | 通过；解锁后读取恢复并取得原密钥。 |
| Keychain 设置和清理 | 通过；恢复原 `login.keychain-db` 搜索列表和默认设置，临时 Keychain、测试 harness、临时测试模块和 `main.rs` 声明均已移除，未发现 `/tmp` 残留。 |
| 未执行 | 真实应用 account、真实登录 session，以及当前登录 Keychain 或用户会话的应用生命周期。 |

该证据补充了当前 Cargo desktop 的多 profile/account 密钥复用和隔离边界。真实应用 account/login session 仍未测试，不能据此声称正式账户生命周期或完整 S2 已验收。

## 2026-12-21 隔离真实磁盘满验收（首次运行，历史失败）

环境为 macOS arm64。使用隔离的 16 MiB APFS image `/Volumes/SiftivraFault`，真实填充过程触发 `ENOSPC`/`StorageFull`。

| 项目 | 结果 |
| --- | --- |
| 第二次填充与 baseline | 保留约 4 MiB 可用空间时，SQLCipher DB baseline 写入成功。 |
| 数据库写入故障 | 第 50 次 DB put 真实触发 `disk_full_attempt=50`。 |
| 关闭重开 | 关闭后使用原 32-byte key 重开返回 `EncryptedDatabaseRejected`。 |
| 旧数据保留 | 验收失败；旧数据保留未通过，不能声称 recovery 通过。 |
| 清理与影响 | DB、filler 和 image 已删除；`disk6` 已卸载；`df` 确认系统盘未受影响。 |

该证据保留为首次运行的失败记录。真实磁盘满已触发，但 SQLCipher WAL 留下部分内容，关闭重开未恢复旧数据。后续修复和复验见下节。

## 2026-12-21 隔离真实磁盘满修复后复验

环境为 macOS 27.2.1 arm64、Rust stable 1.100.1、`aarch64-apple-darwin`。在隔离的 16 MiB APFS image `/Volumes/SiftivraFault` 中保留约 4 MiB 可用空间，真实填充触发 `ENOSPC`/`StorageFull`；第 62 次数据库写入触发 `disk_full_attempt=62`。

首次失败的数据库留下约 3.1 MiB 的部分 SQLCipher WAL，原 key 关闭重开返回 `EncryptedDatabaseRejected`。修复后，加密 Storage 使用 SQLite `DELETE` rollback journal，明文 Storage 继续使用 WAL。复验关闭 Storage、释放 filler 后，使用原 32-byte key 重开成功；baseline cache 和 reading state 均保留。数据库、filler 和 image 已清理，`disk6` 已 eject，系统盘未受影响。

该真实隔离磁盘满恢复验收已通过。写入中断和受控崩溃重开复验见下节；内核崩溃、跨版本迁移和完整导出恢复仍需单独验收，S2 仍未通过。

## 2026-12-21 隔离真实写入中断与受控崩溃重开复验

环境为 macOS `27.2.1 arm64`、Rust stable `1.100.1`、`aarch64-apple-darwin`。两个场景均使用隔离的 16 MiB APFS image；原 32-byte key 仅在 harness 进程内使用。

### 写入中断

写入 `10 MiB` filler 后约 `5.6 MiB` 可用空间。writer 在 `in_write:1` 状态写入 `14 MiB` payload；强制卸载卷导致进程以 `SIGKILL (137)` 结束。重新挂载并释放 filler 后，使用原 key 重开成功，baseline cache/reading 保留，interrupted row 不存在。

### 受控崩溃

真实返回 `SQLITE_FULL`，marker 为 `error:0/DiskFull`，进程 abort 状态为 `134`。释放 filler 后使用原 key 重开成功，baseline 保留，失败 row 不存在。

### 边界和清理

另一次无 filler 的 kill 在 `in_write:0` 后该行已经提交。该次只记录为提交边界，不算失败事务恢复证据。所有场景结束后均执行 `diskutil eject /dev/disk6`；临时 image 和 harness 已删除，无残留进程或卷。

真实隔离磁盘满、写入中断和受控崩溃重开已通过；内核崩溃、跨版本迁移、完整导出恢复、正式 Keychain `service`/`account`、Keychain system lock/unlock/app restart lifecycle 和跨设备 recovery 仍未完成，S2 仍未通过。

## 2026-12-22 Rust 原生数据源适配与桌面联调增量

本轮完成三个已审核来源的 Rust 原生软件切片。实现没有逐行翻译 LatestNews TypeScript，也没有打开真实网络任务。

- GitHub：`GitHubRepository`、`GitHubEndpointKind` 和 `GitHubPageRequest` 表达仓库、release/commit endpoint 和分页请求；API 页大小限制为 `1..=100`，Atom endpoint 不伪造 API 分页；跨页合并按输入顺序保留、按规范 URL 去重，并拒绝 source/parser identity 不一致和总条目超过上限。
- Rust Blog：`RustBlogFeed::{Main,InsideRust,Tag}` 表达官方 feed；tag slug 使用受限的小写 ASCII 规则；endpoint 只构造 `blog.rust-lang.org` HTTPS feed；文章 URL 必须保持官方 host，正文、描述、作者和 descendants 在 source boundary 清除。
- 桌面联调：fixture 使用 `RustBlogFeed::Main`，Hacker News 继续使用官方两步 API 合成响应，并增加 GitHub release parser→contract→core→Feed 回归。桌面显示层把通过契约归一化的 Unix 秒/毫秒转换为有界 UTC RFC 3339；非法、越界和缺失值不伪造时间。

本轮本地验证命令及结果：

```text
cargo fmt --all -- --check                         PASS
cargo test -p siftivra-crawler --locked -- --test-threads=1  73/73 PASS
cargo test -p siftivra-crawler-transport --locked -- --test-threads=1  12/12 PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1  117/117 PASS
cargo test --workspace --locked -- --test-threads=1  PASS
cargo clippy --workspace --all-targets --locked -- -D warnings  PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings  PASS
git diff --check                                      PASS
```

三项来源仍为 `reviewed`，没有人工 rights approval，也没有创建默认网络任务。真实来源请求、生产配额、HTTPS/TLS、DNS/IP rebinding、真实 source UI opt-in、原生窗口拖动和完整服务故障矩阵未执行；这些事实不阻塞当前软件切片，但不能写成已通过。S2 仍未整体完成。

## 2026-12-22 当前提交 Rune headless UI 验收

在提交 `aef0179`、macOS `27.2.1 arm64`、Rust stable `1.100.1`（`aarch64-apple-darwin`）上运行以下命令：

```text
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-1920.png --size 1920x1080 --chrome --tree /tmp/siftivra-final-1920.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-960.png --size 960x640 --chrome --tree /tmp/siftivra-final-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-720.png --size 720x480 --chrome --tree /tmp/siftivra-final-720.json
```

| viewport | tree warnings | traffic-light overlap |
| --- | --- | --- |
| `1920x1080` | `[]` | `0` |
| `960x640` | `[]` | `0` |
| `720x480` | `[]` | `0` |

默认截图显示 `4 visible`、`Local fixture refreshed.`、三项来源 `Reviewed · approval required · metadata-only`，以及 `2026-12-20T02:45:00Z` 等 RFC 3339 UTC 时间。该检查提供 headless 软件渲染证据，不证明原生拖动窗口尺寸操作。真实来源请求、权限批准和显式 source UI opt-in 仍未执行；S2 仍未整体完成。

## 2026-12-22 Hacker News 请求计划与运行时到 UI 联调增量

本轮补充两个纯软件边界。`HackerNewsEndpoint` 和 `HackerNewsRequestPlan` 固定官方 `topstories.json` 与 `item/<positive-id>.json` URL，使用独立的 topstories/item parser identity，限制 `u64` 正整数 ID、请求数量和路径边界，并保留输入顺序与重复诊断。请求计划只描述请求，不打开 socket、不重试、不批准来源。

桌面测试只在 dev-dependency 中使用 `siftivra-crawler-transport`。测试构造合成 approved+opt-in GitHub release endpoint，执行 `SourceRegistry → CrawlerRuntime::start/finish → CrawlerOutcome → outcome_to_feed_result → contract/core FeedItem`，并核验 item 与 cursor。默认 UI fixture 仍保持离线，不创建真实网络任务。

本轮验证命令及结果：

```text
cargo fmt --all -- --check                                      PASS
cargo test -p siftivra-crawler --locked -- --test-threads=1      80/80 PASS
cargo test -p siftivra-crawler-transport --locked -- --test-threads=1  12/12 PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1  118/118 PASS
cargo test --workspace --locked -- --test-threads=1              PASS
cargo clippy --workspace --all-targets --locked -- -D warnings  PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings  PASS
git diff --check                                                   PASS
```

真实网络/TLS、逐端点 rights approval、source UI opt-in、生产配额、服务端故障矩阵和原生拖动仍未执行；这些项不能写成已通过，S2 仍未整体完成。

## 2026-12-22 Typed reviewed source catalog 增量

`926fbea` 新增类型化的 `reviewed_source_catalog`。目录使用现有 source-specific descriptor 生成稳定元数据，覆盖 Hacker News `topstories/item`、GitHub `release/commit` API 与 Atom、Rust Blog `main/inside/tag` endpoint，并保留 source ID、endpoint ID、host、URL 和 parser identity。

所有定义保持 `Reviewed`、`metadata-only`、`approval_required=true` 和 `schedulable=false`。目录不创建 `SourceRegistry` endpoint，不构造 `CrawlerRuntime`，不执行网络 I/O；逐端点 rights approval 和用户显式 opt-in 仍是后续独立步骤。

本地验证结果：crawler tests `80/80`、crawler transport `12/12`、desktop tests `118/118`，workspace tests、workspace/desktop strict Clippy、fmt 和 `git diff --check` 通过。真实来源请求、TLS/DNS、权限批准和 source UI opt-in 仍未执行。

## 2026-12-22 Rune UI 第一批 OpenCode 风格重构

本轮只借鉴公开 OpenCode Rune 的工作台交互原则，没有复制其源码、测试、素材或品牌。Siftivra 继续使用 AGPL-3.0-only。

- 来源范围栏、工作区导航、Feed 时间线和详情检查器的层级已重新整理。
- 来源与工作区选中态使用细边框和语义 label，Feed 行与阅读动作减少高饱和蓝色填充。
- hero、命令条和详情表面降低间距与圆角；未选文章时详情检查器显示紧凑空状态。
- 远端地址、Discover 和 Connect 控件移动到侧栏 `Remote opt-in` 上下文，默认离线 fixture 和显式 opt-in 业务行为保持不变。
- Feed 筛选、键盘选择、Enter 外链、Escape 清除选择、阅读状态、crawler status 和响应式断点保持不变。

当前软件验收结果：

```text
cargo fmt --all -- --check                                      PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1  118/118 PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings  PASS
cargo test --workspace --locked -- --test-threads=1              PASS
cargo clippy --workspace --all-targets --locked -- -D warnings  PASS
git diff --check                                                   PASS
```

Rune headless `1920x1080`、`1280x820`、`960x640`、`720x480` viewport 均正确，tree `warnings=[]`，交通灯重叠均为 `0`。该证据属于软件渲染检查，不证明原生拖动尺寸操作。真实来源请求、rights approval、source UI opt-in 和生产网络仍未执行；S2 仍未整体完成。

## 文档检查

```sh
git diff --check
```

本次文档编辑已完成 UTF-8/LF 与 `git diff --check` 检查；提交状态以交付记录为准。

## 本轮 SourceBatch 本地端到端软件回归

新增 `crates/siftivra-api/tests/source_roundtrip.rs`，把只读 SourceBatch 的
builder、`FixtureTransport` 和 request-aware decoder 放入同一条本地回归路径：

- `latest=true`、显式 source、column/type selector、since 和 limit 的 JSON wire
  keys、RequestId、响应 echo 和 decode 全部匹配；
- selector-only `latest=true` 的 partial 响应保留 omitted source 和未知 error code，
  request-aware decode 成功；
- 篡改 column echo 后 fail-closed。
- SourceItems 的 `latest=true` GET query、source/since/limit echo 和 stale-cache error
  diagnostic 通过；source echo 不一致时 fail-closed；缺失 since/limit 只在调用方没有
  发送对应参数时兼容，调用方发送参数而响应缺失时拒绝。
- SourceItems 和 SourceBatch 的 raw `limit=101` round-trip 均验证 builder 将 wire
  limit 和 response echo 规范化为 `100`，request-aware decoder 成功。

本地验证：`cargo test -p siftivra-api --locked -- --test-threads=1` 为 `77` 个测试通过，
`cargo clippy -p siftivra-api --all-targets --locked -- -D warnings` 通过，且
`cargo fmt --all -- --check`、`git diff --check` 通过。该切片只使用内存 fixture，
不访问真实服务、不改变 LatestNews 契约，也不代表生产 HTTPS/TLS、DNS 或完整远端矩阵已通过。

## 2026-12-24 History 搜索与事件分页端点隔离

代码提交 `c72c647809e4764ca78840340649b791b02523ba` 已推送到 `origin/main`。History 搜索响应携带规范服务地址和查询词，应用结果时会核验它们仍匹配当前 workspace、服务地址和查询词。事件首屏和后续分页使用这次成功搜索绑定的服务地址；地址变化时不发送跨端点事件请求，已在途的事件响应也会因地址变化被丢弃，原事件页和游标保持可用。

环境为 macOS `27.2.1`（build `26B131`、ARM64）、Rust `1.100.1`、Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。与提交匹配的隔离桌面候选 SHA-256 为 `b9c511bae41b70e4b0decd4603eab52d9bb8bcacd05cd8d91296d80534a3c3b0`。隔离候选与主线基线相比只纳入该提交的 11 个文件变更。完整验证结果如下：

```text
cargo fmt --all -- --check                                                    PASS
cargo clippy --workspace --all-targets --locked -- -D warnings              PASS
cargo build --workspace --locked                                             PASS
cargo test --workspace --locked -- --test-threads=1                         338/338 PASS
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check                PASS
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked  PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings  PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1  185/185 PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked history_ -- --test-threads=1  37/37 PASS
cargo build --manifest-path apps/desktop/Cargo.toml --locked                PASS
git diff --check                                                             PASS
```

macOS 原生窗口使用隔离应用 bundle 和本地 mock 服务 `127.0.0.1:60990`。查询 `rust` 返回一条带 `event-1` 的历史文章。应用成功加载事件首屏后，将服务地址改为 `http://127.0.0.1:60990/alternate` 并点击下一页。界面显示 `history event endpoint changed; search again`，并保留原事件文章。访问日志只有两次直接 mock 冒烟 GET、一次 History 搜索 GET 和一次事件首屏 GET。分页没有向 `/alternate` 发出请求。测试命令为 `python3 -u -m http.server 60990 --bind 127.0.0.1 --directory /tmp/siftivra-history-native-fixture-aefs4x6a`。应用和本地服务在检查后均已退出。

本结果只证明当前提交的软件检查和这一项 macOS 原生窗口 History mock 交互。它没有复验真实服务、其他操作系统、VoiceOver、IME、发布包、完整 U5/U6 或整个 S2；这些验收状态继续保持各自记录的值。

## 2026-12-24 SourceBatch 来源缺失诊断与请求范围

提交 `bc82dc2eea6cbad2836895645088be511e4617a5` 修正 request-aware
SourceBatch 解码器的显式来源缺失处理。固定 LatestNews revision
`de296df70c427be159539793e03f533a9208a96a` 会将无效或不可用的显式来源从
`filters.sourceIds` 中省略，在 `requestedSourceCount` 中计数，并在 `errors` 中返回对应
`sourceId`。解码器现在只在每个未回显的显式来源都有精确匹配的来源诊断且来源计数足够时接受
该部分响应。诊断缺失、通用诊断、诊断指向其他来源、计数不足和无 selector 请求外来源仍拒绝。
响应来源集合、selector、since、limit 和其余 request echo 校验仍然生效。

旧解码器的本地红测在 `decode_batch_for_request` 返回 `InvalidBatchMeta` 时失败。修复后的
contract 回归和完整 `FixtureTransport` → request-aware decoder 回归通过。验证环境为 macOS
`27.2.1` ARM64 和 Rust `1.100.1`。提交 SHA 为 `bc82dc2eea6cbad2836895645088be511e4617a5`，
并已推送到 `origin/main`。

```text
cargo test -p siftivra-contract -p siftivra-api --locked -- --test-threads=1  141/141 PASS
cargo clippy -p siftivra-contract -p siftivra-api --all-targets --locked -- -D warnings  PASS
cargo fmt --all -- --check                                                        PASS
git diff --check                                                                  PASS
cargo test --workspace --locked --quiet -- --test-threads=1                       340/340 PASS
cargo clippy --workspace --all-targets --locked -- -D warnings                   PASS
cargo build --workspace --locked                                                 PASS
```

该修复只增加固定来源诊断缺失场景的兼容性，未访问真实服务、未更改 LatestNews 仓库和
服务端契约。它不证明完整来源矩阵、全部 selector 组合或 S2 整体通过。

## 2026-12-24 SourceBatch stale-cache 状态显示

提交 `b8e25ee8876cd26cda46e8fda880663936482cc9` 将完整 SourceBatch 中带有效文章的
`stale-cache` 和 `degraded-cache` 状态映射到 `FeedStatus::Stale`，并显示
`Stale cache · refresh recommended`。映射读取已验证来源状态，未用本机当前时间推算新鲜度。
partial 和错误诊断沿用现有优先级并保留旧 Feed。合法空响应仍为正常远端刷新结果。兼容 API
`load_remote_items` 仍返回通过验证的陈旧文章。与状态和文章组合方式的对照基线为 [固定
LatestNews revision `de296df70c427be159539793e03f533a9208a96a`](https://github.com/bruceblink/LatestNews/blob/de296df70c427be159539793e03f533a9208a96a/src/routes/feed.tsx)。

环境为 macOS `27.2.1` ARM64、Rust `1.100.1`、Rune revision
`32ca207562f0f043d00773373f914f389ac7dc34`。隔离构建程序 SHA-256 为
`bbe928501823027dba8a9a351fb41c869d28c7e719003d1a8b2de431b2b88486`。四条新增 SourceBatch
状态回归和完整 desktop 串行测试 `189/189` 通过。workspace 的 `340/340` 是根工作区测试
候选结果。以下 desktop 检查通过：

```text
cargo +1.100.1 fmt --manifest-path apps/desktop/Cargo.toml -- --check  PASS
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets  PASS
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings  PASS
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1  189/189 PASS
cargo build --manifest-path apps/desktop/Cargo.toml --locked  PASS
git diff --check  PASS
```

本地 SourceBatch 服务使用只读容器和合成文章数据。镜像为本机 ARM64
`nginx:1.31.9-alpine`，image ID 为
`sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`。容器通过
`127.0.0.1:61004` 接收请求。`health` 健康检查通过，五种 SourceBatch POST 场景均返回
HTTP `200`，错误方法返回 `405`，未定义路径返回 `404`。测试覆盖正常响应、stale-cache、
degraded-cache、合法空响应和 partial 响应。

Computer Use 在 macOS 原生窗口依次触发正常刷新、保存文章、stale-cache 刷新、partial
响应和正常恢复。stale-cache 与 partial 提示准确，已选文章和 `Saved 1` 状态均保留；恢复
响应后陈旧或部分提示消失。Headless 结构/截图取自相同的 mock 数据。`stale` 视图
`1920×1080` 的 tree SHA-256 为
`e3a1056f37f272b3bdecc4f7e416e2a22b35f5524d79621ced48b45a6970c921`，PNG SHA-256 为
`7f7ffefd2d0c02b0f8b21cac5b78997074e3b7e2de495621ae3cd09cb3af190f`。最小窗口
`960×640` 的 tree SHA-256 为
`5d707c53da20e4fb5b52087a2d1cb0a9afd11321c3e4715f080e3be28f54b68d`，PNG SHA-256 为
`623943a8a4fafb7f1c9e6b2d10c72f4a891a18ee8a9fb62903a01c00f5f3fdec`。

本次 partial 响应仍暴露一项已有的长诊断文字越界。`1920×1080` 视图的 notice 超出父区域
约 `246.7pt`。相同问题在之前的 `552f94d0...` 布局版本也出现，见
`/tmp/siftivra-cache-acceptance.il9mjc/baseline-partial.json`。该问题不影响本次状态映射和
旧 Feed 保留测试，也不能据此标记 partial 长文本布局通过。记录完成时，本地 Docker mock
仍为后续界面验收运行。后续 UI 提交 `5d813bb77f6aedf1104f47c0e939e1d142247937` 修复了
长诊断宽度越界。macOS 宽窗实机检查显示两行完整的 `role=status` 诊断，旧 Feed 和
`Saved 1` 状态仍保留。`1920×1080` 和 `960×640` 软件检查的结构场景没有预置旧 Feed。
这两项检查确认诊断换行为两行，未超出提示面板，且结构树 `warnings=[]`。后续详情见
[栏头对齐与状态诊断换行验收](ui/53-sidebar-theme-and-reader-layout.md)。

UI 验收结束后，已运行
`docker compose -p siftivra-cache-acceptance -f <mock目录>/compose.yaml down --remove-orphans -t 2`。
检查确认该 Compose 项目的容器、网络均已移除，`127.0.0.1:61004` 不再监听。

上述结果只覆盖本地 SourceBatch wire status、界面状态转换和本轮 macOS mock 交互。它不证明
服务端 freshness header、真实服务时钟、缓存年龄、其他平台或 U5/U6；S2 整体保持未通过。

## 2026-12-24 Feed 响应请求范围核验

代码提交 `142c32e2c643d42b5209de5ad96eb531add97e33` 已推送到 `main`。桌面候选二进制 SHA-256 为 `9df8bb574e1ea88ace1d8b081bd267ac9f07023ceb9c743dc4e773016cb8e1a4`。Feed 响应现在携带请求开始时规范化的服务地址和原始来源筛选。来源发现响应携带请求开始时的规范化服务地址。请求完成后，应用先核对这些值再更新状态。服务地址或 Feed 来源筛选已变更时，界面显示重新发起操作的诊断，保留原文章、来源列表、选中项和阅读状态。等价的尾部斜线写法仍通过核验。用户需要再次显式执行 Connect 或 Discover 才会请求新地址。

对照基线为 `8b58f53dcd13197fedd4044655a1e766065491eb`，基线桌面二进制 SHA-256 为 `4a991d32e486f2cd458201808a77273e642b3c9d6c3a914f0ad6519eb7c658c9`。

修复前新增的四项延迟 HTTP 回归中有三项按预期失败，定向测试为 `7/10`。失败分别覆盖请求等待时修改服务地址、修改 Feed 来源筛选，以及修改来源发现服务地址。尾部斜线规范等价地址用例通过。修复后增加筛选变化时来源发现仍成功的用例，`remote_transport_tests` 为 `11/11`，桌面串行测试为 `194/194`。

验证环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。根工作区 fmt、严格 Clippy、build 和串行测试均通过，根工作区测试为 `340/340`。桌面 fmt、all-targets check、严格 Clippy、build 和串行测试均通过。视觉 Python 测试为 `53/53`，UI token 审核扫描 `47` 个非注册表 Rust 文件并通过，`git diff --check` 通过。

本地合成 mock 使用 ARM64 `nginx:1.31.9-alpine`，镜像 ID 为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，绑定 `127.0.0.1:61005`。隔离 Feed 响应延迟约 `11` 秒，来源目录响应延迟约 `13` 秒。修复前原生窗口的 /old Feed 响应在界面已改为 /new 后覆盖四篇现有文章。修复后用同一场景复验，旧结果显示 `remote feed scope changed; refresh again`，原四篇文章、已选文章和 `Saved 1` 仍保留。手动 Connect 后，界面加载 /new 下的 `B explicitly refreshed article`。旧地址的来源发现响应显示 `source discovery scope changed; discover again`，保留原来源与文章。手动 Discover 后才加载 `B mock source`。

原生复验只在地址变化时检查 Feed 和 Discover。Feed 来源筛选变化、等价尾部斜线和 Discover 期间的来源筛选变化由软件回归检查。请求访问日志位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-remote-scope-7kkzbxdz/mock-requests.log`，SHA-256 为 `83ad81a551dcc7807440b9a47e623710457f0936e119fd0e7ede275c9de0559c`。编辑地址未触发额外请求。验收后已退出隔离应用并删除 mock 容器和 Compose 网络，端口无残留。本轮没有访问真实服务。完整 S2、U5 和 U6 仍未完成。

复跑命令如下。mock Compose 文件和测试响应位于本机验收临时目录。

```sh
cargo test --manifest-path apps/desktop/Cargo.toml --locked remote_transport_tests:: -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
cargo test --workspace --locked --quiet -- --test-threads=1

docker compose -p siftivra-scope-check -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-remote-scope-7kkzbxdz/compose.yaml up -d --pull never --wait --wait-timeout 35
docker compose -p siftivra-scope-check -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-remote-scope-7kkzbxdz/compose.yaml down --remove-orphans -t 2
```

回退该实现可以运行 `git revert 142c32e2c643d42b5209de5ad96eb531add97e33`。

## 2026-12-24 阅读状态按服务端点隔离

代码候选 `0a1e693c459613e172475f33852ed6b89d568bed` 将远端文章的阅读状态按规范化服务地址分开。服务地址以 `desktop-endpoint-v1:` 和 SHA-256 摘要构成范围标识。完整或陈旧的 Feed 响应、成功的 History 搜索，以及已经验证的 History 缓存恢复，会使用对应服务的范围。只编辑服务地址、部分响应或失败响应时，应用保留当前显示内容的阅读范围。来源目录刷新不改变文章的阅读范围。切换服务时，应用清除上一服务的选中行和滚动位置。同一服务的正常刷新保留它们。

本地数据继续使用原有 `desktop/local/default` 范围。原有 SQLite 行没有来源服务字段，因此不能判断它们属于哪个远端服务。本次没有迁移或重写这些行。两个原有行都已在原范围保留。本次没有改变 SQLite schema。已使用这份旧数据库分别写入 A 和 B 服务的同 ID 阅读状态。新服务记录按 `desktop-endpoint-v1:` 范围各自保存。重开后，两项新状态分别恢复。

验证环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。代码候选程序 SHA-256 为 `98a905f6ba38ed1a626060f9e10e59d8036ee1bb5f8f76a28b21d32c3663eb81`，前一代码基线 `697c3a3c16ebc6cf504452d8c3399bb520e10910` 的程序 SHA-256 为 `9df8bb574e1ea88ace1d8b081bd267ac9f07023ceb9c743dc4e773016cb8e1a4`。根工作区格式、全 target 检查、严格 Clippy、构建和串行测试通过。根工作区测试为 `343/343`。桌面格式、全 target 检查、严格 Clippy、构建和串行测试通过。桌面测试为 `200/200`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `50` 个非注册表 Rust 文件并通过。

macOS 实机使用本地 A/B mock 和原有隔离 SQLite 数据库验证。先确认本地旧文章仍显示 `Saved`。同一 mock 在基线版本中复现了问题。保存 A 的文章后，B 返回的同 ID 文章继承了 `Saved` 状态和 A 文章的选中状态。候选版本中，A 服务返回一篇未读文章并保存后，修改 B 地址不会改变当前文章状态。显式连接 B 后，B 返回的同 ID 文章显示 `Unread`，且没有继承 A 的选中状态。随后先将 B 文章标为 `Read`，再将它隐藏。退出并重开应用后，B 仍显示在隐藏列表。返回 A 后，A 文章仍为 `Saved`。A 的 History 搜索结果也显示 `Saved`。返回本地 Feed 后，旧文章仍为 `Saved`。上述检查没有请求真实 LatestNews 服务。

同一隔离数据库的检查结果为 `PRAGMA quick_check=ok`，schema version 为 `2`。两条原有 `desktop/local/default` 记录与验收前逐字段相同。后台单个有界 worker 按账户和 profile 最多读取 `100000` 条跨节点阅读状态，并在每条写入命令中携带目标范围。新增记录分别属于 A 和 B 的 SHA-256 范围，状态为 `Saved` 和 `Hidden`。基线记录与最终记录副本分别位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-reading-scope-bvd8yilv/baseline-reading-records.json` 和 `candidate-reading-records.json`。SHA-256 分别为 `8046e1d112234ef6296074228634e1ad54489777d4518fa4cfebf6fb08be48b9` 和 `e9b42f97b295b0286a6d66c64564c91e35e4d344e1a755f27247a5c30f66ebc1`。

本地 mock 为 ARM64 `nginx:1.31.9-alpine`，镜像 ID 为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，只绑定 `127.0.0.1:61006`。HTTP 访问日志的 SHA-256 为 `b1f0d796b9ffa2f2f23de455f31eea69f1d24ba400c85cfdbb81acbce5afd4c3`。应用关闭后，mock 容器、Compose 网络和本地监听端口均已清理。

U3 宽窄窗口、主题和工作区离屏矩阵为 `50/50`，正式 manifest SHA-256 为 `e92c9de0520183c8bb1e2035c84f8224c9c15fe62579b1354e392fbeb09a7a90`。文章详情与阅读操作离屏矩阵为 `4/4`，manifest SHA-256 为 `68ff69e39523558e9ba6b55548726a21a12fac1045f85df4a227e56b8b1f6f55`。两份 manifest 都绑定候选提交和固定 Rune revision。离屏采集各自保留 `native=NOT_RUN`。原生窗口交互结果按上文单独记录。采集根目录为 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-reading-scope-bvd8yilv/`。

主要复跑命令如下。

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked --quiet -- --test-threads=1

cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target

PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
```

需要回退该项代码时可以运行 `git revert 0a1e693c459613e172475f33852ed6b89d568bed`。本项没有完成完整 S2、U5 或 U6 验收。其他平台和辅助技术检查仍待执行。

## 2026-12-24 History 缓存新鲜度与启动恢复

代码提交 `5c2ec3cb0d1b2f752469c3ec8bd1c2c19a8631e6` 已推送到 `main`。桌面候选二进制 SHA-256 为 `404c28b636f36682c47ed58a199d0d332a8822f3d67329f8d94b3e25632af301`。本切片按现有 `CachePolicy` 读取已保存的 `fetched_at_ms`。缓存不超过 7 天时标为已保存。缓存超过 7 天时仍可用于本次失败回退，并显示陈旧标记。时间戳超前当前时间 60 秒以上时拒绝显示。边界值由确定性测试覆盖。

每次 History 搜索都保存请求票据、规范化服务地址和完整搜索条件。较早搜索的缓存无法覆盖新搜索。用户取消搜索、切换工作区或编辑请求条件后，尚未返回的旧缓存不会再显示。用户仍在 History 工作区内编辑搜索条件时，已经显示的文章会保留，并标注来自上一搜索范围。当前请求成功返回时，网络结果优先应用。合法空结果也会清除当前旧文章和缓存状态提示。网络请求先失败且请求范围仍一致时，应用可以显示本地文章。错误提示保留网络失败诊断，并同时说明屏幕当前显示的是已保存或陈旧历史。加载事件详情时，缓存来源提示继续可见。

缓存读取、响应格式与搜索条件校验以及文章映射仍在 History 持久化 worker 中完成。应用用文章搜索响应已有的 `meta.generatedAt` 作为快照时间，没有新增时间字段。显式 SQLite worker 正在启动时，只暂存最近一条已校验的成功响应。History worker 就绪后，应用写入该响应。SessionOnly 状态不暂存网络快照。确定性回归先在 `PersistenceState::Starting` 复现合法空成功丢失问题，再验证连续两次成功只写入最新一份空响应。该修复没有更改 SQLite schema、缓存保留期限或自动清理行为。

验证环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。根工作区格式、全 target 检查、严格 Clippy、构建和串行测试通过，根工作区测试为 `343/343`。桌面格式、全 target 检查、严格 Clippy、构建和串行测试通过，桌面测试为 `213/213`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `52` 个非注册表 Rust 文件并通过。`git diff --check` 通过。根和桌面 Cargo.lock 均未变化。

本地模拟服务使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，只监听 `127.0.0.1:61007`。5 项隔离 SQLite 与离屏回归全部通过。超过未来容差的时间戳在加载和网络失败后均不进入文章列表。超过 7 天的快照在 HTTP `503` 后保留，并显示陈旧提示。验收时仍在 7 天内的快照在 HTTP `503` 后显示为已保存历史，同时保留实际错误。HTTP `200` 合法空响应清除旧文章和状态提示，并在 SQLite 中替换为零条文章的响应。

最终构建的真实 macOS 窗口通过 Computer Use 读取并操作。界面复核了陈旧快照与近期快照遇到请求失败时的文章及错误提示，服务地址编辑后的“previous saved history”提示，合法空结果对旧行和错误提示的清除，以及未来时间戳在请求加载和失败后的拒绝。窗口退出后确认验收实例已结束。本地 SQLite 检查通过 `PRAGMA quick_check`，schema version 为 `2`。原有 `desktop/local/default` Saved 记录保持原值。离屏检查和原生窗口检查均绑定桌面候选二进制 SHA-256。

本地验收工作目录为 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-history-cache-5x8lou90/`。5 项离屏结果摘要位于 `history-acceptance/results.json`，SHA-256 为 `5a34fbb8d060d59cf6a95619375443fe743254dff43d817871d92e82f015e92d`。验证入口为 `verify-history-acceptance.py`，目录中保留各场景的结构树、PNG、隔离 SQLite 和日志。本地模拟 HTTP 请求日志 SHA-256 为 `8c7945754c9e657de41cae2d713e80924ba144a688b0b9486088b18565373347`。检查结束后，Compose 容器和网络已移除，监听端口也已关闭。

同一代码提交的 U3 窄宽窗口、主题和工作区离屏矩阵通过 `50/50`。正式清单为 `u3-acceptance/manifest.json`，SHA-256 为 `cab4f03aea38c06a69ab2900e8b8f314fa460e159221e0db80acd42d897c031c`。文章详情与阅读操作矩阵通过 `4/4`。正式清单为 `u4-detail-acceptance/manifest.json`，SHA-256 为 `1242a64fc59535df322ead9be2da394b77b0e45c9acf37f3ec2cdfa6b56c9754`。两份离屏清单均将原生状态记录为 `NOT_RUN`。本节的真实窗口复核是独立的 History 交互证据，未更改两份清单的状态。

复跑命令如下。模拟服务 Compose 文件位于本机验收临时目录。

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked --quiet -- --test-threads=1

cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target

PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py

docker compose -p siftivra-history-cache -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-history-cache-5x8lou90/compose.yaml up -d --pull never --wait --wait-timeout 35
python3 /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-history-cache-5x8lou90/verify-history-acceptance.py apps/desktop/target/debug/siftivra-desktop
docker compose -p siftivra-history-cache -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-history-cache-5x8lou90/compose.yaml down --remove-orphans -t 2
```

需要回退该项代码时可以运行 `git revert 5c2ec3cb0d1b2f752469c3ec8bd1c2c19a8631e6`。本项只验收所列的 History 缓存和桌面矩阵。完整 S2、U5 和 U6 仍未完成。真实 LatestNews 服务、其他平台、VoiceOver、输入法和 Retina 验收均未执行。

## 2026-12-24 History 注册事件分页与键盘操作

代码提交 `26bb6b6c4c355fb5bfc8b105658e1ede97848bb9` 已推送到 `main`。候选桌面程序 SHA-256 为 `62caf4cc2e77515377f070662b16b3bd099acb1a6a5971d0ebd8b20c07d602a3`。事件详情每次最多显示 4 条已读取文章，提供 Previous 和 Next 浏览入口。浏览已加载文章不会产生 HTTP 请求。到达当前已加载页末尾后，用户可继续发送下一页请求。合法空页按响应推进游标，并保留已显示文章和当前位置。读取失败会保留原文章和当前位置。响应中的事件身份变化会停用旧游标、保留原文章并显示显式 Reload 操作。Reload 期间或失败后仍保留原文章。新首屏成功并通过身份校验后才替换旧文章。

确定性回归通过临时状态、加载器与 loopback HTTP 服务覆盖首屏和多个分页、合法空页、分页失败、身份变化、失败后的 Reload 和成功重载。测试还验证上一页和下一页使用固定 4 行切片，并且本地浏览不启动网络请求。Rune Runtime 键盘回归在 macOS 受限 Tab 模式下通过 Tab 和 Enter 操作 Previous/Next，并核对文章切片变化及请求接收器为空。

验证环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。根工作区格式、全 target 检查、严格 Clippy、构建及串行测试通过，测试为 `343/343`。桌面格式、全 target 检查、严格 Clippy、构建及串行测试通过，测试为 `218/218`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `53` 个非注册表 Rust 文件并通过。`git diff --check` 通过。

本地分页服务使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，只监听 `127.0.0.1:61008`。旧候选 `834ddec` 在原生窗口中遇到 6 条首屏、合法空页和 5 条末页时，一直只显示前 4 条。旧候选在事件身份变化时只显示通用错误，也保留了失效的下一页游标。SHA-256 为 `23f207a9b8f03df3611dda21e82490181352058c672babf7a8457700c6dc7aeb` 的分页候选原生窗口验证了可继续请求末页、切换已加载文章和身份变化后的显式 Reload。该候选的 8 条 mock HTTP 日志 SHA-256 为 `745dc1d1fd85790c8e81544d7511123067003268a46ce9955021e9058c76d573`。最终桌面候选原生窗口用 Tab 和 Enter 从第 1–4 条切到第 5–6 条，再返回第 1–4 条。窗口发出且成功的请求限于一次文章查询和一次事件首屏加载。日志 SHA-256 为 `68ebc2953a7dd632422eac221b752b9c309da1fe30cab349a88e8c9c1eab6ae7`。受限键盘设置未修改。

最终候选的 6 项离屏重放均通过，结构树无 warnings。浅色 `960×640` 回放也验证了第 5、6 条和相关按钮位于可视窗口内。重放汇总 `event-paging-captures-mbs3go9n/results.json` 的 SHA-256 为 `f993d42e921a50b44ad092a14aac4143799369c2dcf6c10770a46bf530fcc6c8`。U3 `50/50` 和 U4 `4/4` 的正式 manifest 均绑定提交 `26bb6b6`，分别为 `f387d0f1fea918640b39c2fe0187cccf429af49a5417ea4433a6b330f6cd3502` 和 `c5a6ecc44dbe27e3036a227abfc5e8bd0ee6baeffe9a05692b2fcdfad87a0b65`。两份 manifest 的原生字段仍为 `NOT_RUN`，真实窗口证据另行记录。

临时验收文件与复跑脚本位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/`。首次分页窗口检查后，Compose mock 容器和网络已清理。随后为了验证同一主线的 History 视图样式，临时重新启动了本地 mock。最终分页窗口和回放脚本均已退出。样式核查期间，该容器仍监听 `127.0.0.1:61008`，服务状态待样式核查结束后确认。完整 S2、U5、U6、真实 LatestNews 服务、VoiceOver、IME 和 Retina 验收继续单独记录。

可用以下命令复核：

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked --quiet -- --test-threads=1

cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target

PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py

docker compose -p siftivra-event-pages -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/compose.yaml up -d --pull never --wait --wait-timeout 35
python3 /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/verify-event-paging.py apps/desktop/target/debug/siftivra-desktop --previous history-event-previous-loaded --later history-event-next-loaded --reload history-event-reload
docker compose -p siftivra-event-pages -f /var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-event-pages-ub14349h/compose.yaml down --remove-orphans -t 2
```

如需回退，可以运行 `git revert 26bb6b6c4c355fb5bfc8b105658e1ede97848bb9`。本次只验收 History 注册事件浏览交互，不代表 S2、U5 或 U6 整体完成。

## 2026-12-24 History 工作区隔离与逐行来源范围校验

两个代码提交已推送到 `main`。`e841bfc1955164e2a7e507cb0ee190f4390dbf5f` 隔离 History 与 Feed 的文章列表、来源选项、来源筛选、Feed 状态和阅读范围。进入 History 时开始独立的空列表。退出 History 时恢复进入前的 Feed 内容、来源筛选、收藏状态和稳定状态。History 结果不再替换 Feed。用户在 History 中手动连接服务时，应用先恢复 Feed，再按恢复后的来源筛选发出显式请求。切换工作区时，Feed 请求仍按原路径取消，来源发现也执行原有取消检查。

`14b3c01d04e8a3e7b7a4b6a66c6a52a902dae704` 核验每条 History 结果与请求的 `source` 和 `since` 条件。来源过滤要求 `sourceIds` 包含请求来源，并允许文章同时属于其他来源。时间过滤使用文章顶层 `publishedAt`。数值按 UTC 毫秒处理，格式正确的日期字符串沿用共享时间归一化规则。时间等于 `since` 的文章通过。设置 `since` 时，缺少时间、时间无效或早于 `since` 的文章会以 `InvalidSearchItem` 在该请求的解码边界失败。来源不匹配的文章也会返回该错误。校验先确认请求回显，再按顶层 `publishedAt` 检查时间条件。该规则对应固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的 FTS 与 LIKE 查询条件。

完整代码候选的桌面程序 SHA-256 为 `ba4a91875d07ab6441d560a546fef724ce00ed3caa108a47c81ba0610f8b79fc`。环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。根工作区格式、全 target 检查、严格 Clippy、构建和串行测试通过，测试为 `347/347`，其中 contract `64/64`、API `81/81`。桌面格式、全 target 检查、严格 Clippy、构建和串行测试通过，测试为 `226/226`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `58` 个非注册表 Rust 文件并通过。`git diff --check` 通过。

两项错误行为先在 `d5c58c1` 基线上复现。其原生窗口进入 History 后仍显示 Feed 文章，完成 History 查询后切回 Feed 又显示 History 结果。固定 LatestNews 校验中的行范围错误也分别在 contract decoder 和单次 loopback HistoryClient 请求中复现。修复后，contract/API 回归核验多来源文章、来源遗漏、`since` 相等边界、过旧或无效时间、缺少顶层时间，以及基于真实 GET 解码链的拒绝行为。GET 请求只发送一次 `source` 和一次归一化 `since`。

S2 窗口回归在同一轮包含进入空 History、同一 article ID 的 Feed/History 阅读状态隔离、History 成功和合法空结果、HTTP `503` 后保留 History 行、Reading 和 Feed 返回、来源筛选和 Saved 状态恢复，以及从 History 显式 Connect 后使用原 Feed 来源请求。真实 macOS Computer Use 使用候选程序 SHA-256 `8c26e17be0adbc77b756f3c0ad4a01cdf394115433cc849c5b3a2386c522a947`。该候选包含 `e841bfc` 的完整桌面实现。原生窗口复核使用深色主题和会话内阅读状态。离屏对照另外覆盖浅色紧凑窗。

隔离 HTTP 服务使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，只监听 `127.0.0.1:61009`。原生候选只发出六个显式 mock 请求，依次覆盖 Feed batch、History 成功、`503`、合法空结果、History 再查询和用户触发的 Feed Connect。候选请求日志 SHA-256 为 `460f6dbb39f57c9eec699cdc231358e0f07a9755507cfbcb3cbd384ff19dfc38`。基线只在复现问题时发出 Feed batch 和 History 查询。日志 SHA-256 为 `010bfaeb16ab93c772dc8dd0406941297ecae63804c617bba9c6098207866917`。离开 History 本身没有产生网络请求。验收后，mock 容器和网络已删除，端口已关闭。检查没有访问真实 LatestNews 服务。

相同桌面候选的离屏前后对照在宽窗 `1920×1080` 和紧凑窗 `960×640` 执行。每个候选各有四组结果，结构树无 warnings。基线结果 SHA-256 为 `a35998d4ce3674ff307f7b780891cdedc95c8af33d1ccf4d635f4701e1bada90`，修复后结果 SHA-256 为 `63d0167adcdc3bff435b641c514e8de10fc3302467923181f8a5ecc3b00506d3`。完整代码候选绑定 U3 `50/50`，manifest SHA-256 为 `1e91549776f0b74cd2312d4f2c39c634b54914c4279ae8ddbe8e78a06ad7df3c`；U4 `4/4`，manifest SHA-256 为 `9f2e078a999c925503eca2a21f79ada7c1b2a4b26d851feb4c3d48bc262248d7`。两份离屏 manifest 的 native 字段均为 `NOT_RUN`。上述原生窗口交互有独立的 Computer Use 证据，不修改 manifest 的状态。

复跑代码质量检查使用本记录开头所列根工作区、桌面和视觉命令。离屏差异可以使用本机验收目录中的 `verify-workspace-offscreen.py` 和默认离线文章样本复查。该离屏脚本不访问 HTTP。目录为 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-workspace-scope-7bweri2q/`。需要独立回退桌面隔离可以运行 `git revert e841bfc1955164e2a7e507cb0ee190f4390dbf5f`，需要独立回退 History 行范围验证可以运行 `git revert 14b3c01d04e8a3e7b7a4b6a66c6a52a902dae704`。本节只记录以上 History 范围，不代表 S2、U5 或 U6 整体完成。其他系统及辅助技术检查仍需单独验收。

## 2026-12-24 History 多来源归属与 since 时间单位

两个实现提交已推送至 `origin/main`。`19bbcc93130ab9dd623e3bfa98c772eb32391cfa` 让 History 搜索文章和注册事件文章保留响应中的全部已验证来源。之前，同一文章属于两个来源时，映射只留下第一个来源，用户按第二个来源筛选会漏掉文章。修复后，侧栏和详情显示完整来源，第二来源也能筛选出共享文章。两项回归测试在修复前复现问题，修复后通过。该映射也用于已保存搜索结果的恢复。

`a8177828b876edd543ad8b9791b45d6473e8b6f7` 修复 `since` 请求中的时间单位。固定 LatestNews 代码把小于 `100000000000` 的数值解释为秒。Siftivra 原来将所有已归一化毫秒值都作为数字发送，因此早期时间会被服务再次按秒放大。History GET、SourceItems GET 和 SourceBatch POST 现在对小于该分界的时间发送带毫秒精度的 UTC 日期字符串。分界值及更大的时间继续发送整数毫秒。响应回显仍使用规范化后的整数毫秒核验。归一化结果若截断为 `0` 毫秒则拒绝。日期、正数秒、毫秒输入和响应 echo 语义得到保留。

独立 oracle 从只读固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 读取 `shared/article-time.ts`，并将解析函数用于三种请求构建器实际生成的 wire 值。`14` 组输入乘以 History GET、SourceItems GET 和 SourceBatch POST，共 `42/42` 匹配。输入覆盖 `1` 毫秒、早期日期、分界值前后、现代带时区日期、正数秒和截断为零的亚毫秒值。修复前同一 oracle 检出 `21/42` 项不匹配。上游解析器 SHA-256 为 `696eec0d41c0188a630673905a10ac77a276b4dd49c1dd19f6097768e8168e0f`。最终结果 SHA-256 为 `a05ec0f68aaf520a856789ab099e0cceb072e7cfd9e2a76ddf4b29c59c0c5f57`。该检查运行固定解析函数，不代表运行了上游完整 Vitest 套件。本轮没有访问真实 LatestNews 服务。

完整代码候选桌面程序 SHA-256 为 `dcbe20fe4936cd37ddbb0ca527a71d7e8fbf6571bcb22f923d91d2d620e1b936`。环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1`、Node `24.22.2` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。根工作区格式、全目标检查、严格 Clippy、构建和串行测试均通过，测试为 `358/358`，其中 contract `67/67`、API `89/89`。桌面格式、全目标检查、严格 Clippy、构建和串行测试均通过，测试为 `228/228`。视觉 Python 测试为 `53/53`。UI token 审核扫描 `59` 个非注册表 Rust 文件并通过。没有依赖或 Cargo.lock 改动。

History 来源归属原生验收绑定桌面提交 `19bbcc9` 的程序 SHA-256 `745a0a3b7d566f2f5ee479a756be057add1e84685f752b5d9bcd0b69bd6c09d0`，使用 SessionOnly 阅读状态和深色主题。macOS 实机基线在第二来源筛选时只显示该来源独有文章。修复候选列表行和文章详情均显示 `alpha-feed`、`beta-feed`，按第二来源筛选后仍显示共享文章。注册事件详情显示共享文章标题。原生界面没有显示注册事件行的来源字段，该映射由桌面回归测试核验。原生请求日志记录基线与修复候选合计三次请求，包含一条基线搜索、候选 History 搜索和候选事件详情。SHA-256 为 `24dad443ac8a5c2a5c54fb6d8486291b6febc5d40531b776993a5996a438a306`。mock 使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，只监听 `127.0.0.1:61010`。离屏前后对照在暗色宽窗和浅色紧凑窗执行，共 `4/4`，无 Rune warnings。结果 SHA-256 为 `550c95cf70b4c074148e9f26ec7cfcd6d63975865167a1f0c56b012669ab0de9`。四次离屏请求日志 SHA-256 为 `bb8d165526ca6d1d90b46801e041a5cc857126e52826ea8ff140971264b6e228`。本轮结束时，两个应用实例已退出，mock 容器和网络已删除，本地端口已关闭。`a817782` 合并后的程序没有进行 Computer Use 验收。

合并候选绑定 U3 `50/50`，manifest SHA-256 为 `3374345def1177b930c002f33cc8b8832f6c3828e51a22b44aa921d05b120ce6`；U4 `4/4`，manifest SHA-256 为 `13d66f40e6d04361a160c16d278dd09c65394d7688cbb2e7a472a53cecf2a0c4`。两份离屏 manifest 的 `native` 字段均为 `NOT_RUN`。这些结果只表示对应离屏矩阵通过。

实现和请求 oracle 脚本位于本地验收目录 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-history-coverage-rnu9hxqj/`。`verify-since.mjs` 和 `since-probe.rs` 复查时间单位。`verify-source-attribution.py` 对照多来源离屏结果。两个实现提交可分别用 `git revert 19bbcc93130ab9dd623e3bfa98c772eb32391cfa` 和 `git revert a8177828b876edd543ad8b9791b45d6473e8b6f7` 回退。本节仅记录多来源映射与 `since` 请求时间单位的实现和本地证据。完整 S2、U5 和 U6 验收继续单独跟踪。

## 2026-12-24 SourceBatch 精确计数与阅读状态重试

两个代码提交均已推送到 `origin/main`。`22057b3c45a66b3eb3854fa68c5bc53a18b93bb2` 要求显式来源请求的 `requestedSourceCount` 等于唯一请求来源数。请求可用列或类型筛选器扩大时，保留原来的来源目录扩展计数规则。`d7834bc12c966d571e9308bb6575b754154139ab` 在阅读写入期间保留尚未确认的文章状态。存储不可用后，用户可以点击 Retry 重试本地 SQLite worker；恢复读取不会覆盖待确认的本地操作，收到写入确认后清除对应的待确认记录。待确认记录最多保留 `256` 个阅读范围（节点、账户和 profile）与文章 ID 组合，不接受超过范围的新项。

SourceBatch 合成矩阵先在 `e2c0c66` 基线中复现虚报计数可通过的问题。固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的 `source-batch.test.ts` 和 `resolve-entire-sources.test.ts` 通过 `2` 个文件、`15/15` 项测试，确认其显式计数为唯一可处理来源和无效显式来源的总数。本地 ARM64 `nginx:1.31.9-alpine` 模拟服务在 `127.0.0.1:61011` 提供 `100` 个启用来源和 `1` 个停用来源。基线与候选运行相同的 `2` 个目录读取和 `8` 个 SourceBatch POST，请求日志 SHA-256 相同，均为 `0e64a2f96ea7eb512f0416061adf91a4f82a39c6341fc21935213fb271c7bf71`。矩阵覆盖 `56` 与 `100` 个显式来源完整响应、`100→98` 的已诊断部分响应、`100→99` 的待处理遗漏、虚报 `101` 的回显、无诊断遗漏、来源越界及列筛选从 `1` 扩展至 `100`。候选拒绝虚报、无诊断和越界结果。其他响应通过。基线矩阵 SHA-256 为 `ab769eaa860bc647d4c7522cfbbcff5324ac6e0e49074516fbd2edc35f2a9489`，候选矩阵 SHA-256 为 `3d15f3bb19f55c941ab4b6f3b03a9e9f5be4837333cb568e5673fcf3680d3485`。模拟容器、网络和本地监听端口已清理。没有访问真实服务。

siftivra-contract 测试为 `67/67`，API 测试为 `96/96`。显式计数矩阵 `6/6`、诊断回归 `2/2`、筛选器扩展回归 `3/3` 均通过。桌面候选在 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34` 上，通过格式检查、全目标检查、严格 Clippy、构建和串行测试，测试为 `230/230`，阅读持久化 worker 定向测试为 `11/11`。整合后的根工作区格式、全目标检查、严格 Clippy、构建和串行测试均通过，测试为 `365/365`。视觉 Python 测试为 `53/53`，UI token 审核扫描 `59` 个非注册表 Rust 文件并通过。

阅读重试原生验收绑定程序 SHA-256 `34150979e7363f6379f389a8e3e7ea2849943c83e2b632f100431b447005f0ed`。基线的隔离数据库路径被一个目录占用。界面显示 Retry local storage。用户保存离线文章后，界面暂时显示 Saved。移开仅测试用的阻塞目录并点击 Retry 后，界面仍显示 Saved。退出并重启，再加载离线文章后，基线显示 Unread，数据库没有阅读状态记录。候选数据库预置了本地文章 `2` 的 `Saved` 状态和另一节点下同 ID 文章的 `Read` 状态。存储不可用时，用户把本地文章 `1` 标为 Saved，并对文章 `2` 执行 Save→Unsave。移开阻塞目录并点击 Retry 后，本地 `1` 为 Saved，本地 `2` 已清除，另一节点的 `2` 仍为 Read。退出并重启后，状态保持相同。候选数据库 Retry 后与重开后的 `PRAGMA quick_check` 均为 `ok`，记录摘要相同，SHA-256 为 `4c77bb710b632842d927677f62a13cb8762a9b952b7329adf08eff2617666a53`。应用在存储不可用期间退出时，待确认记录的跨进程保留未纳入本次检查。本次只验证同一进程点击 Retry 后对待确认记录的重放。测试使用显式 SQLite 路径和隔离 profile，没有访问真实服务。

候选数据库测试输入摘要位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-s2-persistence-retry-ehm3wrsy/candidate-seed-state.json`，SHA-256 为 `890dede42a111e53325dde611c46eb78b53cfb5e41bba34859af7fcd8e0301e1`。Retry 后和重开后的结果分别位于同目录的 `candidate-after-retry.json` 与 `candidate-after-reopen.json`，内容和摘要相同。SourceBatch 本地复跑文件位于 `/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-s2-source-matrix-d3it3zzf/`。该目录包含 `matrix-probe.rs`、固定 compose 文件和合成响应。质量检查复跑命令如下。

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked --quiet -- --test-threads=1

cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
```

两个代码提交可分别运行 `git revert 22057b3c45a66b3eb3854fa68c5bc53a18b93bb2` 与 `git revert d7834bc12c966d571e9308bb6575b754154139ab` 复核回退。本节仍不代表完整 S2、U5 或 U6 验收完成。

## 2026-12-24 来源别名、History 事件行逐项校验与 SQLite 重试

三个实现提交均已推送到 `origin/main`。`97675dd025c78b820239e838bf8b3fffef438249` 在 SourceItems GET 和 SourceBatch POST 的响应核验中接受固定 LatestNews 目录声明的来源重定向。直接 GET 支持 `16` 个旧 ID，包含 `qqvideo → qqvideo-cartoon`。SourceBatch 支持 `15` 个可选来源重定向，并将指向同一规范来源的旧 ID 与新 ID 去重。`qqvideo` 的禁用批量来源仍需单来源诊断。无关返回来源和未请求的旧别名诊断仍被拒绝。

固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的本地 TypeScript oracle 与同一组合成响应通过回环 HTTP 对照了来源请求构建器和 request-aware decoder。基线及候选各运行 `40` 个向量，请求日志 SHA-256 为 `6827bf028132d45e4f5191a0a05aa6fe542158a5a5846962a7aad115cb800109`。结果中的 `33` 个决策按预期改变，覆盖 `16` 个 GET 重定向、`15` 个 batch 重定向、旧 ID 和规范 ID 去重及规范 ID 诊断。其余 `7` 项保持预期边界，其中正确诊断的 `qqvideo` 和显式请求别名诊断仍可接受，无关来源、未请求别名诊断和虚报计数仍拒绝。TypeScript oracle SHA-256 为 `4a352f2edc5570904cb651733429735be6f5161ef425e59bcd830a2fd63b0d31`。Rust 基线与候选结果 SHA-256 分别为 `307ed38bc4441586006afff20a7370753fd31bfe19af06de8dd98bb07caf2782` 和 `16771f6ed81f97502d54e692c6076f08587df907c0793bea84004dc42c13c43a`。本地矩阵和重放输入位于 `/tmp/siftivra-s2-source-alias.4x6KDRTl/`。本地 ARM64 `nginx:1.31.9-alpine` 只监听 `127.0.0.1:61013`，验收后已清理容器、网络和端口。

`3f74a9faf4759b6667a29d34e793d0fb6e9e360c` 让 History 事件响应先核验事件身份、原始行数、页大小、分页 cursor 和请求身份，再逐行校验文章。有效文章可继续显示，无效兄弟行会被排除，并在 `Registered event` 详情中显示计数诊断。Archive 会话使用原始行数及原始 article key 检查 cursor；合法空可见页也可以继续推进。无效 cursor 和跨页身份变化仍会拒绝响应，并保留旧事件行。

同一组合成响应在固定 LatestNews TypeScript validator / row projector 与 Siftivra 正常 History 路径中复核。样本含一个有效行、两个无效行、一个全无效页、最后一页、错误 cursor 和改变的事件身份。TypeScript oracle 结果 SHA-256 为 `4b73d617a8dacc82d3546272aadb657ed8d02da6069d2f8f1d5bc233888c5932`。基线将首个含无效兄弟行的事件页整页拒绝，阻止有效行展示和后续 cursor 请求。固定代码候选的本地 History 回放通过 `5/5`，结果 SHA-256 为 `13570eef220559ec2df36b15c4f6356e9e4130ee7b6da737ef0a8195b2b45dfb`。请求日志 SHA-256 为 `638a1b89d9fd8f369a0bda67b0bc07d5de03200c1a418063d8027153455547f4`，依次记录 `after=row-03` 与 `after=row-04`。oracle、输入、日志和回放结果位于 `/tmp/siftivra-s2-event-projection.IU4lIHWr/`。

History 事件响应使用本地 ARM64 `nginx:1.31.9-alpine` 模拟服务，仅监听 `127.0.0.1:61012`。服务、Compose 网络和端口已在验收后清理。较早的临时构建 `8134cdd5ea447cceee321b93a71d640ea89c239b1e8ff5b2ae302ae214cefef3` 曾用 Computer Use 显示混合行页并报告 `2` 条无效行，显示全无效行页并报告 `3` 条无效行且保留下一页操作，并在末页显示旧有效行加一条新有效行。这项临时构建不等于最终提交 `f49df661bec39ca8ece3397a7670bb3e53af76f8` 的原生验收。启动最终候选时 macOS 处于锁定状态，所以没有完成该版 Computer Use。公开样本没有 event ID 时，真实服务 event GET 仍不发送。三份正式离屏 manifest 均绑定最终候选，并将 `native` 记为 `NOT_RUN`。manifest 文件位于 `/tmp/siftivra-s2-runtime-write.Ba2OhBSu/official-u3/`、`official-u4/` 和 `official-mixed/`。

`f49df661bec39ca8ece3397a7670bb3e53af76f8` 修复了 SQLite worker 通知顺序和初始化期间的阅读操作顺序。基线红测复现通知回调开始时 worker 还没有停止，所以同一 UI poll 后仍无法 Retry。另一个受控故障复现了 SQLite 写入失败后留下待重试阅读操作的路径。worker 先关闭数据库连接和命令接收端，再发布结束事件、标记停止并唤醒 UI。初始化期间的阅读操作会保留到 Reading 和 History worker 均 Ready 后再写入。初始化期间的并发 worker 写入曾可重现 SQLite `BUSY_SNAPSHOT`（错误码 `517`）；修复后，阅读写入仅在两个 worker Ready 后排入。测试增加了一个 rusqlite `0.44.0` 直接开发依赖，版本和 SQLCipher features 与既有 storage 依赖一致。

本地存储回归对通知顺序、SQLite 就绪后的写入失败和初始化期间的阅读更新运行 `3` 项测试各 `10` 次，共 `30/30` 通过。每次测试都执行数据库重开检查。唯一新增直接测试依赖为 rusqlite `0.44.0`，版本已存在于 SQLite 存储 crate 使用的依赖图，没有新增 crate 版本。显式 SQLite 候选 SHA-256 为 `59ac0f7c30a87834dafe8131db3cc508ebcfb432f8569d6accb1abb09ca0366e`。隔离数据库的本地 headless 应用测试在启动前预置只拒绝文章 `2` 新行写入的 trigger。Ready 后文章 `1` 的 Saved 写入成功。文章 `2` 的 Saved 操作随后失败，但界面仍显示 Saved 并报告存储错误。移除 trigger 后，用户在同一进程点击 Retry，文章 `2` 写入成功。关闭并重新打开数据库后，`PRAGMA quick_check` 为 `ok`，本地文章 `1` 与 `2` 均为 Saved，另一个节点中同 ID 的文章 `2` 仍为 Read。结果 JSON SHA-256 为 `1946553376e8c957cf55f461ee7f131e04987a64eba7acc0c0eb4dd141ac8b67`，位于 `/tmp/siftivra-s2-runtime-write.Ba2OhBSu/candidate-headless/result.json`。该候选的真实窗口验收未执行。相同 SQLite trigger 下的基线曾在人工修复 trigger 并执行 Retry 后成功重开，结果 SHA-256 为 `e325b508b82bb8d5e0ff38d755497670b5837fd2d9a6cdc03e21cbdd16539a87`；worker notification race 由确定性回归复现，不把前述基线操作说成 UI 丢失。

组合候选在 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34` 上通过根工作区格式、all-target check、严格 Clippy、build 和锁定串行测试，结果 `374/374`。嵌套恢复 helper 的单独回放未计入该总数。桌面格式、all-target check、严格 Clippy、build 和锁定串行测试通过，结果 `239/239`。siftivra-api `105/105`、siftivra-contract `67/67`。Python visual `53/53`，UI token audit 扫描 `61` 个非注册表 Rust 文件并通过。`git diff --check` 通过。候选程序 SHA-256 为 `59ac0f7c30a87834dafe8131db3cc508ebcfb432f8569d6accb1abb09ca0366e`。

U3 正式矩阵 `50/50`，manifest SHA-256 为 `77c170a38b0ec12a5b7a2ada0ffe9cb0fb81776383bfdf21e4b6c7154d606678`。U4 detail `4/4`，manifest SHA-256 为 `8061c22a199eec037adf3f0e290abd80fce2b315d025aace69e722207a0a9cf2`。U3 mixed `4/4`，manifest SHA-256 为 `a08d246726e8f27e3f6b94982d067d52b1d5aab82be55edecc2c8e8c3e9c724d`。三个 manifest 均绑定完整提交 `f49df661bec39ca8ece3397a7670bb3e53af76f8`，`native=NOT_RUN`。正式离屏矩阵不替代前述事件和存储原生状态。

SQLite 修复提交 `f49df661bec39ca8ece3397a7670bb3e53af76f8` 已推送，远端 `origin/main` 返回相同 SHA。重放材料分别位于 `/tmp/siftivra-s2-source-alias.4x6KDRTl/`、`/tmp/siftivra-s2-event-projection.IU4lIHWr/` 和 `/tmp/siftivra-s2-runtime-write.Ba2OhBSu/`。来源别名回放脚本为 `alias-probe.rs`，History 事件脚本为 `capture-events.py`，worker 通知回归在桌面 `reading_persistence_terminal_tests.rs`。三个实现提交可分别使用 `git revert 97675dd025c78b820239e838bf8b3fffef438249`、`git revert 3f74a9faf4759b6667a29d34e793d0fb6e9e360c` 和 `git revert f49df661bec39ca8ece3397a7670bb3e53af76f8` 回退。软件服务的其余差分向量及 S2 其他条件仍按计划继续验收，本节不代表完整 S2、U5 或 U6 已完成。

## 2026-12-24 SourceBatch 矩阵与 History 缓存回归

`d6f967d9b56f633e54e5a39a4bb84e832a16f45d` 新增 History 缓存清理回归。测试先写入 Feed 缓存和三条 History 搜索缓存，以及 Saved、Read、Hidden 阅读状态，再只删除目标 Feed 和 History 缓存。两个相邻 History 记录分别只在 `source_key` 或 `since_key` 上与目标不同。测试核验第二次重复删除返回无变更、两个相邻记录继续保留、数据库关闭重开后状态相同，以及阅读状态没有变化。storage 全套测试为 `64/64`，storage 严格 Clippy 与工作区格式检查通过。生产清理实现没有变化。

`667e32dc68eb37335537641ddb5dfaf22663082c` 修正 `NewsItem.extra` 缺失值的序列化。该字段缺失时仍以缺失字段保存。输入中显式出现 `extra: null` 仍被拒绝。红测先确认旧序列化会生成无法重新解码的 `null`，修复后通过序列化与反序列化往返测试。独立工作区通过格式、全目标检查、严格 Clippy、构建和锁定串行测试。contract 为 `69/69`、storage 为 `64/64`、desktop 为 `239/239`。

另将七种本地合成 History HTTP 响应依次发送至回环模拟服务，由 Ureq 请求并解码响应，再用临时 SQLite 核验关闭重开后的状态。样本包括有效与无效文章混合的结果、全无效结果、错误原始行数、错误查询回显、`unavailable`、合法空结果和有效非空结果。固定 LatestNews TypeScript 校验器与文章逐条处理逻辑核对混合结果时保留 `valid-first` 和 `valid-last` 两个文章编号。主线基线在混合结果中显示旧缓存并报告响应校验错误，在 `unavailable` 响应后则把旧缓存替换为空结果。有效非空响应显示新行，但序列化修复前数据库中仍保留旧行并出现持久化重试提示。序列化修复后的有效非空响应在关闭重开后保存了新行，重试提示也消失。该候选只做离屏回放，未在真实窗口中验收。它尚未接入下一节记录的文章逐条校验修复，因此不能据此宣称混合结果中的无效文章已修复或 S2 已完成。

基线七场结果 SHA-256 为 `9ee92babf0be980d6519f91c022767c4b803523055f2815fc99ae17f168ac410`。修复候选结果 SHA-256 为 `505122cae0581a202e86ab96e9346a17e880eea175b17fd79cf06655c03676d5`，候选桌面程序 SHA-256 为 `29e7342b94a3167b217f7755c531400e8ae8d6abf07c4272e7a43fa36b6cc7a7`。启动该候选时 macOS 已锁屏，因此这版没有真实窗口验收。输入、回放脚本、隔离 SQLite 和结果位于 `/tmp/siftivra-s2-history-search.mSO9VqU1/`。容器只监听 `127.0.0.1:61014`，回放后已清理。

`3592123` 增加 SourceBatch 请求回显矩阵，覆盖显式来源、仅 selector 和来源加 selector 三种请求形态；每种都组合 `latest=false/true` 与完整、来源级错误、通用错误三种响应，共 `18` 个正向向量。Rust 断言核验请求体、标准化 `since`、`101` 到 `100` 的有效 limit，以及响应回显和诊断。另有 `5` 个单字段错误回显或来源范围向量，以及 `3` 个 `since`、`limit` 缺失兼容向量。LatestNews 固定 revision 的 response builder 和错误计数已核对。

API 格式与严格 Clippy 通过，API 全套测试为 `108/108`。另将全部 `18` 个正向向量逐一回放至本地 ARM64 `nginx:1.31.9-alpine` 服务，由 `UreqTransport` 发送请求并解码响应。Docker 日志核验 `POST` 路径和 HTTP `200`，共 `18/18`。服务只监听 `127.0.0.1:61015`，测试后已清理容器、网络和端口。HTTP 日志 SHA-256 为 `e5ecba78c9705ad7d7cead1d2fa462197652b77d71ce155621e47ec027bf99b`。测试和输入位于 `/tmp/siftivra-s2-selector-matrix.esQbGJdt/`。

以上三项均在 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34` 环境中完成。未请求真实来源，未请求生产服务。S2、U5 和 U6 仍按计划分别验收。

`59367d6d501f0104d221cc6b974998b2893348df` 修复搜索结果中的部分文章无效时整页失败的问题。应用先检查原始响应行数、查询回显、搜索状态和分页范围，再逐条校验文章并保留有效结果。混合结果中会显示有效文章。界面只显示一次无效文章数量诊断。含无效文章的结果不写入完整缓存，已保存的有效 History 继续保留。全无效页、错误行数、错误查询回显和索引不可用仍显示错误并保留旧结果。合法空响应与有效非空响应继续保存相应查询结果。

最终本地回放使用七份合成 History 响应、Ureq、回环 HTTP 服务和独立临时 SQLite 文件。混合页原始行数为 `4`，界面显示 `item-valid-first` 和 `item-valid-last`，只出现一次跳过 `2` 条无效文章的提示，并且原完整缓存保持不变。全无效页、错误计数、错误查询和 `unavailable` 都保留旧缓存。合法空查询只替换当前 History 查询的缓存。有效非空查询在进程退出并重开 SQLite 后能读取新行。每份数据库 `PRAGMA quick_check` 均为 `ok`，已有阅读状态和其他范围记录均保持不变。最终结果 JSON SHA-256 为 `9b4d23e5b4c6a81ab1c25f1414cfb06a963addf3fe9d13e17aa183e91ac65984`。固定 LatestNews TypeScript validator 和 row projector 的对照结果 SHA-256 为 `868b3a1615ab18d5aab2714a51e30754a85344da0e1b05847086bf17a361d76a`。

另用基线写入隔离合成数据库的无效 `unavailable` 缓存样本，分别回放旧基线与最终候选面对 HTTP `503` 的行为。旧基线显示该无效缓存。最终候选显示远端错误，未把无效缓存显示为已保存历史，也未改写该条目。最终结果 SHA-256 为 `8ee1ba7d96e82eee16df4e088084d074acd2d17f7dc240e6db31ca4f1ce04d37`。该检查也确认旁路缓存和阅读记录仍保留。两份回放及输入位于 `/tmp/siftivra-s2-history-search.mSO9VqU1/`。

最终代码组合环境为 macOS `27.2.1`（build `26B131`）ARM64、Rust `1.100.1` 和固定 Rune revision `32ca207562f0f043d00773373f914f389ac7dc34`。完整工作区的格式、全目标检查、严格 Clippy、构建和锁定串行测试通过，顶层测试为 `387/387`。该计数排除一个嵌套恢复 helper。最终候选中 API 为 `109/109`、contract 为 `75/75`、storage 为 `64/64`。desktop 格式、全目标检查、严格 Clippy、构建和锁定串行测试通过，desktop 为 `242/242`。Python visual 为 `53/53`，UI token audit 扫描 `62` 个非注册表 Rust 文件并通过。最终桌面程序 SHA-256 为 `6012ac402ffe12a37782ea075587d338433e450ebf9ee46d7e6f1dd0e053a081`。由于启动前检查到 macOS 已锁屏，最终候选没有启动真实窗口，原生验收未执行。该缺失证据不提升 S2、U5 或 U6 整体状态。

正式软件离屏矩阵均通过，且均绑定 `app_commit=59367d6d501f0104d221cc6b974998b2893348df`、`native=NOT_RUN`。U3 工作区、主题与尺寸矩阵为 `50/50`，manifest SHA-256 为 `8ef4caf99bd02632ef7a83f69a6bfc3440c77207f93b0bf61371493f614a2eb6`。U4 detail 为 `4/4`，manifest SHA-256 为 `40ebc7ba3360347bea9e25768522283eaf6f9d2af543da56139231f1fc3e5e79`。U3 mixed 为 `4/4`，manifest SHA-256 为 `77d3038af1f8a662cbb5a3b6271d34d8a04b6f17bb8d396d4da5fd3c025e10a1`。文件分别位于 `/tmp/siftivra-s2-history-search.mSO9VqU1/final-visual-u3/`、`final-visual-u4/` 和 `final-visual-mixed/`。矩阵只证明指定离屏场景；最终候选原生窗口尚未验收。

最终 History 修复提交 `59367d6d501f0104d221cc6b974998b2893348df` 已推送到 `origin/main`，远端分支返回相同 SHA。以上结果只关闭所列的来源请求矩阵、History 缓存序列化、缓存删除范围和搜索结果逐条校验切片。完整 S2、U5 和 U6 仍未完成。

## 2026-12-24 History 日期规范与时钟回退

`16af0901c8807ae81f991b6e0f2ff8c95dc96ac7` 补充缓存时钟回退和阅读操作存储回归。Siftivra core 全套测试为 `30/30`，storage 全套测试为 `65/65`。时钟向后跳过大于允许的未来偏差时，已保存缓存仍保留，分类为 `Invalid` 并提示重新加载。时间回到快照时间之前 `60,000 ms` 的容许边界后，快照分类恢复为 `Fresh`；向前超过 7 天后分类为 `Stale`。本次变更限于回归测试。

同一项 SQLite 回归使用临时数据库记录 `Saved@1900 ms`、`Read@1800 ms`、`Hidden@1700 ms`。数据库关闭重开后，当前范围保留最后一次 `Hidden` 操作和原始更新时间，邻近节点中同 ID 的 `Read@1750 ms` 保持不变。工作区格式、全目标检查、严格 Clippy、build 和锁定串行测试通过，顶层测试为 `389/389`。该计数不含一个嵌套恢复 helper。提交 `16af0901c8807ae81f991b6e0f2ff8c95dc96ac7` 已推送并读取远端 SHA。

`d49850707cb7f18f29a306a8ae2710b8d5bf5485` 修复了 History 中数字发布时间按毫秒契约处理的问题。固定 LatestNews revision 的文章搜索响应以 Unix 毫秒整数提供数字 `publishedAt`。此前桌面将整数转成通用 Feed 时间字符串后，再由通用排序规则推测秒或毫秒，早于阈值的规范毫秒值会被错误地视为秒。现在 History 搜索和事件行在转换为 Feed 行时按毫秒显示。RFC3339 及数字字符串继续按照 LatestNews 时间归一化规则转换为 UTC 秒或毫秒。缺失和无法显示的日期显示 `unknown`，超过四位年份显示范围的有效毫秒值保留原数字文本供排序使用。

固定 LatestNews TypeScript 时间归一化 oracle 结果 SHA-256 为 `3dcc5e726a05681f21440a4c9bbe4c659c616a389c6aee05d905195962d323eb`。其中 `newest-millis` 为 `2026-05-28T20:26:40.123Z`，`later-rfc3339` 为 `1973-01-01T00:00:00Z`，`raw-early-millis` 为 `1972-01-01T00:00:00Z`，并按此顺序排列。真实 Ureq 客户端通过本地 Docker HTTP 服务加载合成文章。History 搜索行顺序结果 SHA-256 为 `b2d06c803e33bfa033a40f2ab74e5e8e5b4b9a788fc62d063d38cd3ac308d9de`。选中文章后实际加载注册事件，文章详情和事件行均显示 UTC 时间。事件详情结构树 SHA-256 为 `b7d078199666ba1a388344edd4dd9472532954dd0611d02eb7716be030fa0bae`，事件行结果 SHA-256 为 `cdf314a0f583e9b2778854125928ce7d75dbef9ed8264d04d27b6cbae496363f`。

日期修复提交 `d49850707cb7f18f29a306a8ae2710b8d5bf5485` 的桌面格式、全目标检查、严格 Clippy、build 和锁定串行测试通过，桌面测试为 `245/245`。Python visual 为 `53/53`，token audit 扫描 `62` 个非注册表 Rust 文件并通过。U4 detail 离屏矩阵通过 `4/4`，manifest SHA-256 为 `bd7846ad30f5a27181a1bb91eb4e8f8261ea1e7a602e76a3288366ccea1096e4`。该提交已推送并读取远端 SHA。上述日期和时钟检查使用本地合成响应与临时 SQLite，没有访问真实来源。macOS 锁屏期间没有进行真实窗口验收。

`87b28434708cb93d7c020cce3ead101bec0936b0` 为远端桌面请求增加了全局 `2` 个在途工作线程上限。界面仍可向调度器提交新的远端操作。达到上限时只保留最新的待处理操作。用户切换工作区后，已不适用的待处理操作会被丢弃；已取消线程会继续占用其实际资源槽位，直到请求真正退出。线程异常退出时会释放槽位并唤醒界面。该实现复用现有请求编号和响应 fencing，旧结果仍不能写入当前界面。

修复前的实际桌面 Ureq 回环回放使用本地 `nginx:1.31.9-alpine` 慢响应。快速连续执行 History 搜索时，基线发出 `initial`、`second`、`third`、`latest` 四个请求，最大并发为 `4`；界面最后仍显示最新文章。基线回放摘要 SHA-256 为 `1badfdc8efb0a0486ea85ea3dfc179e4d1672b69739d67d21baaffd786ce502f`。候选只发出 `initial`、`second`、`latest` 三个请求，最大并发为 `2`；`third` 在发出前被更新查询替代，界面最终显示 `item-latest`。候选摘要 SHA-256 为 `b215f3eb5147d1d65df8b158aef3804d2213763a9ff4da746130766f319018a1`。

跨工作区回放先搜索 History 首屏 `eventstart`，选择该文章后请求注册事件第一页。随后启动来源发现并排队 Feed 批量请求，再返回 History 并发起 `latest` 搜索。修复前基线发出 `eventstart`、`loopback-event`、`sources`、`batch`、`latest` 五个请求，最大并发为 `4`；界面最终显示最新 History 行。候选发出 `eventstart`、`loopback-event`、`sources`、`latest` 四个请求，最大并发为 `2`。返回 History 后，未开始的 Feed 批量请求被取消，`latest` History 搜索在槽位释放后启动；界面最终显示 `item-latest`。candidate cross 结果 SHA-256 为 `fd5ebaee15b5ddb07087e5b3bff71bf21927ff206e14186a76b3ee7135104b59`。

两个 loopback 的每个实际 HTTP 响应均返回 `200`。Compose 容器、网络和 `127.0.0.1:61016` 监听端口在各次回放后均已清理。候选 rapid 结果 JSON SHA-256 为 `b215f3eb5147d1d65df8b158aef3804d2213763a9ff4da746130766f319018a1`，cross 结果 JSON SHA-256 为 `fd5ebaee15b5ddb07087e5b3bff71bf21927ff206e14186a76b3ee7135104b59`。主会话对候选的独立 HTTP 日志 SHA-256 分别为 rapid `d812ed77701bbc14a8380079b0cd3496a3bd43966f475329af46f6848eb2c922` 和 cross `ee23b69fd6462499b4266930ecccd40f7df061b84bf665c06af9ac7d989fbf8f`。候选输入、应用和日志位于 `/tmp/siftivra-remote-worker-harness/`，基线和主会话回放位于 `/tmp/siftivra-s2-remote-bound.d8c7t0Ji/`。

提交 `87b28434708cb93d7c020cce3ead101bec0936b0` 的直接父提交为 `27632f7`。本切片九个文件的候选内容摘要为 `d3e178b6aec1b71162643794628a7d3e9c99f2bcc8b9bf4a9f32ee9f780241fb`。桌面格式、全目标检查、严格 Clippy、锁定构建和串行测试通过，desktop 为 `250/250`，其中包括三个 barrier 测试。三项测试分别验证并发上限与最新待处理请求、切换工作区时取消待处理请求，以及工作线程异常退出后的槽位释放和界面唤醒。网络检查仅访问回环测试服务。

提交 `87b28434708cb93d7c020cce3ead101bec0936b0` 的正式软件离屏矩阵均通过，且均绑定该 `app_commit` 与 `native=NOT_RUN`。U3 工作区、主题与尺寸矩阵为 `50/50`，manifest SHA-256 为 `5a8c065618cd47774d6190b77abfbfbfae83834c0d42d1366f87e634272c1219`。候选程序 SHA-256 为 `d52273d9c1822e9d45b6faf90c1035cb2c93ae0900746ea7f93d28d0f9de46a7`。U4 detail 为 `4/4`，manifest SHA-256 为 `d25b06cc2e67f8bb45cb2f8fd0a207d6fb8119e94677fbf8d6fafcb8365892b6`。U3 mixed 为 `4/4`，manifest SHA-256 为 `881be5f283a57cd3924d18df3959780cfa674b47facae82af0c18ca8d9035da6`。远端 `origin/main` 返回相同 SHA，本地和远端分叉计数为 `0 0`。矩阵记录位于 `/tmp/siftivra-s2-remote-bound.d8c7t0Ji/bounds-u3/`、`bounds-u4/` 和 `bounds-mixed/`。这些矩阵只验证指定软件场景，原生验收仍未执行。

## 2026-12-24 工作区取消与断网重连

基线 `60aa2198495022b36a86e5dda0db6ef01134f3cf` 的程序 SHA-256 为 `d52273d9c1822e9d45b6faf90c1035cb2c93ae0900746ea7f93d28d0f9de46a7`。本地慢响应回放中，Feed 刷新期间切换到 Reading list，或来源发现期间切换到 Hidden，等待 `6.6` 秒后界面仍显示对应 Loading 提示。服务日志分别记录 `POST /api/v1/sources/batch` 和 `GET /api/v1/sources` 返回 HTTP `200`，耗时约 `4.02` 秒。基线 Feed 和来源发现结果 JSON 的 SHA-256 分别为 `2f35a2f8fff8b40843509dc2e47af2cdbb83613ae4eb2a55b12a58ef4b3b3a84` 和 `74888c4e27b653c0119a99338639c03abdac48d078e0ec44d5341e29366057b7`。

候选 `df6b0e3dc5df04f1e57d9e8a93201467d212af2d` 在切换工作区时恢复取消前的 Feed 状态。两个回放均显示 `Local fixture refreshed`，没有 Loading 提示。Reading list 保留 Saved 文章，Hidden 显示 `0 visible`。旧请求完成后没有覆盖当前状态。候选 Feed 和来源发现结果 JSON 的 SHA-256 分别为 `9f2acc789b6181076ad10784e26700536bb132b13495be6d0ba03d7ec6822a4c` 和 `812cd3311b84bf49ffec88eb1d22064b2c6416a7e584efc91d7208bc2e736d24`。程序 SHA-256 为 `3587047da16c3cb474dc7fbc19b4c734e0df7dd79e46bdda2c314f688e24bb4d`。

同一程序另做本地断网重连回放。首次 HTTP `200` 加载两条合成文章并保存其中一条。停止 Compose 服务并确认 TCP 拒绝连接后，回放触发显式刷新，界面显示 Connection 错误，保留两条旧文章及 Saved 状态。修改同 ID 测试文章标题并在同一端口启动服务后，回放再次触发显式刷新，界面显示新标题和 Saved 状态，错误提示消失。应用有序退出后，新进程重新请求模拟服务并显示新标题，同时从同一临时 plain SQLite 恢复 Saved 状态。回放通过 Rune headless 结构树检查，结果 JSON SHA-256 为 `013b850b963dd852b3b5fa0d7647c76d9fb44c5c94042170ba5c857853be7fef`，HTTP 日志 SHA-256 为 `03e2c5d94978b901d8c1111152f81464fd86587d8299b79c00ab4081f0b08080`。日志记录三次 POST HTTP `200`，断网期间 TCP 连接未到达 HTTP 服务。

环境为 macOS `27.2.1` ARM64、Rust `1.100.1`、Docker `29.10.1`。回环服务使用 ARM64 `nginx:1.31.9-alpine`，端口 `61026` 和 `61028`。回放结束后已清理 Compose 容器和网络。结果和日志位于 `/tmp/siftivra-s2-cancel.V1dTytBB/`。两个新增回归测试在修复前失败，修复后通过。桌面 fmt、锁定全目标 check、严格 Clippy、build 和串行测试通过，desktop `252/252`。Python visual `53/53` 和扫描 `64` 个 Rust 文件的 token audit 通过。当前 macOS 锁屏，原生窗口检查尚未执行。断网恢复由回放触发显式刷新。

重连的断网、恢复和重开结构树 SHA-256 分别为 `18576133d66c95a09034b70348b9ae4b34980c5132a7a70a832ddd1d1ae0b1e5`、`03d668a0fb8cb8295862f48aa7c365c0d237e5d5e06d5860cc0500c16f9fdec8` 和 `04529f6571ec2983b8f91291cd89a7f73b545827fb4ef9a9483b7ddd22c7bdbc`。结构树采集通过中性指针输入推进 Rune 帧。工作区格式、锁定全目标检查、严格 Clippy、构建和串行测试通过，顶层测试 `389/389`，另有一个嵌套恢复辅助测试通过。

软件离屏矩阵均绑定 `df6b0e3dc5df04f1e57d9e8a93201467d212af2d`，`native=NOT_RUN`。U3 为 `50/50`，manifest SHA-256 为 `35ea0e1faf6ba52320f7318226cdcf385931b7d1d72fb86b427a58e0334b815a`。U4 detail 为 `4/4`，SHA-256 为 `6ae9a7c89052e1cf926aa7524895e0296249efe7195a3f47ea67920c88d575ca`。U3 mixed 为 `4/4`，SHA-256 为 `237b608c6b9f84c0028e5a88557654b87356e4e97267d67c59a3050d5c8e1f9a`。三份 manifest 位于上述目录的 `u3/`、`u4/` 和 `mixed/`。远端 `origin/main` 已读回相同提交，本地和远端分叉计数为 `0 0`。完整 S2 和平台发布验收仍未完成。

## 2026-12-24 SQLite 迁移中断与重启

测试提交 `5a43d5c414976dd4456e272ae38b4c284c6c1446` 的父提交为 `cca122ab2650ac3fd2c179262eae3527d52cd08c`。测试使用仓库支持的 plain SQLite schema v1。父进程持有读事务，子进程通过 `Storage::open` 执行迁移。观察到回滚日志后，测试终止该子进程，释放读锁并重新打开数据库。检查 v1 数据完整、History 表尚未创建，再由 `Storage::open` 完成 v2 迁移。随后写入 History snapshot 并重新打开，核对缓存、阅读状态和版本记录。

macOS `27.2.1` ARM64、Rust `1.100.1` 上，定向测试重复 `25/25` 次通过。工作区格式、锁定全目标检查、严格 Clippy、锁定构建和串行测试通过。工作区顶层测试 `391/391`，另有一个嵌套恢复辅助测试。storage 为 `67/67`。桌面检查、严格 Clippy、构建和测试 `252/252`、Python visual `53/53`、UI token audit `64` 个文件均通过。

桌面程序 SHA-256 为 `b26bf3ccfea7e210d8cb65db9d115f31ae8dba8ee4795ee7461a72eb2262aa70`。使用隔离 profile 和离屏实时渲染加载本地测试文章。合成的临时 v1 数据库含三条阅读状态和一条缓存。持有读事务时，应用写出 `8720` 字节回滚日志。测试终止该应用子进程后，数据库仍为 v1，完整性检查为 `ok`，History 表不存在。恢复后的数据库 SHA-256 与初始值同为 `51b1082da1e1646200639c6a41014d935cb0d2cd440d02f333edace04cd23d02`。重新启动应用后，数据库迁移到版本记录 `[1,2]` 并使用 WAL。Reading list 和 Hidden 均显示对应旧文章，邻近范围的阅读状态和旧缓存保留。再次打开没有新增版本行。结果 SHA-256 为 `5ab52492ca83d48a80851add44505c0557e5c1ede7f0d54ed70e2481da8f4999`。Reading list 和 Hidden 结构树 SHA-256 分别为 `d41b779e584bd7c591b9bf9bcda972c872b8f46d5a310f406de9517ee4260568` 和 `db54c555fe77cc013f6d00c9fe929db336cc20c684c44ac10c09eea2f031debf`。

另一份临时 v1 数据库由测试进程持有排他锁。应用约 `5.475` 秒后显示 Retry local storage。锁定期间在内存中保存文章，释放锁后在同一进程触发重试。迁移成功，重新打开后旧 Saved、Hidden、缓存和重试期间的新 Saved 均保留，完整性检查为 `ok`。结果 SHA-256 为 `1e4ae384c53bf318208a8c17cbe34239ecd6874c1f7ed12a3def1c51fcab45d8`。结构树回放通过中性指针输入推进 Rune 帧。

另用仓库历史提交 `2cd5c84dd19f581449ab6de9fc574761c3822ecd` 的 v1 SQL 创建 WAL 数据库。SQL SHA-256 为 `a0ce314f698a30a96203ad0e6ca3fc417c5bc0c67814a777e188f17c14b91e0c`。旧读事务在应用迁移期间继续读取 v1，新的读连接看到版本 `[1,2]` 和两条 Saved 状态。完整性检查通过。结果 SHA-256 为 `ef5660c1ef5db034754ca0611e624ad397d0b782f291d42912603978b1b669dc`。证据位于 `/tmp/siftivra-s2-migrate.o0qCFnPh/`。本项覆盖仓库已有 v1 格式的本地软件恢复，完整 S2、原生窗口和平台发布验收仍未完成。

远端 `origin/main` 已读回 `5a43d5c414976dd4456e272ae38b4c284c6c1446`，本地与远端分叉数为 `0 0`。U3 工作区矩阵为 `50/50`，manifest SHA-256 为 `063eebdbfdd4b4e8177c96a1369b3cd8a88c9c0780322641121d5495ff28b96f`。U4 detail 为 `4/4`，SHA-256 为 `bc065dd77f7285fecee04d4334121775adce6def9c478f94f422b1c4f0f24834`。U3 mixed 为 `4/4`，SHA-256 为 `8c419be310db7593e6dc19a028e97729c99d5ab44a2f7688754f37dd017e0ca0`。三份 manifest 均绑定该提交，`native=NOT_RUN`。

回放脚本和输入保存在 `/tmp/siftivra-s2-migrate.o0qCFnPh/`。`verify_desktop_migration.py` 执行中断与重启，`verify_locked_retry.py` 执行锁定后重试，`verify_historical_wal.py` 使用 `historical-v1.sql` 和 `historical-v1-revision.txt` 检查旧读事务。复跑时使用新的临时目录，脚本会创建独立数据库和输出目录。命令如下。

```sh
evidence=/tmp/siftivra-s2-migrate.o0qCFnPh
scratch=$(mktemp -d)
cp "$evidence/verify_desktop_migration.py" "$evidence/verify_locked_retry.py" \
  "$evidence/verify_historical_wal.py" "$evidence/historical-v1.sql" \
  "$evidence/historical-v1-revision.txt" "$scratch/"
python3 "$scratch/verify_desktop_migration.py" "$evidence/audited-siftivra"
python3 "$scratch/verify_locked_retry.py" "$evidence/audited-siftivra"
python3 "$scratch/verify_historical_wal.py" "$evidence/audited-siftivra"
```

## 2026-12-24 History 旧结果提示与 HTTP 错误

`f9d9da3d997206fb6ec4625371f0665df5c15a0b` 让 History 客户端在非 2xx 响应时显示 HTTP 状态码。搜索和事件页沿用结构化错误，提示不包含地址、查询内容或响应正文。HTTP `200` 的无效响应继续显示通用校验错误。

`60aa7777e1278bea1dcd663fb73ab9618cf212ee` 记录当前 History 结果的查询和服务地址。用户修改条件或服务地址时，已有结果会显示 `Showing previous history results`。新请求失败时保留旧结果并显示错误。成功返回的新结果、合法空结果和部分结果会更新来源范围并清除旧结果提示。已保存缓存的提示继续按缓存状态显示。

基线 `b0365e9` 的本地回放复现了修改查询和服务地址后旧结果缺少提示的问题。HTTP `503` 与 HTTP `200` 响应校验失败也显示相同错误。修复后的 `11` 个离屏回放场景覆盖修改查询、修改地址、两种请求失败、旧空结果、新结果、合法空结果、部分结果、格式错误、事件 HTTP 错误和紧凑浅色视图。结果 JSON SHA-256 为 `86d1a1ba34c2cc52da7550db5d6c28c99cd8aabe9c7eacb2cbd9273dba8dd253`。HTTP 日志 SHA-256 为 `89b4ce327f7adf29f04ab8889a75a041eaf9769f172dea4dfb2d138f257f43a0`。

验证环境为 macOS ARM64、Rust `1.100.1`。回环服务使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，仅监听 `127.0.0.1:61036`。服务容器、网络和监听端口在回放后已清理。证据位于 `/tmp/siftivra-s2-history-display.dEAClCsJ/`，包括 `combined-after/results.json`、`combined-after-http.log` 和各场景的结构树。

API 测试 `110/110` 通过。工作区格式、锁定全目标检查、严格 Clippy、构建和串行测试通过，含嵌套辅助测试共 `393` 项。桌面格式、锁定全目标检查、严格 Clippy、构建和测试 `256/256` 通过。Python visual `53/53` 和扫描 `65` 个 Rust 文件的 UI token audit 通过。候选程序 SHA-256 为 `9f0e842be2dba486b2b7083aad5407dd214d1c9305603a72ada14302b4091fb3`。

远端 `origin/main` 已读回 `60aa7777e1278bea1dcd663fb73ab9618cf212ee`，本地和远端分叉数为 `0 0`。三份离屏 manifest 均绑定该提交，`native=NOT_RUN`。U3 为 `50/50`，SHA-256 为 `24b7607423071790e49b723b7e18c5392e81aa9d34df51d0f059776983f769f5`。U4 detail 为 `4/4`，SHA-256 为 `639886a83b91c981e3e6b76cdfeecc2f3755095abf2f4af9b75d0e7366a189c4`。U3 mixed 为 `4/4`，SHA-256 为 `d4a8356609001543e958895db3dbe7ed1b00c0f4745987ca67153916d1be2fad`。文件位于 `combined-u3/`、`combined-u4/` 和 `combined-mixed/`。本次 History 修改的真实窗口检查尚未执行，完整 S2 和平台发布验收仍未完成。

## 2026-12-24 SQLite 导出快照一致性

基线 `106ee4a61dab86b834793dae8ff7b44a470f3e98` 在导出缓存后，另一 SQLite 连接提交完整导入。导出中的缓存、阅读状态和 History 分别来自第 `1、2、2` 代。回归期望三表均为第 `1` 代，定向测试失败。测试通过 SQLite authorizer 在准备第二张表的查询时触发导入。基线结果位于 `/tmp/siftivra-s2-history-display.dEAClCsJ/coherent-export-baseline.json`，SHA-256 为 `722b9118d66b46453a3e45212faf4569bb7bd9a3c39335bd7c21cdfcc2b9a5c9`。

修复提交 `1178626987b4f6bac22a54720e2639f47e9efbea` 在一个延迟读事务内读取三表。读取完成后结束事务，再校验和序列化。读取失败时事务自动回滚。两个回归测试确认并发导入期间导出保留完整旧代，下一次导出读取新代，导出可导入新库并在重开后保持一致。读取失败后可再次导出。数据库 schema、导出版本和字段格式保持原样。

macOS `27.2.1` ARM64、Rust `1.100.1` 上，`cargo fmt --all -- --check`、`cargo check --workspace --all-targets --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo build --workspace --locked` 和 `cargo test --workspace --locked -- --test-threads=1` 通过。工作区顶层测试 `394/394`，另有一个嵌套辅助测试通过。storage 为 `69/69`。桌面格式、锁定全目标检查、严格 Clippy、构建和串行测试 `257/257` 通过。Python visual 为 `53/53`，UI token audit 扫描 `65` 个文件并通过。

工作区日志 `coherent-export-workspace.log` 的 SHA-256 为 `4e09404b5a1fe0b042600ec54d4950ea895a77cc43d2f6014bf076b2a3434128`。桌面日志 `coherent-export-desktop-desktop.log` 的 SHA-256 为 `64876e9c7142088cfe27b74c30ce42a96e17d3bd975d575ccc6630f6caa5a00b`。日志位于上述临时目录。测试使用隔离的 SQLite 数据。此项验证不包含真实服务、原生窗口或用户备份流程，完整 S2 仍未通过。

修复已通过普通快进推送到 `origin/main`。远端读回 `1178626987b4f6bac22a54720e2639f47e9efbea`，本地和远端分叉数为 `0 0`。

## 2026-12-24 History 来源目录保留与服务切换

代码基线为 `2380e15359e3bbc9a18223bcce878c532e56bca5`。修复提交 `167e1775332e51e3b50a6f3c09404c0d1e370254` 将最近一次成功接受的来源目录与规范化服务地址一同记录。搜索结果只合并该地址返回的文章来源。相同服务返回合法空结果时，已发现的来源、名称和选中项继续保留。没有执行 Discover 时，成功的单来源文章结果也为相同服务的后续空结果提供来源范围。切换服务并接受成功结果后，界面只显示新服务的返回来源，不沿用旧服务名称或未返回来源。

三个本地 HTTP 回归在基线 `2380e15` 上均失败。它们分别复现切换服务后复用旧名称、空结果后把来源范围改回全部来源，以及未执行 Discover 时相同服务的空结果清除用户选中来源。基线运行日志 SHA-256 为 `4ff01ff2377bfe6dae4535428d9da1e384bb251dcf50e61648ceeccf54cb73f9`。最终定向测试为 `3/3`。搜索范围、合法空结果及后续请求的来源参数均有断言。

独立 ARM64 `nginx:1.31.9-alpine` 本地服务使用地址 `127.0.0.1:61039`。镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`。基线和候选各产生 12 条来源 API 请求。`verify-wire.py` 分别核对 12/12 条请求的顺序、端点、单来源 POST body 和 HTTP `200`。候选回放摘要 SHA-256 为 `3c71159e96b339819c3f9d3a9be59a45bef21a6c2ba26193c74c6c884d3bd1c5`。候选 HTTP 日志 SHA-256 为 `2c481a064f499b6048de3f92da1bee05bfdfb0c1cc3d68901d0e40b36532c196`。测试结束后容器与端口已清理。未请求真实服务。

macOS `27.2.1` ARM64 真实窗口使用候选程序 SHA-256 `177a2fe7c8d5a3e5eee7c64c6270e833998a0de5fbd8bbf24511b921a02eda71`。窗口操作检查服务 A 的来源发现、Hacker News 查询、Rust Blog 空结果及重试，再切到服务 B 查询并重新发现来源。界面显示第二服务文章，随后只显示第二服务的来源目录。原生 HTTP 记录共含 7 条应用请求。服务 B 的两条 Hacker News 请求均成功，另有 B 来源目录查询。记录 SHA-256 为 `e502763a85788d16c382016d98f9389325bdf808145d98757b6dbcc3e70d4452`。这是独立真实窗口证据，不改变离屏 manifest 的 `native=NOT_RUN` 字段。

候选通过桌面格式、锁定全目标检查、严格 Clippy、锁定构建和串行测试 `259/259`。Python visual `53/53`，UI token audit 扫描 `66` 个 Rust 文件并通过。桌面命令日志 SHA-256 为 `ed1839574df6fb35b17e4ac17e122337233b8bf85bea84c38b902ad2c060e888`。候选程序 SHA-256 为 `177a2fe7c8d5a3e5eee7c64c6270e833998a0de5fbd8bbf24511b921a02eda71`。代码提交和各项证据位于 `/tmp/siftivra-s2-remote-directory.oKDdo1vC/`。

U3 工作区、主题和尺寸矩阵为 `50/50`，manifest SHA-256 为 `5671748cf1d9871c1fe912da191ef1f8d6ee3f59010d00c3d3200e8edf3375bd`。U4 detail 为 `4/4`，SHA-256 为 `777eb57523207781dce3fb63ecba48f4e00376a976945f65fd30c16a813c135e`。U3 mixed 为 `4/4`，SHA-256 为 `fbeedf6269b703d5c084941a7432e973e8e013bdfc719476c5447f90d0f0bd54`。三份 manifest 均为 `PASS`，绑定提交 `167e1775332e51e3b50a6f3c09404c0d1e370254` 和 `native=NOT_RUN`。离屏矩阵证据位于上述目录的 `directory-u3/`、`directory-u4/` 和 `directory-mixed/`。

提交 `167e1775332e51e3b50a6f3c09404c0d1e370254` 已推送至 `origin/main`，远端分支读回相同 SHA，本地与远端分叉数为 `0 0`。本项完成所列来源目录与选中状态的软件切片，不代表完整 S2、U5 或 U6 已验收。

## 2026-12-24 来源目录重新发现与全部来源选择

代码提交 `f8047fa2ce35e2acfb60965204df8dd0f0207ff4` 在同一规范服务地址重新发现来源后，保留已经有效的 `ALL_SOURCES` 选择，并用新目录替换旧目录。回归覆盖来源名称更新、旧 ID 删除和新 ID 添加。随后选择新来源并刷新时，实际 HTTP POST 使用新来源 ID。基线 `d1567ada620adffcbfa28e277673d7e8ddf3a67e` 上的新增测试失败，原因是重新发现后 `ALL_SOURCES` 被改成首个来源 `hackernews`。修复后定向回归通过 `1/1`。

macOS `27.2.1` ARM64、Rust `1.100.1` 上，根工作区和桌面格式检查、全目标检查、严格 Clippy、锁定构建和串行测试均通过。桌面测试为 `260/260`。Python visual 为 `53/53`，UI token audit 扫描 `66` 个非注册表 Rust 文件并通过。`git diff --check` 通过。定向日志 SHA-256 为 `6b1543a1d4afb7b89566b0976f831d14f9c034f50ed4e8e021a17ce03b5be1eb`。完整检查日志 SHA-256 为 `17b813c9074f8485be5b7297dd80b239c6dd8301db1a55f1976c3e81141b197d`。日志位于 `/tmp/siftivra-s2-all-sources.a6eMzu/`。测试仅使用本地回环 HTTP 服务，没有访问真实来源。

提交 `f8047fa2ce35e2acfb60965204df8dd0f0207ff4` 已推送到 `origin/main`，远端读回相同 SHA，本地与远端分叉数为 `0 0`。本项只完成来源目录重新发现和 `ALL_SOURCES` 状态的软件切片，不代表完整 S2、U5 或 U6 已验收。

## 2026-12-24 全部来源远端刷新

代码提交 `414ff902df9a561840c54314c98a91a5d5c94b01` 已推送到 `origin/main`。在同一规范服务地址上，`ALL_SOURCES` 刷新会使用最近一次成功发现的全部启用来源 ID。明确选择单个来源时，请求仍只包含该来源。当前服务地址与目录地址不一致时，刷新不会向新服务发送旧目录 ID。目录为空时，客户端不发送 SourceBatch 请求，不回退到默认来源，保留已有 Feed 并显示 `RemoteError`。部分响应遗漏来源时，客户端保留已有 Feed 并显示 `RemoteDegraded`。请求构建器继续执行每次最多 100 个来源和 512 KiB 请求体的既有限制。该切片复用当前远程 worker 生命周期，没有扩大任务并发上限，也不构成应用退出回收验收。

回环 HTTP 来源目录测试组为 `7/7`。测试覆盖全部来源聚合、单源请求、来源目录改名/删除/添加、空目录、部分响应和服务地址切换。修复前的测试复现了 `ALL_SOURCES` 只请求默认 `hackernews` 的问题。macOS `27.2.1` ARM64、Rust `1.100.1` 上，根工作区与桌面格式、全目标检查、严格 Clippy、构建和串行测试均通过。桌面测试为 `263/263`。Python visual 为 `53/53`，UI token audit 扫描 `66` 个非注册表 Rust 文件并通过。`git diff --check` 通过。完整检查日志 SHA-256 为 `3a037e7aec5d0c7f045b50aa89efc3622701bfdc3687212fe9cee994ca6438c9`。来源目录定向日志 SHA-256 为 `608d3cda7cc10547f3d203a59dcdb36be3f41d153a5e69ed5aee154dcbbd4dbd`。两份日志位于 `/tmp/siftivra-s2-all-feed-final-reviewed.EeDxsn/`。

原生窗口使用桌面程序 SHA-256 `7c9d66d5f48f5f9cc670761045a7fa1ad43d822649292225b58f57b6165f1a41`。程序通过临时 macOS 应用包启动，最后一次成功刷新显示 `4 visible`，其中 `hackernews` 和 `rust-blog` 各有两条文章，状态为 `Remote service refreshed`。回环服务使用 ARM64 `nginx:1.31.9-alpine`，镜像摘要为 `sha256:fb4658584bd9a916ffb6f6e365f97c25cfdb2923801f551ea08356e695f14ff7`，端口为 `127.0.0.1:62461`。服务记录 SHA-256 为 `6a7a2572129ceb650c57bc9a8b7a8fdb5542d12a0a114a40f8ec251b8e15986a`。服务日志没有记录 POST body，因此实际窗口的精确来源 ID 由上述 loopback 测试核验。容器、网络、端口和临时应用包均已清理，未请求真实服务。

原生窗口单源操作曾收到静态双源测试响应，客户端按来源范围契约拒绝该响应并保留当前筛选文章。因此本项的原生窗口证据只验收成功的全部来源刷新，单源请求范围由 loopback 回归验收。第一次静态模拟响应也曾对 POST 返回 HTTP `405`，随后已调整模拟服务并完成成功窗口复核。完整 S2、U5 和 U6 仍未验收完成。

## 2026-12-24 全来源请求数量上限

测试提交 `f653257d173fa9ab9285969ba919f932a9fc8e9e` 在桌面 `ALL_SOURCES` 刷新路径锁定 SourceBatch 的 `100` 项来源上限。发现 `100` 个启用来源后，客户端发送包含全部 `100` 个 ID 的单次 POST，并接受合法空响应。发现 `101` 个启用来源后，目录仍可成功加载。刷新在本地请求构建阶段失败，没有发送 POST。旧 Feed 和 `ALL_SOURCES` 选择保持不变，界面状态为 `RemoteError`。

本地回环来源目录边界测试为 `2/2`。根工作区与桌面格式、全目标检查、严格 Clippy、构建和串行测试均通过。桌面测试为 `265/265`。Python visual 为 `53/53`，UI token audit 扫描 `66` 个非注册表 Rust 文件并通过。`git diff --check` 通过。完整检查日志 SHA-256 为 `c5a1efd10a3b1a86823fd2955da7dc13b428a2a23077e60c126642f9936ba796`。定向日志 SHA-256 为 `9f0c8ee5a4bcbf87872e109c7a205ea49f4973b0713b050f662515ed487ffa9b`。日志位于 `/tmp/siftivra-s2-source-cap-reviewed.5lJJfZ/`。测试只使用合成数据和本地回环 HTTP。未访问真实服务，也未新增原生窗口验收。

测试提交 `f653257d173fa9ab9285969ba919f932a9fc8e9e` 已推送到 `origin/main`，远端读回相同 SHA。本节只锁定来源数量边界，不表示完整 S2、U5 或 U6 已验收。

## 2026-12-24 History 缓存时钟回退

测试提交 `b1da23e03fa28c7c24f7e73d0602d451f3b9cdb6` 已推送到 `origin/main`，父提交为 `5d115fa3845b75e6b1b6ad01f61c54a5180ab82a`。新增回归 `clock_rollback_rejects_future_cache_without_replacing_previous_history` 使用固定时间，把当前时间设为 History 缓存 `fetched_at_ms` 的前一天，以验证墙上时钟回退。测试确认超出 future-skew 范围的缓存会被拒绝，已有 History rows 不会被替换，缓存不会显示为 fresh，且 `HistoryError` 会保留。

macOS `27.2.1` ARM64、Rust `1.100.1` 上，桌面格式检查、全目标检查、严格 Clippy、构建和串行测试通过，桌面测试为 `266/266`。`cargo fmt --all -- --check` 和 `git diff --check` 通过。此次改动只新增桌面测试，因此新增测试后没有重跑 workspace check、build 和 test。完整验证日志 SHA-256 为 `0db8e7cb1afd2fd7eedf443990cdccd321224dfe1cb6b774b8cedfc95b231124`，定向日志 SHA-256 为 `6d9970af506c617c1610dc65ae648b562f99c024f57be2d872c9714981cd8764`。日志位于 `/tmp/siftivra-clock-rollback-reviewed.VBCBUG/`。

本节只记录这一项 History 缓存时钟回退行为。其他缓存和阅读状态的时钟语义，以及完整 S2，仍未全部验收。真实服务、原生 UI 和 CI 不适用于本项测试，也未作为通过证据。

## 2026-12-24 待确认阅读操作的退出保护

代码提交 `541d58409f16361b8223734c0d392d2c2451fd1d` 保护显式 SQLite 持久化路径中的待确认阅读操作。普通退出或 `QuitReason::Update` 到达时，若还有待写入操作，应用会暂缓退出，并暂停新的阅读状态操作。每条写入收到确认后，应用只重发一次原退出原因。存储不可用且两个持久化 worker 均已停止时，界面提供重试、取消和明确放弃三项操作。取消通过 `Tx::cancel_quit()` 撤销暂缓的退出请求。放弃只清除未确认操作，不标记写入成功。`QuitReason::SessionEnd` 立即继续退出，并只记录未确认操作数量。

在 macOS `27.2.1` ARM64、Rust `1.100.1` 和 Rune `32ca207562f0f043d00773373f914f389ac7dc34` 上，桌面测试为 `277/277`，视觉测试为 `53/53`，UI token audit 扫描 `71` 个非注册表 Rust 文件并通过。格式、全目标检查、严格 Clippy、构建和 `git diff --check` 全部通过。完整验证日志位于 `/tmp/siftivra-quit-guard-post-rebase.AxApNa/validation.log`，SHA-256 为 `23c1a2733e7dc219ed0609511af142e0270c8c3b26287500afa86941cee6490d`。

实际执行的命令如下。

```sh
rustup run stable rustc -Vv
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -p 'test_*.py'
python3 apps/desktop/tests/visual/audit_ui_tokens.py
git diff --check
```

真实窗口使用隔离临时应用、`SIFTIVRA_STORAGE_PATH=/tmp` 和四条本地合成文章。保存一条后按 Cmd+Q，界面显示未保存提示及 Retry、Cancel、Discard 操作，并禁用阅读状态控件。Cancel 后保存计数仍为 `1`，阅读控件恢复。随后再次按 Cmd+Q 并选择 Discard。记录的进程 PID `66830` 在按钮操作后已退出，未发现匹配的 Siftivra 测试进程。临时应用包已清理。本次未保存窗口截图文件，也未请求真实 LatestNews 服务。

本切片未加入独立 Outbox，也未证明所有后台任务已回收。操作系统会话结束或强制结束进程时，仍可能丢失未确认阅读操作。跨进程持久恢复提案见 [`docs/04-reading-state-durable-outbox-adr.md`](04-reading-state-durable-outbox-adr.md)，该提案仍待审查。完整 S2 仍未通过。

## 2026-12-24 来源目录单源刷新与空结果重试

测试提交 `05e61404582f6597ebef188259d84f8c19abd912` 扩展了本地 HTTP 回环测试。`discovered_directory_survives_single_source_refresh_and_empty_retry` 先发现来源目录，再执行全部来源刷新、非空单来源刷新、合法空结果和同一来源重试。测试确认单来源刷新后目录、来源名称和选择保持不变，并检查三次单来源 POST 都使用 `rust-blog`。服务切换隔离由 `a_different_endpoint_cannot_reuse_discovered_names_or_sources` 和 `a_changed_endpoint_does_not_send_an_old_explicit_source_id` 覆盖。第二服务没有复用第一服务的来源名称或目录 ID，也没有收到第一服务独有的显式来源 ID。本次没有修改运行时代码。

macOS `27.2.1` ARM64、Rust `1.100.1` 上，来源目录测试组通过 `9/9`，桌面串行测试通过 `266/266`。根工作区与桌面的格式、全目标检查、严格 Clippy、构建和串行测试均通过，`git diff --check` 通过。完整验证日志 SHA-256 为 `a2ce2c6d1ab1d49ddafb0da5bc079159d8a820be5f0f4d0551956c12ae2a0e5c`，位于 `/tmp/siftivra-source-directory-reviewed.pqjlWQ/validation.log`。测试只使用本地 mock，没有访问真实服务。本次未新增原生窗口验收。代码提交已推送至 `origin/main`，完整 S2 仍未验收。

## 2026-12-24 当前 main 软件质量门禁

候选提交为 `49f6854c07d87f025c77ee584320a04491664a60`。环境为 macOS Darwin `27.2.0` ARM64、Rust `1.100.1`、`aarch64-apple-darwin`。当前候选通过以下检查：

- `cargo fmt --all -- --check`
- `cargo check --workspace --all-targets --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo build --workspace --locked`
- `cargo test --workspace --locked -- --test-threads=1`：`395/395`
- `cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check`
- `cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked`
- `cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings`
- `cargo build --manifest-path apps/desktop/Cargo.toml --locked`
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`：`277/277`
- `python3 -m unittest discover -s apps/desktop/tests/visual -p 'test_*.py'`：`53/53`
- `python3 apps/desktop/tests/visual/audit_ui_tokens.py`：扫描 71 个 Rust 文件并通过
- `git diff --check`

测试使用项目合成数据和本地测试服务，没有请求真实 LatestNews 服务。本节只记录软件及无头检查结果。待确认阅读操作的原生窗口证据仍绑定代码提交 `541d58409f16361b8223734c0d392d2c2451fd1d`，不由本次无头检查替代。当前 S2-P0 仍待维护者确认，完整 S2 尚未验收。

验证日志位于 `/tmp/siftivra-s2-current-main.SVJYSn/validation.log`，SHA-256 为 `e2921cd379378e70febc319608684daf1d8dcef53a6e135082c27921d37df46a`。
