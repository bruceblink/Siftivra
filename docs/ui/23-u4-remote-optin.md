# U4 显式远程授权软件证据

状态：**默认离线和显式远程操作边界已补充；真实生产服务未执行**。

## 范围

新增回归直接使用桌面 `State`、`RemoteTransportControl` 和本地延迟 HTTP fixture：

- `State::default()` 不创建远程 worker、transport 或 pending result；仅设置 endpoint 不发送请求；
- 只有调用显式 `begin_remote_refresh()` 后，本地 fixture 才收到请求；
- `cancel_remote_refresh()` 会取消并清除 pending result，迟到响应不能替换旧 Feed；
- workspace 切换和刷新替换继续执行取消与 fencing；
- 非 HTTP(S) endpoint 在启动 transport 前失败，并保留已有 Feed。

测试只连接 `127.0.0.1` 的临时本地 fixture。它不访问公网，不使用真实账户、token、Cookie 或生产数据。

## 验证

新增回归：

- `default_state_stays_offline_until_explicit_remote_action`
- `invalid_remote_endpoint_fails_before_starting_transport`

相关取消、替换和 workspace 切换回归位于 `remote_transport_tests.rs`。本地桌面测试为 `148/148`，格式检查和严格 Clippy 通过。

## 边界

本记录证明软件层显式授权、取消和 fencing。真实 LatestNews 服务、TLS/DNS、生产配额、UI 人工点击、真实窗口和原生辅助技术仍未执行。
