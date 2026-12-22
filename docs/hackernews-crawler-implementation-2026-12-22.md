# Hacker News 官方 API 元数据解析器

状态：第二阶段 Hacker News 数据源切片已完成。该切片只解析本地合成 JSON，不发送网络请求，不读取 Cookie 或 token，不接入 Rune UI，也不写入 LatestNews。

## 范围

`siftivra-crawler` 新增 `parse_hackernews`，接受有界 JSON 字节、来源 ID 和 `CrawlLimits`，输出 `CrawlBatch`。解析器只接收官方 Hacker News story 元数据：`id`、`type`、`title`、`url`、`time`、`by` 和 `descendants`。

- `type` 不是 `story`、`dead=true`、`deleted=true` 的记录会被跳过并保留诊断。
- 缺少 URL 或 URL 不安全的 story 会被跳过并保留诊断。URL 超过 4,096 个 UTF-16 单元会直接拒绝。这样不会把 Ask HN 等无外链记录伪装成可打开文章。
- ID、标题和正数 Unix 时间是必需字段；ID 上限为 160 个 UTF-16 单元，标题上限为 500 个 UTF-16 单元；时间转换为 UTC 毫秒。
- `by` 和 `descendants` 保留为结构化元数据；评论、投票、职位、`text`、`kids` 和外链正文不进入结果。
- 规范 URL 去除 fragment，并使用 crawler 统一 HTTP(S) canonical 规则。重复 URL 只保留第一条并返回诊断。
- JSON 字节、条目、对象深度、UTF-16 文本和时间溢出均有界；损坏 JSON、非法 ID、缺失标题/时间和越界输入 fail-closed。

## 官方两步 API 适配边界

官方 `topstories.json` 返回有序的正整数 ID 数组。`parse_hackernews_story_ids` 只接受数组根节点，限制输入字节、ID 数量和 JSON 深度，拒绝负数、小数、字符串、布尔值、零和其他根类型。重复 ID 只保留第一次出现的位置，并返回 `Duplicate` 诊断；结果带有固定 parser version `hackernews-topstories-v1`。

每个 ID 后续对应一个 `item/<id>.json` 请求。`parse_hackernews_item_responses` 接收已经通过 transport 的单对象 JSON 响应，也接受对象数组和 `null` 空响应。它按响应顺序合并对象，限制响应总字节、响应数量、合并条目数量和 JSON 深度，再调用现有 `parse_hackernews`。评论、deleted/dead 记录和缺少 URL 的 story 继续按既有诊断规则跳过；结果的 `source_id` 使用调用方提供的来源 ID。

`HackerNewsEndpoint` 和 `HackerNewsRequestPlan` 是纯值请求描述层。它们固定使用 `https://hacker-news.firebaseio.com/v0`，把 `topstories.json` 与 `item/<positive-id>.json` 分成不同 endpoint/parser identity，并从已验证的 `HackerNewsStoryIds` 生成有界、保序的 item URL 列表。ID 只以 `u64` 进入路径，不能注入路径、查询或主机；重复诊断从 ID 解析结果保留。请求计划不打开 socket、不重试、不批准来源，也不把 topstories ID 响应当作 story batch。

这两个函数是纯值边界。它们不打开 socket、不生成 URL、不执行重试，也不替代 HTTP adapter、scheduler 或 Source Registry。当前没有执行真实 Hacker News 请求、配额验收、服务端故障矩阵或真实来源 opt-in；这些检查必须在来源权限批准后由独立的低频只读 transport 切片完成。

## 权利和网络边界

官方 API 的可访问性不等于评论、外链正文或再分发授权。本切片只处理获批准范围内的 story 元数据。HTTP 超时、状态码、`ETag`、`Last-Modified`、`304`、`429`、重定向、限速和权限策略已经由独立 HTTP adapter、scheduler 和 Source Registry 负责；在来源权利审核和用户明确启用前不发出请求。

## 验证

- `cargo fmt --all -- --check`
- `cargo test -p siftivra-crawler --locked -- --test-threads=1`（当前 crawler suite 76/76，本地回归包含 RSS/Atom、Hacker News 两步 API/request plan、GitHub 和 Rust Blog）
- `cargo test --workspace --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`

fixture 覆盖 story、deleted/dead/comment/poll、缺少 URL/title/time、重复/乱序、malformed JSON、unknown fields、条目/字节/文本边界、无效时间，以及请求计划的官方 URL、空列表、最大数字 ID、ID/path 注入和总条目上限。真实服务、网络失败和 UI 联调未执行。

下一切片：在来源权限审核通过后，执行低频只读 transport 复核，并在显式 source UI opt-in 下完成真实 adapter→core→Rune UI 联调。当前不执行真实请求或默认网络任务。
