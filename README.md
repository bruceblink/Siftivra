# Siftivra

<img src="apps/desktop/assets/siftivra-icon.svg" alt="Siftivra 应用图标" width="80" height="80">

Discover what matters. Siftivra 是本地优先的新闻分析工具。它的设计目标是把重复报道整理成事件，用时间线、可比较的数据和原始证据帮助你理解世界的变化。

**唯一开发基准：[Siftivra 产品设计与需求分析](docs/09-topic-and-event-tracking.md)**。世界概览和个人关注相互独立。

品牌素材包含[横版 Logo](apps/desktop/assets/siftivra-logo.svg)和[应用图标 PNG](apps/desktop/assets/siftivra-icon.png)。桌面侧栏使用同一图标和随主题变化的文字。

**现状**：已支持本地文件预览。核心库能折叠逐字相同且发生日一致的完整报道，并按整篇检索相关材料。检索不等于认定同一事件。[E1 下一步](docs/09-topic-and-event-tracking.md#当前进度和依赖)是用可追溯的原文验证跨来源事件识别，简报和证据回查尚未接入桌面端。默认离线，不自动连接旧服务或迁移数据。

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

## 工程参考

[技术约束与验收记录](docs/README.md) · [工程规范](AGENTS.md) · [许可证](LICENSE)
