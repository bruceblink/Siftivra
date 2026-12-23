# U4 远程授权与状态区分矩阵审计

状态：**本地软件边界已取得证据；UI-024、UI-025 的完整矩阵仍未通过**。

## UI-024 远程显式授权

现有 `remote_transport_tests.rs`、`tests.rs` 和 `docs/ui/23-u4-remote-optin.md` 使用真实桌面
`State` 与本地 `127.0.0.1` fixture，覆盖以下软件边界：

- 默认状态和仅设置 endpoint 时没有远程 worker、pending result 或请求；
- 显式开始 remote refresh 或 source discovery 后才发起本地请求；
- 取消、刷新替换和 workspace 切换执行 cancellation/fencing；
- 非 HTTP(S) endpoint 在 transport 启动前失败，并保留旧 Feed；
- appearance、source filter 和 title filter 不自动启动远程请求。

桌面测试结果为 `148/148`。测试不访问公网，不使用真实账户、token、Cookie 或生产数据。

完整 UI-024 步骤还要求真实 UI 的 Discover/Connect 操作、真实窗口交互和完整请求计数记录。
这些证据尚未绑定当前矩阵，因此保持 `NOT_RUN`。

## UI-025 状态区分

现有 `ui_layout_tests.rs`、`remote_feed_tests.rs` 和 [U4 状态区分软件证据](21-u4-state-visibility.md)
覆盖：

- Offline fixture 与 Local fixture refreshed；
- Loading、Error、Partial 的状态通知分类；
- `RemoteDegraded` 与 `RemoteError` 保留旧 Feed；
- 合法空结果替换为空 Feed 并显示 RemoteRefreshed；
- 当前 `FeedStatus` 没有 `Stale` 枚举，因此没有把 stale 结果伪装为 fresh。

完整 UI-025 步骤还要求 stale/retry 场景和对应 tree/screenshot 证据。当前产品没有定义
`Stale` 状态，真实 stale 语义尚未批准；因此该矩阵保持 `NOT_RUN`。

## 边界

这些证据属于本地软件测试。它们不证明真实 LatestNews 服务、TLS/DNS、生产配额、真实窗口、
原生辅助技术或 U4 整体门禁。
