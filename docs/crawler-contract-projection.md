# Crawler 到 contract DTO 的投影

状态：已实现纯函数投影，未接入网络和 Rune UI。

## 术语和边界

- `CrawlBatch`：crawler parser 输出。它保存来源 ID、文章列表、状态和 parser 诊断。
- `SourceResponse`：现有 `siftivra-contract` 的单来源响应 DTO。它用于进入已有 contract/core 映射。
- `SourceItemsResponse`：现有带来源元数据的响应 DTO。它保留来源状态、计数和空错误数组。
- contract validator：检查 ID、标题、URL、日期和 `extra` 字段。投影函数不复制这些检查。

本切片只复制已经解析的 `NewsItem` 值。它不打开 socket、不读取数据库、不调用 LatestNews，也不修改 `CrawlBatch`。

## 投影函数

- `project_source_response(batch, observed_at_millis)` 生成一个 `SourceResponse`。
- `project_source_items_response(batch, observed_at_millis)` 生成一个 `SourceItemsResponse`。
- `project_source_responses(batches, observed_at_millis)` 按输入顺序生成多个独立来源响应。

`observed_at_millis` 只写入响应 envelope 的 `updatedTime` 和 `generatedAt`。文章缺少 `pubDate` 时继续保持 `None`，不使用观察时间伪造发布时间。

`CrawlStatus::Empty` 映射为 `SourceStatus::Empty`。有文章的 `Healthy` 或 `HealthyWithDiagnostics` 映射为 `SourceStatus::Success`。parser 的重复和跳过诊断保留在原 `CrawlBatch::diagnostics` 中，不转换为 API `errors`，避免把合法数据诊断伪造成传输或接口错误。

投影入口检查来源 ID 非空、每个文章的来源 ID 与批次一致，并拒绝超过 contract 单来源上限的 30 条文章。文章字段仍由 contract validator 检查。多个批次逐个检查，来源不会合并或改变顺序。

## 验证

本地合成 fixture 覆盖：

- complete、empty 和带 parser diagnostics 的 batch；
- 缺少 `pubDate` 时不填充观察时间；
- 多来源顺序和来源隔离；
- 来源不匹配、空来源和 30 条上限；
- URL 等字段继续由 contract validator 拒绝。

验证命令：

```sh
cargo fmt --all -- --check
cargo test -p siftivra-crawler --locked -- --test-threads=1
cargo clippy -p siftivra-crawler --all-targets --locked -- -D warnings
```

当前 crawler crate 测试为 51/51。后续由桌面联调切片把投影结果送入现有 Feed reducer；真实来源仍需 Source Registry、权限审核、显式 opt-in 和有界 transport。
