# U6 UI-039 发布、回滚与许可软件边界

状态：**UI-039 继续 `NOT_RUN`**。本记录是仓库内的软件审计，不是发行验收，也不批准发布。

## 1. 审计范围

本次只检查以下内容：

- Siftivra 的许可声明和当前锁定依赖；
- Rune、Rust 工具链和两个 `Cargo.lock` 的固定身份；
- 仓库内是否存在发行、签名、安装或回滚脚本；
- UI-039 需要的证据类型和当前缺口。

本次没有生成发行包，没有安装或卸载应用，没有修改系统签名设置，也没有执行真实用户数据迁移。`UI-039` 在机器矩阵中保持 `NOT_RUN`。

## 2. 已确认的软件事实

| 项目 | 当前事实 | 证据 |
| --- | --- | --- |
| Siftivra 许可 | 原创代码使用 `AGPL-3.0-only` | 根目录 `LICENSE`、根 `Cargo.toml`、各 crate manifest、`apps/desktop/Cargo.toml` |
| Rust 工具链 | `rustc 1.100.1`，`aarch64-apple-darwin` | `rust-toolchain.toml`、`apps/desktop/rust-toolchain.toml`、`rustup run stable rustc -Vv` |
| Rune 版本 | Git revision `32ca207562f0f043d00773373f914f389ac7dc34` | `apps/desktop/Cargo.toml`、`apps/desktop/Cargo.lock`、`cargo metadata --locked` |
| 根锁文件 | SHA-256 `4cc461cb2ecf0cef12806282c48d51a344e2c838a7466b34aca9877fb31ea2c0` | `Cargo.lock` |
| 桌面锁文件 | SHA-256 `2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754` | `apps/desktop/Cargo.lock` |
| 当前候选 | `a537c6cdaf417a4c1cb59a8dd7217e24f8f35e38`，分支 `main` | `git rev-parse HEAD`、`git branch --show-current` |
| 依赖许可元数据 | `rune` 为 MIT；`rusqlite` 为 MIT；`sqlcipher-src` 为 MIT、BSD-3-Clause、blessing、WTFPL；`openssl-src` 为 MIT/Apache-2.0；`zeroize` 为 Apache-2.0 OR MIT | `cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1` |

[`docs/licensing.md`](../licensing.md) 已记录 AGPL-3.0-only、Rune MIT 和当前 SQLCipher/OpenSSL 构建依赖的来源边界。该文档要求正式发行前补齐第三方 notices、版权声明和许可证文本；它不表示 notices 已经随发行包生成。

## 3. 仓库内的发行入口

当前仓库只发现以下 CI 工作流：

- `.github/workflows/core.yml`：核心格式、Clippy 和测试；
- `.github/workflows/rune-probe.yml`：macOS Rune 能力探针；
- `.github/workflows/ui-baseline.yml`：软件质量和离线 UI 证据。

仓库没有已追踪的 DMG、PKG、MSI、AppImage、安装器、签名、notarization 或发行工作流。`design-prototype/*/package-lock.json` 只属于离线原型，不是桌面发行输入。

## 4. UI-039 所需证据与当前状态

| 检查 | 需要的实际证据 | 当前状态 |
| --- | --- | --- |
| 发行构建 | 目标平台 `--release --locked` 产物、版本和 SHA | `NOT_RUN`；没有发行产物 |
| 安装与首次启动 | 隔离 profile 的安装记录、启动日志和数据目录 | `NOT_RUN` |
| 升级 | 旧版本到候选版本的隔离 profile 数据完整性记录 | `NOT_RUN` |
| 卸载 | 卸载结果、残留文件检查和用户数据保留策略 | `NOT_RUN` |
| 导出与恢复 | 发行候选使用的导出文件、恢复后快照和重开结果 | `NOT_RUN`；现有存储单元/组合测试不替代发行包检查 |
| 回滚 | 候选失败后的旧版本恢复、数据可读性和重复启动记录 | `NOT_RUN` |
| 签名与 notarization | 目标平台签名检查、证书身份和 notarization 结果 | `NOT_RUN`；当前没有相关脚本或产物 |
| 许可与 notices | 完整依赖闭包、版权文件、第三方 notices 和分发包内容核对 | `NOT_RUN`；当前只有许可边界文档和 Cargo 元数据 |
| 用户批准发行 | 对具体版本、平台和产物的批准记录 | `NOT_RUN` |

当前主线允许本机使用 plain SQLite 作为默认软件存储；本记录不新增本机数据加密要求。若未来启用加密存储或正式账户流程，应另立范围并重新验收其导出、恢复和密钥生命周期。

## 5. 下一步最小输入

在 UI-039 可以从 `NOT_RUN` 进入验收前，必须先确定：

1. 目标平台和发行包格式；
2. 版本号、包身份和用户数据目录；
3. 是否需要签名或 notarization，以及负责该操作的凭据边界；
4. 隔离 profile 的安装、升级、卸载、导出、恢复和回滚脚本；
5. 第三方 notices 的生成方式和人工复核人。

完成这些输入后，先生成可审阅的测试发行包，再执行 UI-039 的完整清单。没有这些证据时，不把编译、Cargo metadata 或 headless UI 截图写成发行通过。

## 6. 本次验证

在仓库根目录执行：

```text
git rev-parse HEAD
git branch --show-current
rustup run stable rustc -Vv
shasum -a 256 Cargo.lock apps/desktop/Cargo.lock
cargo metadata --locked --format-version 1
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1
git ls-files
```

上述命令均完成；未执行发行构建、签名、安装、升级、卸载、导出/恢复发行包、回滚、真实用户 profile 或远端 CI 轮询。
