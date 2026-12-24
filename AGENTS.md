# Siftivra 工程规范

- 唯一写入目标是 Siftivra 仓库。LatestNews、Rune 上游及生产部署只读；不得迁移数据、修改接口或发布旧客户端。不得将上游开发主线直接作为自动更新依赖。
- 每阶段先读取 docs/01-development-and-design-plan.md、docs/architecture.md、docs/latestnews-contract.md、docs/acceptance-criteria.md；独立小 PR，先测试、审查再变基合并，不能绕过门禁。初始空仓库允许一次主线 bootstrap。
- Rust core 无 UI/IO 依赖；视图状态与平台适配隔离；非 UI 线程执行有界 IO，输入数据先经契约验证才提交状态；不允许无界队列、跨请求身份或静默吞错。
- 确定性测试用合成数据、可控时钟及本地 HTTP 夹具；真实 LatestNews 只允许手工或明确授权的小规模只读联调，不使用维护/刷新令牌、不负载测试、不采集生产用户数据。
- 固定 Rune revision、工具链、Cargo.lock；变更引入原生回归矩阵。不得把未执行测试、源码存在、编译、无头截图当作原生验证。
- 结果记载 SHA、环境、运行命令、样本、通过/失败/未执行及已知风险；失败须阻断对应阶段。初期优先 macOS。
- 日志与测试产物不保存 token、Cookie、真实账户信息或未授权第三方内容；默认使用隔离 profile；禁止写入 LatestNews 的数据目录。
- 未决许可证前不复制上游受许可实现、测试文件或素材，不正式发行；具体见 docs/licensing.md。
- 新增及修改后台任务必须遵循 [后台任务生命周期工程规范 V1.0](docs/background-task-lifecycle.md)，区分取消、结果投影、任务终态、句柄回收和退出超时；保持现有软件与平台验收边界。
