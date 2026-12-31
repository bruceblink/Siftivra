# Siftivra

<img src="apps/desktop/assets/siftivra-icon.svg" alt="Siftivra 应用图标" width="80" height="80">

Discover what matters. Siftivra 是本地优先的新闻分析工具。它的设计目标是把重复报道整理成事件，用时间线、可比较的数据和原始证据帮助你理解世界的变化。

[产品设计与需求分析](docs/09-topic-and-event-tracking.md)区分世界概览和个人关注。事件分析仍在设计阶段，当前可在本地预览 RSS 与 Atom 文件。

品牌素材包含[横版 Logo](apps/desktop/assets/siftivra-logo.svg)和[应用图标 PNG](apps/desktop/assets/siftivra-icon.png)。桌面侧栏使用同一图标和随主题变化的文字。

**状态** S2 的模拟数据与本地软件范围已通过，LP-T01–04 已通过。S3 正在开展 macOS 原生实测。跨平台验收、共享 Rune 依赖配对和正式发行仍待完成。阶段详情见[主线开发计划与产品设计](docs/01-development-and-design-plan.md#5-阶段顺序与当前状态)。现有代码包含离线状态机、显式 opt-in 的 LatestNews 读取路径、Rune 桌面工作台、History archive worker 和显式 opt-in 阅读状态配对 Outbox Worker。LatestNews 原项目与服务独立运行。

## 运行

根工作区不依赖 Rune 或网络，使用 Rust 1.101.0：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

桌面工作区固定上游 Rune Git SHA 和 Rust 1.101.0：

```sh
cd apps/desktop
cargo generate-lockfile # 首次解析；提交锁文件后不再自动更新
cargo check --locked --all-targets
cargo test --locked
cargo run --locked
cargo run --locked -- --snap probe.png --scene refreshed
```


## 本地订阅预览

```sh
cargo run --locked -p siftivra-crawler --bin siftivra-preview -- first.xml second.atom
```

读取用户提供的 RSS 2.0 或 Atom 文件，按 URL V1 聚合同文并以 JSON 展示标题与来源序号。此入口不联网、不写库。桌面联网订阅仍待接入，现有远端读取路径将逐步移除。见[自主采集与退役边界](docs/08-local-collection-adr.md)。

## 文档

- [主线开发计划与产品设计](docs/01-development-and-design-plan.md)
- [架构技术说明](docs/architecture.md)
- [LatestNews 产品继承与三方源码证据矩阵](docs/latestnews-product-parity.md)
- [LatestNews 兼容契约与联调](docs/latestnews-contract.md)
- [开发历史与候选验收记录](docs/development-history-2026-12-24.md)
- [验收标准与性能研究](docs/acceptance-criteria.md)
- [源码证据与基线](docs/upstream-evidence.md)
- [许可证决策](docs/licensing.md)
- [工程规范](AGENTS.md)
- [Sip 信息源与信息处理源码研究](docs/sip-source-research.md)
- [候选来源目录与授权审核](docs/source-rights-and-catalog.md)
- [Source Registry 数据规范](docs/source-registry.md)
- [信息采集与筛选研究及候选指标](docs/information-pipeline-research.md)
- [Storage 本地数据加密研究 ADR](docs/02-storage-encryption-adr.md)

默认 SessionOnly。正式账户、Keychain 和产品加密不属于当前 S2 软件验收范围。P2/P3 证据见 [阅读 Worker](docs/s2-p2-reading-worker-acceptance-record.md) 和 [跨进程恢复](docs/s2-p3-subprocess-acceptance-record.md)。已有合成采集到 UI 联调，真实来源接入须另行批准。阶段顺序以 [主线开发计划与产品设计](docs/01-development-and-design-plan.md) 为准。旧应用及服务继续独立运行，正式切换须另行批准。
