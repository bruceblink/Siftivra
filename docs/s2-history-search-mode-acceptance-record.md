# S2 History 搜索模式软件验收记录

## 范围与环境

- 基线提交 `758c958084773b04d7ccaeffd9132a18b2b9cb0f`。History 代码提交 `b3b6076c68d5fa4acbe697304cc1dbc3e82e8d32`，合并验收候选 `c851210aa0352646152d1098b9d9ea6417d10c09`。
- macOS 27.2.1 ARM64，Rust `1.100.1`。
- `apps/desktop/Cargo.lock` SHA-256 为 `fa0660e42a41106d95e3f820ce6b5a002b64fa09c40a2666b0830366f77aed47`。根目录 `Cargo.lock` SHA-256 为 `bcbe98fc75a9ce629e86108af250fe2d061bce2b6d28f4eba74e4eca0b4d8197`。
- 使用本机回环 HTTP 测试服务和合成响应。未请求真实服务。

## 结果

服务返回的 `searchMode` 随已验证的 History 结果进入界面。合法空结果也显示 FTS 或 LIKE。索引不可用时显示 unavailable 错误，不将其当作成功空结果。缓存读取重新验证响应并恢复原模式。切换查询或服务后，旧结果仍保留原模式，错误范围的缓存不能替换当前结果。

| 命令 | 结果 |
| --- | --- |
| `cargo test --manifest-path apps/desktop/Cargo.toml --locked history_tests::search_mode -- --test-threads=1` | PASS，3/3 |
| `cargo test --manifest-path apps/desktop/Cargo.toml --locked history_toolbar_reports_only_the_displayed_results_search_mode -- --test-threads=1` | PASS，1/1 |
| `git diff --check` | PASS |
| 主会话桌面测试 | PASS，346/346 |
| 主会话严格 Clippy、build、fmt | PASS |
| 主会话视觉测试、token audit | PASS，53/53；token audit PASS |

测试覆盖本地 HTTP 的 FTS、LIKE 和 unavailable 响应，合法空、缓存恢复及跨查询和服务的缓存隔离。UI 测试检查工具栏文本及离开 History 后不显示该模式。

主会话在真实 Rune 窗口连接 `127.0.0.1` 本地测试服务。History 返回 LIKE，工具栏可见该模式。窗口测试二进制 SHA-256 为 `c6143e66489c8e40240d7877e081ce7ae66b5d0ce609689ca277d802617ed908`。测试未请求真实服务。

## 边界

真实窗口证据仅覆盖本切片的 History 模式显示。真实服务联调和其他平台的完整矩阵尚未验证。本记录不代表 LP-T03 或 S2 整体通过。
