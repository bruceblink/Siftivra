# U4 持久化和失败恢复软件矩阵证据

状态：**UI-027 已绑定当前候选 `a377881d34108219d86beb27827c3ecaf85e31fa`，本地 SQLite、SessionOnly、worker 失败恢复和 scope 隔离的软件验收为 PASS；真实 profile、原生窗口和 U4 整体门禁未执行**。

## 覆盖范围

现有 `reading_persistence_worker_tests.rs`、`history_persistence_worker_tests.rs` 和 `reading_persistence_tests.rs` 使用真实桌面 `State`、临时 SQLite 文件和后台 worker，覆盖：

- 默认 `State` 保持 `SessionOnly`，不启动 worker，不读取真实 profile；
- reading/history 状态写入临时数据库，关闭 worker 后重开并 hydrate；
- scope、query、base URL 隔离；
- hydration 期间的用户更新优先于旧快照；
- worker 打开失败可见，后续写入被拒绝；
- `PersistenceState::Unavailable` 在路径修复后显式 retry，恢复到 `Ready`；
- generation rollover 停止旧 worker、丢弃旧事件并等待 quiesce；
- queued write 在 stop 前完成，stop 后的写入被拒绝；
- invalid payload 不写入存储；未提交成功的记录不进入重新打开的快照；
- reading hydration override 数量有界。

## 验证

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
```

当前桌面测试为 `146/146`，workspace 严格 Clippy 和格式检查通过。测试只使用临时目录；不设置 `SIFTIVRA_STORAGE_PATH` 的默认测试保持 `SessionOnly`。

## 边界

这些测试证明 UI-027 的软件持久化和失败恢复协议。它们不证明真实用户 profile、生产数据、断电、kernel panic、完整主机恢复、跨设备恢复、真实窗口交互或原生辅助技术；这些边界仍保留为未执行项，不影响本地软件 PASS。

2026-12-24 新增阅读状态按服务端点隔离回归，覆盖同 ID 的 A/B 服务、本地旧状态和 worker 重开，验收结果见 [S2 阅读状态按服务端点隔离](../s2-acceptance-record.md#2026-12-24-阅读状态按服务端点隔离)。该项证据不改变 UI-027、U5 或 U6 的整体状态。

2026-12-24 新增 History 缓存新鲜度与 SQLite 启动恢复验收，覆盖 7 天新鲜期、未来时间戳拒绝、失败回退和启动期间最新快照写入，详见 [S2 History 缓存新鲜度与启动恢复](../s2-acceptance-record.md#2026-12-24-history-缓存新鲜度与启动恢复)。该项记录不改变 UI-027、S2、U5 或 U6 的整体状态。
