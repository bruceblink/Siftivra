# U4 状态区分软件证据

状态：**离线、加载、错误、partial 和合法空结果的状态边界已补充；原生和真实服务验收未执行**。

## 范围

本切片直接使用桌面 `State`、`FeedStatus` 和 `RemoteFeedResult`。测试验证：

- 默认状态显示离线本地 fixture，不能被识别为远程刷新；
- 本地刷新显示 `Local fixture refreshed.`，不生成远程状态提示；
- `RemoteDegraded` 显示 partial 和 `previous Feed retained`，并保留旧 Feed；
- 远程错误显示 Error，且保留旧 Feed；
- 合法的远程空结果替换 Feed 为空，并显示 `RemoteRefreshed`；
- 状态提示类别保持 Loading、Partial、Error 的区分。

当前 `FeedStatus` 没有 `Stale` 枚举。该切片不把 stale 结果伪装成 fresh，也不新增未定义的 stale 状态。

## 验证

新增回归测试：

- `offline_fixture_and_local_refresh_are_not_remote_statuses`
- `degraded_and_error_results_keep_old_feed_but_legal_empty_is_fresh_empty`

建议命令：

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
git diff --check
```

## 边界

这些测试证明软件状态和旧 Feed 保留语义。它们不执行真实远程服务、生产网络、真实窗口或原生辅助技术验收。
