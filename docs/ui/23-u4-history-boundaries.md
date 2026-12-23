# U4 History 取消、乱序和事件分页软件证据

状态：**History 软件边界已补充；真实服务、原生窗口和 U4 整体门禁未完成**。

## 检查范围

现有 `history_tests.rs` 与本切片回归直接使用桌面 `State`、本地 loader 和事件响应结构，覆盖：

- History 搜索必须有显式 HTTP(S) base URL 和非空 query；无效输入不启动 worker；
- 切换 workspace 会取消待处理 History 结果；旧结果不能覆盖新 query 结果；
- History 文章没有 `eventId` 时不生成事件详情加载目标；
- 旧事件结果不能覆盖新事件结果；事件 identity 改变显示为错误；
- 事件响应错误不伪造新条目；
- 合法空事件页可以推进 cursor，下一页仍按该 cursor 请求，最终空页不伪造条目或后续页。

## 验证

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1 history_tests
git diff --check
```

本次定向测试为 `18/18`。新增测试为
`history_event_empty_page_advances_cursor_without_fabricating_items`。

## 边界

这些断言使用本地合成响应，不访问公网，不证明真实服务的完整分页兼容、生产网络故障、真实窗口交互、VoiceOver、IME 或持久化恢复。`UI-026`/`UI-028` 的完整矩阵仍需独立验收。
