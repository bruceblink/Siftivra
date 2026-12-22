# Hacker News 官方 API 元数据解析器

状态：第二阶段第二个数据源切片已完成。该切片只解析本地合成 JSON，不发送网络请求，不读取 Cookie 或 token，不接入 Rune UI，也不写入 LatestNews。

## 范围

`siftivra-crawler` 新增 `parse_hackernews`，接受有界 JSON 字节、来源 ID 和 `CrawlLimits`，输出 `CrawlBatch`。解析器只接收官方 Hacker News story 元数据：`id`、`type`、`title`、`url`、`time`、`by` 和 `descendants`。

- `type` 不是 `story`、`dead=true`、`deleted=true` 的记录会被跳过并保留诊断。
- 缺少 URL 或 URL 不安全的 story 会被跳过并保留诊断。URL 超过 4,096 个 UTF-16 单元会直接拒绝。这样不会把 Ask HN 等无外链记录伪装成可打开文章。
- ID、标题和正数 Unix 时间是必需字段；ID 上限为 160 个 UTF-16 单元，标题上限为 500 个 UTF-16 单元；时间转换为 UTC 毫秒。
- `by` 和 `descendants` 保留为结构化元数据；评论、投票、职位、`text`、`kids` 和外链正文不进入结果。
- 规范 URL 去除 fragment，并使用 crawler 统一 HTTP(S) canonical 规则。重复 URL 只保留第一条并返回诊断。
- JSON 字节、条目、对象深度、UTF-16 文本和时间溢出均有界；损坏 JSON、非法 ID、缺失标题/时间和越界输入 fail-closed。

## 权利和网络边界

官方 API 的可访问性不等于评论、外链正文或再分发授权。本切片只处理获批准范围内的 story 元数据。HTTP 超时、状态码、`ETag`、`Last-Modified`、`304`、`429`、重定向、限速和权限策略属于下一步独立 HTTP adapter；在来源权利审核和用户明确启用前不发出请求。

## 验证

- `cargo fmt --all -- --check`
- `cargo test -p siftivra-crawler --locked`（RSS/Atom + Hacker News 共 16 个本地回归）
- `cargo test --workspace --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`

fixture 覆盖 story、deleted/dead/comment/poll、缺少 URL/title/time、重复/乱序、malformed JSON、unknown fields、条目/字节/文本边界和无效时间。真实服务、网络失败和 UI 联调未执行。

下一切片：在来源权限审核通过后，增加有界 HTTP adapter；所有数据源 adapter 完成后，才进入 adapter→core→Rune UI 联调。
