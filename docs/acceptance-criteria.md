# 验收标准与性能基准

> 2026-12-31：[ADR 08](08-local-collection-adr.md) 已取代远端优先路线。下文 LatestNews 接口及产品对照仅适用于历史路径回归；独立采集以 L1–L4 验收，不得用旧接口成功替代。

本文定义专项验收条件。产品范围与阶段顺序统一见 [唯一开发基准](09-topic-and-event-tracking.md)。

## 既有版本回归用例（不定义产品排期）

新增用例初始均为 NOT_RUN，现有 S2/U0–U6 门禁及专项 PASS 不变。每项使用固定 LatestNews `de296df70c427be159539793e03f533a9208a96a` 与 Siftivra 候选、Rune revision、lock、fixture SHA、命令、原始日志、机器/OS、PASS/FAIL/NOT_RUN 及差异 ADR。从 [继承矩阵](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/latestnews-product-parity.md) 追溯。先合成/mock 与差分，真实低频只读联调另授权。以下不是本次运行结果。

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

历史 UI 回归仍须核对[机器可读验收用例矩阵](ui/acceptance-matrix-v1.json)。所有新增用例以 `NOT_RUN` 初始化；必须绑定候选 Commit SHA、Rune revision、lock、环境、输入及原始证据。视觉基线不得自动更新；Headless 结构/像素证据和实际原生窗口证据单独验收。既有 S2 软件层标准保持不变，目标平台发布须独立通过适用 U5/U6 门禁。文档批准不代表程序、原生渲染或性能验收通过。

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

每项 acceptance record 记录 commit+lock、机器/OS、工具、输入数据、命令、原始输出、状态 pass/fail/not-run、缺陷及复跑。S3 已取得 macOS 原生呈现取证和单端资源采样等证据，具体候选、条件和限制见[S3 历史采样记录](s3-measurement-record.md)。完整配对与原生目标仍待验收。正式发行须许可证/第三方 notices、签名、安装升级卸载、旧版回滚、独立数据目录与导出验证；未批准不发布。旧客户端完全独立。

## 工程复验命令

每个切片记录候选 SHA、工具链、锁文件、环境、样本、命令、原始结果和 PASS/FAIL/NOT_RUN。软件检查按变更范围执行，Rust 代码的常用检查如下。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --test-threads=1
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
python3 -m unittest discover -s apps/desktop/tests/visual -q
python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --check
```

上述命令是复跑入口。实际执行结果以对应候选的记录为准。真实窗口、IME、辅助技术、GPU、设备、性能、签名和回滚需分别验证。无头截图和编译不能证明原生验收通过。正式发行前须完成适用的平台、许可与发布条件，详见 [许可证决策](licensing.md)。


## 历史界面回归方法（不作为新界面设计）

T0 静态：根和桌面 fmt/clippy/check/locked test，Cargo.lock 必须存在；依赖方向及 token 使用 lint（允许 design_system/adapter 的白名单）；全量 preserve 行为测试。
T1 单元：颜色对比度、主题映射、字号、布局阈值（1199/1200/1201，819/820/821 以及新阈值）、命令可用性、图标名称、视图投影、过滤、计数、稳定键。测试不只断言常量，还断言行为。
T2 组件：按键/焦点、hover/pressed/disabled/loading/error、菜单关闭及焦点回归、文本/IME 编辑、语义 key、控件对比；截图以真实 Rune 输出为证。
T3 交互/业务回归：四工作区、Up/Down/Enter/Escape、选择清除、保存/已读/隐藏/恢复、筛选、来源切换、刷新、滚动恢复、显式网络授权、失败/重试、过期结果、重启持久化恢复；使用既有测试 + 新 UI 驱动测试。
T4 Headless 几何与像素：PNG 解码、尺寸/缩放、内容非空非纯色、tree 关键控件键、可见可达、无非预期重叠/截断/溢出、滚动区有效、字体无缺字；区分合理裁剪（滚动 viewport/虚拟行）与错误裁剪；不能只看 warnings 为空。若本版 tree 不提供文字边界，追加专用布局断言或 screenshot 检查，不假定 schema。
T5 原生：真实窗口和设备、系统字体、缩放、输入法、无障碍辅助技术；记录截图/视频/手工步骤。禁止用截图树推断 VoiceOver 可用。
T6 性能/稳定性：release 端到端（input→present，不把 Headless CPU timing 当显示帧耗时）；同机同版本同 fixture 对比；根业务数据完整性、更新频率与资源回收。

详细用例见 [机器可读验收用例矩阵](ui/acceptance-matrix-v1.json)。U0.1 已将 UI-001 至 UI-004 记录为 PASS；其余未执行用例仍按矩阵记录为 NOT_RUN 或其他实际状态。历史源码报告不等价于本轮独立执行。

### 5.1 截图矩阵与执行策略
PR 快速层：refreshed 未选中/选中、history-fixture、ReadingList/Hidden 正常或空、错误/部分/长标题；1440×900 和 960×640，两个主题；按变更选择相关场景，固定 smoke 必须运行。
夜间/合并候选层：1920×1080、1440×900、1280×820、1280×800、1199/1200/1201×820、960×640、720×480 headless 压力；主题 light/dark、缩放 1x/2x（仅接口支持时；否则单列实机）、中/英/日混合；正常/选中/空/加载/错误/部分/离线/长标题/高密度。全组合并非每次必要：核心场景×全主尺寸×双主题强制；边界、输入法等正交专用用例；记录覆盖缺口。
发布层：实际目标平台和设备；移动 390×844 等在对应宿主实现后执行。

### 5.2 可重复执行命令（U0.1 已执行；以下保留为复验入口）
```bash
git rev-parse HEAD
rustc -Vv
cargo -V
test -s Cargo.lock
test -s apps/desktop/Cargo.lock
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
mkdir -p evidence
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene refreshed --size 960x640 --chrome \
  --snap evidence/refreshed-960x640.png \
  --tree evidence/refreshed-960x640.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene history-fixture --size 960x640 --chrome \
  --snap evidence/history-fixture-960x640.png \
  --tree evidence/history-fixture-960x640.json
```
U0.1 实际执行记录和证据索引见 [U0.1 UI 离线基线证据](ui/00-baseline.md)。本轮已确认 UI-001 至 UI-004 为 PASS。U0.2 软件证据见 [Rune 能力核对](ui/01-rune-capability.md)、[虚拟列表能力实验](ui/02-virtual-list-capability.md) 和 [Rune A/B 记录](ui/04-rune-ab-capability.md)；原生字体、输入法、焦点和缩放证据见 [原生窗口、文字与缩放能力记录](ui/03-native-text-capability.md)，状态保持 `NOT_RUN/DEFERRED`。U0.3 软件 CI 配置和本地检查见 [U0.3 软件 CI 与结构门禁记录](ui/05-u03-ci-evidence.md)；远端 Actions 运行未轮询。U1.1 原型软件检查见 [U1.1 Siftivra 高保真原型记录](ui/06-u1-prototype.md)，用户已批准视觉方向。U2.1/U2.2 适配、U2.3 gallery 和 Dark/Light 软件切换证据见 [U2.1/U2.2 UI Kit 适配切片记录](ui/09-u2-adapter-evidence.md)、[U2.3 离线组件 Gallery 记录](ui/10-u2-gallery.md) 和 [U2.1 桌面主题切换证据](ui/11-u2-theme-evidence.md)；下一步需要补齐真实 Kit/组件状态和批准边界。硬件原生证据不阻塞当前软件切片。theme/scale/fixture/interaction CLI 参数待核实后实现，不杜撰当前参数；debug headless 与 release 性能单独运行，未来 release 是否启用 devtools 需明确。

### 5.3 视觉差分门禁
- 命名：<app-sha>/<rune-sha>/<platform-renderer-font-id>/<scene>/<theme>/<logical-size>@<scale>/{actual.png,tree.json,metadata.json,diff.png,log.txt}。
- U0 重复同输入同平台至少 5 次，计算像素噪声和几何稳定性；锁定字体、时间、动画完成、颜色空间、分辨率、输入、renderer、fixture。不同平台/renderer 不共享像素 golden。
- U2 之后只使用人工批准的 Rune golden；可根据校准制定像素变化区域和颜色容差，不设未经验证的“1% 就自动通过”。禁止自动覆盖 golden；所有变更输出 before/after/diff、变化原因。
- 负样本验证：删除关键按钮、截掉标题、遮盖面板、错色、纯色 PNG、过大偏移时必须使相应 gate 失败；同场景允许的抗锯齿差异不应引发无因失败。
- 审阅者检查真实完整截图（不是缩略图）及局部细节、必要时与原型叠加；视觉审阅人不能仅凭测试数字确认美观。

### 5.4 性能预算（沿用现有 docs/acceptance-criteria.md，以下均为目标）
- macOS 同机 60Hz p95 frame interval ≤16.67ms、掉帧率 ≤1%；需要 120Hz 设备才测 8.33ms，未测标 NOT_RUN。
- 关键交互 p95 不劣于基线 10%，本地可见反馈候选绝对 p95 ≤50ms；统计噪声后再冻结，至少一个核心指标（首条可见或内存）可复现降低 ≥20% 作为现有发布对照目标。
- 30 来源、3000/10000 合成行；1/10/60Hz 更新为合成压力，并非线上轮询；正常生产频率仍不快于 120s。固定种子、同机、交替运行，冷暖≥10 对，交互每场景≥7 对；记录 p50/p95/p99/max、失败、原始 samples、CPU/GPU、内存、首条可见、输入到呈现、恢复、功耗（设备支持时）。
- 30 分钟持续运行，发布前 2 小时、重复关闭/重开；检查队列、任务、内存趋势、worker/进程回收；UI 线程不得执行阻塞式 HTTP 或数据库写入。
- 性能门禁不得用单次测试或删除慢样本替代；无法取得可比环境则不写性能已达标。
