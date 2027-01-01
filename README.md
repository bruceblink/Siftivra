# Siftivra

<img src="apps/desktop/assets/siftivra-icon.svg" alt="Siftivra 应用图标" width="80" height="80">

Discover what matters. Siftivra 是本地优先的新闻分析工具。它的设计目标是把重复报道整理成事件，用时间线、可比较的数据和原始证据帮助你理解世界的变化。

**唯一开发基准：[Siftivra 产品设计与需求分析](docs/09-topic-and-event-tracking.md)**。世界概览和个人关注相互独立。

品牌素材包含[横版 Logo](apps/desktop/assets/siftivra-logo.svg)和[应用图标 PNG](apps/desktop/assets/siftivra-icon.png)。桌面侧栏使用同一图标和随主题变化的文字。

**现状**

桌面默认打开虚构的本地简报。可查看公共概览、关注、进展、图表和出处，也可打开获准的 JSON 快照或预览 RSS/Atom 标题。事件和说法由输入提供，系统不从标题自动认定事件或事实。默认离线，不自动连接旧服务或迁移数据。功能边界和验证状态见[本地简报验收记录](docs/p0-local-briefing-acceptance.md)。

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
cargo check --locked --all-targets
cargo test --locked
cargo run --locked
cargo run --locked -- --snap probe.png --scene refreshed
```

启动后可用 **Back to reader** 返回原阅读器，用侧栏 **Daily briefing** 再打开简报。原阅读器的 **Refresh** 保留其工作区行为。更新本地简报输入时，在 **Local files → Open local file** 重新选择文件。可在 **Local files** 创建或打开独立的进度文件。未启用时进度仅在本次会话有效。

JSON 示例和输入约定见[本地简报验收记录](docs/p0-local-briefing-acceptance.md#本地输入)。该记录也说明筛选、进度恢复、RSS/Atom 预览及离屏检查的边界。

## 本地订阅预览

```sh
cargo run --locked -p siftivra-crawler --bin siftivra-preview -- first.xml second.atom
```

读取用户提供的 RSS 2.0 或 Atom 文件，按 URL V1 聚合同文并以 JSON 展示标题与来源序号。此入口不联网、不写库。桌面也可通过 **Local files** 打开单个文件，标题标为未审阅。桌面联网订阅仍待接入，现有远端读取路径将逐步移除。见[自主采集与退役边界](docs/08-local-collection-adr.md)。

## 工程参考

[技术约束与验收记录](docs/README.md) · [工程规范](AGENTS.md) · [许可证](LICENSE)
