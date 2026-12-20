# Siftivra

Discover what matters. 面向实时资讯聚合、筛选、阅读与知识发现的独立 Rust 应用。

**状态：S2 开发中；S1 已通过验收，S2 尚未通过。** 现有代码包含离线状态机、显式 opt-in 的 LatestNews 读取路径、Rune 桌面工作台和 `SIFTIVRA_STORAGE_PATH` 显式 opt-in History archive worker；完整恢复仍在开发。LatestNews 原项目与服务独立运行，不需要修改、替换或停机。

## 运行

根工作区不依赖 Rune 或网络，使用 Rust stable 1.100.1：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

桌面工作区固定上游 Rune Git SHA 和 Rust stable 1.100.1：

```sh
cd apps/desktop
cargo generate-lockfile # 首次解析；提交锁文件后不再自动更新
cargo check --locked --all-targets
cargo test --locked
cargo run --locked
cargo run --locked -- --snap probe.png --scene refreshed
```

首个真正的联调数据源为 [LatestNews Web 服务](https://news.likanug.top)，经现有 /api/v1 读取接口获取真实资讯。默认启动仍为离线 fixture；远端读取和 History archive 持久化均需要显式 opt-in，不在 UI 线程执行 IO。实时服务不是 CI 的必需依赖；不在正式服务上做压力测试。

## 文档

- [产品设计](docs/product-design.md)
- [架构](docs/architecture.md)
- [LatestNews 兼容契约与联调](docs/latestnews-contract.md)
- [开发计划](docs/development-plan.md)
- [验收标准与性能研究](docs/acceptance-criteria.md)
- [源码证据与基线](docs/upstream-evidence.md)
- [许可证决策](docs/licensing.md)
- [工程规范](AGENTS.md)
- [Sip 信息源与信息处理源码研究](docs/sip-source-research.md)
- [候选来源目录与授权审核](docs/source-rights-and-catalog.md)
- [Source Registry 数据规范](docs/source-registry.md)
- [信息采集与筛选独立实现及验收计划](docs/information-pipeline-plan.md)
- [Storage 本地数据加密方案（待批准提案）](docs/02-storage-encryption-adr.md)

当前文档参考基线为 `29bb8f9`（`docs: align encryption adr baseline`；当前开发计划和 S2 验收记录分别见 `docs/development-plan.md` 与 `docs/s2-acceptance-record.md`），当前运行时代码基线为 `9a23254`（`fix(contract): trim dates before UTF-16 bounds`）。历史文档基线 `3ab550b`（`docs: propose storage encryption ADR`）只新增待批准的 Storage 加密方案，不代表运行时 encryption 已实现；历史运行时代码基线 `d203437`（`feat: add explicit history snapshot expiration`）只增加显式、按 scope 的过期删除边界，且不设置自动 TTL 或默认保留期限。S2 仍不声明完整 History archive 恢复、完整 export/import 迁移、retention/TTL、encryption、真实存储故障、动态事件页持久化或完整原生交互已通过；`f319b2f` 收紧 export v1/v2 版本边界，`4adbdec` 补充 History 导入失败后的三表原子回滚和关闭重开回归，`a44221b` 补充 schema 迁移失败时保持数据库字节和旧数据。上述证据不等同真实磁盘写入中断或内核崩溃恢复。S6/R0 文档研究已合并，但不代表运行时信息源或采集能力已实现。核心检查与 macOS 桌面验收分别运行，结果以开发计划和 S2 验收记录为准。
