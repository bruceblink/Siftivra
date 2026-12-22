# Rust Blog 爬虫实现记录

状态：本地纯解析与端点描述已实现。真实请求、权利批准和桌面真实来源 opt-in 未执行。

## 1. 实现范围

`crates/siftivra-crawler/src/rust_blog.rs` 在通用 RSS/Atom 解析器之上增加 Rust Blog 的来源边界。它不复制 LatestNews 的 TypeScript 代码，也不打开网络连接。调用方提供已经读取的有界 XML 字节，模块返回可继续通过 contract projection 的 `CrawlBatch`。

支持三类官方端点：

- 主 feed：`https://blog.rust-lang.org/feed.xml`；
- Inside Rust：`https://blog.rust-lang.org/inside-rust/feed.xml`；
- tag feed：`https://blog.rust-lang.org/tags/<slug>/feed.xml`。

`RustBlogFeed` 用枚举表示端点身份。tag slug 只允许 1 到 64 个小写 ASCII 字母、数字和连字符，禁止路径、查询串、大小写变体和首尾连字符。端点仍需通过 `SourceRegistry` 的 rights status 和显式 opt-in 检查后才可以调度。

## 2. 数据边界

- 通用解析器负责字节、条目、深度、UTF-16 字段、XML 实体和 HTTP(S) URL 的限制。
- Rust Blog source boundary 要求每篇文章的规范 URL 使用 `blog.rust-lang.org` HTTPS 主机。
- 只保留标题、链接、ID 和日期等最小 metadata；`description`、`summary`、`content` 在离开 source boundary 前清除。
- 外部文章链接、非法 slug、损坏 XML 和超出限制的输入 fail-closed，不返回可提交的部分批次。
- 主 feed、Inside Rust 和 tag feed 使用独立的稳定 `source_id`/`endpoint_id`；不会在端点失败时切换到另一种 feed。

## 3. 本地回归

`rust_blog_tests.rs` 覆盖：

- 三类端点 URL 和 identity；
- tag slug 注入边界；
- RSS metadata 解析、tracking query/fragment 规范化和内容清除；
- Atom 兼容输入；
- 外部主机链接拒绝；
- malformed XML 和响应字节上限。

测试使用合成 XML。未执行真实 HTTPS/TLS、DNS/IP rebinding、配额、服务条款批准或生产数据读取。
