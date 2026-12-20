# S1 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S1 macOS 远端真实 Feed
- 记录时间：2026-12-20
- 代码验证提交：`9ffe60d`（`feat: add feed keyboard navigation and links`）、`2e7cfcb`（`feat: add opt-in desktop remote feed loader`）、`95b7bb9`（`build: refresh desktop native HTTP lock`）、`3d9bf8c`（`feat: add bounded native HTTP transport`）和 `ef1ac2c`（`chore: adopt AGPLv3 licensing`）
- 前一项代码提交：`2e7cfcb`（`feat: add opt-in desktop remote feed loader`）
- 更早的 S1 代码提交：`5ab5e32`（`feat: add desktop source and title filters`）、`c3d73d3`（`refactor: use validated desktop decode boundary`）、`4ad22b7`（`feat: add validated API response decoding`）、`dc0ab4b`（`feat: render desktop fixture feed`）、`541c441`（`fix: align source batch contracts with LatestNews`）、`6fcd3ef`（`feat: add scoped feed reducer`）、`c0fdaf5`（`feat: add deterministic LatestNews fixture transport`）、`566ed7f`（`feat: validate LatestNews batch items`）、`ef251bd`（`feat: add LatestNews discovery contracts`）
- 分支：`main`。当前 `HEAD` 和 `origin/main` 均为 `9ffe60d`，上述新提交已推送。
- GitHub Rune macOS workflow：已有记录的运行 [`50582128303`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303)，macOS job [`156077397068`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303/job/156077397068)，head SHA 为 `5ab5e32`，结果为成功；本次新增提交未记录新的 workflow 运行。
- 根工作区工具链：Rust `1.100.1`，Cargo `1.100.1`，host `aarch64-apple-darwin`

本记录覆盖 S1 的确定性 fixture transport、bounded native `UreqTransport`、Feed reducer、LatestNews 来源批量契约、响应解码、Feed 输入边界与 URL 规范化，以及 `apps/desktop` 离线 fixture Feed 的来源、标题筛选、键盘选择和安全外链。桌面新增 `load_remote_items(base_url)` 显式 opt-in 路径：调用者提供远端基础 URL 后，使用 `UreqTransport` 请求 `/api/v1/sources/batch`，再通过 `siftivra_api::decode_batch` 进入统一响应解码边界。桌面默认启动路径仍使用本地 fixture，不会自动连接真实服务。新增本地 TCP 成功请求和非法 URL 测试均通过；离线 Feed 的真实窗口证据已记录在下文，真实服务实际桌面刷新仍未验收。S1 阶段尚未验收。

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

## 已执行检查

### 当前代码验证（`3d9bf8c`、`95b7bb9`、`ef1ac2c`）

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
  - `siftivra-core`：23 个测试通过，0 失败。其中 10 个为单元测试，13 个为 `crates/siftivra-core/tests/feed.rs` 中的 integration tests。
  - 三个 crate 的文档测试均为 0 个失败。

### Native `UreqTransport` 验证（`3d9bf8c`）

```sh
cargo test -p siftivra-api --test ureq_transport --locked
```

结果：退出码 0，7 个 native transport tests 通过，0 失败。测试使用本地 TCP HTTP fixture，不访问真实 LatestNews。`UreqTransport::new()` 固定 15 秒 end-to-end 请求超时和 25 MiB 响应体上限；测试覆盖成功响应、保留非 2xx 状态供解码边界处理、连接失败和响应超时分类、超限响应体拒绝、非 HTTP(S) URL 入口拒绝，以及已取消请求和被 fencing 的旧响应在读取完成后拒绝写回。请求均保留 `RequestId`，连接失败错误不暴露请求地址。

### `apps/desktop` 验证（`9ffe60d`，locked offline）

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
- `cargo test --locked --offline`：退出码 0，13 个桌面测试通过，0 失败。链接阶段输出 1 条 macOS `__eh_frame` compact unwind warning；未影响退出码和测试结果。
- `cargo run --locked --offline -- --snap /tmp/siftivra-desktop-keyboard-links.png --scene refreshed`：退出码 0，生成非空 `1440x960` RGBA PNG；日志显示 1 frame、28 个 layout nodes、447 个 instances、426 个 glyphs。

本次桌面切片在统一 `decode_batch` 边界上增加两个 fixture 来源、来源按钮、大小写不敏感的标题筛选、空结果状态和可滚动列表，并验证刷新保留筛选状态。`load_remote_items(base_url)` 只在调用者显式提供基础 URL 时启用，内部使用 `UreqTransport` 请求批量端点并用 `decode_batch` 解码；默认 `load_fixture_items()` 路径和 snapshot 运行仍离线。新增 `remote_loader_posts_batch_and_maps_feed_items` 使用本地 TCP fixture 验证成功 POST、请求路径和条目映射；新增 `remote_loader_rejects_invalid_base_url_before_network_io` 验证非法 `file://` URL 在网络访问前被拒绝。`9ffe60d` 继续在此边界上增加键盘选择、滚动锚定请求和安全外链过滤；新增测试覆盖选择移动与边界、Escape 清除、Enter 请求安全 URL 以及 HTTP(S) 过滤。`apps/desktop` 仍不直接依赖 `serde_json` 或 `siftivra-contract`。`apps/desktop/Cargo.lock` 已在 `95b7bb9` 刷新；上述格式、offline locked Clippy、编译、13 个测试和 snapshot 检查均通过。该验证未对真实 LatestNews 服务执行桌面刷新。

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

两个进程均由验收过程启动并使用 Ctrl-C 结束，未留下残余进程。该证据是实际原生窗口中的离线 fixture Feed 渲染，不能证明真实 LatestNews 服务刷新。该章节截图不覆盖 `9ffe60d` 的键盘和外链行为；这两项目前只有桌面单元测试证据，尚未在真实窗口中执行。当前 UI 没有远端开关或基础 URL 输入；`load_remote_items(base_url)` 仍仅提供显式代码调用路径。

### GitHub Rune macOS workflow（`5ab5e32`）

GitHub Actions [运行 `50582128303`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303) 的 macOS job [`156077397068`](https://github.com/bruceblink/Siftivra/actions/runs/50582128303/job/156077397068) 检出 head SHA `5ab5e32`，结果为成功。该 job 的 lock 解析、`cargo fmt -- --check`、`cargo check --locked --all-targets`、`cargo test --locked`、Rune snapshot、PNG 非空检查和 `rune-probe-evidence` artifact 上传全部通过；artifact 包含 `apps/desktop/Cargo.lock` 和 snapshot PNG。该 workflow 提供 macOS 无头检查证据，不等于真实可见窗口 Feed 验收。

### 既有 S1 代码检查

`ef251bd` 和 `566ed7f` 的验收记录已记载同一组格式、Clippy 和 workspace 测试命令及其通过结果。本次在包含 `c0fdaf5`、`6fcd3ef`、`541c441`、`dc0ab4b`、`4ad22b7`、`c3d73d3`、`7258fd6`、`5ab5e32`、`3d9bf8c`、`95b7bb9` 和 `ef1ac2c` 的当前提交上重新执行了上述命令。`4ad22b7` 的 8 个 response decode 测试覆盖成功响应、非 2xx、空响应、超限响应、非法 JSON 和契约违规路径；`c3d73d3` 让桌面使用同一 `decode_batch` 边界；`7258fd6` 增加字段边界、URL 规范化、时间排序和来源/批量数量上限测试；`5ab5e32` 覆盖来源选择、大小写不敏感标题筛选、空结果和刷新状态保留；`3d9bf8c` 的 7 个 native transport tests 覆盖有界 HTTP(S)、15 秒超时、25 MiB 响应体上限、取消和 fencing；`95b7bb9` 的 desktop lock 已通过 offline locked 检查。
`2e7cfcb` 的 desktop 改动由上面的 `apps/desktop` locked offline 格式、Clippy、编译、测试和 snapshot 命令单独覆盖；`9ffe60d` 的键盘和外链改动由同一组命令覆盖，desktop tests 从 9 个增至 13 个。它们不改变根 workspace 的既有验证范围。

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

脱敏与保存计数：完整响应正文 `3` 份均未写入文件；来源 ID `1` 个只保留长度和哈希前缀；条目标题、URL、ID 和 `extra` 内容均未保存。请求期间未发现或保存 token、Cookie 或真实用户数据。请求成功说明真实只读端点在本次检查时可达，不等于桌面真实窗口渲染或完整 S1 阶段验收通过。

## 未完成或未执行

| 项目 | 状态 |
| --- | --- |
| Feed reducer 接入应用流程 | 部分完成。纯 Rust reducer 已实现并通过 10 个单元测试和 13 个 integration tests，已接入 `apps/desktop` 的离线 fixture Feed flow；`load_remote_items(base_url)` 已提供显式调用路径，但尚未在真实服务上执行桌面实际刷新或接入自动刷新调度。 |
| 本地 fixture/native transport 和响应解码 | 已完成确定性内存路由、bounded native `UreqTransport` 及响应解码。`siftivra-api` 共 20 个测试通过，其中 5 个 fixture transport 测试、8 个 response decode 测试和 7 个 native transport tests。fixture 和 native tests 使用本地数据或本地 HTTP fixture，不是线上服务，不证明真实 LatestNews 桌面接入。 |
| 取消和请求 fencing 的 Feed 接入 | 部分完成。fixture transport 和 native `UreqTransport` 可记录取消和 fencing，并拒绝旧响应写回；尚未证明 Feed 应用流程在取消或旧响应返回时不会更新桌面状态。 |
| 桌面离线 Feed UI | 部分完成。fixture UI 已实现两个来源、来源按钮、大小写不敏感标题筛选、空结果状态、可滚动列表和刷新状态保留，使用统一 `decode_batch` 边界并通过无头 snapshot；默认状态和 refreshed 状态已在真实原生窗口中验收。远端 loader 仅显式 opt-in，真实服务实际桌面刷新仍未验收。 |
| 来源选择、标题/来源/更新时间、刷新、筛选、键盘操作和外链 | 部分完成。fixture UI 已完成来源选择、标题筛选、标题/来源/更新时间展示、刷新状态保留、Up/Down 选择、Escape 清除和 Enter 安全外链请求；键盘和外链只有桌面单元测试证据，尚未在真实窗口中验收。 |
| 真实 LatestNews 服务联调 | 已完成一次低频只读检查。`node`、`sources` 和一个目录来源的 `items?limit=20` 均返回 HTTP 200；没有执行 `load_remote_items` 对真实服务的桌面实际刷新、写入接口或高频请求。 |
| 桌面真实窗口 Feed 渲染 | 部分验收。当前离线 fixture Feed 的默认状态和 refreshed 状态已在真实 Rune 窗口中显示，截图路径见上文；该证据不证明 `load_remote_items` 远端刷新或真实服务渲染。 |
| 键盘操作和外链 | 部分完成。`9ffe60d` 已实现 Up/Down、Escape 和 Enter 处理，并限制为安全 HTTP(S) URL 后调用 `Tx::open_url`；4 个 desktop tests 通过。真实窗口中的键盘导航和外链打开仍未执行。 |
| 虚拟行和滚动锚点 | 未完成。当前 fixture 使用可滚动容器，但尚未实现或验证虚拟行和滚动锚点。 |

## 当前结论

`541c441` 的 LatestNews 来源批量契约、`c0fdaf5` 的确定性 fixture transport、`6fcd3ef` 的 scoped Feed reducer、`dc0ab4b` 的桌面 fixture Feed、`4ad22b7` 的响应解码、`c3d73d3` 的桌面统一 `decode_batch` 接入、`7258fd6` 的 Feed hardening、`5ab5e32` 的桌面来源/标题筛选、`3d9bf8c` 的 bounded native `UreqTransport`、`95b7bb9` 的 desktop lock refresh、`ef1ac2c` 的 `AGPL-3.0-only` 许可证、`2e7cfcb` 的显式 opt-in 远端 loader 和 `9ffe60d` 的键盘/外链切片已在各自范围内通过根 workspace 或 `apps/desktop` 的格式检查、严格 Clippy、编译、测试和 snapshot 检查。GitHub Rune macOS workflow 运行 `50582128303`、job `156077397068` 对 head SHA `5ab5e32` 已成功完成 lock 解析、fmt、check、test、snapshot、PNG 检查和 artifact 上传；native、desktop lock、license、opt-in loader 和键盘/外链提交未记录新的 workflow 运行。当前证据包含 20 个 API 测试（5 个 fixture transport + 8 个 response decode + 7 个 native transport）、11 个 contract 测试、23 个 core 测试（10 个单元测试 + 13 个 integration tests）和 13 个桌面测试。根目录 [`LICENSE`](../LICENSE) 已记录 `AGPL-3.0-only`。真实服务只读端点检查也已在 2026-12-20 完成，三次请求均返回 HTTP 200，字段和条目数量结果见上表；另有真实原生窗口证据证明离线 Feed 默认状态和 refreshed 状态可见；该窗口证据不证明真实服务桌面接入、键盘操作或外链打开，也不等于完整 S1 阶段验收通过。

S1 仍未通过阶段验收。`load_remote_items(base_url)` 只提供显式 opt-in 的远端加载路径；离线 fixture Feed 的真实窗口已验收，但真实服务实际桌面刷新仍未验收。键盘选择和安全外链已在代码和桌面单元测试中完成，真实窗口中的键盘/外链行为仍未验收；虚拟行和滚动锚点仍未完成，相关桌面实际渲染仍是阻塞项。fixture 中的来源选择、标题筛选、空结果状态、可滚动列表和刷新状态保留已完成，但这些结果不替代真实服务接入证据。

## 文档检查

```sh
git diff --check
```

本次文档编辑后的检查通过。验收记录文件未提交或推送。
