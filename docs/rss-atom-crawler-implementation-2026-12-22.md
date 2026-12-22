# RSS/Atom 解析器实现记录

状态：第二阶段第一个数据源切片已实现。该切片只做本地 XML 解析，不执行网络请求，不改变 Rune UI、desktop state 或 LatestNews 数据。

## 1. 范围和边界

新增 `crates/siftivra-crawler` crate，并加入根 workspace。crate 依赖 `quick-xml`、`serde_json` 和 `siftivra-contract`。解析函数接收来源 ID、已读取的 XML 字节和 `CrawlLimits`，返回可由 `NewsItem` 消费的规范文章记录。

本切片不授予任何来源访问权限。来源是否允许接入，仍由来源目录、权利审核和用户明确启用决定。解析器没有 HTTP client、Cookie、token、重定向处理或 LatestNews 写入能力。HTTP 状态码、`ETag`、`Last-Modified`、`304`、`429`、超时、重试和主机访问策略留给下一切片。

## 2. 解析接口

- `parse_feed(source_id, input, limits)`：纯函数式边界，不联网。
- `FeedFormat`：支持 RSS 2.0 根元素 `rss` 和 Atom 根元素 `feed`。
- `CrawlLimits`：限制响应字节数、条目数、字段 UTF-16 code unit 数和 XML 深度。
- `CrawledArticle`：包含 `source_id`、contract `NewsItem`、规范 URL `canonical_key` 和受限 `summary`。
- `CrawlBatch`：包含 `parser_version`、格式、`CrawlStatus`、`CrawlHealth`、文章和非致命诊断。

RSS `<item>` 支持 `guid`、`title`、文本或 `href` 形式的 `link`、`pubDate`/`dc:date` 和 `description`。Atom `<entry>` 支持 `id`、`title`、`link rel="alternate"`、`published`/`updated` 和 `summary`/`content`。命名空间前缀按本地元素名识别；不会复制原始 HTML 或不受限正文。

文章必须有非空 ID、标题和 HTTP(S) URL。URL 会统一 scheme/host 大小写、去除默认端口、fragment、连续尾部斜杠和已知 tracking query key，并拒绝控制字符、空 authority、userinfo、错误端口、反斜杠和非 HTTP(S) scheme。文章顺序按输入保持。相同规范 URL 只保留第一条，并返回 `CrawlDiagnostic::Duplicate`。没有日期的文章仍是合法文章，日期字段保持 `None`。

## 3. 失败和限制

以下情况返回明确的 `CrawlError`，不会返回可继续提交的部分批次：

- 输入超过 `max_bytes`；
- 根元素不是 RSS 或 Atom；
- XML 损坏、结束标签不匹配、DOCTYPE 或未支持的实体引用；
- XML 深度或条目数超过限制；
- 缺少 ID、标题、URL 或字段为空；
- ID、标题、日期、URL 或摘要超过 UTF-16 限制；
- URL 不符合 contract 的 HTTP(S) 安全边界。

解析器通过 `DecodingReader` 支持带 BOM 或 XML 声明的 UTF-16 输入。只解析 XML 预定义实体和合法字符引用；其他实体失败关闭。

## 4. 本地合成 fixture 覆盖

`crates/siftivra-crawler/src/tests.rs` 覆盖 11 个回归测试：

- RSS 2.0、Atom、命名空间和备用链接；
- XML 实体、CDATA、fragment 去除和规范 URL；
- UTF-16 输入；
- 合法空结果、无日期文章和输入顺序保持；
- 相同规范 URL 的诊断与去重；
- malformed XML、缺失字段、DOCTYPE 和非法实体；
- 来源 ID、字节、条目、UTF-16 字段、端口和非 HTTP(S) URL 边界。

304、429、301、跨 origin 重定向、Retry-After、取消、断线和 HTTP 响应截断没有伪造为 XML fixture。这些行为属于下一步有界 HTTP adapter 的本地 transport fixture，并且必须在来源权利审核后实现。

## 5. 已执行验证

环境：macOS `aarch64-apple-darwin`，`rustup run stable rustc -Vv` 为 Rust `1.100.1`，使用仓库 `Cargo.lock`。

```text
cargo fmt --all -- --check                         PASS
cargo test -p siftivra-crawler --locked           PASS (11 tests)
cargo test --workspace --locked                   PASS
cargo clippy --workspace --all-targets --locked -- -D warnings  PASS
```

## 6. 下一步

下一切片实现独立的有界 HTTP adapter：在来源已审核且用户明确启用后，应用 HTTPS、响应字节上限、15 秒截止、重定向和公网地址策略，保留 HTTP 状态和缓存头诊断，再把成功响应交给本 crate。该 adapter 仍不能写 LatestNews 或 desktop state；爬虫数据源与 Rune UI 的联调放在所有来源 adapter 完成后的独立切片。
