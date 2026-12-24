# 后台任务生命周期工程规范 V1.0

状态：维护者批准的工程约束；不是现有实现已符合规范的声明。适用于新增、修改后台任务及其验收。既有缺口按现行开发计划逐步修复；不得因此改写历史验收、跳过门禁或提前推进阶段。

## 1. 强制契约

- 每项后台任务必须有唯一 TaskId、明确所有者（应用、窗口或操作）、可追踪的任务句柄、取消路径、结果归属、资源边界和退出结果。禁止无监督 detach；句柄移交必须有可追踪接收方。
- Application Supervisor 管理运行时、任务注册表、有界准入及根取消信号。窗口仅管理自身 scope、订阅和投影；窗口关闭不隐含应用退出。操作 scope 使用生命周期内不复用的 epoch/request ID，防止旧结果、重复终态和跨 scope 更新。
- UI 状态由 UI 线程独占更新；后台任务仅通过有界消息或终态槽发布。UI poll/update 不执行阻塞 IO、block_on、join 或可能阻塞的 Runtime drop。发送成功才触发唤醒；消费端关闭后停止该订阅，窗口独占任务协作取消。终态不可静默丢弃，队列满必须有显式策略和可观测结果。
- 协作取消必须覆盖等待、网络 IO、CPU 批次及持久化边界；给阻塞调用配置独立的有界中断/超时机制。取消只是请求，不证明任务已停止。异步 abort 后必须 await 观察终态；已经运行的 spawn_blocking 与普通线程不可依赖 abort 强制停止。不可控且必须硬截止的工作需独立隔离、终止及恢复方案。
- UI 结果投影与业务副作用独立：UI 先接受取消则拒绝随后迟到成功；先接受完成则不能被后来取消覆盖。重复结果只投影一次。已提交的文件、数据库、远端副作用必须保留真实状态，以事务、幂等键、检查点或对账处理，不因 UI 取消宣称回滚。
- 任务业务终态（Complete/Failed/Cancelled 或明确的已提交状态）和回收终态（Reaped/Unreaped）分离。干净退出只有所有应回收任务实际结束、对应句柄 join/await、资源释放和必要持久化均有证据时才成立。超时、panic、进程退出、框架回调标记、取消信号、token drop 均不能单独作为回收成功证据。

## 2. 运行时与关闭契约

独立线程 + current-thread Tokio Runtime 适合小型探针或明确隔离的长期 worker，必须保留 std JoinHandle。生产多任务优先复用应用级 Runtime（候选设计，不要求现在迁移），由监督器保留 JoinHandle/JoinSet；有界队列和并发限制不得放松。移动端、Web、非 Tokio host 使用等价所有权与退出机制，不机械套用桌面 Runtime。

生命周期：Running → Quiescing（停止准入、失效投影、发取消）→ Draining（非 UI 协调器等待）→ Stopped 或 TimedOut/Failed。接受关闭/退出后幂等；取消关闭请求不得提前停任务；重复退出不得重置截止时间。超时保留尚可回收的任务句柄与责任主体，并记录未回收项；进程即将终止时依赖已经持久化的恢复点，下一次启动对账。禁止把停止等待当成已回收。

Rune 固定研究 revision [75744cec4665b9e11516d1a69f31c588cdef3e9a](https://github.com/anomalyco/rune/tree/75744cec4665b9e11516d1a69f31c588cdef3e9a) 提供 [关闭与退出钩子](https://github.com/anomalyco/rune/blob/75744cec4665b9e11516d1a69f31c588cdef3e9a/crates/rune-host/src/app/hooks.rs) 和 [有界清理 token](https://github.com/anomalyco/rune/blob/75744cec4665b9e11516d1a69f31c588cdef3e9a/crates/rune-host/src/app/quit_request.rs)：
- on_close_request / on_quit_request 处理允许、拒绝或延期。on_close 失效窗口 scope；on_quit 幂等停止应用准入并发根取消。最后窗口关闭可能先 on_close 再 on_quit，不能依赖固定顺序或重复销毁。
- on_quit_cleanup 在支持的交互式退出路径将 token 交给非 UI 清理协调器。业务退出报告独立于 token；报告须区分 Clean、TimedOut、Failed。平台不支持或系统会话结束时，不能等待任意长时间，须在运行中持久化重要状态。Android 最终 Activity 销毁、Web pagehide、系统强杀和会话结束分别验收。
- 初始桌面交互退出预算提案：2 秒（协作取消 1 秒、异步 abort/await 0.5 秒、剩余协调与记录 0.5 秒）。不是实测 SLA，也不是对不可中止工作必然结束的保证；按业务与平台验收后确定，保持现有更严格门禁。

## 3. 验收与可观测性

新增及修改后台任务的 PR 必须说明所有者、取消传播、队列和并发上限、业务终态、资源回收及退出预算，明确无法取消的 I/O 和恢复策略。采用受控时钟、门闩、通道、故障注入及 join/await 证据，不用 sleep 猜测竞态顺序。

必须覆盖适用场景：提前关闭/退出（包括首帧前）；拒绝关闭；取消先于/同时/晚于完成；结果已入队但未投影；发送端/接收端断开；队列满；过期代际、重复结果、重开；异步 abort/await；不可中止阻塞任务导致超时且不虚报回收；重复退出不延长 deadline；任务 join 和真实代表性资源释放；适用持久化恢复与应用/窗口 scope 隔离。

记录候选 commit、依赖 revision、环境、命令、场景、TaskId/scope（无敏感 payload）、单调事件序列、取消请求和确认、业务终态、资源释放证据、join/await 结果、未回收项、退出码和恢复点。按 PASS/FAIL/NOT_RUN/不适用（附理由）分别记录。L0 纯 Rust 软件测试、L1 Rune 离屏测试、L2 真实原生平台测试分层，不可互相替代；现有开发与发布门禁保持不变。

研究依据：2026-12-24 独立 Linux Rust 1.99.1 / Tokio 1.54.1 实验 15/15，通过额外 100 轮串行及 20 轮并行，总计 1815 次测试执行；模拟 UI 投影、join、取消与 UnixStream 对端 EOF。阻塞任务在 shutdown_timeout 返回后继续运行的反例通过。这是独立实验结果，非本仓库候选 CI；实际 Rune 离屏候选未编译/运行，原生提前退出未验证。不得据此标记任何产品阶段已验收。

## 4. Siftivra 适用规则

当前主线基线 [e9280c6fa8d69fd4f6cf0da1c3293809ce803d3b](https://github.com/bruceblink/Siftivra/commit/e9280c6fa8d69fd4f6cf0da1c3293809ce803d3b)。保留 architecture.md 的 scope、latest-wins 和 IO 约束，以及 acceptance-criteria.md 的软件优先边界。UI-037 现有 [软件边界](ui/39-u6-stability-software-boundary.md) 与 NOT_RUN 状态不变；当前方案不是现有所有 worker 均已回收的声明。

- 信息源同步、缓存写入、Reading/History 持久化归应用 scope；页面搜索、分页、正文请求与窗口订阅归视图 scope。关闭页面不自动取消已安全提交的持久化操作。
- 绑定 endpoint/node/account/filters/session generation、请求 ID 与 cursor；同一查询 latest-wins，来源并发和分页独立；取消或过期结果不能推进 cursor、替换有效 Feed 或越 scope 写入。仍运行的阻塞 ureq socket 不能因 fencing 就称已物理取消。
- 数据库操作使用独立事务边界、明确错误与恢复点；用户持久动作不得静默丢弃。读取/抓取/解析/持久化任务监督器按既有 S2 与 UI 阶段逐步实现；应用退出停止准入与调度，按安全事务边界完成/取消写入和恢复记录，等待任务并报告未回收项。保持既有并发限制、最小刷新间隔、opt-in、授权及 source rights 审核。
- 不改变 LatestNews 读接口、默认离线模式、生产服务、现有 UI 重构路线、平台门禁和 S6 信息采集边界。长期共享 Runtime 是候选实现方向，不要求此 PR 更换当前 worker。

该规范只约束后续实现；不修改运行时代码、锁文件、依赖、CI 或发布流程。
