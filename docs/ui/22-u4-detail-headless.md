# U4.1 ArticleDetail 与 ReadingToolbar headless 软件证据

状态：**详情工具栏 headless 软件检查通过；原生窗口与真实外链未执行**。

## 检查范围

`capture_u4_detail.py` 在 `refreshed` scene 中用 Down 选择首条文章，并在 Dark/Light、
`1920×1080`/`960×640` 下检查：

- `article-detail` 和 `article-reading-toolbar` 存在且几何有效；
- toolbar role 为 `toolbar`、label 为 `Reading actions`，不抢焦点；
- `detail-reading-save/read/hide` 都是可聚焦 button，label 分别为 Save article、Mark read、Hide article；
- `detail-open` 是可聚焦 link，label 为 Open selected article；
- selected ArticleRow、Feed/detail 几何和 Rune `warnings=[]`。

该脚本不执行真实网络请求，也不触发真实外链。非法 URL 由现有 `safe_external_url` 单元回归覆盖。

## 结果

在 clean HEAD `f00e33c` 上，4/4 captures 通过。证据目录为
`/tmp/u4-detail-headless-v1`，manifest SHA-256 为
`d4fa7161bbe07da4dc69878bf98c8214650f275a044a1ab21902388e03881c88`。

该证据证明软件结构和状态语义，不等价于真实窗口点击、系统焦点、VoiceOver、IME、Retina 或真实外链打开。
