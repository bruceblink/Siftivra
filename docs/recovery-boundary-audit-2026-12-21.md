# 恢复边界审计记录

## 范围

本记录审查四类恢复要求：跨版本迁移、跨设备恢复、kernel panic/断电恢复和完整主机恢复。审查只使用仓库已有的实现、测试和文档。未制造 kernel panic、断电或系统级故障，也未访问生产数据。

## 环境与基线

- 仓库提交：`7c41cbf0b6aa8355e9357734e878ccb985f5b0e4`
- 平台：macOS arm64，`aarch64-apple-darwin`
- Rust：`1.100.1`
- storage 测试：`61/61` 通过

## 可追溯的版本边界

当前 storage 实现只声明并验证以下版本：

- SQLite schema：`MIN_SUPPORTED_SCHEMA_VERSION=1`，`SCHEMA_VERSION=2`。仓库提供 schema v1→v2 migration，并对更高或未知版本 fail-closed。
- Plaintext compatibility snapshot：`EXPORT_VERSION=2`，只兼容 legacy export `version=1`。v1 缺少 history 字段时可导入并重新导出 v2；v1 明确包含 history 字段或 `null` 时拒绝；v2 缺少 history 字段时拒绝。
- Encrypted database-file：使用固定长度 `StorageKey`，恢复前后执行 snapshot 校验和关闭重开校验。该路径属于可选兼容能力，不是当前桌面主线。

仓库没有可追溯的旧版发布数据库、旧版 encrypted JSON、跨设备密钥包装格式、账户身份协议或外部版本迁移样本。`StorageScope` 的 node/api/account/profile/query 字段只提供当前实例的隔离键，不能构成跨设备恢复协议。

## 已执行验证

在同一提交和工具链下运行：

```sh
cargo test -p siftivra-storage --locked -- --test-threads=1
```

结果：`61 passed; 0 failed`。覆盖的相关边界包括：

- schema v1 migration、关闭重开和 migration failure 保持数据库字节不变；
- legacy export v1 import、关闭重开和重新导出 v2；
- export/import replacement、`SQLITE_FULL` 回滚和未知 export version 拒绝；
- encrypted schema v1→v2 migration、encrypted export/restore、错误 key、unsupported schema 和关闭重开。

这些测试证明当前仓库声明的 v1→v2 本地边界。它们不证明未提供协议的外部旧版迁移或跨设备恢复。

## 结果与限制

| 边界 | 状态 | 结论 |
| --- | --- | --- |
| SQLite schema v1→v2 | **通过** | 有确定性 fixture、迁移、关闭重开和失败保护测试。 |
| export v1→v2 | **通过** | 仅是内部 plaintext compatibility snapshot，字段和事务边界已验证。 |
| 外部旧版/跨版本迁移 | **未执行** | 没有可追溯旧版格式、样本和迁移协议，不能安全推断兼容关系。 |
| 跨设备 recovery | **未执行** | 没有密钥包装、身份绑定、冲突处理和恢复协议；不把文件复制或本地 reopen 当作通过。 |
| kernel panic/断电 | **未执行** | 用户态测试不能替代内核或供电故障证据。 |
| 完整主机恢复 | **未执行** | 现有隔离镜像、SIGKILL 和 DiskFull 证据不覆盖主机、文件系统或硬件恢复。 |

## 需要的后续输入

若要实现外部跨版本或跨设备恢复，必须先批准独立 ADR，并提供：版本化文件格式、密钥包装和身份绑定规则、迁移/回滚语义、冲突处理、恢复后 scope 校验、测试样本和失败清理要求。没有这些输入时，不新增猜测性的迁移代码或导出格式。

S2 当前仍未通过。该结论由缺少外部恢复协议和未执行的系统级故障证据造成，不影响已经通过的本地 schema、export/import、DiskFull 和进程 SIGKILL 回归。
