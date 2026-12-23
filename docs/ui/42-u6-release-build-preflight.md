# U6 UI-039 release 构建软件预检

状态：**release 构建预检通过；UI-039 继续 `NOT_RUN`**。

本记录只覆盖当前 macOS arm64 release 构建、依赖许可元数据和仓库许可证文件检查。
它不表示已经生成可分发安装包，也不表示签名、notarization、安装升级或回滚已经通过。

## 固定输入

| 项目 | 值 |
| --- | --- |
| 候选提交 | `802cfe5034db65aa42ea0a17de07fd92c9350cf4` |
| Rust | `1.100.1`，`aarch64-apple-darwin` |
| Rune | `32ca207562f0f043d00773373f914f389ac7dc34`，MIT |
| 根 Cargo.lock SHA-256 | `4cc461cb2ecf0cef12806282c48d51a344e2c838a7466b34aca9877fb31ea2c0` |
| 桌面 Cargo.lock SHA-256 | `2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754` |
| release binary | `apps/desktop/target/release/siftivra-desktop` |
| binary SHA-256 | `0ded7a9c5c9180dcd75f2c958a708271817a9bba6e2b65db984daa1c5696d9e1` |
| binary size | `62,346,368` bytes |
| binary format | Mach-O 64-bit executable arm64 |

## 已执行检查

在仓库根目录执行：

```text
rustup run stable rustc -Vv
cargo build --manifest-path apps/desktop/Cargo.toml --release --locked
file apps/desktop/target/release/siftivra-desktop
shasum -a 256 apps/desktop/target/release/siftivra-desktop
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1
```

结果：release profile 构建退出码为 `0`，构建耗时约 `1m17s`。binary 存在、可执行，格式为
arm64 Mach-O。`cargo metadata` 解析到 `205` 个 package。

关键许可证元数据：

| package | license | source |
| --- | --- | --- |
| `siftivra-*` packages | `AGPL-3.0-only` | workspace |
| `rune` | `MIT` | fixed Git revision |
| `rusqlite` | `MIT` | crates.io |
| `sqlcipher-src` | `MIT AND BSD-3-Clause AND blessing AND WTFPL` | crates.io |
| `openssl-src` | `MIT/Apache-2.0` | crates.io |
| `ureq` | `MIT OR Apache-2.0` | crates.io |

`LICENSE`、`docs/licensing.md`、根 Cargo.lock 和桌面 Cargo.lock 均存在、非空、UTF-8、LF 行尾。
原创代码继续使用 `AGPL-3.0-only`；Rune 的 MIT 许可证和第三方依赖的许可证信息仍需在正式分发包中
生成并人工复核 notices。

## UI-039 未完成项

以下检查本轮没有执行：

- DMG、PKG、MSI 或其他安装包生成；
- 安装、首次启动、升级、卸载和用户数据目录检查；
- 导出、恢复、回滚和旧版本兼容演练；
- 代码签名、notarization、公证凭据和签名验证；
- 第三方 notices 随分发包生成和人工复核；
- 用户对具体版本、平台和产物的发行批准。

因此，release binary 只证明当前源代码可以在固定 Rust/Rune/lock 输入下编译。UI-039 和 U6
仍不能标记为 `PASS`，也不能据此发布任何平台产物。
