# U4 UI-025 stale 状态设计

状态：**设计阶段，尚未实现**。本记录定义 UI-025 的软件协议和验收输入。它不改变当前 `FeedStatus`，也不把 UI-025 标记为 PASS。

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

该语义与 core 的 `CacheFreshness::Stale` 保持一致。desktop 需要在接入缓存观察值时建立明确字段映射，不从时间字符串或 UI 文案推断 freshness。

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

当前 core 已有 `CacheFreshness::Stale` 纯值语义。desktop 尚未有 `FeedStatus::Stale`，也没有 stale fixture 或真实缓存 freshness 字段映射。因此 UI-025 继续为 `NOT_RUN`。

后续顺序为：确认字段映射和文案 → 实现 desktop 状态转换 → 添加 stale fixture 与回归 → 生成 headless 证据 → 更新验收矩阵。真实服务时钟、网络缓存头和原生窗口行为单独验收。
