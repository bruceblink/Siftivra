# U4 状态区分软件证据

状态：**软件状态区分已完成，包含 stale 合成场景；原生和真实服务验收未执行**。

## 范围

本切片直接使用桌面 `State`、`FeedStatus` 和 `RemoteFeedResult`。测试验证：

- 默认状态显示离线本地 fixture，不能被识别为远程刷新；
- 本地刷新显示 `Local fixture refreshed.`，不生成远程状态提示；
- `RemoteDegraded` 显示 partial 和 `previous Feed retained`，并保留旧 Feed；
- 远程错误显示 Error，且保留旧 Feed；
- 合法的远程空结果替换 Feed 为空，并显示 `RemoteRefreshed`；
- `FeedStatus::Stale` 保留四条缓存文章，显示 `Stale cache · refresh recommended`，使用 warning 状态提示，不进入 `RemoteRefreshed`；
- `stale-fixture` 不启动网络或 persistence worker，状态树包含 `role=status` 和完整 label；
- 状态提示类别保持 Loading、Partial、Stale、Error 的区分。

真实服务的 freshness 时钟、缓存响应头和原生窗口行为仍未执行。该切片只验证软件合成 stale 语义。

## 验证

新增回归测试：

- `offline_fixture_and_local_refresh_are_not_remote_statuses`
- `degraded_and_error_results_keep_old_feed_but_legal_empty_is_fresh_empty`
- `stale_fixture_keeps_cached_feed_and_requests_refresh`
- `status_notice_is_visible_for_loading_error_and_partial_states` 包含 Stale 类别和完整 label

建议命令：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
git diff --check
```

## 边界

这些测试证明软件状态、stale 文案和旧 Feed 保留语义。它们不执行真实远程服务、生产网络、真实窗口或原生辅助技术验收。
