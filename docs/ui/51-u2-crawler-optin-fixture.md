# U2 合成 crawler opt-in UI fixture

状态：**本地软件证据 PASS**。本记录绑定代码提交 `707f31b`，用于记录 SourceRegistry 到 Rune UI 的合成 opt-in 边界和可见状态文案。

## 1. 场景和数据边界

`crawler-opt-in-fixture` 是独立的 Rune 软件验收场景。它在内存中创建一个 `synthetic-github` source 和 `release-fixture` endpoint，依次执行以下状态转换：

- `Candidate → Reviewed`
- `Reviewed → Approved`
- `Approved + exact endpoint opt_in`
- `endpoint_for_schedule`

端点使用 `https://fixture.example/releases.xml` 作为策略输入。场景随后加载已有的全来源合成 fixture，经过现有 parser、contract、core 和 Feed 映射进入界面。

场景不启动 transport，不打开 socket，不读取凭据，不访问 LatestNews 数据目录。默认 `refreshed` 场景和侧栏的 Reviewed/approval required 状态保持不变。

## 2. UI 结果

合成场景的 `remote-status` 标签和侧栏卡片正文包含以下信息：

- `Synthetic fixture`
- `approved`
- `explicit opt-in`

该文案表示测试策略状态。它不表示真实来源已经完成 rights approval。

## 3. 验收证据

- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1` 通过，desktop `169/169`。
- `cargo test --workspace --locked -- --test-threads=1` 通过，API `77`、contract `61`、core `45`、storage `61`、crawler `81`、crawler-transport `12`。
- `cargo fmt --all -- --check` 通过。
- `cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- Python visual tests `31/31` 通过，token audit 通过。
- `crawler-opt-in-fixture` headless 检查使用 `1280×820`，viewport 正确、`warnings=[]`、`remote-status` key 存在。
- `git diff --check` 通过。

真实 rights approval、真实来源请求、TLS/DNS、生产配额、真实窗口和原生辅助技术仍需独立验收。
