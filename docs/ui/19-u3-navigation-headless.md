# U3 四工作区导航 headless 软件证据

状态：**导航结构语义已加入 headless 检查；最终矩阵结果待当前脚本提交后重新绑定**。

## 检查范围

`capture_u3.py` 现在对每个 workspace scene 检查四个侧栏入口：

- key 固定为 `workspace-feed`、`workspace-history`、`workspace-reading-list`、`workspace-hidden`；
- role 为 `button`，并保持 `focusable=true`；
- 当前 workspace 的结构树字段 `itemSelected=true`，标签包含 `(selected)`；
- 其他 workspace 不得处于 selected 状态，标签不得包含 `(selected)`。

该检查与现有 PNG、结构树、几何、Refresh、ArticleRow、Save/Read/Hide 和显式 opt-in 检查一起执行。它验证软件结构树，不等价于真实窗口焦点、VoiceOver、IME 或鼠标操作。

## 结果边界

最终 40 个场景的通过结果、应用提交、manifest SHA-256 和证据目录以
`docs/ui/17-u3-headless-matrix.md` 为准。该记录不改变原生平台门禁，也不单独宣称 UI-016 的完整手工验收已经完成。
