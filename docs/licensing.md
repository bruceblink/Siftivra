# 许可证说明

## 当前结论

Siftivra 的原创代码使用 GNU Affero General Public License Version 3，仅限该版本，SPDX 标识为 `AGPL-3.0-only`。完整许可证文本位于仓库根目录的 [LICENSE](../LICENSE)。根 workspace、三个核心 crate 和 `apps/desktop` package 的 Cargo manifest 均声明该标识。

该许可适用于 Siftivra 自行编写并纳入本仓库的代码。AGPL-3.0-only 不会改变第三方代码、服务、文章或图片的原有许可和版权归属。

## 上游和第三方内容

- `LatestNews` 是独立上游项目。其 `LICENSE.md` 记录客户端和 shared 部分使用 `GPL-3.0-only`，服务端使用 `AGPL-3.0-only`。Siftivra 只依据公开 API 和可观察行为进行独立实现，不把 LatestNews 源码、测试文件、名称、图标资产或新闻内容作为本项目的许可内容。
- `Rune` 上游使用 MIT 许可证。Siftivra 使用其依赖时保留 Rune 的原有许可证和版权声明。
- 第三方文章、图片和其他上游数据不随 Siftivra 授权。分发或展示这些内容时，必须按照内容提供者的许可和适用法律处理。

## 已锁定的构建依赖许可证

Siftivra 的 `siftivra-storage` 使用 `rusqlite 0.44.0` 的
`bundled-sqlcipher-vendored-openssl` 构建特性。该特性会把 SQLCipher 和
OpenSSL 源码编译进构建产物。它们的许可证不替代 Siftivra 的
`AGPL-3.0-only`，发布时必须随二进制提供对应的第三方 notices、版权声明和
许可证文本。

| 依赖 | 锁定版本 | 许可证 | 当前用途 |
| --- | --- | --- | --- |
| `exacl` | `0.13.0` | MIT | 读取并核验 profile 目录和 Outbox 文件的 ACL |
| `getrandom` | `0.4.4` | MIT OR Apache-2.0 | 为 UUIDv4 生成提供随机字节 |
| `openssl-src` | `3.6.3` | MIT / Apache-2.0 | SQLCipher vendored OpenSSL 构建源码 |
| `rusqlite` | `0.44.0` | MIT | SQLite Rust 接口；当前启用 SQLCipher vendored build 特性 |
| `rustix` | `1.1.5` | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 安全 Unix 文件访问和 effective UID 读取 |
| `sha2` | `0.10.9` | MIT OR Apache-2.0 | 计算配对备份的 SHA-256 |
| `sqlcipher-src` | `4.21.0` / `4.22.0` 源包版本 | MIT AND BSD-3-Clause AND blessing AND WTFPL | SQLCipher vendored 源码；两个版本由当前锁文件的依赖图同时记录 |
| `uuid` | `1.23.3` | Apache-2.0 OR MIT | UUID 类型和 UUIDv4 配对/操作标识 |
| `zeroize` | `1.9.2` | MIT OR Apache-2.0 | 清除 `StorageKey` 的密钥字节 |

在正式发布前，必须从锁定依赖的发布包核对许可证和版权文件，并更新第三方
notices 与源码提供说明。当前 SQLCipher、Keychain、明文一次性迁移和加密
export 尚未完成；本节只记录已引入的构建依赖，不代表加密功能已经验收。

## 历史背景和维护要求

仓库初始阶段只包含独立工程骨架，曾记录 LatestNews 与 Rune 的上游许可边界，并明确不复制上游实现。当前许可证决定已经确认：Siftivra 原创代码按 `AGPL-3.0-only` 发布。

后续若引入派生代码、素材或其他受许可内容，应保留原始版权声明和许可证文本，更新来源记录，并检查它们与本项目分发方式的兼容性。新增依赖的许可证也应记录在发布前的第三方 notices 中。
