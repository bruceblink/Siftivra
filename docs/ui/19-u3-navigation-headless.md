# U3 四工作区导航 headless 软件证据

状态：**导航结构语义的 headless 软件检查通过；原生焦点验收未执行**。

## 检查范围

`capture_u3.py` 现在对每个 workspace scene 检查四个侧栏入口：

- key 固定为 `workspace-feed`、`workspace-history`、`workspace-reading-list`、`workspace-hidden`；
- role 为 `button`，并保持 `focusable=true`；
- 当前 workspace 的结构树字段 `itemSelected=true`，标签包含 `(selected)`；
- 其他 workspace 不得处于 selected 状态，标签不得包含 `(selected)`。

该检查与现有 PNG、结构树、几何、Refresh、ArticleRow、Save/Read/Hide 和显式 opt-in 检查一起执行。它验证软件结构树，不等价于真实窗口焦点、VoiceOver、IME 或鼠标操作。

## 结果边界

最终 40 个场景通过。应用提交为 `3f9e04c40d471110e477e8612f4fb05aecac08ae`，manifest SHA-256 为 `60c73198eb6e1b06ad0989dcf031f6ffaae364fdcbb48763a3b88948d32b25ca`，证据目录为 `/tmp/siftivra-u3-headless-navigation`。该记录不改变原生平台门禁，也不替代真实窗口焦点、VoiceOver、IME 或鼠标验收。
