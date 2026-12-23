# U4 stale 状态软件边界审计

状态：**UI-025 继续 `NOT_RUN`**。本审计确认了可复用的 core 缓存能力，但没有新增未批准的桌面 stale 语义。

## 检查范围

本次检查覆盖：

- `crates/siftivra-core/src/cache.rs` 的 `CachePolicy`、`CacheFreshness::Stale` 和 `CacheStore`；
- `apps/desktop/src/feed.rs` 的远程响应解码；
- `apps/desktop/src/remote_feed_result.rs` 的远程结果类型；
- `apps/desktop/src/state.rs` 的 `FeedStatus`、远程刷新和旧 Feed 保留路径；
- `docs/ui/21-u4-state-visibility.md`、`docs/ui/25-u4-remote-state-matrix.md` 和机器可读验收矩阵。

## 结论

core 已经可以在合成时间下计算 `Fresh`、`Stale` 和 `Invalid`。该能力是纯内存策略，未执行网络或持久化操作。

桌面远程响应当前只产生 `Complete(Vec<FeedItem>)` 或 `Degraded(...)`。响应没有携带 `fetched_at`，桌面 `State` 也没有持有 `CacheStore`、缓存 scope 或可注入的当前时间。因此桌面不能从现有远程结果安全地计算 stale。

当前桌面状态仍正确保留以下语义：

- 默认离线 fixture、加载中、远程错误和 partial 结果有不同提示；
- 远程错误和 partial 结果保留旧 Feed；
- 合法空结果可以替换为空 Feed；
- 失败结果不会被标记为 fresh，也不会伪造 stale。

如果现在新增 `FeedStatus::Stale`，至少需要批准并定义响应时间字段的所有者、桌面使用的当前时钟、时间回拨和未来时间处理，以及 retry 期间旧 Feed 和状态提示的转换。仅把 `CacheFreshness::Stale` 直接映射到 UI 会掩盖这些接口缺口，并可能把没有时间依据的错误结果误标为 stale。

## UI-025 状态

UI-025 需要 stale/retry 的状态树、截图和回归测试。当前产品没有批准上述时间和响应语义，因此不新增生产代码，不把 core 的 stale 单元测试当作桌面验收证据。UI-025 继续保持 `NOT_RUN`；已经完成的离线、loading、error、partial、合法空和旧 Feed 证据继续有效。

## 后续最小输入

要重新打开 UI-025，需要先批准：

1. 远程响应或本地缓存记录中的 `fetched_at` 字段及其来源；
2. 可控的桌面当前时间来源，以及时间回拨和未来时间的处理规则；
3. stale 与 retry 的可见状态、旧 Feed 保留规则和失败后的恢复规则。

批准后再实现桌面状态映射，并补充合成时间测试、retry 结果树和截图证据。

## 本次未执行

未执行真实 LatestNews 服务、生产网络、真实窗口、原生输入、真实账户和远程 CI。该审计只记录本地软件接口边界，不改变验收矩阵状态。
