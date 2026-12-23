# 验收标准与性能基准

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

每项 acceptance record 记录 commit+lock、机器/OS、工具、输入数据、命令、原始输出、状态 pass/fail/not-run、缺陷及复跑。当前无性能实测；初始探针只是离线可构建性待验证。正式发行须许可证/第三方 notices、签名、安装升级卸载、旧版回滚、独立数据目录与导出验证；未批准不发布。旧客户端完全独立。
