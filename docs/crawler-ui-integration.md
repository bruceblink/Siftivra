# Crawler 到 Rune UI 本地联调

状态：已完成本地合成 fixture 联调和 SourceRegistry 到 Rune UI 的合成 opt-in 边界，未执行真实来源请求。

## 数据流

桌面默认 Feed 使用 `apps/desktop/src/crawler_fixture.rs` 的合成数据。数据流固定为：

1. Rust Blog RSS、Hacker News JSON 由 `siftivra-crawler` 的 source-specific Rust parser 读取；GitHub release/commit parser 通过独立的 crawler 回归验证。
2. `CrawlBatch` 由 `project_source_responses` 投影为 `SourceResponse`。
3. 每个 `SourceResponse` 先执行现有 contract `validate()`。
4. 已验证的来源条目通过 `source_items_to_feed` 转为 core `FeedItem`。
5. `Reducer` 以 `offline-crawler-fixture` scope 生成 Feed snapshot。
6. Rune `State::refresh_fixture` 使用该 snapshot 更新界面。

该路径不打开 socket，不读取 LatestNews 数据目录，不使用凭据，也不调用 native crawler transport。真实来源仍需通过 Source Registry、rights review 和显式 opt-in。

桌面测试另外保留一条 runtime 合成回归：使用已批准且显式 opt-in 的 GitHub release
测试策略调用 `CrawlerRuntime::start/finish`，把 `CrawlerOutcome` 交给
`outcome_to_feed_result`，再经过 contract、core reducer 和 `FeedItem`。该策略和响应只在
测试中创建，默认 UI 仍使用离线 fixture，不启动网络任务。

桌面侧栏还显示只读的 `crawler-status` 区域。它列出 Hacker News、GitHub 和 Rust Blog 的 `reviewed` metadata-only 状态，并明确显示 `approval required`。该区域不接受任意 URL，不创建 worker，也不改变默认离线行为。只有完成人工批准后，后续切片才可以把对应 endpoint 交给 `CrawlerRuntime`。

## 合成 opt-in UI 场景

`crawler-opt-in-fixture` 是独立的软件验收场景。它在内存中构造 `SourcePolicy` 和 `SourceEndpointPolicy`，按 `Candidate → Reviewed → Approved → opt_in → endpoint_for_schedule` 顺序验证 SourceRegistry 边界。验证成功后，场景通过后台 worker 读取一个合成 RSS 响应，校验并映射到 Feed。

场景使用本地注入 GET，不使用原生网络 transport，不打开 socket，不读取凭据，也不改变默认 `refreshed` 场景的来源目录。直接 headless 检查使用 `1280×820`，结果为 viewport `1280×820`、tree `warnings=[]`、`remote-status` key 存在，标签和侧栏卡片正文均包含 `Synthetic fixture`、`approved` 和 `explicit opt-in`。`707f31b` 修复了该状态只存在于可访问标签的问题。该证据只验证本地软件桥接。真实 rights approval、真实来源请求、TLS/DNS、生产配额和原生窗口验收仍未执行。

## 全来源离线联调场景

在 `crawler-all-sources` 和 `crawler-opt-in-fixture` 中，Feed 的 Refresh 使用当前合成场景的端点。选择单个来源时只请求该来源，保留目录、选中项和其他来源文章。空结果后仍可重试该来源。失败保留旧 Feed。返回 Feed 时恢复场景目录和文章，迟到的请求不能覆盖远端或其他场景。默认离线 Feed 与 Discover 的行为保持不变。

定向测试通过 Rune 的 `refresh` 按钮触发请求，并核对 URL、请求 ID、目录、空结果重试和文章保留。多端点来源收到 304 时，由于当前没有端点级旧文章，刷新会报错并保留旧 Feed。详细边界见 [Crawler Runtime 设计](crawler-runtime.md)。

独立的 `crawler-all-sources` Rune scene 在后台 worker 中采集合成响应。默认 `refreshed` 场景和 UI-015 视觉基线保持不变。该场景依次执行下列步骤。

1. Hacker News 两个 item 请求。独立的离线测试继续覆盖 `topstories` 和 `HackerNewsRequestPlan`；
2. Rust Blog `Main` 与 `InsideRust` RSS/Atom 合成端点；
3. GitHub release API 与 commit API parser；
4. 每个 batch 的 contract projection、`SourceResponse::validate`、core reducer 和 Rune
   `State`/Feed 映射。

场景输出 6 条文章，覆盖 `hackernews`、`rust-blog`、`rust-blog-inside-rust`、
`github-release` 和 `github-commit` 五个来源身份。测试确认文章 ID 不重复、来源选项完整、首条文章可选中。worker 在全部端点完成后只发送一个结果。合法空端点不贡献文章，失败时保留旧 Feed 并显示来源错误。场景使用本地 GET 实现，不打开 socket。三项真实来源仍是 `reviewed`，逐端点授权、真实网络和显式来源 UI opt-in 尚未执行。

多来源代码候选为 `cc5fabc0e68b5f73ae3475436ec834483f70fe24`。本地 mock 批次定向测试为 `6/6`。测试核对六个 URL 和独立请求 ID，并验证七端点拒绝、取消后的后续端点不启动、过期结果不修改 Feed。workspace 测试为 `454/454`，desktop 测试为 `289/289`。格式、严格 Clippy 和构建均通过。验证环境为 macOS ARM64 和 Rust `1.100.1`。真实来源与原生窗口仍未验证。

Rust Blog 的 `Tag("async")` 也有独立的 parser→contract 回归。测试验证 `source_id` 为
`rust-blog-tag-async`、官方 URL 规范化、元数据保留以及 summary、author、descendants 清除。
该切片将 crawler 测试计数更新为 `81/81`，仍只使用合成输入。

`apps/desktop/src/crawler_outcome.rs` 定义了 crawler 结果到 Feed 的映射边界：`Parsed` 先经过 contract projection、`SourceResponse::validate` 和 core reducer；合法空结果替换为空 Feed；`NotModified` 保留旧 Feed；HTTP、解析、重定向、取消、限速和撤销失败都返回结构化 degraded 结果并保留旧 Feed。非法 URL 在 contract 层拒绝，不进入界面。

刷新未到期时，界面按本次请求的调度时钟计算剩余毫秒，向上取整为秒并提示重试时间。固定批次取已知阻塞端点中最晚的截止时间。Hacker News 的发现结果可能重新选择文章，重试时间也计入发现请求自身的调度限制。被阻止的刷新保留已显示的文章。切换来源会清除旧提示，并保留各端点的调度记录。该行为使用合成来源验证。

## fixture 内容

- `rust-blog` 使用两个 RSS 条目。
- `rust-blog` fixture 通过 `RustBlogFeed::Main` 和 `parse_rust_blog` 读取。source adapter 限制官方主机，并在进入 contract 前清除 summary、author 和 descendants。
- `hackernews` 使用两个官方故事格式的 JSON 条目。parser 保留官方数字 ID，因此 UI fixture 使用 `1` 和 `2` 作为文章身份。
- 四个条目的标题、来源、URL 和时间顺序保持 LatestNews 参考原型的展示内容。
- 观察时间只写入来源 envelope。缺少 `pubDate` 的文章保持 `None`；现有 desktop 映射按既有契约回退到来源 `updatedTime`。
- UI 映射保留合法字符串日期。对通过契约归一化的 Unix 秒或毫秒值，桌面层使用有界的 Rust Gregorian 日期转换显示为 UTC RFC 3339；非法值或超出四位年份显示范围的值保留原始值，不能伪造时间。

## 回归边界

本地 desktop 测试覆盖：

- 四条 crawler fixture 经过 contract 和 reducer 后进入 Feed；
- 空 Hacker News 响应和无日期 RSS 条目不伪造文章发布时间；
- 损坏 RSS/JSON 返回明确错误，`apply_fixture_result` 保留旧 Feed；
- contract 拒绝不安全 URL 时，数据不进入 Feed；
- 来源筛选、键盘选择、外链和阅读状态继续使用 crawler 生成的文章 ID。

验证命令：

```sh
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
```

当前桌面测试为 169/169。真实 HTTPS/TLS、DNS/IP rebinding、真实来源显式 opt-in、原生窗口手工操作和真实服务 UI 联调仍未执行。

## 来源刷新增量的原生窗口验收

代码提交 `8425cbdabef0b01761e95885ef6cc09937ae450f` 在 macOS `27.2.1` ARM64 原生窗口中使用 `crawler-all-sources` 合成场景验收。选择 `rust-blog` 后显示 1 篇。点击 Refresh 后，目录仍有 5 个来源，选中来源仍显示 1 篇。再选择 `All sources` 后显示 6 篇。

空结果后重试原来源、失败保留旧 Feed、切换远端和拒收过期结果由软件测试验证。desktop 测试 `335/335`，视觉测试 `53/53`，token 审计通过。根工作区和 desktop 的格式、严格 Clippy、构建与测试均通过。完整日志位于 `/tmp/siftivra-final-refresh.0MFe36`。锁文件和二进制摘要见 [Crawler Runtime 设计](crawler-runtime.md)。

本次原生窗口操作只使用合成数据。真实来源授权、真实网络和生产配额仍未验证。

## 当前提交的 Rune headless 验收

提交 `aef0179` 在 macOS `27.2.1 arm64`、Rust stable `1.100.1`（`aarch64-apple-darwin`）上完成三档软件渲染检查。命令如下：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-1920.png --size 1920x1080 --chrome --tree /tmp/siftivra-final-1920.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-960.png --size 960x640 --chrome --tree /tmp/siftivra-final-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-final-720.png --size 720x480 --chrome --tree /tmp/siftivra-final-720.json
```

三档输出的 viewport 分别为 `1920x1080`、`960x640` 和 `720x480`；tree `warnings` 均为 `[]`，交通灯重叠均为 `0`。默认截图显示 `4 visible`、`Local fixture refreshed.`、三来源 `Reviewed · approval required · metadata-only` 状态区，以及格式化后的 Hacker News UTC RFC 3339 时间。该证据是 headless 软件渲染结果，不等同原生拖动窗口尺寸操作。真实来源请求、权限批准和 source UI opt-in 仍未执行。
