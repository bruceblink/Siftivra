# S2 History 查询条件验收记录

## 候选与范围

- 代码提交 `15e90c5442fb4927dead450f4c3fdeb6d0dba14c`。在隔离暂存候选上验证，环境为 macOS 27.2.1 ARM64、Rust `1.100.1`。
- History 支持输入查询词、可选来源、起始时间和 1–100 条结果上限。用户点击 Search 后才请求服务。
- 请求、响应校验和缓存使用同一组条件。非法输入保留旧结果并显示错误。条件或服务变化后，迟到结果不能覆盖当前范围。合法空结果替换旧结果。
- 测试使用本机回环 HTTP 服务和合成数据。未访问真实来源。

## 软件与窗口结果

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 完整测试 | PASS，352/352 |
| History 定向测试 | PASS，8/8 |
| SQLite 查询范围隔离 | PASS，1/1 |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked history_tests::search_ -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked persisted_history_filters_have_separate_cache_scopes -- --test-threads=1
```

测试覆盖 31 条和 100 条结果的本地 HTTP 读取与缓存回读，来源、时间、上限和服务地址的缓存隔离，以及输入变化后的旧响应拒绝。Rune 测试覆盖 1200×820 和 960×640 的表单布局与输入焦点。

真实 macOS 窗口连接本地测试服务。输入 `rust`、`history-source`、`2025-01-01T00:00:00Z` 和 `31` 后，请求参数为 `q=rust&limit=31&source=history-source&since=1735689600000`。合法空结果和 LIKE 模式正常显示。窗口测试二进制 SHA-256 为 `db49a918fb19b25a79256f272de9a9ac1ee2398e7b5d9b65e61064df09fdd731`。

## 后续候选的历史读取会话

本节基于 Siftivra `7eb84e92dbd0a6a094dcf80912d1d9e694e6213d`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。范围为历史读取会话和后台读取任务，使用本地合成数据。桌面目录与批准的 `c789316` 一致，两份锁文件保持原样。

历史会话使用已有的读取任务，由独立的 `ReadOwner` 管理。应用最多使用两个读取任务所有者。会话按服务地址、节点、账户和配置隔离。请求 ID、取消状态和截止时间共同限制结果写回。搜索按归一化后的查询词、来源、时间和数量匹配。相同查询失败时保留已有结果并标记陈旧。其他查询失败时不显示旧结果。合法空结果清空旧列表，搜索模式保留 FTS 或 LIKE。

事件入口只接受搜索结果中已验证的登记事件 ID。每页限 30 条。会话保留原始行数和游标，丢弃无效行后仍可继续分页。重复文章键只显示一次。事件别名或登记时间变化时，保留已有页面并要求重新加载第一页。重新加载成功后才能继续分页。每次操作只读取一页，单个事件最多保留 100 页。文章使用规范 URL 生成本地阅读身份。

已有核心分页测试 7/7 通过。桌面视觉测试 53/53 和 UI 令牌检查通过。固定 LatestNews 对照在禁止网络的环境中运行，20/20 个向量符合上游预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效。

本地 HTTP 测试 5/5 通过。测试覆盖查询回显、搜索模式、空结果、503、旧结果保留、事件游标重试、身份变更后重新加载、服务切换和迟到响应。测试还覆盖非法输入、较早日期、服务要求的等待时间和读取超时。测试只连接本地模拟服务。

工作区 620 项、桌面 498 项测试通过。固定来源 Rust 对照单独运行 1/1 通过。工作区和桌面的格式、严格 Clippy、构建及差异检查通过。桌面目录与 `c789316` 一致。

```sh
cargo test --locked --offline -p siftivra-core archive::tests -- --nocapture
cargo test --locked --offline -p siftivra-api --test history_session_native -- --nocapture
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --quiet
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --exit-code c78931632f6d710d731b67bce1cc636b288240c1 -- apps/desktop
git diff --check
```

固定来源对照在禁止网络的 macOS 沙箱中运行。`latestnews_checkout` 指向固定版本的本机 LatestNews 目录。

```sh
parity_fixture=$(mktemp /tmp/siftivra-history-parity.XXXXXX)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v node)" scripts/check_source_batch_parity.mjs "$latestnews_checkout" --selection-fixtures "$parity_fixture"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$parity_fixture" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v cargo)" test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
rm "$parity_fixture"
```

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-api/src/vnext_feed/history.rs` | `0822d65ec146c532d1ac01e160e058e3bcd75ede5cd4eb645b6b1103748e2436` |
| `crates/siftivra-api/src/vnext_feed/history/event.rs` | `1acf14bc13390dc4652e286096244ed745547cde2dafea085c13d017e27b8fbf` |
| `crates/siftivra-api/src/vnext_feed/history_wire.rs` | `08732a27705e3b544563a20ca8dce4b94562ab76c62474aa829145c90b74ad84` |
| `crates/siftivra-api/src/vnext_feed/worker.rs` | `af6e229a32f3eaa241b405f6f2e4873b6aeb1459a990ad3604b0737c8893cc9b` |
| `crates/siftivra-api/src/vnext_feed/worker/operation.rs` | `6230e217fae401f6c75dbec118a9adc1c89d54259027f059ff5e08356ae563c1` |
| `crates/siftivra-api/src/vnext_feed/worker/history.rs` | `794dcb5e686f35dd97c7a21e0e58b49c81175a1b876d8351ca766ab909fd1997` |
| `crates/siftivra-api/src/vnext_feed/session.rs` | `2dacb895646cc055ae8c2d58afc6d0656773cbbe14fb1aa5d73702d165dd42df` |
| `crates/siftivra-api/tests/history_session_native.rs` | `dac97fe4f51945d60cff6b1416e6de0694c4482b8170138f368c3e3e698b6c44` |
| `crates/siftivra-api/tests/history_session_native/server.rs` | `ac07e5eb4214f0a22e6505cd65f210a85e840ba252d217b1a69dc8560e924d03` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |
| `apps/desktop/Cargo.lock` | `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e` |

正式窗口接入、原生交互、历史结果持久化和自动连续加载空页仍待验收。完整 LP-T03 和 S2 尚未通过。

## 后续候选的事件空页连续读取

本节基于 Siftivra `316e36b0a3e5f6d94ee36aff686e08310fb71a01`。验证环境为 macOS 27.2.1 ARM64、Rust 1.100.1。范围为历史事件读取会话和已有读取任务，使用本地合成数据。桌面目录与批准的 `c789316` 一致，两份锁文件保持原样。

用户打开事件、继续分页或重新加载时，会话逐页接受经过验证的结果。页面未增加可见文章时，继续使用已接受的原始游标。无效行和重复文章不会产生新的可见文章。读到新文章或到达末页时停止。单次操作最多连续接受 5 个空页。到达上限且还有游标时，状态为 `Continue`，用户可再次操作。单个事件最多保留 100 页。

同一次操作的请求共用读取任务的截止时间。失败、取消、超时或切换范围后，未接受的页面不能推进游标。重试从最后接受的游标继续。事件成员可能在分页期间变化，结果不保证固定快照。重新加载失败时保留已有页面和身份变化提示。

桌面视觉测试 53/53 和 UI 令牌检查通过。固定 LatestNews 来源对照在禁止网络的环境中运行，20/20 个向量符合上游预期，Siftivra 19/20 个结果一致。另一项按既有约定保留未知错误码。19 个来源选择场景中 11 个有效、8 个无效。

本地 HTTP 测试 10/10 通过。测试覆盖 5 个空页后停止、重复行、失败和取消后的原游标重试、切换范围后的迟到响应、共享截止时间，以及分页期间事件成员变化。读取任务定向测试 19/19 通过，API 严格 Clippy 通过。

```sh
cargo test --locked --offline -p siftivra-api --test history_session_native -- --nocapture
cargo test --locked --offline -p siftivra-api --lib vnext_feed::worker -- --nocapture
cargo clippy --locked --offline -p siftivra-api --all-targets -- -D warnings
```

| 文件 | SHA-256 |
| --- | --- |
| `crates/siftivra-api/src/vnext_feed/history.rs` | `00bbf09d271b25c7e3e25e5c1fd07151ced9252cd6674a899e98f38f94bfcf26` |
| `crates/siftivra-api/src/vnext_feed/history/event.rs` | `ac6a07e3d50d1a48ba6c06dd0a677cb8b6f7351f8f7c0c8201b42991a9c95117` |
| `crates/siftivra-api/src/vnext_feed/worker.rs` | `52d798fdecf8209df0086b3d834e4551fe2581f6a1601d64167bf7dde6e7e497` |
| `crates/siftivra-api/src/vnext_feed/worker/admission.rs` | `ca8cccdb759134e2b3580dcffcbab61f3a8a2728136fcfd43a1d0e11af538ab0` |
| `crates/siftivra-api/src/vnext_feed/worker/history.rs` | `10b2cb16559e21a58d9273c6d6acf9d07b6f1a8d352ee98ada975d68a9c0c1e4` |
| `crates/siftivra-api/tests/history_session_native.rs` | `3409f256cdce8fceb01a7d910273d53537e07e7088aee4d37c125a16a2eb4666` |
| `crates/siftivra-api/tests/history_session_native/empty_pages.rs` | `f5900610308e9c8b68dae1a6006f8efa2a3435e22fa4c7553f211123bc7d6d8c` |
| `crates/siftivra-api/tests/history_session_native/server.rs` | `ac07e5eb4214f0a22e6505cd65f210a85e840ba252d217b1a69dc8560e924d03` |
| `Cargo.lock` | `f499ef9a202953ae7f79f397c805c1b48ef477abe9612d652948d518ae50669b` |
| `apps/desktop/Cargo.lock` | `9cc7633abf1eef62f9db97c2a9471d18a4ab578e568032c5b2662e26addd834e` |

工作区 625 项、桌面 498 项测试通过。固定来源 Rust 对照在禁止网络的环境中单独运行，1/1 通过。工作区和桌面的格式、严格 Clippy、构建及差异检查通过。桌面目录与 `c789316` 一致。修改文件的 UTF-8、LF 和 Rust 文件行数检查通过。

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo build --workspace --locked --offline
cargo test --workspace --locked --offline --quiet
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline --quiet
git diff --exit-code c78931632f6d710d731b67bce1cc636b288240c1 -- apps/desktop
git diff --check
```

```sh
parity_fixture=$(mktemp /tmp/siftivra-event-parity.XXXXXX)
/usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v node)" scripts/check_source_batch_parity.mjs "$latestnews_checkout" --selection-fixtures "$parity_fixture"
SIFTIVRA_PINNED_BATCH_SELECTOR_FIXTURES="$parity_fixture" /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)' "$(command -v cargo)" test --locked --offline -p siftivra-api --test pinned_batch_selector_oracle -- --ignored
rm "$parity_fixture"
```

正式窗口接入、原生交互、历史结果持久化及完整 LP-T03 和 S2 验收仍待完成。

## 历史候选的未完成范围

其他平台未验证。此记录仅证明本切片通过。LP-T03 和 S2 整体仍未完成验收。
