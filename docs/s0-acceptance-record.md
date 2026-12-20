# S0 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S0 独立初始化
- 记录时间：2026-12-20（macOS 本地时区）
- 当前验证提交：`fc7c821`（`docs: refresh S0 desktop acceptance record`）
- 相关工具链提交：`342c88c`（`chore: upgrade Rust toolchain to 1.100.1`）
- 分支：`main`，工作区在检查后保持干净，并与 `origin/main` 同步
- 环境：macOS 27.2.1，arm64
- 仓库工具链：根工作区和桌面探针均固定 Rust `1.100.1`

## 已执行检查

| 检查 | 命令或证据 | 结果 |
| --- | --- | --- |
| Rust 编译器版本 | `rustup run 1.100.1 rustc -Vv` | 通过。Rust `1.100.1`，host `aarch64-apple-darwin`，LLVM `23.1.5` |
| 根工作区格式、Clippy 和测试 | `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；`cargo test --workspace --locked` | 通过。10 个单元测试和 0 个文档测试通过 |
| 桌面探针格式、编译和测试 | `cd apps/desktop && cargo fmt -- --check`；`cargo check --locked --all-targets`；`cargo test --locked` | 通过。1 个单元测试通过 |
| Rune 依赖锁定 | `apps/desktop/Cargo.lock` | 已提交。Rune 及其子包固定到 `32ca207562f0f043d00773373f914f389ac7dc34` |
| Rune 无头 snapshot | `cargo run --locked -- --snap /tmp/siftivra-rune-probe.png --scene refreshed` | 通过。生成非空 `1440x960` RGBA PNG。输出为 1 帧，GPU 初始化 `181.1 ms`，首帧 `27.41 ms` |
| GitHub Rune macOS workflow | [运行 50573105421](https://github.com/bruceblink/Siftivra/actions/runs/50573105421)，head SHA 为当前验证提交 | 通过。macOS job `156049361937` 的 lock 解析、格式、`cargo check --locked --all-targets`、`cargo test --locked`、snapshot、PNG 非空检查和 artifact 上传均通过 |
| GitHub Core quality | [运行 50572670005](https://github.com/bruceblink/Siftivra/actions/runs/50572670005)，head SHA `342c88c` | 通过。Rust 1.100.1 工具链提交的核心检查完成 |
| macOS 原生窗口和主机交互 | Computer Use 启动临时 `/tmp/SiftivraProbe.app`，读取 AX 树并执行按钮、关闭、重新打开和退出 | 通过。窗口标题为 `Siftivra · prototype`，可见 `Refresh fixture` 按钮和 `status`。点击后状态变为 `Local fixture refreshed.`，关闭并重新打开后恢复 `Offline fixture · no server connected`，随后正常退出。临时 `.app` 只用于验收，不是仓库产物 |

核心检查覆盖当前 `siftivra-core` 的刷新请求 fencing、latest-wins、取消、分页失败重试、重复去重、游标推进、空可见页和身份变化处理。

## 未执行或未完成

| 项目 | 状态和原因 |
| --- | --- |
| 真实 LatestNews 服务联调 | 未执行。S0 不需要真实服务请求 |
| 性能和三桌面平台矩阵 | 未执行。属于后续阶段 |

首次生成桌面锁文件时，当前用户的全局 Git 配置把 GitHub HTTPS URL 重写为 SSH，Cargo 获取 Rune 时因 SSH banner 失败。使用临时空 Git 配置和 `CARGO_NET_GIT_FETCH_WITH_CLI=true` 重试成功。全局 Git 配置未修改。

## S0 当前结论

核心 Rust 检查、桌面探针编译测试、固定锁文件、无头 snapshot、当前提交的 macOS workflow 以及原生窗口交互已形成证据。S0 独立初始化阶段验收条件已通过。真实 LatestNews 服务联调、性能实验和其他平台属于后续阶段，下一项工作是按计划进入 S1。
