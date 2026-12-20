# S1 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S1 macOS 远端真实 Feed
- 记录时间：2026-12-20
- 代码验证提交：`398950b`（`test: fence stale desktop remote results`）、`861f42e`（`feat: integrate virtual feed rows`）、`5eb6573`（`feat: add remote source discovery`）、`f984ad5`（`feat: add explicit desktop remote feed opt-in`）、`14c4b17`（`feat: add virtual feed window geometry`）、`9ffe60d`（`feat: add feed keyboard navigation and links`）、`2e7cfcb`（`feat: add opt-in desktop remote feed loader`）、`95b7bb9`（`build: refresh desktop native HTTP lock`）、`3d9bf8c`（`feat: add bounded native HTTP transport`）和 `ef1ac2c`（`chore: adopt AGPLv3 licensing`）
- 前一项代码提交：`861f42e`（`feat: integrate virtual feed rows`）
- 更早的 S1 代码提交：`5eb6573`（`feat: add remote source discovery`）、`f984ad5`（`feat: add explicit desktop remote feed opt-in`）、`14c4b17`（`feat: add virtual feed window geometry`）、`9ffe60d`（`feat: add feed keyboard navigation and links`）、`2e7cfcb`（`feat: add opt-in desktop remote feed loader`）、`5ab5e32`（`feat: add desktop source and title filters`）、`c3d73d3`（`refactor: use validated desktop decode boundary`）、`4ad22b7`（`feat: add validated API response decoding`）、`dc0ab4b`（`feat: render desktop fixture feed`）、`541c441`（`fix: align source batch contracts with LatestNews`）、`6fcd3ef`（`feat: add scoped feed reducer`）、`c0fdaf5`（`feat: add deterministic LatestNews fixture transport`）、`566ed7f`（`feat: validate LatestNews batch items`）、`ef251bd`（`feat: add LatestNews discovery contracts`）
- 分支：`main`。当前 `HEAD` 和 `origin/main` 均为 `398950b`，上述新提交已推送。
- GitHub Rune macOS workflow：已有记录的运行 [`50582128303`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303)，macOS job [`156077397068`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303/job/156077397068)，head SHA 为 `5ab5e32`，结果为成功；本次新增提交未记录新的 workflow 运行。
- 根工作区工具链：Rust `1.100.1`，Cargo `1.100.1`，host `aarch64-apple-darwin`

本记录覆盖 S1 的确定性 fixture transport、bounded native `UreqTransport`、Feed reducer、LatestNews 来源和批量契约、响应解码、Feed 输入边界与 URL 规范化，以及 `apps/desktop` 的离线 fixture Feed、远端来源发现、键盘选择、安全外链、虚拟行和旧响应 fencing。desktop 代码已拆分为 `main.rs`、`feed.rs`、`state.rs`、`ui.rs` 和 `tests.rs`；最终行数分别为 `33`、`399`、`328`、`316`、`592`，均小于 600 行。远端来源发现使用 GET `/api/v1/sources` 和 `decode_sources`，Feed 请求使用 `UreqTransport`、`decode_batch` 和 reducer；默认启动路径仍使用本地 fixture，不会自动连接真实服务。S1 的离线、真实服务、原生窗口、键盘/外链、virtual rows 和 fencing 证据已记录在下文，S1 阶段已通过验收。

## 已完成切片

| 提交 | 范围 | 结果 |
| --- | --- | --- |
| `ef251bd` | 新增 `siftivra-contract` crate。加入 `NodeResponse`、`SourcesResponse`、来源元数据 DTO 和显式验证器。覆盖 camelCase 字段、节点身份、来源 ID、来源名称、来源间隔、HTTP(S) URL、重复来源 ID 和合法空目录。 | 已提交并推送。 |
| `566ed7f` | 增加 `BatchResponse`、`BatchData`、`BatchMeta` 和 `ArticleItem`。覆盖 `publishedAt`、`sourceId` 解码，条目 ID、标题、HTTP(S) URL、发布时间、来源 ID、`limit` 和 100 条上限验证。 | 已提交并推送。 |
| `c0fdaf5` | 新增 `siftivra-api` crate 和无网络运行时依赖的 `FixtureTransport`。支持 node、sources、items、batch 的确定性路由，保留 `RequestId`，在交付前检查 HTTP URL、请求 ID、响应体大小，并记录取消和 fencing 状态。 | 已提交并推送。5 个 API fixture transport 测试通过。 |
| `6fcd3ef` | 新增按 `Scope` 隔离的 Feed reducer。对 HTTP(S) URL 做规范化，按规范 URL 去重并合并来源 ID，保持稳定排序；合法空结果可替换快照，partial/failure 和全为非法行的结果保留旧快照。 | 已提交并推送。7 个 Feed reducer 测试通过。 |
| `541c441` | 将来源批量响应契约对齐 LatestNews。新增来源状态、来源响应、来源条目响应、批量筛选和批量响应 DTO，支持字符串或数字形式的条目 ID 和时间，并更新契约验证。 | 已提交并推送。 |
| `dc0ab4b` | 在 `apps/desktop` 接入 `FixtureTransport`、`SourceBatchResponse` 和 Feed reducer，渲染离线 fixture 的标题、来源、更新时间和刷新状态；失败结果保留旧条目。 | 已提交并推送。3 个桌面单元测试通过。 |
| `4ad22b7` | 增加 `decode_node`、`decode_sources`、`decode_source_items` 和 `decode_batch`。在响应进入应用层前统一检查 HTTP 状态、空响应、25 MiB 上限、JSON 解码和 DTO 契约验证。 | 已提交并推送。8 个 API decode 测试通过。 |
| `c3d73d3` | 移除 `apps/desktop` 对 `serde_json` 和 `siftivra-contract` 的直接依赖，改用 `siftivra_api::decode_batch` 进入统一响应解码边界；保留 fixture Feed 的 ID 和发布时间转换。 | 已提交并推送。 |
| `7258fd6` | 加强 Feed 输入边界，限制 ID、标题和发布时间字段；规范 URL 的 tracking 参数、host、默认端口、路径和 query；按时间点进行最新优先排序，并拒绝超过每来源 30 条或批量 100 条的结果。将 Feed reducer 集成测试移到 `crates/siftivra-core/tests/feed.rs`。 | 已提交并推送。13 个 core integration tests 通过。 |
| `5ab5e32` | 扩展为两个 fixture 来源，增加来源按钮、大小写不敏感的标题筛选、空结果状态和可滚动列表；刷新后保留来源与标题筛选状态。 | 已提交并推送。7 个桌面测试通过。 |
| `3d9bf8c` | 新增显式 native `UreqTransport`，使用 `ureq`/rustls 执行有界 HTTP(S) 请求；默认请求超时 15 秒、响应体上限 25 MiB，保留 `RequestId`，拒绝非 HTTP(S) URL，并在响应完成前后检查取消和 fencing，映射连接、超时、协议和 TLS 错误。 | 已提交并推送。7 个 native transport tests 通过，覆盖成功响应、非 2xx 响应、连接/超时、响应体超限、非 HTTP(S) URL、取消和旧响应 fencing。 |
| `95b7bb9` | 刷新 `apps/desktop/Cargo.lock`，固定 desktop native HTTP 依赖解析结果。 | 已提交并推送。桌面 locked offline 验证见下文。 |
| `ef1ac2c` | 采用 `AGPL-3.0-only`，新增根目录完整许可证文本和各 package manifest 标识，并更新许可边界说明。 | 已提交并推送。完整许可证文本见根目录 [`LICENSE`](../LICENSE)。 |
| `2e7cfcb` | 为 `apps/desktop` 增加 `load_remote_items(base_url)` 显式 opt-in 远端 Feed 加载。该路径使用 `UreqTransport` 对 `/api/v1/sources/batch` 发起请求，再用 `decode_batch` 验证响应并通过 Feed reducer 生成条目；默认路径仍为离线 fixture。 | 已提交并推送。新增本地 TCP 成功请求和非法 URL 拒绝测试；桌面测试共 9 个通过，详细命令见下文。 |
| `9ffe60d` | 增加 Feed 条目的 Up/Down 选择、Escape 清除选择和 Enter 外链激活。选中行具备焦点语义和高亮，移动时调用 `scroll_into_view_in`；Enter 只对安全 HTTP(S) URL 请求 `Tx::open_url`，过滤非 HTTP(S)、凭据、非法端口和空主机。 | 已提交并推送。新增 4 个 desktop tests；桌面测试共 13 个通过。 |
| `14c4b17` | 在 `siftivra-core` 增加无 UI/IO 依赖的 `VirtualFeedWindow`、`RowKey` 和 `ScrollAnchor`。窗口几何执行范围夹紧、overscan、空列表处理、非法尺寸拒绝、超大有限值处理和锚点恢复。 | 已提交并推送。新增 7 个 core unit tests；提交时 helper 尚未接入 desktop，后续由 `861f42e` 接入实际列表。 |
| `f984ad5` | 将 desktop 拆分为 `main.rs`、`feed.rs`、`state.rs`、`ui.rs` 和 `tests.rs`。加入远端 URL 输入、明确的 `Connect real service (opt-in)` 按钮和 `remote` scene。远端请求在后台线程执行，由 `Waker`/`poll` 回传；`RefreshGate` ticket 丢弃旧响应，失败保留旧 Feed。请求体固定为 `{"sources":["hackernews"],"limit":20}`，统一经过 `UreqTransport`、`decode_batch` 和 Feed reducer；默认离线启动不联网。 | 已提交并推送。desktop 16 个测试通过；所有 desktop 源文件均小于 600 行。 |
| `5eb6573` | 增加 `GET /api/v1/sources` 的 `decode_sources` 接入、禁用来源过滤、`Discover sources (opt-in)` 按钮和 `discover` scene。发现成功后使用来源名称和选择更新 source picker，并将选中的来源 ID 写入后续 batch body；发现失败保留旧来源和 Feed。 | 已提交并推送。desktop tests 从 16 增至 24；提交时 desktop 文件行数为 `feed.rs` 399、`main.rs` 33、`state.rs` 282、`tests.rs` 515、`ui.rs` 276。 |
| `861f42e` | 接入 Rune `virtual_rows`，固定行高 `88` 和稳定 item keys；Feed viewport 使用 `on_scroll_offset_state` 将 core `VirtualFeedWindow` 的 `ScrollAnchor` 写入状态，并按 scope、空列表和非有限 offset 安全夹紧。source picker 使用 `w_full().h(44).scroll_x()` 处理 56 个来源的横向溢出。 | 已提交并推送。desktop tests 共 26 个；最终 desktop 文件行数为 `main.rs` 33、`feed.rs` 399、`state.rs` 328、`ui.rs` 316、`tests.rs` 540，均小于 600 行。 |
| `398950b` | 增加 `late_remote_result_cannot_replace_newer_feed` 回归测试。测试用 channel 控制旧 worker 和新 worker 的启动、完成顺序，确认新 Feed 先写入后，旧响应不能覆盖当前 Feed。该提交只修改测试，不改变 `1caa0bf` 的 desktop 行为。 | 已提交并推送。desktop tests 共 27 个，无 linker warning。 |

## 已执行检查

### 当前根工作区验证（`14c4b17`、`f984ad5`、`5eb6573`、`861f42e`、`398950b`）

验证环境为仓库锁定的 Rust `1.100.1`，host `aarch64-apple-darwin`。根 workspace 的测试范围包含 `siftivra-api`、`siftivra-contract` 和 `siftivra-core`。

```sh
rustup run stable rustc -Vv
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

结果：全部通过。

- `cargo fmt --all -- --check`：退出码 0。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：退出码 0，`Finished dev profile`，无 warning。
- `cargo test --workspace --locked`：退出码 0。
  - `siftivra-api`：20 个测试通过，0 失败（5 个 fixture transport 测试 + 8 个 response decode 测试 + 7 个 native transport tests）。
  - `siftivra-contract`：11 个单元测试通过，0 失败。
  - `siftivra-core`：30 个测试通过，0 失败。其中 17 个为 unit tests，13 个为 `crates/siftivra-core/tests/feed.rs` 中的 integration tests；新增的 7 个 unit tests 覆盖 `VirtualFeedWindow` 的空列表、范围夹紧、overscan、非法尺寸、超大值和锚点恢复。
  - 三个 crate 的文档测试均为 0 个失败。

### Native `UreqTransport` 验证（`3d9bf8c`）

```sh
cargo test -p siftivra-api --test ureq_transport --locked
```

结果：退出码 0，7 个 native transport tests 通过，0 失败。测试使用本地 TCP HTTP fixture，不访问真实 LatestNews。`UreqTransport::new()` 固定 15 秒 end-to-end 请求超时和 25 MiB 响应体上限；测试覆盖成功响应、保留非 2xx 状态供解码边界处理、连接失败和响应超时分类、超限响应体拒绝、非 HTTP(S) URL 入口拒绝，以及已取消请求和被 fencing 的旧响应在读取完成后拒绝写回。请求均保留 `RequestId`，连接失败错误不暴露请求地址。

### `apps/desktop` 最终验证（`398950b`，locked offline）

```sh
cd apps/desktop
cargo fmt -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo check --locked --offline --all-targets
cargo test --locked --offline
cargo run --locked --offline -- --snap /tmp/siftivra-desktop-feed.png --scene refreshed
```

结果：全部通过。

- `cargo fmt -- --check`：退出码 0。
- `cargo clippy --locked --offline --all-targets -- -D warnings`：退出码 0，无 warning。
- `cargo check --locked --offline --all-targets`：退出码 0。
- `cargo test --locked --offline`：退出码 0，27 个桌面测试通过，0 失败，无 linker warning。其中 `late_remote_result_cannot_replace_newer_feed` 使用 channel 控制旧/新 worker 顺序，确认旧结果不覆盖新 Feed。
- 最终 snapshot：`/tmp/siftivra-desktop-virtual-final.png`，对应 tree：`/tmp/siftivra-desktop-virtual-final.json`。PNG 为非空 `1440x960` RGBA；tree 包含 `feed-rows`、稳定的 `item-*` keys，且 `source-picker` 的 `clips` 为 `true`，无 linker warning。

本次桌面切片在统一 `decode_batch` 边界上增加两个 fixture 来源、来源按钮、标题筛选、空结果状态和可滚动列表，并验证刷新保留筛选状态。`f984ad5` 增加显式远端 URL 输入和 `Connect real service (opt-in)` 按钮；`5eb6573` 增加 `Discover sources (opt-in)`、`discover` scene、`GET /api/v1/sources` 和禁用来源过滤，发现后的来源名称和选择用于后续 batch body，失败时保留旧来源和 Feed。`861f42e` 使用 Rune `virtual_rows` 渲染 Feed，固定行高 `88`，记录带 scope 的 ScrollAnchor，并将 source picker 改为横向滚动。`398950b` 增加 27-test latest-wins regression，使用 channel 控制旧/新 worker，旧响应不能覆盖新 Feed。远端请求在后台线程执行，通过 `Waker`/`poll` 回到 UI，使用 `RefreshGate` ticket 丢弃旧响应；请求统一经过 `UreqTransport`、`decode_sources`/`decode_batch` 和 Feed reducer，默认启动和 fixture snapshot 仍不联网。`apps/desktop` 仍不直接依赖 `serde_json` 或 `siftivra-contract`。`apps/desktop/Cargo.lock` 已在 `95b7bb9` 刷新；上述格式、offline locked Clippy、编译、27 个测试和 snapshot/tree 检查均通过，无 linker warning。该验证未把 headless tree 或 snapshot 作为原生输入证据。

`apps/desktop/src/main.rs` crate root 使用 `#![cfg_attr(target_os = "macos", allow(linker_messages))]`，只抑制 Apple ld `27106.1` 对大型 Rune debug image 的已知 `linker_messages` false-positive。该属性保留 panic unwinding 和调试信息，不关闭其他 linker 错误，也不改变 panic 策略。最终 `cargo test`、`cargo check`、snapshot 和线上命令日志均无 linker warning。

### 真实原生窗口 Feed 验收（2026-12-20 UTC）

本次在 macOS 原生窗口中启动当前 `apps/desktop`，验证离线 fixture Feed 的默认状态和刷新状态。环境为 macOS `27.2.1`、`arm64`、Rust `1.100.1`。执行命令如下：

```sh
cd apps/desktop
cargo run --locked
cargo run --locked -- --scene refreshed
```

通过 CoreGraphics `CGWindowListCopyWindowInfo` 观察到两个实际窗口的 owner 为 `siftivra-desktop`，title 为 `Siftivra · prototype`，窗口尺寸为 `1440x960`。使用 `screencapture -x -o -l <window-id>` 取得窗口截图：

- `/tmp/siftivra-native-window-19253.png`：默认启动状态显示 `Offline fixture · no server connected`，并显示来源按钮、标题过滤输入、空结果区域和 `Refresh fixture` 按钮。
- `/tmp/siftivra-native-refreshed-19293.png`：`refreshed` 场景显示 `Local fixture refreshed.`、`Showing 4 item(s)`、来源按钮和四条离线 fixture Feed 条目。

两个进程均由验收过程启动并使用 Ctrl-C 结束，未留下残余进程。该证据是实际原生窗口中的离线 fixture Feed 渲染，不能证明真实 LatestNews 服务刷新。该章节截图不覆盖 `9ffe60d` 的键盘和外链行为；真实系统按键和系统浏览器验收见下文独立章节。远端 UI 证据见下文。

### 真实服务 headless realtime tree 验收（`f984ad5`）

按低频、只读方式运行 `remote` scene。执行命令如下：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top cargo run --locked -- \
  --scene remote --frames 300 --realtime \
  --out /tmp/siftivra-real-remote-final-20261220 \
  --every 300 --tree /tmp/siftivra-real-remote-final-tree.json
```

命令退出码为 `0`。脱敏后的 realtime tree 字段显示：`status` 为 `Remote service refreshed.`；Feed 计数为 `20`；来源包含 `hackernews`。`filter-status`、`source-picker` 和 `feed-items` 节点存在，未保存条目标题、URL、ID 或响应正文。`--out` 目录和 tree 文件均位于 `/tmp`，不属于仓库提交。请求没有认证头、Cookie，也没有调用写入接口。

### 真实来源发现 headless tree 验收（`5eb6573`）

按低频、只读方式运行 `discover` scene。执行命令如下：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top cargo run --locked -- \
  --scene discover --frames 300 --realtime \
  --out /tmp/siftivra-real-discover-final-20261220 \
  --every 300 --tree /tmp/siftivra-real-discover-final-tree.json
```

命令退出码为 `0`，无 linker warning。脱敏 tree 显示 `Remote source catalog refreshed.`、`source-picker` 和 `source-hackernews` 节点；其余真实目录只保留用于选择的脱敏结构，未保存来源响应正文。输出目录和 tree 文件位于 `/tmp`，不属于仓库提交。请求没有认证头、Cookie，也没有调用写入接口。

### 最终真实服务 headless virtual Feed tree 验收（`861f42e`）

最终 virtual rows 版本按低频、只读方式运行：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top cargo run --locked -- \
  --scene remote --frames 300 --realtime \
  --out /tmp/siftivra-real-remote-virtual-final-20261220 \
  --every 300 --tree /tmp/siftivra-real-remote-virtual-final-tree.json
```

命令退出码为 `0`，无 linker warning。tree 显示 `Remote service refreshed.`、`20` 条 Feed 和 `feed-rows` 节点；item keys 保持稳定。未保存条目标题、URL、ID 或响应正文。输出目录和 tree 文件位于 `/tmp`，不属于仓库提交。请求没有认证头、Cookie，也没有调用写入接口。

### 真实服务原生窗口 Feed 验收（`f984ad5`）

在同一 macOS 环境使用 `remote` scene 启动真实窗口：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top cargo run --locked -- --scene remote
```

环境为 macOS `27.2.1`、`arm64`、Rust `1.100.1`。通过 CoreGraphics 观察到实际窗口的逻辑尺寸为 `720x480`；使用 `screencapture` 保存的 Retina PNG 为 `1440x960`，路径为 `/tmp/siftivra-native-remote-final-27080.png`。窗口显示真实 URL `https://news.likanug.top`、来源 `hackernews`、`20` 条 Feed 和状态 `Remote service refreshed.`。进程由验收过程启动后清理，无残余进程；该命令无 linker warning。请求没有认证头、Cookie，也没有调用写入接口。该原生窗口证明真实服务刷新和 Feed 渲染；键盘和外链操作另有下文的真实系统验收章节。

### 最终真实服务原生窗口 Feed 验收（`861f42e`）

最终 virtual rows 版本使用同一 `remote` scene 启动真实窗口：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top cargo run --locked -- --scene remote
```

环境为 macOS `27.2.1`、`arm64`、Rust `1.100.1`。CoreGraphics 观察到 owner=`siftivra-desktop`、title=`Siftivra · prototype`，逻辑尺寸为 `720x480`。初始约 6 秒仍处于加载状态，继续等待总计约 38 秒后取得最终截图 `/tmp/siftivra-native-remote-final-head-late-35974.png`；PNG 为 `1440x960`、`135178` bytes。窗口显示 `Remote service refreshed.`、真实 URL、来源 `Hacker News`、20 条 Feed、真实标题和时间、三个按钮以及 virtual Feed 首行。最终命令无 linker warning；进程使用 Ctrl-C 清理，未留下残余进程。该证据是 `861f42e` 的最终真实服务原生窗口验收；键盘和外链操作另有下文的真实系统验收章节。请求没有认证头、Cookie，也没有调用写入接口。

### 真实原生窗口键盘和外链验收（`1caa0bf` 行为 + `398950b` 测试）

`1caa0bf` 的 desktop 行为与 `398950b` 的仅测试改动不冲突。执行命令如下：

```sh
cd apps/desktop
cargo run --locked -- --scene refreshed
```

CoreGraphics 观察到 Siftivra 窗口逻辑尺寸为 `720x480`。在实际系统窗口中执行按键并取得截图：

- Down 选中第一条，蓝色选中状态截图：`/tmp/siftivra-native-key-down-1-38943.png`。
- 再次 Down 选中第二条，蓝色选中状态截图：`/tmp/siftivra-native-key-down-2-39105.png`。
- Escape 清除选中状态截图：`/tmp/siftivra-native-key-escape-39148.png`。
- Down 后 Enter 激活第一条，系统 Chrome 打开 `https://example.test/articles/rust-offline`，截图：`/tmp/siftivra-native-external-link-39264.png`。

验收只关闭本次打开的新 Chrome tab，原有 Chrome 窗口保留。Siftivra 和 Cargo 进程均已清理，无残留。该证据来自实际系统按键和系统浏览器，不是无头输入；外链 URL 是 fixture 提供的安全 HTTPS 示例。

### GitHub Rune macOS workflow（`5ab5e32`）

GitHub Actions [运行 `50582128303`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303) 的 macOS job [`156077397068`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303/job/156077397068) 检出 head SHA `5ab5e32`，结果为成功。该 job 的 lock 解析、`cargo fmt -- --check`、`cargo check --locked --all-targets`、`cargo test --locked`、Rune snapshot、PNG 非空检查和 `rune-probe-evidence` artifact 上传全部通过；artifact 包含 `apps/desktop/Cargo.lock` 和 snapshot PNG。该 workflow 提供 macOS 无头检查证据，不等于真实可见窗口 Feed 验收。

### 既有 S1 代码检查

`ef251bd` 和 `566ed7f` 的验收记录已记载同一组格式、Clippy 和 workspace 测试命令及其通过结果。本次在包含 `c0fdaf5`、`6fcd3ef`、`541c441`、`dc0ab4b`、`4ad22b7`、`c3d73d3`、`7258fd6`、`5ab5e32`、`3d9bf8c`、`95b7bb9`、`ef1ac2c`、`9ffe60d`、`14c4b17`、`f984ad5`、`5eb6573`、`861f42e` 和 `398950b` 的当前提交上重新执行了上述命令。`4ad22b7` 的 8 个 response decode 测试覆盖成功响应、非 2xx、空响应、超限响应、非法 JSON 和契约违规路径；`c3d73d3` 让桌面使用同一 `decode_batch` 边界；`7258fd6` 增加字段边界、URL 规范化、时间排序和来源/批量数量上限测试；`5ab5e32` 覆盖来源选择、大小写不敏感标题筛选、空结果和刷新状态保留；`3d9bf8c` 的 7 个 native transport tests 覆盖有界 HTTP(S)、15 秒超时、25 MiB 响应体上限、取消和 fencing；`14c4b17` 的 7 个 core unit tests 覆盖虚拟窗口范围和锚点；`5eb6573` 覆盖来源 discovery、禁用来源过滤、来源名称和失败保留；`861f42e` 覆盖 virtual rows、稳定 keys、scope/空/非有限 scroll offset 处理和 source picker 横向滚动；`398950b` 覆盖旧/新 worker 的 latest-wins 回归；`95b7bb9` 的 desktop lock 已通过 offline locked 检查。
`2e7cfcb` 和 `9ffe60d` 的 desktop 改动由上面的 `apps/desktop` locked offline 格式、Clippy、编译、测试和 snapshot 命令单独覆盖；`f984ad5` 的远端 UI、`5eb6573` 的来源 discovery、`861f42e` 的 virtual rows 和 `398950b` 的 fencing 回归由同一组命令覆盖，desktop tests 从 13 个增至 27 个。它们不改变根 workspace 的既有验证范围。

### 许可证记录（`ef1ac2c`）

Siftivra 原创代码采用 `AGPL-3.0-only`。根目录完整许可证文本位于 [`LICENSE`](../LICENSE)，`docs/licensing.md` 记录第三方依赖和 LatestNews/Rune 上游许可边界。本记录只确认许可证文件和 manifest 标识已纳入提交，不代表已经完成正式发行前的第三方 notices、签名或安装验收。

### 真实 LatestNews 只读端点检查（2026-12-20 UTC）

本次按低频顺序只读请求真实服务。没有发送认证头，没有使用 Cookie，没有调用 refresh、maintenance、force 或其他写入接口。每个响应只在进程内解析，未保存完整响应正文、标题、URL、条目 ID、token 或用户数据。

执行命令（来源 ID 在记录中脱敏）：

```sh
curl --fail-with-body --max-time 15 https://news.likanug.top/api/v1/node
curl --fail-with-body --max-time 15 https://news.likanug.top/api/v1/sources
curl --fail-with-body --max-time 15 \
  'https://news.likanug.top/api/v1/sources/<selected-source-id>/items?limit=20'
```

| 请求 | HTTP / curl | 耗时 | 响应字段和验证结果 |
| --- | --- | ---: | --- |
| `/api/v1/node` | HTTP `200`，exit `0` | `1.038127 s` | `application/json;charset=UTF-8`；顶层为对象，包含 `data`、`meta`、`errors`；`errors` 为数组且数量为 `0`；`meta.generatedAt` 存在；`data` 包含 `apiBasePath`、`columns`、`connections`、`endpoints`、`health`、`node`、`sources`、`summary`。`data.node` 字段存在，但具体身份和版本值未保留。可选 federation/capabilities 字段未返回，未将可选字段缺失判为失败。 |
| `/api/v1/sources` | HTTP `200`，exit `0` | `1.094988 s` | `application/json;charset=UTF-8`；顶层包含 `data`、`meta`，无 `errors`；`data.sources` 返回 `56` 个来源，来源项包含 `id`、`name`、`title`、`type`、`column`、`columnName`、`home`、`interval`、`disabled`、`color`；`meta` 包含 `columnCount`、`disabledCount`、`generatedAt`、`redirectCount`、`sourceCount`。本次只保留字段类型和列表数量，未把元数据计数值写入记录。 |
| `/api/v1/sources/{selected-id}/items?limit=20` | HTTP `200`，exit `0` | `2.689599 s` | `application/json;charset=UTF-8`；顶层包含 `data`、`meta`、`errors`；`errors` 数量为 `0`；`data` 包含 `id`、`items`、`name`、`status`、`updatedTime`；返回 `20` 条。每条包含 `id`、`pubDate`、`title`、`url`、`extra`；`id`、`title`、`url` 三项在 `20/20` 条中存在，标题非空 `20/20`，HTTP(S) URL `20/20`。`meta` 包含 `generatedAt`、`itemCount`、`limit`、`sourceId`、`status`、`unfilteredItemCount`。来源 ID 仅保留长度 `10` 和 SHA-256 前 16 位 `a25ae9f320afa969`。 |

脱敏与保存计数：完整响应正文 `3` 份均未写入文件；来源 ID `1` 个只保留长度和哈希前缀；条目标题、URL、ID 和 `extra` 内容均未保存。请求期间未发现或保存 token、Cookie 或真实用户数据。这三次基础只读端点检查本身不等于桌面渲染或完整 S1 阶段验收；远端 tree 和原生窗口证据见上文独立章节。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| Feed reducer 接入应用流程 | 已完成 S1 范围。纯 Rust reducer 已实现并通过 17 个 unit tests 和 13 个 integration tests，已接入 desktop fixture、来源 discovery、远端 opt-in flow 和 virtual rows；真实服务 headless tree 与最终原生窗口刷新已通过。 |
| 本地 fixture/native transport 和响应解码 | 已完成确定性内存路由、bounded native `UreqTransport` 及响应解码。`siftivra-api` 共 20 个测试通过，其中 5 个 fixture transport 测试、8 个 response decode 测试和 7 个 native transport tests。fixture 和 native tests 使用本地数据或本地 HTTP fixture，不是线上服务，不证明真实 LatestNews 桌面接入。 |
| 取消和请求 fencing 的 Feed 接入 | 已完成 S1 范围。transport tests、`RefreshGate` 和 `398950b` 的 27-test latest-wins regression 均通过；旧 worker 结果不能覆盖新 Feed。 |
| 桌面 Feed UI | 已完成 S1 范围。fixture UI、标题筛选、来源按钮、来源 discovery、空结果、显式远端 URL/按钮和 virtual rows 已接入；远端刷新统一经过 `UreqTransport`、`decode_sources`/`decode_batch` 和 reducer，默认启动仍离线。headless tree 和最终真实服务窗口证据均已记录。 |
| 来源选择、标题/来源/更新时间、刷新、筛选、键盘操作和外链 | 已验收。fixture 和远端 Feed 已显示来源、标题、更新时间并支持来源 discovery、来源选择、筛选、刷新、Up/Down、Escape 和 Enter 安全外链请求；键盘和外链已通过实际系统按键和系统浏览器验收。 |
| 真实 LatestNews 服务联调 | 已验收 S1 范围。来源 discovery tree、最终 virtual Feed tree 和真实服务原生窗口均成功；请求没有认证头、Cookie 或写入接口，响应正文未保存。自动高频刷新不属于本阶段。 |
| 桌面真实窗口 Feed 渲染 | 已验收。离线 fixture、真实服务 Feed、virtual rows、键盘选择和外链均有原生窗口证据；最终真实服务窗口 owner/title 为 `siftivra-desktop`/`Siftivra · prototype`，逻辑尺寸 `720x480`。 |
| 键盘操作和外链 | 已验收。实际系统 Down/Down/Escape 截图和 Enter 打开系统 Chrome 的 fixture HTTPS URL 均通过；新 Chrome tab 已关闭，原 Chrome 保留，Siftivra/Cargo 无残留。 |
| 虚拟行和滚动锚点 | 已验收。`VirtualFeedWindow`、`RowKey`、`ScrollAnchor` 已接入 desktop `virtual_rows`；固定行高为 `88`，scope/空/非有限 offset 安全夹紧，tree 和最终原生窗口均显示 virtual Feed。 |
| S1 剩余边界 | 默认启动保持离线；真实服务仅手动显式刷新并按低频只读方式使用；存储、调度和完整产品替换属于 S2 或后续阶段。本表边界不阻塞 S1 验收。 |

## 当前结论

`541c441` 的 LatestNews 来源批量契约、`c0fdaf5` 的确定性 fixture transport、`6fcd3ef` 的 scoped Feed reducer、`dc0ab4b` 的桌面 fixture Feed、`4ad22b7` 的响应解码、`c3d73d3` 的桌面统一 `decode_batch` 接入、`7258fd6` 的 Feed hardening、`5ab5e32` 的桌面来源/标题筛选、`3d9bf8c` 的 bounded native `UreqTransport`、`95b7bb9` 的 desktop lock refresh、`ef1ac2c` 的 `AGPL-3.0-only` 许可证、`2e7cfcb` 的显式 opt-in 远端 loader、`9ffe60d` 的键盘/外链切片、`14c4b17` 的虚拟 Feed 几何 helper、`f984ad5` 的远端 UI opt-in 集成、`5eb6573` 的来源 discovery、`861f42e` 的 desktop virtual rows 集成和 `398950b` 的 latest-wins 回归已在各自范围内通过根 workspace 或 `apps/desktop` 的格式检查、严格 Clippy、编译、测试和 snapshot 检查。根 workspace 的 `cargo fmt --all -- --check`、严格 workspace Clippy 和 workspace tests 全部通过：API 20 个、contract 11 个、core 17 个 unit + 13 个 integration。desktop 的 fmt、Clippy、check、test 和 snapshot/tree 全部通过，desktop 27 个 tests 通过，最终 snapshot 为 `1440x960`，最终日志无 linker warning。GitHub Rune macOS workflow 运行 `50582128303`、job `156077397068` 对 head SHA `5ab5e32` 已成功完成 lock 解析、fmt、check、test、snapshot、PNG 检查和 artifact 上传；后续 native、desktop lock、license、opt-in、键盘/来源 discovery/virtual rows、fencing 和远端 UI 提交未记录新的 workflow 运行。根目录 [`LICENSE`](../LICENSE) 已记录 `AGPL-3.0-only`。来源 discovery tree、最终 remote virtual tree、最终真实服务原生窗口以及真实系统键盘/Chrome 证据均已在 2026-12-20 以无认证、无 Cookie、无写接口方式完成；tree、窗口和系统按键结果显示真实服务刷新、来源、20 条 Feed、键盘选择、Escape 清除和安全 HTTPS 外链打开，正文未保存。

**S1 阶段验收：通过。** 通过证据包括离线 fixture、真实来源 discovery、真实服务 native Feed、真实系统键盘/外链、`virtual_rows`/`ScrollAnchor` 和 `398950b` 旧响应 fencing 回归。默认启动保持离线，真实服务只执行手动、显式、低频只读刷新；本结论不代表 S2 的本地存储、自动调度或完整产品替换已完成。

## 文档检查

```sh
git diff --check
```

本次文档编辑后的检查通过。验收记录文件未提交或推送。
