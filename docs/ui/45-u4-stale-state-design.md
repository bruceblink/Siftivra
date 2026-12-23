# U4 UI-025 stale 状态设计

状态：**软件语义已实现并通过本地 SourceBatch mock 验收**。原生窗口完成了本地 mock 交互复验。真实服务 freshness 响应和缓存年龄验收仍未执行。

## 术语和命名

| 术语 | 英文标识 | 职责与边界 |
| --- | --- | --- |
| 新鲜数据 | `Fresh` | 数据在 freshness 时间窗口内，可以显示为成功刷新结果 |
| 陈旧缓存 | `Stale` | 已有缓存可以继续显示，但超过 freshness 时间窗口，需要建议刷新 |
| 部分结果 | `Partial` | 一次请求只返回部分来源或部分诊断，不能当作完整刷新 |
| 离线数据 | `Offline` | 本地合成 fixture 或 session-only 数据，不表示远程服务成功 |
| 远程刷新成功 | `RemoteRefreshed` | 当前请求返回完整且通过 contract 校验的数据 |

`Stale` 描述缓存的新鲜度。它不表示网络请求成功，也不替代 `Partial`、`Error` 或 `Offline`。

## 推荐的软件语义

当缓存时间超过 freshness 窗口，桌面状态应进入 `Stale`。状态转换应满足以下规则：

1. 保留已有 Feed 条目和当前选择。
2. 显示 `Stale cache · refresh recommended` 状态提示，并使用 warning 语义色。
3. 不设置 `RemoteRefreshed`，不清除旧错误诊断以外的阅读状态。
4. 用户执行刷新后进入 `RemoteLoading`。成功响应进入 `RemoteRefreshed`，部分响应进入 `RemoteDegraded`，失败响应进入 `RemoteError`，旧 Feed 继续保留。
5. 合法的远程空结果可以替换 Feed 为空。空结果不能被标记为 stale。
6. stale 状态不能只通过颜色表达。结构树必须包含稳定 key、`role=status` 和完整 label。

该语义与 core 的 `CacheFreshness::Stale` 保持一致。桌面按经 contract 验证的 LatestNews 来源状态建立字段映射，不从文章时间、墙上时间或 UI 文案推断 freshness。当前实现不声称知道缓存年龄。

## 建议的数据状态

后续实现可以使用以下独立状态结构：

```text
FeedStatus::Stale {
    age_ms: u128,
    refresh_after_ms: u64,
}
```

`age_ms` 和 `refresh_after_ms` 只用于有界文案和测试。它们不进入文章数据，不改变 `ReadingStatus`，不作为远程请求身份。

## 合成 fixture 场景

新增 `stale-fixture` 软件场景时，场景应：

- 载入现有离线 crawler fixture，保留四条文章和来源选择。
- 将状态设为 stale，不启动网络、worker 或 persistence IO。
- 生成默认未选中和 Down 选择两个结构树/PNG 证据。
- 验证旧 Feed 条目、阅读状态、滚动锚点和来源统计保持稳定。
- 验证状态提示 label 包含 `Stale cache` 和 `refresh recommended`。

## UI-025 验收条件

UI-025 只有在以下证据齐全后才可以标记软件 PASS：

- `FeedStatus` stale 状态和状态转换测试。
- stale fixture 的默认、选择、刷新成功、partial 和失败回归。
- 至少一个 `1920×1080` 和一个 `960×640` headless PNG/tree。
- 结构树 `warnings=[]`，status label 和 source/article key 稳定。
- `cargo fmt --all -- --check`、desktop tests、workspace tests、strict Clippy 和 `git diff --check` 通过。
- 证据绑定实现 SHA、fixture 输入和原始输出 SHA-256。

## 当前状态与后续顺序

core 已有 `CacheFreshness::Stale` 纯值语义。desktop 有 `FeedStatus::Stale` 和 `stale-fixture`。在线只读 SourceBatch 路径现在也映射 `stale-cache` 与 `degraded-cache`。只有状态为这两种之一且来源含有文章时，完整响应才进入 stale 提示。partial 或错误诊断沿用现有处理并保留旧 Feed。空文章结果继续使用正常的空 Feed 语义。

2026-12-24 的本地验收通过 Docker Compose SourceBatch mock，覆盖正常刷新、带文章的 stale-cache、degraded-cache、合法空结果和 partial。Computer Use 在 macOS 原生窗口验证 stale 提示、文章选择、`Saved 1` 和恢复后的提示清除。desktop 全量测试 `189/189`、格式检查、all-targets check、严格 Clippy 和 build 通过。根工作区测试 `340/340`，严格 Clippy、格式检查和 build 通过。完整环境、二进制 SHA、Docker 镜像及原始视图 SHA 记于 [`docs/s2-acceptance-record.md`](../s2-acceptance-record.md)。

这项映射接受服务返回的缓存分类，不测量本地缓存年龄，不解析真实服务时钟，也不验收缓存相关响应头。真实服务 freshness 字段、clock skew 和生产缓存语义仍需独立核实。完整 S2、U5 和 U6 仍保持各自未完成状态。
