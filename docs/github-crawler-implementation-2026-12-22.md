# GitHub 官方发布与提交元数据解析器

状态：第三阶段第一个数据源切片已完成。代码只解析本地合成 JSON 或 Atom 字节，不发送网络请求，不读取 Cookie 或 token，不写入 LatestNews，也不接入 Rune UI。

## 范围

`crates/siftivra-crawler/src/github.rs` 暴露四个独立的 parser identity：

- `github-release-api-v1`：GitHub Releases REST JSON。
- `github-commit-api-v1`：GitHub Commits REST JSON。
- `github-release-atom-v1`：GitHub Releases Atom。
- `github-commit-atom-v1`：GitHub Commits Atom。

调用方必须选择 `GitHubFeedKind`。发布和提交不会互相作为备用来源。四种解析结果继续使用 `CrawlBatch`、`CrawledArticle` 和 `CrawlHealth`，并在 `FeedFormat` 中保留传输和语义的区别。

解析器只保留公开的最小元数据：平台 ID、标题、规范 GitHub URL、时间和可选作者。发布结果在 `NewsItem.extra` 中记录 `draft` 与 `prerelease`。提交只使用 commit message 的第一行作为标题，不保留提交正文、diff、文件、assets 或 comments。Atom 发布源没有 draft/prerelease 字段，因此这两个标记固定为 `false`，不推断远端状态。

## 输入边界与失败处理

- 输入字节、条目数量、JSON/XML 深度和保留文本均使用 `CrawlLimits`。ID、标题、日期和 URL 还受数据约定的 UTF-16 上限约束。
- URL 必须是 HTTPS，主机必须精确为 `github.com` 或 `api.github.com`。规范化会去除默认端口、fragment 和已知跟踪参数；私有主机、HTTP、用户信息和异常端口直接返回 `InvalidUrl`。
- JSON 允许官方列表、单对象和合法 `null` 空结果。未知 JSON 字段忽略，缺少必需字段、类型错误、损坏 JSON、越界输入 fail-closed。
- Atom 只接受 `feed` 根元素和完整 `entry`。未知元素跳过，损坏 XML、DOCTYPE、实体错误、缺少 ID、标题、链接或时间直接返回错误。
- 规范 URL 重复项只保留首条，并返回 `CrawlDiagnostic::Duplicate`。输入顺序保持不变；乱序不被重新排序。
- 发布 API 的草稿可以有空的 `published_at`，此时保持时间为 `null`，不把 `created_at` 冒充发布时间。非草稿必须有 `published_at`。提交时间优先使用 `commit.author.date`，缺失时使用 `commit.committer.date`。

## 权利和 HTTP 边界

GitHub 官方 API 或 Atom 可访问不代表可以复制 README、提交正文、发布正文或评论。本切片只处理获批准范围内的链接和元数据。分页 `Link`、`304`、`401/403/404/429/5xx`、重定向、`ETag`、`Last-Modified`、超时和取消都属于下一步有界 HTTP adapter；本切片不伪造这些响应，也不发起真实请求。

## Rust 原生端点描述和分页组合

`GitHubRepository`、`GitHubEndpointKind` 和 `GitHubPageRequest` 组成一个纯值请求描述层。它们只接受两个经过校验的路径段，分别保留 release/commit 和 API/Atom 的 endpoint identity，并生成固定的 HTTPS URL。REST 请求限制在 `1..=100` 条，Atom 请求不伪造 API 分页。请求描述不会打开 socket，也不会绕过 Source Registry、rights review、重定向或响应大小策略。

`merge_github_pages` 只合并已经由同一 parser identity 解析成功的页。调用方必须按请求顺序传入页；函数保留顺序，在跨页边界按规范 URL 去重，偏移诊断索引，并用 `CrawlLimits.max_items` 限制合并结果。不同 source identity 或不同 release/commit parser identity 直接返回结构化错误，不会把一种来源作为另一种来源的备用数据。

## 本地测试数据

`src/github_tests.rs` 使用合成数据覆盖：

- release/commit 的 JSON 和 Atom，以及 release 的 draft/prerelease；
- 标题、作者、时间、规范 URL、乱序和规范 URL 重复；
- 缺字段、损坏 JSON/XML、unknown fields、私有或错误 URL；
- 合法空结果、字节/条目/文本/深度边界；
- 提交正文、diff、assets、files 和 comments 字段不进入输出。
- repository/path 校验、API 页码 URL、Atom 禁止分页、跨页顺序/去重和跨 source/endpoint 拒绝。

没有执行真实 GitHub 请求、HTTP 状态矩阵、重定向检查或 Rune/LatestNews 联调。下一步应先补独立 HTTP adapter fixture，再按来源权限审核和用户 opt-in 进入数据源与 UI 联调。

## 验证

- `cargo fmt --all -- --check`
- `cargo test -p siftivra-crawler --locked -- --test-threads=1`
- `cargo clippy -p siftivra-crawler --all-targets --locked -- -D warnings`

完整工作区验证由主会话在合并前执行。
