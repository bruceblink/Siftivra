# U4 History 矩阵软件证据

状态：**本地软件边界已覆盖；真实服务和原生验收未执行**。

## UI-026 乱序及过期响应

`history_tests.rs` 使用真实桌面 `State`、generation fence 和本地延迟 loader，覆盖：

- workspace 切换取消旧 History 结果；
- 新 query 结果到达后，旧 query 结果不能覆盖 Feed；
- 旧 event 结果不能覆盖新的 event 详情；
- event identity 改变会显示错误，不会写入旧条目。

## UI-028 History 局部和事件分页

同一测试模块覆盖：

- 无 `eventId` 的文章不生成事件详情加载目标；
- 事件错误页显示错误且不伪造条目；
- 合法空页推进 cursor，下一页使用该 cursor，最终空页停止分页；
- History 查询需要显式 HTTP(S) base URL 和非空 query。

新增回归 `history_event_empty_page_advances_cursor_without_fabricating_items`。History 定向测试结果为 `18/18`，使用本地合成响应，不访问公网。

## 边界

这些证据证明本地状态机、取消、generation fence 和 cursor 处理。它们不证明真实服务分页兼容、生产网络故障、TLS/DNS、真实窗口、VoiceOver、IME 或持久化恢复。机器矩阵状态仍由主会话根据完整验收条件决定。
