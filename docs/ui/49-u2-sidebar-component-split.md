# U2 侧栏职责拆分候选记录

状态：**本地软件证据 PASS。** 本记录不声明 U2、S2 或原生验收通过。

## 1. 绑定基线与未决项

- 当前代码基线：`c84e22037e6706b0372402ba6fc959c33cb8ea21`，父提交为 `d817f13`。
- 侧栏拆分后的本地 Rust、Python 和结构检查均已通过。GitHub macOS capability probe、完整 UI baseline workflow、真实窗口和原生检查仍需独立执行。

## 2. 独立职责

- `apps/desktop/src/ui_sidebar.rs`（186 行）：侧栏、来源列表、workspace 导航、全局搜索以及 LatestNews 显式 opt-in 控件；`remote_context`、`remote_opt_in_controls` 保持模块私有，仅 `sidebar` 暴露给父模块。
- `apps/desktop/src/ui_layout.rs`（375 行）：保留布局 facade、工具栏、Feed/详情栏及响应式组合，继续调用原有 `responsive_geometry`。
- 从已同步、格式检查通过的主线直接移动原函数，复核三段函数定义和函数体逐字节一致（仅 `sidebar` 可见性变化）。保留原调用、稳定 key、布局、ThemeTokens、数据源过滤行为、显式远端访问及状态回调。无新增网络调用、依赖、锁文件、产品样式或 golden 变更。
- `capture.py` 将 `ui_sidebar.rs` 纳入证据输入 SHA-256。结构 validator 保持原规则；测试覆盖三个场景 × 四种尺寸 × 六个控件 × 四种边界样本，共 288 组正反样本：左右越界拒绝、左右精确贴边允许、纵向滚动允许。合成边界测试不代表实际 Rune 渲染。

## 3. 本地证据及验收要求

环境：当前 macOS arm64，Rust stable `1.100.1`（`aarch64-apple-darwin`），Python visual tests 使用 `PYTHONDONTWRITEBYTECODE=1`。

- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q`：31/31 PASS（扩展已有测试子样本；测试函数总数不变）。
- `PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py`：PASS，含负样本。
- `rustup run stable rustc -Vv`：Rust `1.100.1`，host `aarch64-apple-darwin`。
- `cargo fmt --all -- --check`：PASS。
- `cargo test --workspace --locked -- --test-threads=1`：PASS，API `77`、contract `61`、core `45`、storage `61`、crawler `81`、crawler-transport `12`，doc tests 通过。
- `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`：PASS，desktop `165/165`。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：PASS。
- `git diff --check`：PASS。原函数与新模块函数体对照、单一 sidebar 调用检查：PASS。
- 锁定 Rune `32ca207562f0f043d00773373f914f389ac7dc34` 和 Cargo.lock 未改变。
- 真实窗口、原生字体、IME、VoiceOver、Retina、GPU、发行、真实服务调用：NOT_RUN。批准的三栏视觉基线不变；任何视觉差异应独立审查，不自动更新 golden。

回退：独立 PR 可回退，未引入数据迁移或外部依赖。后续必须先完成该候选门禁、审查、再 Rebase Merge。
