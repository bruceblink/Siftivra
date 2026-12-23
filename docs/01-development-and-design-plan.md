# Siftivra 统一开发与设计计划

状态：当前 S2 软件开发继续进行。本文把阶段计划、架构边界、UI 设计和爬虫接入顺序合并为一个可执行入口。本文不替代 `docs/development-plan.md`、`docs/architecture.md`、`docs/latestnews-contract.md` 或各专项验收记录。

## 术语和命名

- **工作区（Workspace）**：Rune 界面中的 Feed、Discover、History、Reading list 和 Hidden 页面。它负责展示当前视图和用户操作，不负责网络协议解析。
- **爬虫适配器（Crawler adapter）**：纯 Rust parser 和 source policy。它把一个已接收的 RSS、Atom、Hacker News 或 GitHub 响应转换为受限的文章元数据。
- **爬虫传输（Crawler transport）**：只执行有界 GET、重定向和响应限制。它返回受限响应，不解析文章，也不写入 UI 状态。
- **Source Registry**：本地来源策略和显式 opt-in 检查层。它不等同于 LatestNews 远端来源目录，不创建网络任务。
- **软件验收**：Cargo、contract、core、worker、fixture、headless tree 和脚本证据。
- **原生验收**：真实窗口、字体、IME、辅助技术、GPU、设备或发行包证据。软件验收不能替代原生验收。

## 1. 当前基线

- 代码基线为 `1a95f06`，远端 `origin/main` 已同步。Discover 功能提交为 `bb9b580`，随后通过 `d2f6d61`、`13a333d` 和 `1a95f06` 完成软件与视觉回归修正。
- 设计与计划记录基线为 `36db0af`，远端 `origin/main` 已同步。
- UI 使用用户提供的 `下载.svg` 作为三栏视觉基线。应用级 chrome 为 `64px`，侧栏宽度按窗口宽度的 `20.8%` 计算，保留 `149px` 最小值和 `420px` 上限。
- UI 已完成语义颜色令牌、扁平资讯行、选中行焦点条、详情书签与安全外链操作、文章预览、Feed 行副标题、Article 正文和窄窗口堆叠规则。
- 既有验收记录为 `1a95f06` 记载了 desktop `176/176`、workspace tests、strict Clippy、Rust fmt、visual `32/32` 和 token audit 通过。U3 headless 矩阵的 `50` 个 captures 及 manifest SHA-256 `5f8dfbfbf63d12c09cfa0160d823fd97094bcaeec3ad1a623adda01e2c1ecd9a` 绑定提交 `13a333d`，证据位于 `/tmp/siftivra-u3-discover-1798036808`。
- `/tmp/siftivra-latest-reference-1798037657/` 目前包含 `refreshed-1920x1080.png` 和 `selected-1920x1080.png` 及对应结构树。两张图都是 `1920×1080` headless 截图；该目录没有 manifest，无法据此绑定候选提交 SHA 或可复核的整组摘要。
- 2026-12-23 的 S2 本地测试候选为 `07810c7222c142c6c82dc4dae9482014f2a06e44`。在 Rust `1.100.1`、macOS `27.2.1` ARM64 上，API `78/78`（`source_roundtrip` `9/9`）、desktop `176/176`（`remote_feed_tests` `9/9`）及根工作区、桌面锁定检查和 visual `32/32`、token audit 均通过。loopback HTTP 回归覆盖两次 `503` 后第三次显式恢复，并核对三份 POST body；本地多来源 selector 与带时区 `since` 的错误 echo 被拒绝。
- UI 窗口控件修复候选为 `d144cce45f8af971640a43e6a4c3139abeffb3ef`，PR `#6` 已开且未合并。它移除了应用自绘的三点，并复核 macOS 原生控件仍在辅助功能树中可见。浅色和深色真实窗口各核验一次，`1920×1080` 与 `960×640` 的 headless 截图共 `4/4` 通过。该结果不提升 U5/U6 阶段验收状态。
- `d144cce` 的完整 U3 `50` 张 headless 采集在第 `15` 张中止。`Discover` 深色 `960×640` 场景中，旧的 `rust-blog-inside-rust` 来源文字超出父节点测量范围 `6.4pt`；失败 manifest SHA-256 为 `e3bbaf0319377b12069df8d3360e58286eca2b74bc2b8cb963c3ac8d6a8c91e3`，此前已完成 `14` 张。相同溢出也在 UI 修复前 `1a95f06` 的隔离可执行文件中复现。来源筛选切片仍需处理该问题；当前不记录完整 U3 通过。
- 完整 U5/U6 原生窗口矩阵、字体回退、IME、VoiceOver、Retina、GPU、性能长测、签名和发行回滚仍未验收。它们按 U5/U6 记录，当前不阻塞软件开发。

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
- 左栏提供 Siftivra 品牌、搜索框、工作区导航、来源列表、显式远程 opt-in 状态和设置入口。
- 中栏提供 Today 或当前工作区标题、说明、筛选标签和资讯行。
- 资讯行按“元数据 → 标题”排列。选中行显示灰色表面和左侧焦点条，书签操作位于行右侧。Read 和 Hide 保留在详情区。
- 资讯行使用三层文字层级。元数据为 `15px/400`，标题为 `20px/600`，副标题为 `15px/400`。副标题按来源族映射到 `Distributed systems`、`Language and tooling`、`Release and source updates` 或 `Engineering and reliability`。
- 右栏提供 Article 标题、来源、发布时间、阅读状态、书签、打开文章、阅读动作和文章预览。
- Article 使用 `20px/500` 区域标题、`16px/500` 来源眉题、`42px/600` 文章标题、`16px/400` 元数据、`18px/400` 正文和 `22px/600` 章节标题。文章预览保留两段正文，表达系统韧性和架构可靠性。
- 侧栏品牌为 `32px/700`，导航为 `17px/500`，区段标签为 `13px/600`，来源文字为 `15px/400`。Today 标题为 `34px/600`，说明为 `18px/400`，筛选标签为 `16px/500`。
- Discover 工作区用于展示已通过本地 crawler fixture 的来源文章。它不自动连接真实服务。
- 窄窗口使用纵向滚动和堆叠布局。最小窗口为 `960×640`，默认窗口为 `1920×1080`。
- 所有文章行使用稳定 `item-{article_id}` key、固定虚拟列表行高和完整可访问标签。

## 4. 阶段计划

### 已完成

1. UI-015 三栏视觉基线和 Rune UI Kit 语义令牌。
2. Feed、History、Reading list、Hidden 工作区的软件状态、键盘选择和阅读动作。
3. RSS/Atom、Hacker News 和 GitHub 的有界 Rust parser。
4. policy-only crawler HTTP adapter、Source Registry 最小策略和 crawler transport 本地 fixture。
5. synthetic crawler opt-in 场景。它验证 `Candidate → Reviewed → Approved → opt_in → endpoint_for_schedule`，不创建 socket。
6. UI 参考样式整体重构，代码绑定 `d11cc94`，文档绑定 `14e268b`。
7. 最新 UI 对齐提交 `1a95f06`。它把 chrome 调整为 `64px`，按 `20.8%` 计算侧栏宽度，统一字号层级，并补充 Feed 行副标题和 Article 正文。

### 当前已完成切片

**Discover 工作区与 crawler fixture 联调**

- 增加 SVG 中的 Discover 工作区入口。
- 复用 `load_all_crawler_fixture_items()`，在内存中加载 Hacker News、Rust Blog 和 GitHub 的合成文章。
- Discover 显示六条通过 parser、contract、core reducer 的文章，并支持来源筛选、搜索、选择和详情阅读。
- Discover 不创建网络任务，不改变默认 Feed，不把 `reviewed` 来源转换为真实 `approved` 来源。
- 记录 workspace、source options、selected article、empty state 和响应式 headless 证据。
- Discover 代码绑定 `bb9b580`，视觉回归修正绑定 `d2f6d61` 和 `13a333d`；随后 `1a95f06` 完成最新 UI 视觉对齐。该 UI 提交的既有软件记录包含 desktop `176/176` 和 visual `32/32`；U3 `50` 个 headless captures 的 manifest 绑定 `13a333d`。
- 真实窗口、真实远端请求、真实来源授权、字体回退、IME、VoiceOver、Retina、GPU、性能长测和发行验收仍未执行。

### 后续顺序

1. 继续补齐本地服务矩阵的 `latest`、selector、`since`、`limit`、partial/error、request echo 和连续失败恢复向量。
2. 对 UI 继续补齐空状态、loading、partial、error、stale 和来源筛选细节。
3. 只有在逐端点 rights 状态为 `approved`、策略未过期且用户显式 opt-in 后，才进行低频真实 transport 复核。
4. 真实服务复核完成后，再做 Rune UI 的真实 opt-in 联调。真实请求不保存响应正文、Cookie、token 或真实账户数据。
5. 最后处理 U5/U6 的原生、性能、发行和回滚证据。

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
| Remote | 低频只读请求和 request-aware decode | 必须有显式 opt-in 和脱敏摘要 |

UI-029 至 UI-039 的真实平台、性能、稳定性、视觉发行和回滚用例继续保持 `NOT_RUN`，不能用 headless 或编译结果替代。

## 6. 远端 opt-in 与授权边界

- `reviewed` 来源不能直接创建网络任务。
- `approved` 只表示完成了对应用途的权利审核。endpoint 还必须 active、未过期且通过 host/parser 校验。
- 用户必须明确触发 Discover、Connect 或其他远程动作。默认启动保持离线。
- 真实服务只使用读接口。禁止 refresh、maintenance、force、clearCache、压测和维护令牌。
- 任何 401、403、429、5xx、超时、重定向拒绝或解析失败都要保留结构化诊断，并保留上一份有效 Feed。

## 7. 提交、变基和回滚

- 每个独立功能先完成对应验收，再创建一个 Conventional Commit。
- 推送前执行 `git fetch origin`，确认分叉后使用 rebase。禁止强制推送。
- 代码和文档分开提交。每次提交后读取远端 SHA，确认 `origin/main` 已同步。
- 失败切片保留最后一个通过提交。回滚边界为回到该提交，不删除用户数据、不修改 LatestNews 和不触碰关联项目。
- 不把未执行的原生、硬件、真实服务或发布检查写成通过。

## 8. 当前结论

当前设计和软件基线已经统一到 `1a95f06/36db0af`。Discover 工作区与离线 crawler fixture 联调已完成，最新 UI 视觉对齐也已完成。主线继续进行软件服务矩阵，再进入经批准的真实 opt-in 复核。S2 和 U2/U3/U4 整体状态继续按各自验收记录管理，不能由单个 UI 切片提前关闭。
