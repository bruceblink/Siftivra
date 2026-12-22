# Siftivra 产品设计

状态：初始设计，目标不是当前实现声明。

当前文档参考基线为 `29bb8f9`（`docs: align encryption adr baseline`；当前开发计划和 S2 验收记录分别见 `docs/development-plan.md` 与 `docs/s2-acceptance-record.md`），当前运行时代码基线为 `9a23254`（`fix(contract): trim dates before UTF-16 bounds`）。历史文档基线 `3ab550b`（`docs: propose storage encryption ADR`）的加密方案仍待批准，不代表运行时 encryption 已实现；历史运行时代码基线 `d203437`（`feat: add explicit history snapshot expiration`）提供显式按 scope 的 History snapshot 过期删除边界：调用方提供 cutoff，严格删除 `fetched_at_ms < cutoff`，相等时间保留，负 cutoff 拒绝，不设自动 TTL 或默认保留期限。

## 用户和价值

技术从业者、研究者和希望高效掌握重要事件的阅读者。核心任务：选择可信来源，在统一时间线发现值得阅读的资讯，去重后快速判断价值，保留阅读进度与关注内容。强调信息质量与可追溯，不以刷新频率代替实时性，不承诺全网实时。

## 产品范围

- S1 MVP：桌面 macOS，真实 LatestNews 远端节点；来源目录、选择来源、Feed、刷新、时间/栏目筛选、来源与时间、外链、加载/空/部分/错误/离线状态。首次启用真实服务明确标识，展示真实来源及更新时间，禁止拿示例冒充真实新闻。
- S2：历史档案检索、已注册事件详情、动态 keyset 分页、收藏/已读/隐藏、离线快照、设置与数据导出；来源健康和可诊断故障。
- S3：跨桌面平台，桌面键盘操作、响应式分栏、低资源占用；随后的移动端与 Web 独立验收。
- S4+：洞察、关注与订阅、统一跨设备体验；同步只在新契约与授权确立后实现。MVP 不含全文重新发布、服务器重写、自动事件归属、向量检索、自动插件兼容、AI 摘要、生产多端双写。

## 交互设计

桌面左栏来源/栏目，中央虚拟化资讯列表，右侧可选信息详情（窄窗口退化为详情导航）。顶部筛选、状态与刷新；条目含标题、可信来源、时间及已读状态，不展示无来源推断。首屏加载保留旧有效数据并显示更新时间；刷新不抢占用户的阅读位置。新条目到达时保留滚动锚点，提示“有新资讯”，点击才回到头部。合法空结果、部分失败、限流、断网与权限错误分别显示。

当前 UI 参考原型位于 `design-prototype/latestnews-reference`。原型复用 LatestNews `/feed` 的工作区导航、scope 切换、状态标签、来源和分类摘要，以及 `/archive` 的检索表单和结果状态。原型已在真实 Chrome 窗口中检查。原型使用合成文章数据，不能证明真实服务联调。`201afcb` 将 Rune Feed 调整为相同的工作台层次：品牌侧栏、工作区导航、顶部标题/来源搜索、hero 状态区、来源选择、详情元数据、reading state 和 source summary；文章行只负责本地选择，外链仅从详情按钮或键盘 Enter 打开。`06bff90` 为桌面窗口设置 `1200x820` 最小内容尺寸和 `1280x860` 初始尺寸，增加标题栏安全区，并在窄宽度和矮高度下切换为可滚动的响应式布局。`3fc516a` 与 `2651ee3` 收口 UI 第一阶段，补齐导航选中语义、加载/错误/部分状态提示、长文本换行和状态可访问性标记；后续按开发计划先实现爬虫，再做数据与 UI 联调。Feed 行的 Save、Read、Hide/Unhide 操作更新当前 session 的 `ReadingStore`；公开的 `ReadingPersistence` 提供显式 SQLite status/set/export/import adapter，`SIFTIVRA_STORAGE_PATH` 启用后台 worker 后执行有界 hydration 和 write-through，默认未设置该变量时 `State` 不打开数据库，也不在 UI 线程执行文件 IO；hydration override limit 回归覆盖 Ready 前用户状态保护。当前 export 只在记录校验通过且记录数、总字节数受限时生成；这不代表完整恢复已经完成。`e64d83b` 增加 Storage schema v1→v2 migration，并提供 `HistorySearchScopeInput`、`HistorySearchScope`、`HistorySearchSnapshot` 以及 `history_search_snapshot` 的有界 `put/get/remove` API；payload 由 storage 作为已校验的 opaque bytes 保存，scope、query、source、since 和 limit 组成记录身份。`d9b5231` 在 `SIFTIVRA_STORAGE_PATH` 显式 opt-in 下接入 History archive 后台 worker：只持久化已通过 contract 验证的 `ArticleSearchResponse` opaque payload，执行有界 write-through 和 reopen hydration，按 scope、query、source、since、limit 隔离；默认无 opt-in 时仍保持 session-only，不打开 SQLite，也不在 UI 线程执行 IO。dynamic event pages 不持久化。`f319b2f` 收紧 export v1/v2 字段边界：v1 缺失 `history_search_snapshots` 时兼容，显式字段或 `null` fail-closed，v2 始终输出该字段；schema v1→v2 关闭重开和再次写入回归已覆盖。`4adbdec` 补充 history 导入写入失败后的三表原子回滚和关闭重开回归；`a44221b` 补充 schema 迁移失败时保持数据库字节和旧数据的回归；`d203437` 增加显式按 scope 的 snapshot 过期删除边界，调用方传入 cutoff，严格删除早于 cutoff 的记录、保留相等时间，不设自动 TTL 或默认保留期限。export v2 继续包含 history snapshot 并显式兼容 v1 import；atomic replacement/reopen tests 已覆盖 v1 数据保留和 v2 history rows。完整 export/import 迁移与恢复、完整 retention policy、encryption、真实故障验证仍属于后续 S2 边界，History archive workspace 不能被视为 S2 已完成。

移动端采用单栏列表和详情栈、触摸目标至少 44pt/48dp（平台验收时检查）、系统安全区域、返回手势及动态字体。Web 使用同一 Rust 业务及可复用 Rune 视图，浏览器平台适配不可假定与原生完全相同。可访问性：键盘遍历、可见焦点、语义名称、阅读顺序、降低动画、色彩不作为唯一状态标识。中文及中英混排为一等场景。

## 用户数据与边界

独立 Siftivra profile，不读取或写入 LatestNews 现有存储。原产品继续运行，用户可双客户端试用而不共享写入。只缓存有权限读取且必要的内容；用户导出可移植、版本化，读状态不因清理缓存而消失。当前 storage 还使用 `PRAGMA max_page_count` 做有界 `SQLITE_FULL` 写满模拟，结果不能替代真实主机磁盘故障验收。对外正式发布前完成许可证、商标剩余项、隐私说明、签名与真实设备验收。
