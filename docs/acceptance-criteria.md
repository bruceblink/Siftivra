# 验收标准与性能基准

> 2026-12-31：[ADR 08](08-local-collection-adr.md) 已取代远端优先路线。下文 LatestNews 接口及产品对照仅适用于历史路径回归；独立采集以 L1–L4 验收，不得用旧接口成功替代。

本文定义专项验收条件。产品范围与阶段顺序统一见 [主线开发计划与产品设计](01-development-and-design-plan.md)。

## V2.0 产品继承专项增量验收

新增用例初始均为 NOT_RUN，现有 S2/U0–U6 门禁及专项 PASS 不变。每项使用固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 与 Siftivra 候选、Rune revision、lock、fixture SHA、命令、原始日志、机器/OS、PASS/FAIL/NOT_RUN 及差异 ADR。从 [继承矩阵](latestnews-product-parity.md) 追溯。先合成/mock 与差分，真实低频只读联调另授权。以下不是本次运行结果。

| 用例 | 必须检查的输入与结果 | 阶段 |
| --- | --- | --- |
| LP-T01 | 显式 source/sources 完整分区、未知 ID/selector 组合、limit/since/columns/types echo、空/partial/503/错误；遗漏必须有专属诊断，失败保留同 scope 旧数据，合法空不回填；差分 100% 或记录获批差异 | S2 |
| LP-T02 | URL 变体、同条多来源、排序 tie、源切换及迟到响应；保留来源集合与稳定 key，不污染其他 endpoint/node/account/profile，刷新不跳动 | S2 |
| LP-T03 | q/source/since/limit、FTS/LIKE、503 与空结果；registered/candidate、alias/registeredAt、游标倒退/错误计数、动态变更和重载；禁止候选 event GET、禁止声称固定快照 | S2 |
| LP-T04 | pending/ACK 丢失、Unknown/Rejected、较新 revision、主库锁/缺失、paired restore、错误 scope、取消/退出及 2 秒交互期限；重启只能按原操作幂等恢复，不把 OutboxOnly 标为已应用；已确认持久接纳不可静默丢失 | S2 |
| LP-T05 | 用户状态语义矩阵 (later/favorite/hidden/read/history)、独立标志组合、迁移版本/冲突/重复导入/回滚；合成 export 无损，未知映射拒绝，不写旧目录；真实迁移仅另行审批 | S6 |
| LP-T06 | insights 选择范围、limit、计数、generatedAt、partial/errors、已登记/候选/冲突、来源集合且可跳转验证过的 event ID；坏行不能污染兄弟；合法空与 unavailable 分离，缓存不冒充实时，不写入事件注册表 | S6 |
| LP-T07 | 来源健康/设置/导出；明确展示可用/缺失/陈旧、权限、失败原因和更新时间；无能力控件禁用，不泄露诊断中的凭据；授权时合成导出 round-trip | S6 |
| LP-T08 | Registry Candidate→Reviewed→Approved、到期/撤销、opt-in、host/redirect/限速/响应上限、重复条目；不允许未审查端点进入真实调度；正文许可/存储限额/删除可追溯 | S6 可选 ADR |
| LP-T09 | 同一合法标注集固定版本与种子，基线为 LatestNews 现有算法：报告去重 precision/recall、事件误合并/漏合并、相关性 NDCG@K、有效来源占比及 p95 处理延迟；候选不注册，禁止以减少覆盖获得虚假收益，先冻结样本/门槛，达不到即 defer | S6 可选 ADR |
| LP-T10 | 同平台原生窗口、安装/升级/卸载和回滚、中文 IME/a11y、网络切换/睡眠/退出、本地恢复/内存；按下文既有性能与平台门禁，不拿 Rune headless 与 Electron 端到端值直接比较 | S3–S6 |
| LP-T11 | 同步仅独立 ADR；操作重放、断网、时钟回拨、删除 tombstone、重复/乱序、账号切换、回滚；跨端收敛/no silent data loss，未批准不启用 | S6 可选 ADR |

LP-T01–04 不取代现有 S2 验收条件。S6 正式发布还需承诺范围 LP-01–06/08 等价、LP-T05–07/10 相关条件通过及所有适用 UI/平台/许可/发行门禁；可选 LP-T08/09/11 未实施明确 NOT_APPLICABLE 或 NOT_RUN（理由），不得宣称有功能。旧端退出需用户另行批准。实际设备断电/内核崩溃未测试不得写为 PASS。

仅文档修改按范围、链接、基线一致性审查，不声称运行时通过；代码 PR 执行既有 CI。


所有数值是初始候选预算，待相同条件实测校准后固化；不以目标值当结果。

## UI 重构专项门禁（2026-12-23）

U0–U6 UI 重构采用 [开发与测试验收规范 V1.0](ui/development-and-acceptance-v1.md) 和 [机器可读验收用例矩阵](ui/acceptance-matrix-v1.json)。所有新增用例以 `NOT_RUN` 初始化；必须绑定候选 Commit SHA、Rune revision、lock、环境、输入及原始证据。视觉基线不得自动更新；Headless 结构/像素证据和实际原生窗口证据单独验收。既有 S2 软件层标准保持不变，目标平台发布须独立通过适用 U5/U6 门禁。文档批准不代表程序、原生渲染或性能验收通过。

## 正确性和 CI

- S0 core：cargo fmt、clippy -D warnings、cargo test --locked；包括 latest-wins、取消、重复完成、游标倒退/超前、重复去重、身份变化、空可见页、reload 过期结果、计数错误。Rune 独立 macOS 手动/相关 PR workflow；生成 lock 仅 bootstrap，正式验收必须固定 lock。headless PNG/tree/script 可提供结构和交互证据，不能证明可见原生窗口。
- S1：全部本地 HTTP 契约向量通过；真实只读 endpoint 单独验收；启动、来源选择、加载/空/失败/部分/重试、刷新位置保持；退出没有残留进程/后台请求。非法数据不得改变旧有效 UI。
- S2（当前软件层门槛）：跨语言差分 fixture 100% 匹配或有获批差异；重复、乱序、过期、取消、跨 endpoint、合法空、遗漏、版本与损坏行投影、动态成员变更；断网重连、写入中断、磁盘满、时钟倒退、迁移重启、导出导入，软件可复现范围内用户数据零丢失。缓存清理仅影响缓存；未验证状态不得标 fresh。真实硬件故障、窗口手工拖动和跨设备实机恢复不属于当前软件层 S2 门槛，按平台证据单独记录。
- 所有阶段记录 P0/P1 缺陷；崩溃、错配、数据丢失、契约错误接受立即阻断。真实线上样本不替代合成测试。

## 当前软件优先范围（2026-12-21）

本阶段只用软件证据推进开发和 S2 判断。contract、API、core、desktop worker、local fixture、低频只读服务、plain SQLite 以及可重复的软件故障恢复属于当前门槛。kernel panic、断电、完整主机恢复、真实硬件窗口拖动、真实设备点击、跨设备实机操作和移动端真机检查保留未执行事实与风险，但不阻塞软件开发。

桌面 UI 使用默认 `1920x1080`、最小 `960x640` 和响应式 headless tree 作为当前软件验收证据。用户已选择不要求手工改变窗口尺寸，因此原生拖动尺寸不作为当前门槛。公开测试数据没有 `eventId` 时不发送 event GET；本地 contract/fixture 事件分页测试仍需通过。事件服务和硬件平台证据在获得可用样本或设备后单独复核。

性能实验和完整原生矩阵属于后续发布准备工作。它们的未执行状态不能写成通过，也不能反向阻塞当前软件层切片；软件层仍必须满足本节列出的格式、测试、契约、错误处理和数据完整性条件。

## 性能实验（后续发布准备，不阻塞当前软件层 S2）

基线 LatestNews React/Electron，同 SHA 同 fixture；Rune 固定 rev。macOS 同设备/系统/分辨率/刷新率/字体/内容/缓存/供电，交替顺序。真实网络与回环结果分列。30 来源常规，3000/10000 合成 rows，1/10/60 Hz 更新、可选 120 Hz 压力；正常生产轮询仍 ≥120s。记录资源、请求数/字节、首条可见、输入到呈现、frame interval、CPU/GPU、PSS/平台等价内存、功耗、掉帧、缓存命中、恢复延迟。冷暖至少 10 对，交互每场景至少 7 对，p50/p95/p99/max、原始向量、噪声与失败样本；禁止剔除慢样本。30 分钟持续运行（120 槽位）并在发行前 2 小时、重复 lifecycle；统计资源趋势与退出回收。

目标：同 60Hz 实机 p95 帧间隔 ≤16.67ms、掉帧率 ≤1%；关键交互 p95 不劣于对照 10%，至少一项核心指标（首条可见/内存）可重复降低 ≥20%。差异不超过测量噪声不认定收益。移动真机与同设备原 PWA 可运行版本对照，禁止跨设备排名。Rune headless benchmark 不含 paint/GPU/present/a11y，不能拿 CPU commit 数字直接对比 Electron 端到端。

## 原生矩阵（后续平台证据，不阻塞当前软件层 S2）

macOS：原生实际可见窗口、激活/焦点/关闭重开、Retina、中文 IME、快捷键、VoiceOver、睡眠恢复、外链、进程回收。Windows：混合 DPI、窗口焦点、IME、键盘/UI Automation、系统浏览器及安装。Linux：Wayland/X11、Vulkan/软件回退、字体及输入、AT-SPI、窗口管理器。各平台实际录制或日志证据；无头截图/Xvfb/编译不等于真实窗口。

iOS：模拟器构建 + 真机，触摸/滑动、转向/安全区、动态字体、VoiceOver、键盘/中文、挂起恢复/低内存、网络切换/功耗、签名安装。Android：模拟器 + ARM64 真机与中低端机，Surface attach/detach、返回/导航手势、混合字号、TalkBack、IME、进程死亡、网络切换、APK/AAB 签名、GPU fallback。Web：Chrome/Safari/Firefox 至少记录各自 WebGPU 或 CPU fallback，WASM MIME/HTTPS/CORS/CSP，首屏体积和加载、键盘/IME、a11y DOM mirror、离线/配额/刷新；不可用能力有明确降级。

## 证据与发布

每项 acceptance record 记录 commit+lock、机器/OS、工具、输入数据、命令、原始输出、状态 pass/fail/not-run、缺陷及复跑。S3 已取得 macOS 原生呈现取证和单端资源采样等证据，具体候选、条件和限制见[主线计划的 S3 记录](01-development-and-design-plan.md#5-阶段顺序与当前状态)。完整配对与原生目标仍待验收。正式发行须许可证/第三方 notices、签名、安装升级卸载、旧版回滚、独立数据目录与导出验证；未批准不发布。旧客户端完全独立。
