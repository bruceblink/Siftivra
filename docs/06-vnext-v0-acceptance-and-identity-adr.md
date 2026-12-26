# V0 验收与领域身份 ADR

日期：2026-12-25。状态：V0 设计与独立契约验收通过；允许启动 V1 合成数据垂直切片。不代表正式运行时、存储迁移、生产服务、UI 或跨平台验收通过。

设计基线见 [Siftivra 产品定位、参考架构和开发路线](05-vnext-product-and-architecture.md)。本 ADR 适用于本轮实现。现有 [阅读状态 Outbox ADR](04-reading-state-durable-outbox-adr.md) 继续约束旧实现，不自动替代或修改其数据。

## 裁决

1. 产品围绕技术工作者和研究者的本地优先信息发现与阅读工作台。LatestNews 为既有只读服务契约；Rune 为目标原生界面。保持现有客户端、服务及数据路径。
2. URL V1 是独立身份域。使用标准 URL 解析器；仅 HTTP(S)，输入和规范化结果最多 4096 字节；拒绝空 authority、用户凭据、控制字符、空白和反斜线。采用解析器规范化的 scheme、host、默认端口等，不进行未经证明的来源别名、语义参数、片段或尾斜线折叠。
3. 身份存储为版本整数 1 和 32 字节 SHA-256 摘要；哈希输入为 ASCII 域分隔符 `siftivra:article:url:v1\0`（最后一个字节为 NUL），再接规范 URL 的 UTF-8 字节。同 digest 时仍比较规范 URL；不一致则拒绝。规范 URL 不能进入日志；摘要不等于加密。远端文章 ID 与来源观测仅用于服务引用，不是阅读状态主键。
4. 已读、收藏、稍后读、隐藏独立 Set/Unset；明确的操作 UUID、期望 revision 与 endpoint/node/account/profile/source namespace 隔离。合成 UUID scope 的编码不是生产鉴权契约；节点自报 ID 不代表身份认证。
5. 推荐独立用户库的一次 SQLite 事务，原子写入用户状态与操作回执。exact UUID/payload/revision/scope 重试返回原结果，不重新执行；冲突或陈旧版本拒绝。COMMIT 未知或确认丢失通过重新打开并核对同一操作解决。不为已验证的情况默认引入第二个持久化 Outbox。用户库不可用时不得宣称已持久保存；生产写任务、回执查询授权、保留与清理策略仍在 V2 验收范围。
6. 旧 key、数据库、配对 Outbox 及服务保持原状。不得自动读取、复制、迁移、重放或清理真实旧数据。缓存与用户库隔离。独立新 profile 的真实接入与迁移另行验收。

## 固定证据

- 设计 PR [#13](https://github.com/bruceblink/Siftivra/pull/13)，合并提交 `42b34cb40cf056d153c3adbce5f17362e417ee69`。
- 身份 PR [#14](https://github.com/bruceblink/Siftivra/pull/14)，候选 `a2fc432f7e874e2a0af7d021e1c33953c59598d7`，合并提交 `9d559907207f6f87898106969bb814e8d6ada54f`。固定候选 [Core](https://github.com/bruceblink/Siftivra/actions/runs/51710035683)、[UI baseline](https://github.com/bruceblink/Siftivra/actions/runs/51710035668)、[macOS](https://github.com/bruceblink/Siftivra/actions/runs/51710035660) 全部通过。
- 事务回执 PR [#15](https://github.com/bruceblink/Siftivra/pull/15)，候选 `aa35796b881c7137c53e421021482a204ab89a45`，合并提交 `a291b1505666cf4127e8551aa24381ee44b95a57`。[Core](https://github.com/bruceblink/Siftivra/actions/runs/51713924273) 全部步骤通过，包括两个独立 SQLite 实验。
- 以合并提交 `a291b1505666cf4127e8551aa24381ee44b95a57` 重新检出，在 Linux 上用固定 Rust 1.100.1 实际复跑：core 68/68、Python SQLite 4/4、独立 Rust SQLite 16/16。具体事务实验边界及先前 100 轮重复、200 次子进程终止证据见 [实验说明](../experiments/vnext-receipts/README.md)。不等同整个平台测试。
- #14 合并后 main 的 Core、macOS 成功；[UI baseline](https://github.com/bruceblink/Siftivra/actions/runs/51713009101) 首次 Runner 无执行步骤即取消，定向重跑另行核查。该未完成平台检查不构成 V0 独立领域证据，亦不能用于声称 V1 原生界面验收通过。

### V0 退出条件逐项映射

- 同 URL 异 ID：`url_identity_is_independent_of_upstream_id`；合成 Feed、History、Event ID 不同，身份相同。
- 同 ID 异 URL：`reused_upstream_id_cannot_transfer_state_between_distinct_urls`；Python 重开数据库验证旧状态未转给新 URL；V1 仍需验证实际 Feed adapter。
- 保守规范化及坏 URL：`potentially_semantic_variations_remain_distinct`、`invalid_and_oversize_urls_are_rejected`；固定摘要向量跨 Rust/Python 一致。输入 `https://EXAMPLE.test:443/release` 与 `https://example.test/release` 规范化为后一 URL。版本 1 摘要为 `8a773d527ab4c400634d48700695aa87f8ab4d03292e850463429244f7932845`。
- 状态独立、作用域隔离：`reading_decisions_are_independent_and_idempotent`、`all_five_scope_components_and_url_identity_are_isolated`、冲突 UUID 与 stale revision 测试；强制 digest 碰撞拒绝。
- 旧域隔离：Python 以与新 digest 拼写相同的旧 text key 构造旧数据库与旧 Outbox；写新库后两旧文件字节摘要不变。Rust 实验不初始化旧数据库或损坏缓存。本结论仅覆盖合成文件与设计命名空间，不能声称已验证真实数据迁移。
- 数据与授权边界：本 ADR 和设计冻结上述约束，实验只在新临时目录使用合成数据；没有真实服务、账号、用户数据、旧路径或生产写入。生产身份绑定和授权检查仍须实现后验证。

## V1 第一项独立切片

以 [产品继承矩阵](latestnews-product-parity.md)、[LatestNews 接口约定](latestnews-contract.md) 与 [LP-T01/02](acceptance-criteria.md) 为输入。在不连接真实服务、不启用新用户库、不替换旧 UI 的前提下，先验收合成 Feed fixture → typed DTO/adapter → application/domain。至少验证：

- 两个来源、同 URL 异 ID 合并且保留全部来源观测；同 ID 异 URL 保持不同文章；相同时间稳定排序。
- 显式来源、时间和请求 echo；有效空结果清空旧列表，503/partial/无效响应不伪装为空，旧可用快照按实际范围标记。
- 切换来源或刷新 generation 后拒绝迟到响应，保留有效选择及滚动锚点。
- 无真实 HTTP、持久写入或账号；与现有运行时隔离。实现测试先通过后再接入 Rune。进入 Rune 阶段前另行固定 Siftivra/RoamSend 的 Rune 与 rune-components 一致版本及实际构建证据；现有依赖 pin 不假定已经统一。
- 整体 V1 尚未验收：原生 Feed/详情、关闭窗口取消及无阻塞 IO、LP-T01/02 完整矩阵、低频显式只读联调须分别完成。

V2 顺序与原设计保持不变。事务实验是 V2 设计输入，不能用其替代真实新用户库、生命周期、加密、恢复和 UI 验收。

## V2 独立阅读库软件验收

Siftivra 的 `siftivra-user-store` 已通过独立阅读库软件验收。基线为 `4883f8b64e5dffd9c2009d0659369b00189ac7c7`。测试使用临时目录和合成数据。运行环境为 macOS 27.2.1 ARM64、Rust 1.100.1。

- 调用方指定新建或打开的独立目录。新建要求目录不存在，打开要求库文件具有预期标记和版本。Unix 下检查目录和文件权限，拒绝符号链接。旧库或其他文件的测试样本未被修改。
- 文章使用已批准的规范 URL 身份。库同时比较摘要对应的 URL。端点、节点、账号、配置和来源范围分别参与状态隔离。已读、收藏、稍后读和隐藏可独立设置和清除。
- 一次事务同时保存状态和操作回执。同一 UUID、范围、文章、操作内容和期望版本的重试返回原回执。操作内容冲突或期望版本过期时拒绝写入。提交结果未知时，调用方可重新打开库，使用原操作核对回执或重试。
- 专项测试 15/15 通过。测试覆盖 SQLite 写入锁、触发器引发的事务回滚、延迟外键引发的提交结果未知、子进程提交后在返回确认前退出，以及重开后的回执和重复提交。测试还覆盖范围隔离、URL 不一致、旧库拒绝和符号链接。

复跑命令如下。

```sh
cargo test --locked --offline -p siftivra-user-store --test reading_store -- --nocapture
cargo clippy --locked --offline -p siftivra-user-store --all-targets -- -D warnings
cargo fmt --all -- --check
```

上述命令均通过。`crates/siftivra-user-store/src/profile.rs` 的 SHA-256 为 `31026423100b1bad26d13eeb73cd81b6aea2f67b51abb4f4bdf90fd63eb8c503`，`src/transaction.rs` 为 `1f926c6147193cf2fa0fcad901ac05eb1a49f3fa4d6019524534c13f06be3a58`，`tests/reading_store.rs` 为 `732c036659bb9cbfeb02d432ed8bf47151b5e1ef4e134f43d11591611fea2f44`。

根工作区 641 项、桌面工作区 498 项测试通过。两个工作区的格式、严格 Clippy 和构建检查通过。桌面基线的 53 项视觉测试通过，桌面目录与提交 `c78931632f6d710d731b67bce1cc636b288240c1` 一致。固定来源选择测试 1/1 通过。

桌面尚未接入新库。阅读写入任务、回执保留和清理策略、原生窗口与替换验收仍待完成。旧库及配对 Outbox 继续按原方式运行，未自动读取或迁移真实数据。测试未覆盖磁盘写满、系统崩溃和断电。LP-T04 的完整恢复与退出条件及 S2 整体验收仍未通过。

## V2 阅读写入任务软件验收

阅读写入任务与 SQLite 页容量恢复的软件验收通过。本轮基于 `365a3d058fd8b092d0bbd2fa098691b283f6f3c4`。测试使用临时目录和合成阅读操作，环境为 macOS 27.2.1 ARM64、Rust 1.100.1。

- `ReadingWriter` 由应用持有。调用方明确选择创建或打开的独立目录。工作线程负责打开 SQLite，并报告就绪或启动失败。任务和每次接纳的操作各有独立 ID。
- 同时最多接纳一项操作。结果尚未取走时，后续操作也会被拒绝。调用方保留原操作 UUID 和内容，待通道空闲或重新打开后可按原操作重试。
- 关闭时停止接纳新操作。已接纳的操作继续执行到事务边界，并保留结果。非 UI 线程等待工作线程退出。等待超时会保留线程句柄，后续可继续回收。只有实际完成线程 join 才报告已回收，线程 panic 单独报告。
- SQLite 页容量测试通过设置 `max_page_count` 触发真实的 `SQLITE_FULL`。测试核对失败操作没有留下部分记录，先前的状态和回执仍在。恢复容量并重开后，原操作只提交一次，重复提交返回原回执。专项测试 1/1 通过，额外重复 10 次均通过。

写入任务生命周期测试 8/8 通过，覆盖启动失败、队列满、未取走的结果、关闭后已接纳操作完成、超时保留句柄、后续回收和线程异常。默认并行测试另重复 20 次，160 次测试执行均通过。合成线程异常用于验证异常回收结果。写入任务 `crates/siftivra-user-store/src/writer.rs` 的 SHA-256 为 `9bd81bd1f1a0d19e10aca3274e1efcd9e8002678e222627e3585863946a9433c`，`src/writer/tests.rs` 为 `2c9f1c9ea0b0be81d7a35d87870fceb04b1d3543cb4cda187c489e5b67a8bb5d`。

页容量测试文件 `crates/siftivra-user-store/src/transaction/full_tests.rs` 的 SHA-256 为 `51665b41d5d30bd6e9a6cc060dd225f73d87c5295cf59ccc92cf99a821244834`。复跑命令如下。

```sh
cargo test --locked --offline -p siftivra-user-store --lib writer::tests -- --nocapture
cargo test --locked --offline -p siftivra-user-store --lib transaction::full_tests::sqlite_full_rolls_back_and_same_operation_recovers_after_reopen -- --exact --nocapture
```

根工作区 650 项测试通过。`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 和 `cargo build --workspace --locked --offline` 均通过。固定来源选择测试 1/1 通过。LatestNews 固定源码的 20 个向量通过基线核验，Siftivra 结果中 19/20 与上游一致。未知错误码的差异已记录。

桌面目录树 `600cda3e21190b87bfe23f3e42514e1e25ec909f` 与批准的基线 `c78931632f6d710d731b67bce1cc636b288240c1` 一致。桌面严格 Clippy、构建及 498 项测试通过。53 项视觉测试和语义令牌检查通过。

本轮未接入桌面窗口。旧库和配对 Outbox 继续按原方式运行。回执保留和清理策略、窗口接入、完整原生验收和 S2 整体验收仍待完成。页容量测试未填满设备，未模拟系统崩溃或断电。

## V2 跨视图阅读身份软件验收

本轮基线为 `50ca6b3ebd108253eb4d9f8aec72b6497f147c25`。环境为 macOS 27.2.1 ARM64、Rust 1.100.1。使用本地 HTTP 测试服务、合成文章和独立临时 SQLite 目录。

- Feed 已提供验证后的规范 URL。`HistoryArticle::canonical_url()` 从公开的文章数据解析 URL，并核对其身份。历史搜索和已登记事件均可调用。数据与身份不一致时返回空值。服务文章 ID 和事件游标继续用于服务请求与分页。
- `FeedConnection::node_identity()`、`FeedConnection::scope()`、`FeedScope::account_scope()` 和 `FeedScope::profile()` 提供创建阅读范围所需的连接信息。宿主负责账户与来源范围的授权。节点自报身份不证明服务可信。
- 独立阅读库的版本 2 扩大节点名称的存储范围，支持节点发现允许的 Unicode 名称。版本 1 的已有范围继续可用。写入超出版本 1 范围的节点前，调用方须显式调用 `ReadingStore::upgrade()`。打开库时不执行升级。
- 本地 HTTP 测试服务的历史测试 12/12、阅读库测试 28/28 通过。历史测试包含 Feed、历史搜索和已登记事件之间的同 URL 读写、同一服务 ID 对应不同 URL、来源范围隔离、重开和原 UUID 重试。两个 Unicode 节点案例也通过。
- 独立库版本 1 升级测试 4/4 通过。测试使用版本 1 的数据库结构，核对升级后的状态和回执、最大范围写入、升级失败回滚及拒绝其他库。版本 2 的范围编码上限为 3316 字节。

测试依赖仅用于 API 的测试目标。根工作区 658 项测试通过，格式、严格 Clippy 和构建检查通过。固定来源选择测试 1/1 通过。桌面目录与批准的 `c78931632f6d710d731b67bce1cc636b288240c1` 基线一致，桌面构建、严格 Clippy 和 498 项测试通过。53 项视觉测试及语义令牌检查通过。

复跑命令如下。

```sh
cargo test --locked --offline -p siftivra-api --test history_session_native
cargo test --locked --offline -p siftivra-user-store
cargo test --locked --offline -p siftivra-user-store --lib profile::tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline
```

源码和测试的 SHA-256 分别为

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-api/tests/history_session_native/shared_reading.rs` | `246bafb28c7f64404d2c78a4ae492f1e5510989e5cdfd25a8354d6d1a8585a69` |
| `crates/siftivra-api/src/vnext_feed/history_wire.rs` | `d2f7b2fd72944f4a089f0a3bea76c0b4f7f679849134280833c15979fe1291e8` |
| `crates/siftivra-user-store/src/profile.rs` | `7db97754a87cb75e0fda7bc98045635e7aa380c451d9a3247d3fb893080a003f` |
| `crates/siftivra-user-store/src/profile/tests.rs` | `e1e13d72b5a8d80adc220027c0d06468f08a579ee445f912a0bcb30db77a9031` |

桌面正式接入及原生窗口验收仍待完成。测试未使用真实磁盘耗尽、系统崩溃或真实用户数据。

桌面接入前需统一 Siftivra 和 RoamSend 的 Rune 与已发布 Rune Components 固定版本，并验证两端构建。当前 Siftivra 桌面固定 Rune `32ca207562f0f043d00773373f914f389ac7dc34`，RoamSend 的 Rune 研究程序固定 `080b6271e3f0d3e15b2d7c0a718265217a6a8084`。当前 Rune Components 尚无发布版本。完整 S2 和原生验收仍待完成。
