# Siftivra 统一开发与设计计划

## 当前统一入口（2026-12-24）
本修订以 `44bd9290c298afc1d508d7a7bb28410a3b1aa964` 为源码核查基线。以下旧基线、计数与 UI 记录保留为历史证据，不替代 P2/P3 最新记录。产品定位为 LatestNews 下一代 Rune 客户端；主要服务端保持现有 LatestNews，合成 crawler 是独立研究和有条件补充。后续顺序以 [开发计划更新](development-plan.md)、[产品设计](product-design.md)、[架构](architecture.md)、[继承矩阵](latestnews-product-parity.md) 和 [验收](acceptance-criteria.md) 裁决；S2 整体未过，不提前启动 S6。P2/P3 的已有软件与指定 macOS 原生证据见各记录。此处历史接口、UI 规格与工作区证据仍有效于各自候选。


状态：当前 S2 软件开发继续进行。本文把阶段计划、架构边界、UI 设计和爬虫接入顺序合并为一个可执行入口。本文不替代 `docs/development-plan.md`、`docs/architecture.md`、`docs/latestnews-contract.md` 或各专项验收记录。

## 术语和命名

- **工作区（Workspace）**：Rune 界面中的 Feed、Discover、History、Reading list 和 Hidden 页面。它负责展示当前视图和用户操作，不负责网络协议解析。
- **爬虫适配器（Crawler adapter）**：纯 Rust parser 和 source policy。它把一个已接收的 RSS、Atom、Hacker News 或 GitHub 响应转换为受限的文章元数据。
- **爬虫传输（Crawler transport）**：只执行有界 GET、重定向和响应限制。它返回受限响应，不解析文章，也不写入 UI 状态。
- **Source Registry**：本地来源策略和显式 opt-in 检查层。它不等同于 LatestNews 远端来源目录，不创建网络任务。
- **软件验收**：Cargo、contract、core、worker、fixture、headless tree 和脚本证据。
- **原生验收**：真实窗口、字体、IME、辅助技术、GPU、设备或发行包证据。软件验收不能替代原生验收。

## 1. 历史基线与验收记录

- 该记录的代码基线为 `b232c38b31de2dcee2b1e965bb011c90a666044d`，已推送到 `origin/main`。UI 窗口控件修复提交 `d144cce` 随 PR `#6` 已进入 main。本次侧栏主题按钮和阅读布局设计及验收记录见 [主题切换与阅读布局](ui/53-sidebar-theme-and-reader-layout.md)。
- 该记录的设计和计划基线为 `3a6e84c75670525e16d9d6bfe07bec06c2b6179e`，主线设计与界面验收记录见 [主题切换与阅读布局](ui/53-sidebar-theme-and-reader-layout.md)。后续提到的更早提交和计数均按各自代码版本记录。

### 历史验收记录
- 设计与计划记录基线为 `36db0af`，远端 `origin/main` 已同步。
- UI 使用用户提供的 `下载.svg` 作为三栏视觉基线。应用级 chrome 为 `64px`，侧栏宽度按窗口宽度的 `20.8%` 计算，保留 `149px` 最小值和 `420px` 上限。
- UI 已完成语义颜色令牌、扁平资讯行、选中行焦点条、详情书签与安全外链操作、文章预览、Feed 行副标题、Article 正文和窄窗口堆叠规则。
- 既有验收记录为 `1a95f06` 记载了 desktop `176/176`、workspace tests、strict Clippy、Rust fmt、visual `32/32` 和 token audit 通过。U3 headless 矩阵的 `50` 个 captures 及 manifest SHA-256 `5f8dfbfbf63d12c09cfa0160d823fd97094bcaeec3ad1a623adda01e2c1ecd9a` 绑定提交 `13a333d`，证据位于 `/tmp/siftivra-u3-discover-1798036808`。
- 2026-12-23 的 S2 本地测试候选为 `07810c7222c142c6c82dc4dae9482014f2a06e44`。在 Rust `1.100.1`、macOS `27.2.1` ARM64 上，API `78/78`（`source_roundtrip` `9/9`）、desktop `176/176`（`remote_feed_tests` `9/9`）及根工作区、桌面锁定检查和 visual `32/32`、token audit 均通过。loopback HTTP 回归覆盖两次 `503` 后第三次显式恢复，并核对三份 POST body；本地多来源 selector 与带时区 `since` 的错误 echo 被拒绝。
- `07810c7` 的本地服务测试覆盖多来源、selector、带时区 `since`、错误 echo，以及连续两次 HTTP `503` 后显式重试成功。该候选的 API 为 `78/78`，desktop 为 `176/176`；它通过的测试为本地合成请求与回环 HTTP 服务，不代表完整服务兼容。
- UI 窗口控件修复提交 `d144cce45f8af971640a43e6a4c3139abeffb3ef` 已进入 `main`。它移除了应用自绘的三点，并复核 macOS 原生控件仍在辅助功能树中可见。浅色和深色真实窗口各核验一次，`1920×1080` 与 `960×640` headless 检查共 `4/4` 通过。
- `d144cce` 的完整 U3 `50` 张 headless 采集在第 `15` 张中止。`Discover` 深色 `960×640` 场景中，旧的 `rust-blog-inside-rust` 来源文字超出父节点测量范围 `6.4pt`。失败 manifest SHA-256 为 `e3bbaf0319377b12069df8d3360e58286eca2b74bc2b8cb963c3ac8d6a8c91e3`，此前已完成 `14` 张。相同问题也在 `1a95f06` 的隔离可执行文件中复现。后续的 `4876679` 已在离线矩阵修正该文字溢出。
- `48766798837d17f20720e261ed4aff7e3bd59e73` 的本地验收记录显示 desktop `178/178`、Python visual `32/32` 和 token audit 通过。U0.1 baseline 为 `16/16`，四组重复像素差均为 `0`，manifest SHA-256 为 `d146334a07fd355de006b7dac6c8a4fce46bc48322e2efaa13228e4a49ed959e`；U3 为 `50/50`，manifest SHA-256 为 `3c6ea346ccb5f3866f2e6ba334451699fee677c3aadb7a87601d1c68daef53c5`。两份 manifest 的 `app_commit` 均绑定 `4876679`。该提交已经直接推送到 `origin/main`，随后 `b232c38` 和 `3a6e84c` 更新了侧栏主题和阅读布局。
- `4876679` 的同版 mock 回归为 crawler `81/81`、crawler transport `12/12`、desktop `crawler_` 定向测试 `21/21`。网络拒绝沙箱内，`refreshed`、`discover-fixture` 和 `crawler-opt-in-fixture` 分别显示 `4`、`6` 和 `6` 条合成文章。前两场显示 `Reviewed` 目录状态，第三场只显示 synthetic fixture 的批准和显式 opt-in。用户于 `2026-12-23` 确认本轮来源联调使用 mock 数据；本轮不访问三个真实外部来源。将来的真实请求仍须先获逐端点权利批准，再由用户明确 opt-in。
- 最新 `3a6e84c` 的本机结果为根工作区 `338/338`、desktop `179/179`、Python visual `42/42`；格式、strict Clippy、构建和 token audit 通过。Rune macOS probe `51376168845` 在 `b232c38` 成功，UI baseline `51378514720` 在 `3a6e84c` 成功并完成全部步骤。UI baseline `51376168982` 对 `b232c38` 被取消且没有步骤运行。对 `3a6e84c` 还以 Computer Use 核验了侧栏主题按钮、`Tab` 顺序和亮暗切换；选中、保存和恢复 Feed 状态在切换后保留。使用的隔离桌面程序 SHA-256 为 `1d4de31df80f0c83a4693eaf7e6aea7f7a582d77850487ccc32cfa46a2f0c8db`，退出后进程已回收。此项证明该切片的指定原生交互，不代表 UI-029 至 UI-039 的完整原生窗口矩阵、性能、签名和发行回滚验收。

## 2. 统一架构设计

```mermaid
flowchart LR
    A[来源策略与 Source Registry] --> B[有界 crawler adapter]
    B --> C[有界 crawler transport]
    C --> D[contract 验证与 request echo]
    D --> E[core Feed reducer]
    E --> F[State view model]
    F --> G[Rune UI shell]
    G --> H[用户操作]
    H --> E
```

- `siftivra-core` 保持纯 Rust。它不依赖 Rune、HTTP 或 SQLite。
- contract 层在入口校验外部数据。已验证的值再传给 core 和 UI。
- API 与 crawler transport 使用有界请求、响应体限制、取消和旧结果 fencing。
- Source Registry 只允许 `approved`、未过期、active 且用户显式 opt-in 的端点进入调度路径。
- 默认启动继续使用离线 fixture。任何真实来源请求都必须是低频、只读、明确触发的操作。
- partial、error、stale 和合法空结果保持不同状态。失败不能把旧数据标记为新鲜成功。
- 阅读状态与缓存状态分开保存。来源或 endpoint 变化不能读取其他 scope 的阅读状态。

## 3. UI 设计规则

- 视觉层使用 `bg`、`surface`、`selected`、`text`、`text_secondary`、`separator`、`focus` 和 `accent` 语义令牌。
- 窗口顶部保留 `36pt` 原生拖动区域。侧栏标题行高 `36pt`，主题按钮为 `36×36pt`，位于品牌标题右侧。首次 `Tab` 可以到主题按钮。`Enter` 和空格都能切换主题。搜索框固定在侧栏滚动区域上方。
- 侧栏滚动区域提供五个工作区、来源筛选和远端 opt-in 状态。远端服务连接仍由用户显式触发，默认启动保持离线。
- 主区域顶部显示 Today 或当前工作区标题、简短说明、本地刷新动作及结果状态。没有真实操作的筛选标签已移除。初始离线状态显示刷新本地样本的说明。加载、错误、部分结果与过期缓存继续使用各自的状态文案。
- Feed 文章行保留稳定 `item-{article_id}`、`article` role、完整可访问标签和 `104pt` 固定高度。行内按顺序显示紧凑来源与时间、最多两行标题和简短副标题。选中行保留焦点提示条和保存动作。选中前后元数据区均保持 `32pt`，以免布局跳动。阅读和隐藏动作放在文章详情中。
- 详情区域先提供文章来源、标题、打开外链和阅读动作，再显示阅读状态、发布时间和文章编号。旧的静态示例正文及其章节装饰已移除。无安全文章链接时不会显示打开动作。来源汇总最多列出六项，长名称会缩短显示，但辅助标签保留完整名称。
- 宽度低于 `1200pt` 时，文章列表与详情上下排列，`workspace-content` 支持垂直滚动。阅读动作和统计卡保持在详情滚动内容中。宽度达到 `1200pt` 后使用三栏，详情区可独立垂直滚动。侧栏在紧凑高度下自行滚动。窗口最小尺寸为 `960×640pt`，启动尺寸为 `1920×1080pt`。
- 当前界面字号以实现和验收记录为准。品牌为 `18–24pt`，导航为 `13pt`，区段标签为 `12pt`，来源文字为 `13pt`，Feed 标题为 `27pt`，Feed 说明为 `14pt`，文章行元数据为 `12pt`、标题为 `16pt`、副标题为 `11.5pt`，详情文章标题为 `32pt`。
- Discover 工作区用于展示已通过本地 crawler fixture 的来源文章。它不自动连接真实服务。

## 4. 阶段计划

### 已完成

1. UI-015 三栏视觉基线和 Rune UI Kit 语义令牌。
2. Feed、History、Reading list、Hidden 工作区的软件状态、键盘选择和阅读动作。
3. RSS/Atom、Hacker News 和 GitHub 的有界 Rust parser。
4. policy-only crawler HTTP adapter、Source Registry 最小策略和 crawler transport 本地 fixture。
5. synthetic crawler opt-in 场景。它验证 `Candidate → Reviewed → Approved → opt_in → endpoint_for_schedule`，不创建 socket。
6. UI 参考样式整体重构，代码绑定 `d11cc94`，文档绑定 `14e268b`。
7. `1a95f06` 完成的标题栏高度、侧栏宽度、字号层级、Feed 行副标题和 Article 正文属于历史设计记录。
8. `b232c38` 把主题切换按钮移入侧栏，并重排文章详情布局。当前实现和验收范围见 [主题切换与阅读布局](ui/53-sidebar-theme-and-reader-layout.md)。

### 当前已完成切片

**Discover 工作区与 crawler fixture 联调**

- 增加 SVG 中的 Discover 工作区入口。
- 复用 `load_all_crawler_fixture_items()`，在内存中加载 Hacker News、Rust Blog 和 GitHub 的合成文章。
- Discover 显示六条通过 parser、contract、core reducer 的文章，并支持来源筛选、搜索、选择和详情阅读。
- Discover 不创建网络任务，不改变默认 Feed，不把 `reviewed` 来源转换为真实 `approved` 来源。
- 记录 workspace、source options、selected article、empty state 和响应式 headless 证据。
- `bb9b580`、`d2f6d61` 和 `13a333d` 完成 Discover 工作区及相关历史软件采集。`13a333d` 的 U3 `50` 张 manifest 不用于代表后续候选；当前与 `b232c38` 同系列的验收见上方 53 号记录。
- `b232c38` 的侧栏主题切换和阅读布局已在 `3a6e84c` 对齐设计记录。本机验收通过根工作区、desktop、visual 和 token audit。VoiceOver、IME、Retina、GPU、完整性能长测和发行验收仍需各自检查。

### 后续顺序

1. 在本地 synthetic fixture 和 loopback HTTP 上补足未覆盖的 LatestNews request builder、response echo、History 事件分页和来源范围错误向量。
2. 每个查询绑定规范化的服务 endpoint；切换 endpoint 时，旧搜索结果、event identity、cursor 和 in-flight 结果必须保持原 endpoint scope。网络联调使用 mock 数据。
3. 按 `docs/s2-acceptance-record.md` 尚未完成的条件，继续审核可复现的存储、差分和恢复证据。endpoint 权利审核与明确 opt-in 仍是未来真实请求的先决条件。
4. U5/U6 的原生辅助技术、性能、签名、安装和回滚继续单独验收。当前软件提交不能替代这些检查。

## 5. 软件验收矩阵

每个切片必须绑定候选 SHA、锁定工具链、输入 fixture、命令和原始结果。

| 层级 | 必须检查 | 当前规则 |
| --- | --- | --- |
| Rust | `cargo fmt --all -- --check` | 失败即阻断提交 |
| Desktop | `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` | Discover 切片需覆盖 workspace、选择和状态 |
| Workspace | `cargo test --workspace --locked -- --test-threads=1` | 所有 crate 通过 |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 不降低 lint 等级 |
| Visual | `python3 -m unittest discover -s apps/desktop/tests/visual -q` | 结构、响应式和警告检查通过 |
| Tokens | `python3 apps/desktop/tests/visual/test_ui_token_audit.py` | token 注册表和负样本通过 |
| Diff | `git diff --check` | 无空白错误 |
| HTTP fixture | 本地合成响应覆盖 request builder、request-aware decode、partial/error、echo、取消与连续失败恢复 | 不访问真实来源。每次请求验证 endpoint、method、字段和 response scope |
| Remote | 真实 endpoint 只作获批准后独立的只读复核 | 逐端点 `approved`、策略有效且用户显式 opt-in；脱敏记录请求和结果 |

UI-029 至 UI-039 的真实平台、性能、稳定性、视觉发行和回滚用例继续保持 `NOT_RUN`，不能用 headless 或编译结果替代。

## 6. 远端 opt-in 与授权边界

当前开发验收使用本地 mock 数据和回环 HTTP。用户于 `2026-12-23` 选定该范围。mock 验收不会改变任一真实来源的 rights 状态。真实服务请求继续按下列条件执行。

- `reviewed` 来源不能直接创建网络任务。
- `approved` 只表示完成了对应用途的权利审核。endpoint 还必须 active、未过期且通过 host/parser 校验。
- 用户必须明确触发 Discover、Connect 或其他远程动作。默认启动保持离线。
- 真实服务只使用读接口。禁止 refresh、maintenance、force、clearCache、压测和维护令牌。
- 任何 401、403、429、5xx、超时、重定向拒绝或解析失败都要保留结构化诊断，并保留上一份有效 Feed。

## 7. 提交、变基和回滚

- 用户已明确要求本轮直接在 `main` 开发并推送。每个独立功能先完成对应验收、创建一个 Conventional Commit，再在变基到最新上游后普通推送到 `origin/main`。
- 推送前执行 `git fetch origin`，确认分叉后使用 rebase。禁止强制推送。
- 代码和文档分开提交。每次提交后读取远端 SHA，确认 `origin/main` 已同步。
- 失败切片保留最后一个通过提交。回滚边界为回到该提交，不删除用户数据、不修改 LatestNews 和不触碰关联项目。
- 不把未执行的原生、硬件、真实服务或发布检查写成通过。

## 8. 当前结论

该记录的代码基线为 `b232c38b31de2dcee2b1e965bb011c90a666044d`，设计记录基线为 `3a6e84c75670525e16d9d6bfe07bec06c2b6179e`。本机根工作区、桌面、Python visual 和 token audit 已通过，GitHub UI baseline 在 `3a6e84c` 上完成全部步骤。主要软件缺口仍按 S2 验收记录跟踪。用户要求后续在 `main` 开发推送，并确认来源联调使用 mock 数据。先补本地 History、来源范围和 request/response 边界矩阵，再分别验收 U5/U6 原生、性能和发行项目。完整 S2、U5 和 U6 均不因当前切片而标记完成。
