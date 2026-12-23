# U4 显式远程授权软件矩阵审查

状态：**本地软件边界已取得证据；完整 UI-024 矩阵仍未通过**。

## 已覆盖的边界

`apps/desktop/src/remote_transport_tests.rs` 和 `apps/desktop/src/tests.rs` 使用本地
`127.0.0.1` HTTP fixture 及真实桌面 `State`，覆盖以下行为：

- 默认 `State` 没有远程 worker、pending result 或 transport；只设置 endpoint 不发送请求；
- 显式调用 `begin_remote_refresh` 后才接收本地 fixture 请求；
- 非 HTTP(S) endpoint 在 transport 启动前失败，并保留原 Feed；
- `cancel_remote_refresh`、刷新替换和 workspace 切换执行 cancel/fence，迟到响应不能覆盖旧 Feed；
- source discovery 只在显式调用后启动，并且不替换现有 Feed；
- appearance、source filter 和 title filter 的状态更新不自动启动远程请求。

相关测试包括：

```text
default_state_stays_offline_until_explicit_remote_action
invalid_remote_endpoint_fails_before_starting_transport
explicit_remote_cancel_drops_pending_result_and_keeps_feed
superseding_remote_refresh_cancels_transport_and_old_feed_cannot_win
workspace_switch_cancels_source_discovery_transport
default_state_has_no_remote_work_pending
discover_scene_requires_explicit_base_url_and_keeps_default_state_offline
appearance_toggle_preserves_feed_and_remote_state
source_discovery_worker_updates_sources_without_replacing_feed
```

桌面测试已达到 `148/148`，workspace 严格 Clippy 和格式检查通过。

## 未覆盖边界

这些测试只使用本地 fixture。它们不证明真实 LatestNews 服务、TLS、DNS、生产配额、真实
Discover/Connect 点击、真实窗口交互或原生辅助技术。UI-024 需要独立的完整矩阵绑定后，才可
更新机器可读验收状态；当前不把本记录写成 UI-024 `PASS`。
