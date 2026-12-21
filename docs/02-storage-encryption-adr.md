# ADR：Storage 本地数据加密方案（提案）

状态：已批准方案，运行时部分实现。本文定义实现边界和验收条件；完整加密验收尚未完成，也不代表 S2 已通过。

当前运行时代码基线已推进到 `4532593`（`feat(desktop): add account session boundary`）。前置 `7d2498f` 已完成 persistence worker session generation fencing，前置 `fcb7538` 已更新原生最小尺寸和响应式断点；真实 `1280x860`/`960x640` 原生窗口启动尺寸已通过验收，但手工拖动缩放仍未执行。`6aabd16` 只覆盖显式 `SIFTIVRA_STORAGE_PATH` 的本地持久化状态机；`495335b` 让 history worker 在 reading worker `Ready` 后启动，避免同一 SQLCipher 数据库并发打开，并在 reading unlock 回归中断言 `Unlocking` 中间状态、为最终 `Unlocked` 断言保留 reading/history 错误诊断。前置 `82de646` 在 Rune 侧栏增加 `Local storage` 卡片，仅当 `persistence_provider.is_some()` 时显示；`SessionOnly` 默认隐藏，`Unlocked`/`Locked`/`Unavailable` 分别显示 `Lock local storage`/`Unlock local storage`，`Unlocking` 显示不可重复触发的 `Unlocking local storage…`，动作复用 `State::lock_persistence` / `State::unlock_persistence`。`4532593` 另有不连接网络的 `account_session.rs` 内部边界骨架，只提供有界 `AccountScope` 和内存 `LoginSessionManager`，不接入正式账户、KeyProvider、Keychain 或正式账户 UI。该功能不代表正式账户、正式账户 UI 或系统 Keychain 原生事件。

提案形成时的历史文档基线为 `3ab550b`，该提交只包含本提案；提案形成时的运行时代码基线为 `d203437`。当前文档状态以 `docs/development-plan.md` 和 `docs/s2-acceptance-record.md` 为准；前置运行时代码基线为 `05e8b2e`（`test(storage): cover encrypted export restore roundtrip`；前置 `ed0b1f1`、`1ce6cc9`、`d1809f9`）；当前已启用 SQLCipher encrypted Storage、32-byte StorageKey、macOS Keychain worker、显式 plaintext->encrypted migration、encrypted database-file export、整库 encrypted database-file restore 和 explicit key rotation；新增 restore schema v3 fail-closed、symlink restore source 拒绝、collision-safe profile/account KeyProvider identity 回归、no-replace hard-link 发布语义和 encrypted export/restore 端到端组合回归，并保留 legacy identity 读取回退。`Storage::export_snapshot`/`import_snapshot` 的 JSON 仅是受字段、大小和事务边界保护的内部 plaintext compatibility snapshot，不是用户安全导出、加密备份或跨设备恢复包。安全导出和恢复继续使用 SQLCipher database-file export/restore。encrypted JSON envelope 是未来需要单独 ADR、格式冻结和验收的能力，当前未批准且不属于 S2 的安全导出要求；正式应用 account/登录 Keychain 生命周期、内核崩溃、跨版本迁移和跨设备 recovery 仍未完成。

## 术语和命名规则

| 术语 | 英文标识 | 职责 | 不包含的职责 |
| --- | --- | --- | --- |
| 密钥提供者 | `KeyProvider` | 获取、创建、轮换和删除应用密钥，并返回不透明的 `key_id` | 不保存文章内容，不决定 profile 或 account 权限 |
| 密钥标识 | `key_id` | 标识某个密钥版本，供解密和轮换选择 | 不是密钥本身，不是用户密码 |
| 密钥链 | Keychain | macOS 等平台提供的受保护密钥存储 | 不自动定义应用的导出、恢复和删除语义 |
| 口令密钥派生 | KDF | 从用户口令和随机 salt 派生加密密钥 | 不保存用户口令，不替代认证标签 |
| 密文信封 | ciphertext envelope | 保存格式版本、算法、nonce、密文、认证标签及必要参数 | 不包含明文 fallback，不绕过 `Storage` 校验 |
| 关联数据 | associated data | 绑定 schema、profile、account、scope、格式版本等不可加密但必须校验的身份 | 不把查询内容当作密钥 |
| 加密状态 | encryption state | 表示未配置、已解锁、已锁定、密钥不可用或迁移中 | 不表示用户已经完成账号认证 |

后文使用 `profile`、`account_scope`、`node_scope` 和 `api_scope` 表示现有 Storage 身份字段。`key_id`、密钥材料和口令永远不写入日志、普通导出或仓库。

## 背景和约束

- `d203437` 只提供显式 scope 的 History snapshot 过期删除。它不提供自动 TTL、加密或完整恢复。
- 当前 export v1/v2 是内部 plaintext compatibility snapshot，不是用户安全导出。v1 缺少 `history_search_snapshots` 时可以兼容；显式字段、`null` 和未知版本有 fail-closed 回归。安全导出使用 SQLCipher database-file export/restore。
- 当前 SQLite payload、History payload 和 Reading state 由 BLOB/JSON bytes 保存。`SIFTIVRA_STORAGE_PATH` 只是数据库路径，不能作为密钥来源。
- 默认启动保持离线和 session-only。IO 在后台 worker 执行。加密实现必须保留有界队列、取消、原子写入和错误可见性。
- 项目优先 macOS，但后续计划包含 Windows、Linux、移动端和 Web。平台差异必须通过 `KeyProvider` 接口隔离。
- 不复制第三方实现、密钥、测试或素材。加密依赖、许可证、平台安全存储和发布签名需要独立审核。

## 目标和排除项

目标：

1. 保护本地敏感数据和 SQLCipher database-file 导出，检测篡改、截断、错误密钥和错误版本。
2. 保持 profile/account/scope 隔离，绑定密钥和 associated data。
3. 在密钥不可用、认证失败、迁移失败或恢复失败时保留旧数据，返回结构化错误，不静默降级。
4. 支持可审计的首次创建、解锁、锁定、重启、轮换、备份、恢复和删除流程。

排除项：

- 本 ADR 不决定第三方服务端加密，不改变 LatestNews 接口。
- 本 ADR 不把本地缓存称为安全存档，不承诺防止已解锁进程或宿主操作系统读取内存。
- 本 ADR 不自动选择默认密钥、硬编码密钥、环境变量密钥或由查询/account 字段派生的密钥。

## 方案 A：macOS Keychain 加可移植 `KeyProvider`

### 结构

- 首个平台实现使用 macOS Keychain 保存应用生成的随机数据密钥和 `key_id` 映射。
- Storage 只依赖抽象接口，例如 `get_or_create(profile, account_scope) -> KeyHandle`、`unlock`、`rotate` 和 `delete`。SQLite、export 和 desktop worker 不直接调用 Keychain API。
- 未来平台通过独立 adapter 接入 Windows Credential Manager、Linux Secret Service、iOS Keychain 等。没有适配器的平台保持“加密不可用”状态，不自动保存明文密钥。
- Keychain 项目名称、访问组、可用性、锁定行为和删除行为必须在平台 ADR 中固定。`profile` 和 `account_scope` 不能共享不透明密钥，除非用户明确选择共享策略。

### 生命周期

- 首次启用：后台 worker 请求 `KeyProvider` 创建密钥，写入密钥版本和加密状态；数据库迁移在加密成功且可读回后才替换旧状态。
- 解锁：应用启动或用户显式解锁时获取密钥。未解锁时不读取密文，不把密钥传给 UI 文本状态。
- 锁定：清除 worker 可访问的临时 key handle，停止依赖解锁状态的读写；旧数据库保持不变。
- 重启：重新通过 Keychain 获取密钥，不从数据库、环境变量或 export 读取密钥材料。
- 轮换：创建新 key 版本，按有界批次重新加密，所有批次成功并校验后原子切换；失败时保留旧 key 和旧数据。
- 删除：先显式删除数据库和导出副本，再删除 Keychain key；顺序和失败恢复必须记录为操作结果。删除密钥后不保证数据可恢复。

### 优点和限制

优点：macOS 用户无需把口令写入应用；密钥由操作系统保护；适合 macOS-first 交付和系统锁定生命周期。

限制：跨设备恢复需要导入密钥或重新建立恢复流程；无 Keychain 的平台不能复用实现；CI 不能只用内存 mock 声称真实 Keychain 通过。

## 方案 B：用户口令加 KDF

### 结构

- 用户口令只在解锁操作的短时内存中存在，不写入 SQLite、Keychain、日志或 export。
- 使用经过批准的 KDF（候选为 Argon2id；精确版本、内存、迭代和并行参数必须固定）从随机 salt 派生 key-encryption key。
- 通过该 key 解封应用生成的数据密钥。KDF 参数、salt、key version 和算法标识写入密文信封的公开部分，不写入口令。
- 多 profile/account 使用不同的 key record 或不同的 associated data。不能用查询文本、用户名或 `account_scope` 直接作密钥。

### 生命周期

- 首次创建：随机生成 salt 和数据密钥，验证派生 key 可以解封并读回测试数据，再原子写入元数据。
- 解锁：执行有界 KDF，成功后仅在 worker 生命周期内保留 key handle；失败返回 `WrongKey` 或 `AuthenticationFailed`，不修改数据库。
- 锁定/重启：清除内存 key handle；重启必须重新输入口令。不能自动从环境变量恢复。
- 口令变更：用旧口令解封数据密钥，用新口令重新封装；旧口令失败时不改变任何数据。
- 丢失口令：没有恢复密钥时数据不可恢复。这个后果必须在启用前明确展示并进入验收记录。

### 优点和限制

优点：不依赖平台 Keychain，跨平台恢复规则更统一；加密导出可以携带 KDF 参数和密文数据。

限制：需要设计密码输入、暴力尝试限制、口令变更和恢复体验；KDF 参数不当会形成安全或性能风险；用户忘记口令时没有安全回退。

## 已批准方向与实施前提

推荐先采用方案 A：macOS Keychain 作为首个平台密钥来源，公共 `KeyProvider` 作为跨平台边界。方案 B 可以作为没有平台密钥存储时的后续 adapter，但不能在未评审 KDF 和口令生命周期前加入运行时。

以下决策已批准，运行时已部分实现：

1. 首个平台使用 macOS Keychain；公共 `KeyProvider` 保留跨平台边界。没有受支持密钥提供者的平台进入 `encryption unavailable` 状态，不回退到明文写入。
2. 数据保护边界为整库加密。实现必须覆盖 SQLite 数据库及 SQLCipher database-file 导出的敏感数据，不能只保护 payload 而留下未说明的敏感元数据。内部 plaintext compatibility snapshot 不属于安全导出边界。
3. 明文 v1/v2 只允许用户显式执行一次性迁移。迁移必须在临时目标中完成有界重加密、解密回读和完整校验，再通过同目录 no-replace link 发布；不得静默迁移、静默明文回退或在加密模式下默认接受明文导入。发布成功后临时链接清理为 best-effort，不能把清理失败报告为发布失败。
4. 首期不承诺跨设备恢复。Keychain 不可用、密钥丢失、锁定或恢复失败时保持旧数据不变，返回结构化错误；恢复包和跨设备恢复需要另行设计和验收。
5. 锁定、Keychain 不可用、删除和轮换失败必须清除 worker 可访问的临时密钥句柄，停止依赖解锁的读写，并保留旧密钥和旧数据，直到新状态完成校验。

实现前必须冻结整库密文格式、KeyProvider 接口、密钥生命周期、明文迁移和失败回滚语义，并完成确定性测试和真实 macOS Keychain 验收。当前已实现 SQLCipher encrypted Storage、Keychain worker、explicit plaintext migration、encrypted database-file export、`Storage::restore_encrypted_from` 整库恢复和 explicit key rotation；真实隔离磁盘满、写入中断和受控崩溃重开已通过，整库导出与 restore 已有回归。未来 encrypted JSON envelope 不是当前安全导出路径，尚未批准实现，也不作为本阶段的完成条件。正式应用 account/登录 Keychain 生命周期、内核崩溃、跨版本迁移和跨设备 recovery 尚未完成。未满足这些条件前，不得声称 encryption 已完成。

## 未来能力：密文信封（当前不适用）

仓库没有可追溯的旧版 encrypted JSON 协议、样本或发布文件。本节只记录未来独立能力的设计检查项，不定义当前协议，不改变现有 JSON snapshot 版本，也不构成 S2 实现要求。只有在需要便携式加密备份时，才应另立 ADR，冻结格式、密钥包装、associated data、KDF、版本迁移和失败回滚后再实现。

未来实现前应冻结独立格式版本。建议字段如下：

| 字段 | 作用 | 约束 |
| --- | --- | --- |
| `envelope_version` | 密文格式版本 | 未知主版本 fail-closed |
| `key_id` | 不透明密钥版本标识 | 不含密钥材料，不跨 profile 复用 |
| `algorithm` | 固定 AEAD 套件标识 | 不接受调用方任意算法字符串 |
| `nonce` | 每次加密的随机 nonce | 长度和唯一性必须测试 |
| `ciphertext` | 加密后的 payload 或数据密钥 | 有界，不能直接当明文 bytes |
| `authentication_tag` | 完整性标签（如算法不内置） | 缺失或不匹配返回认证错误 |
| `kdf` | KDF 名称、版本、salt、参数 | 只允许审核过的参数范围 |
| `associated_data` | schema、export 版本、profile/account/scope、数据类型 | 解密前必须逐字段比较 |
| `created_at_ms`、`rotated_at_ms` | 审计和轮换识别 | 不作为密钥，不信任为权限判断 |

`ciphertext`、nonce、tag、salt 和 KDF 参数都必须有长度上限。明文 JSON v1/v2 不应伪装成密文 envelope。未知字段、未知版本、错误 profile、错误 associated data、错误 tag 和截断输入必须 fail-closed。

## 明文兼容快照、加密文件导出和恢复

当前 JSON export v1/v2 仅供 Storage、迁移流程和内部测试使用，是 plaintext compatibility snapshot。它不能直接提供给用户作为安全备份，也不能作为跨设备恢复包。encrypted database-file export/restore 是当前唯一支持的安全导出路径；明文 JSON 不能直接声明为加密格式。未来如果确实需要便携式 encrypted JSON，必须先建立独立 ADR，并完成独立格式和生命周期验收。

1. 在加密未启用时，继续按现有 v1/v2 规则读取和验证明文 export。
2. 用户显式启用加密后，先创建密钥并在临时目标中完成有界 re-encrypt、解密回读和完整校验。
3. 只有目标校验成功后，才通过同目录 no-replace link 发布数据库或生成 SQLCipher database-file export。目标已发布后不再返回失败；临时链接清理为 best-effort。旧明文副本的保留、删除和失败恢复需要用户选择。
4. 用户可见的加密模式默认拒绝把内部 plaintext snapshot 当作安全导入；若批准一次性迁移，必须在 UI 明确显示并把失败结果保留在旧数据库。
5. 任何 export/import 失败都不能删除旧数据、覆盖旧 key、留下未保护的临时密文或把认证错误降级成空结果。

`4058cd7` 增加 `Storage::restore_encrypted_from` 的整库 SQLCipher 文件恢复。调用方必须提供已关闭且 quiescent 的源文件；源文件只通过 `fs::copy` 读取，不打开或修改源文件。目标已存在时立即返回 `DestinationExists`。恢复先在目标所在目录创建临时文件，复制整个 SQLCipher 文件后用提供的 key 打开并导出 snapshot，关闭后重开并再次比较 snapshot；两次校验成功后才执行同目录内的原子 `rename`。源文件存在 `-wal`、`-shm` 或 `-journal` sidecar 时返回 `RestoreSourceNotQuiescent`。任一步失败都会清理临时主文件及 SQLite sidecar，保持源文件和目标路径不变。`encrypted_restore_reopens_and_preserves_source_bytes`、`encrypted_restore_rejects_wrong_key_without_mutation_or_temp_files`、`encrypted_restore_rejects_existing_destination_without_mutation` 和 `encrypted_restore_rejects_non_quiescent_source_without_destination`（返回 `RestoreSourceNotQuiescent`）四个回归覆盖整库恢复、key/snapshot 校验、关闭重开和失败清理；当前 `siftivra-storage` tests 达到 56/56。该回归证明 SQLCipher 整库导出与恢复的确定性边界；内部 plaintext snapshot 不是安全导出，未来 encrypted JSON envelope 需独立 ADR。跨版本迁移、跨设备 recovery 或正式应用生命周期验收仍未完成。

`8bf8453` 新增实际 SQLCipher fixture 的 schema 迁移回归。`encrypted_schema_v1_migrates_to_v2_and_reopens_with_data` 先使用 SQLCipher key 创建 schema version=1 fixture，并写入 cache 与 reading 行；`Storage::open_encrypted` 迁移到 `SCHEMA_VERSION=2` 后，首次读取和关闭重开后的读取均保留 `encrypted-v1-cache` 与 `ReadingStatus::Saved`。`encrypted_unsupported_schema_preserves_file_bytes` 创建 schema version=3 的 SQLCipher fixture；打开返回 `UnsupportedSchemaVersion { version: 3 }`，打开前后的数据库主文件字节完全相同。两项回归在该提交时共属于 53/53 个 `siftivra-storage` tests，不把 unsupported v3 当作可迁移版本。

`6e1b880` 新增 `encrypted_restore_migrates_schema_v1_and_reopens_with_data`。测试先使用 SQLCipher key 创建 schema version=1 的加密 fixture，再通过 `Storage::restore_encrypted_from` 恢复到目标文件；恢复过程迁移到 `SCHEMA_VERSION=2`，目标首次读取和关闭重开后的读取均保留 `encrypted-v1-cache` 与 `ReadingStatus::Saved`。恢复前后源文件字节完全相同，目标主文件不以明文 SQLite 头 `SQLite format 3\0` 开头。该回归使当前 `siftivra-storage` tests 达到 54/54；不等同未来独立 encrypted JSON envelope、完整跨版本迁移、跨设备 recovery 或正式应用生命周期验收。

`60a534d` 新增 `encrypted_restore_rejects_unsupported_schema_without_mutation`，验证 schema v3 在 restore 阶段返回 `UnsupportedSchemaVersion`，源文件字节不变、目标不存在且无临时文件残留。`d1cbe98` 拒绝 symlink restore source，避免绕过 sidecar 检查；`b262327` 使用 collision-safe profile/account identity，并在读取时回退 legacy identity。

当前工作树的发布边界：通过 close/reopen 和 snapshot 校验后，恢复、明文迁移和 encrypted database-file export 都使用同目录 no-replace hard link 发布。目标在预检查后出现时，hard link 返回 `AlreadyExists`，已有目标保持不变；hard link 成功后目标已经发布，临时链接清理只执行 best-effort，清理失败不再返回失败。该边界不改变历史提交的验收记录，也不代表完整跨版本迁移或跨设备 recovery 已完成。

`1ce6cc9` 使 `Storage::rotate_encryption_key` 只把 SQLCipher `CORRUPT`/`NOTADB` 映射为 `EncryptedDatabaseRejected`；`DiskFull`、`Busy` 和 I/O 错误保持为可操作的 SQLite 错误。该切片不声称完成 rekey 后关闭重开和 KeyProvider 原子切换全流程。

`ed0b1f1` 增加 Unix-only 进程 SIGKILL recovery 回归：子进程在未提交事务内写入 marker，父进程通过 `Child::kill` 取得 signal 9，重开临时数据库后 baseline 保留且 partial rows 未发布。该证据覆盖进程 SIGKILL，不等同 kernel panic、断电、真实内核崩溃或完整主机故障恢复。

## 端到端 encrypted export/restore 组合回归

`05e8b2e` 使用隔离临时数据库先写入 cache/reading，再通过 `Storage::export_encrypted_to` 生成 SQLCipher backup，并使用 `Storage::restore_encrypted_from` 恢复到新目标。回归验证源文件和备份文件字节不变、备份没有明文 SQLite 头、目标 snapshot 与关闭重开后的 snapshot 一致，以及源目录和目标目录的 migration temp 文件清理。该确定性组合证据不等同 kernel panic、断电、跨设备 recovery 或完整主机故障恢复。

磁盘故障恢复使用不同的日志模式。加密 Storage 使用 SQLite `DELETE` rollback journal。真实 `ENOSPC` 可能在 SQLCipher WAL 中留下约 3.1 MiB 的部分 WAL，并导致原 key 关闭重开失败；`DELETE` journal 允许 SQLite 回滚失败事务并在释放空间后保留已提交数据。明文 Storage 继续使用 WAL，以保持既有读取行为。

## 真实隔离故障恢复证据（2026-12-21）

环境为 macOS `27.2.1 arm64`、Rust stable `1.100.1`、`aarch64-apple-darwin`。测试使用隔离的 16 MiB APFS image，原 32-byte key 仅在 harness 进程内使用。

- **写入中断**：写入 `10 MiB` filler 后约 `5.6 MiB` 可用空间。writer 在 `in_write:1` 状态写入 `14 MiB` payload；强制卸载卷导致 `SIGKILL (137)`。重新挂载并释放 filler 后，原 key 重开成功，baseline cache/reading 保留，interrupted row 不存在。
- **受控崩溃**：真实返回 `SQLITE_FULL`，marker 为 `error:0/DiskFull`，进程 abort 状态为 `134`。释放 filler 后原 key 重开成功，baseline 保留，失败 row 不存在。
- **边界和清理**：另一次无 filler 的 kill 在 `in_write:0` 后行已提交，只记录为提交边界，不算失败事务恢复证据。所有卷均执行 `diskutil eject /dev/disk6`；临时 image 和 harness 已删除，无残留进程或卷。

真实隔离磁盘满、写入中断和受控崩溃重开已通过，SQLCipher 整库导出与 `Storage::restore_encrypted_from` restore 已有回归。正式 `com.bruceblink.siftivra.storage` service 字符串的隔离 account 验收已通过；未来 encrypted JSON envelope 仍未批准，真实应用 account、当前登录 Keychain/用户会话锁定与应用重启生命周期、内核崩溃、跨版本迁移和跨设备 recovery 仍未完成，S2 仍未通过。

## 错误和日志边界

建议引入结构化错误类型：`KeyUnavailable`、`KeychainLocked`、`WrongKey`、`AuthenticationFailed`、`UnsupportedEnvelopeVersion`、`UnsupportedAlgorithm`、`InvalidKdfParameters`、`CorruptCiphertext`、`AssociatedDataMismatch`、`ReencryptionFailed` 和 `RecoveryUnavailable`。用户界面显示可操作的短消息；日志只记录非敏感错误类别、`profile`/`key_id` 的脱敏标识和操作状态，绝不记录口令、密钥、nonce 与明文 payload。

## 验收矩阵

### 确定性测试

- 固定算法和 KDF 参数的合法向量、随机 nonce 唯一性与长度边界。
- 错误 key、错误 `key_id`、错误 tag、错误 associated data、截断和未知 envelope 版本均拒绝。
- profile/account/scope 交叉读取均拒绝；旧密文不会被新 key 静默覆盖。
- 首次创建、解锁、锁定、重启、口令变更或 key rotation、删除和失败回滚。
- 明文 v1/v2 显式迁移、encrypted database-file export/import；内部 plaintext snapshot 不作为安全导出；重复导入、旧数据保留和关闭重开。未来 encrypted JSON envelope 只有在独立 ADR 批准后才进入新的验收矩阵。
- 临时文件、队列满、取消、SQLite 写失败和受控重开不留下未保护数据。

### 平台测试

- macOS：真实 Keychain 解锁、系统锁定/解锁、权限拒绝、Keychain 删除和应用重启。
- 无 Keychain 的 CI：只验证 `KeyProvider` 合约和测试 adapter，不把 mock 结果标为系统 Keychain 通过。
- Windows/Linux/移动/Web：每个平台独立选择 adapter 和生命周期，不假设 macOS 行为自动成立。
- 发布测试：依赖许可证、签名、日志脱敏、导出文件权限、升级/回滚和恢复说明分别验收。

已在 macOS `27.2.1 arm64`、Rust `1.100.1`（`aarch64-apple-darwin`）、`keyring` `3.6.3`（`apple-native`）上，直接引用 `apps/desktop/src/key_provider.rs` 的 `PlatformKeyProvider`，通过 `StorageKeyProvider::get_or_create(profile, account_scope)` 使用正式 service 常量 `com.bruceblink.siftivra.storage`、唯一临时 profile/account 和临时 Keychain 完成隔离验收。独立进程写 encrypted DB 与 reading state 返回 `write-ok`；另一独立进程关闭后 reopen/read 返回 `read-ok`；锁定临时 Keychain 后返回 `locked-rejected`；解锁后返回 `read-ok`；删除后返回 `delete-no-entry`。验收结束后恢复原 `login.keychain-db` 搜索列表和默认设置，临时 Keychain、harness、凭据和 `/tmp` 均无残留。该复验没有使用真实应用 account，也没有锁定当前登录 Keychain 或用户会话；真实账户和登录会话仍未测试。

在当前运行时代码基线 `b262327` 的 desktop Cargo 测试上下文中，进一步使用临时隔离 Keychain、正式 service `com.bruceblink.siftivra.storage` 和两个 profile/account 复验实际 provider。新 provider 对同一 identity 的密钥逐字节复用；不同 identity 的密钥不同；锁定临时 Keychain 后返回 `SecureStore`，解锁后读取恢复。测试结束后恢复原 `login.keychain-db` 搜索列表和默认设置，临时 Keychain、测试 harness、临时测试模块和 `main.rs` 声明均已移除，未发现 `/tmp` 残留。真实应用 account/login session 仍未测试。

## 当前结论

`27b221c` 的 `StorageKeyProvider::clear_cached_key()` 只清除进程内缓存并保留 secure-store backing secret；`0992ad5` 让 reading/history `Handle` 提供有序 Stop，`7d2498f` 进一步加入 session generation、rollover/quiesce、旧事件丢弃和 terminated 处理。`6aabd16` 在显式 `SIFTIVRA_STORAGE_PATH` 下加入 `PersistenceState`：默认无环境变量保持 `SessionOnly`；reading worker 先启动，收到 `Ready` 后再启动 history worker，避免同一 SQLCipher 数据库并发打开；双 `Ready` 后进入 `Unlocked`；unlock 回归先断言 `Unlocking`，最终状态断言附带 reading/history 错误诊断；`State` 只保存 path/provider/Notify `Arc`，不保存 key bytes；lock 停止新写入、rollover/quiesce、清理 key cache 并进入 `Locked`；unlock 复用同一 provider/backing，以新 generation 启动双 worker，双 `Ready` 后进入 `Unlocked`；失败进入 `Unavailable`，旧数据库不变，`Locked`/`Unavailable` 拒绝 reading/history Storage 写入。`82de646` 在 Rune 侧栏增加 `Local storage` 卡片，仅当 `persistence_provider.is_some()` 时显示；`SessionOnly` 隐藏，`Unlocked`/`Locked`/`Unavailable` 分别显示 `Lock local storage`/`Unlock local storage`，`Unlocking` 显示不可重复触发的状态文本，动作复用 `State::lock_persistence` / `State::unlock_persistence`。`4532593` 的 `account_session.rs` 只提供不连接网络的 `AccountScope`、`LoginSessionManager` 和 generation fencing 回归，不改变 `State` 的 `default/local` identity，不接入 KeyProvider、Keychain 或正式账户 UI。当前 desktop tests 为 96/96，storage tests 为 61/61。该切片不实现正式 account/login、账户切换、正式账户 UI 或系统 Keychain 原生锁定/解锁事件；手工拖动缩放仍未完成，Feed/ReadingList/Hidden 的 AX 交互和合成外链已通过真实窗口复验。下一步是正式 account/login 生命周期、macOS 原生锁定/解锁和完整恢复验收；内核崩溃、跨版本迁移和跨设备 recovery 仍未完成。

本文是已批准、运行时部分实现的设计方案。提案形成时的运行时代码基线 `d203437` 没有运行时加密实现；历史文档基线 `3ab550b` 只记录本提案。前置参考运行时代码基线 `05e8b2e` 已实现 SQLCipher encrypted Storage、Keychain worker、显式明文迁移、encrypted database-file export、`Storage::restore_encrypted_from` 整库恢复、explicit key rotation、restore schema v3 fail-closed、symlink restore source 拒绝、collision-safe profile/account KeyProvider identity、no-replace hard-link 发布语义、rekey 错误分类、进程 SIGKILL recovery 和 encrypted export/restore 端到端组合回归。当前 61/61 个 `siftivra-storage` tests 通过。内部 plaintext compatibility snapshot 不属于安全导出，未来 encrypted JSON envelope 未批准；真实应用 account、当前登录 Keychain/用户会话锁定与应用重启生命周期、内核崩溃、跨版本迁移和跨设备 recovery 尚未完成，S2 仍未通过。
