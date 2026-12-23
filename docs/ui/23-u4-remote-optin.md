# U4 显式远程授权软件证据

状态：**软件 PASS（app SHA `4a7afbe`）；真实生产服务和原生 UI 未执行**。

## 范围

新增回归直接使用桌面 `State`、`RemoteTransportControl` 和本地延迟 HTTP fixture：

- `State::default()` 不创建远程 worker、transport 或 pending result；仅设置 endpoint 不发送请求；
- 只有调用显式 `begin_remote_refresh()` 后，本地 fixture 才收到请求；
- `cancel_remote_refresh()` 会取消并清除 pending result，迟到响应不能替换旧 Feed；
- workspace 切换和刷新替换继续执行取消与 fencing；
- 非 HTTP(S) endpoint 在启动 transport 前失败，并保留已有 Feed。
- 本地 HTTP spy 记录请求计数和首行：配置 endpoint、切换主题、过滤和切换来源时计数保持 `0`；
  显式 Discover 后计数变为 `1` 且请求为 `GET /api/v1/sources`，显式 Connect 后计数变为 `1`
  且请求为 `POST /api/v1/sources/batch`。

测试只连接 `127.0.0.1` 的临时本地 fixture。它不访问公网，不使用真实账户、token、Cookie 或生产数据。

## 验证

新增回归：

- `default_state_stays_offline_until_explicit_remote_action`
- `discover_and_connect_only_increment_spy_after_explicit_actions`
- `invalid_remote_endpoint_fails_before_starting_transport`

相关取消、替换和 workspace 切换回归位于 `remote_transport_tests.rs`。新增 spy 回归使用本地
`127.0.0.1` fixture，定向命令为：

```bash
cargo test --manifest-path apps/desktop/Cargo.toml --locked \\
  discover_and_connect_only_increment_spy_after_explicit_actions -- --test-threads=1
```

结果：`1/1` 通过。当前 desktop 全量回归为 `155/155`，包含本切片测试；软件证据绑定 app SHA
`4a7afbe`。该计数只表示软件测试，
不包含真实服务、真实窗口或原生辅助技术验收。

## 边界

本记录证明软件层显式授权、请求计数、取消和 fencing。UI-024 已记录为软件 `PASS`，但真实 LatestNews 服务、TLS/DNS、生产配额、
真实窗口点击和原生辅助技术仍未执行。Rune headless 树已验证 Discover/Connect 控件的稳定 key、
role、focusable 和 explicit opt-in label；该树证据不等价于原生窗口点击。该软件 PASS 不代表 U4 整体通过。

2026-12-24 延迟 mock 验证了 Feed 和来源发现响应的地址范围。地址变化时，旧响应不会替换现有文章或来源。详见 [S2 Feed 响应请求范围核验](../s2-acceptance-record.md#2026-12-24-feed-响应请求范围核验)。
