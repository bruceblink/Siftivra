# U2 参考布局候选记录

状态：**软件视觉基线已批准**。用户已批准本记录中的三栏 Siftivra 参考布局作为新的 UI-015 软件视觉基线。
旧 UI-015 golden 记录继续保留，用于历史追溯。

## 目标

- 左侧保持品牌、搜索、工作区和来源导航。
- 中间使用 `Today` 标题、筛选状态和紧凑文章列表。
- 右侧使用 `Article` 详情栏，并保留阅读状态、来源统计和显式打开动作。
- 默认窗口保持 `1920×1080`，最小窗口保持 `960×640`；紧凑布局使用纵向滚动，不让内容溢出。
- 搜索控件只保留一个 `global-search`，远程连接仍在侧栏的显式 opt-in 区域。

## 当前候选证据

- 候选代码提交：`2ecd9bc`。
- 场景：`refreshed`，本地合成 fixture。
- 输出目录：`/tmp/siftivra-ui-reference.mGxMgI/`
- `1920×1080` PNG SHA-256：
  `6ebd9cad310856b894399f070fb7ec3306bf525b46098f46637593a5751ea43`
- `960×640` PNG SHA-256：
  `02b90c41cddbe894655bf9c22ce0964a97955b15110f4f22bf5fc30e5d74d019`
- 两个结构树的 `warnings` 均为 `[]`，viewport 分别为 `1920×1080` 和 `960×640`。
- Rune `--chrome` 输出：两个尺寸均为 `0 overlapping elements`。
- `cargo fmt --all -- --check`：通过。
- desktop 测试：`164/164` 通过。
- desktop strict Clippy：通过。
- `git diff --check`：通过。

## 验收边界

批准范围包括三栏布局、Today 列表、Article 详情、响应式几何、颜色方向、间距层级和当前软件交互。
真实窗口、字体回退、IME、VoiceOver、Retina、GPU 和发布签核仍单独验收。
默认 fixture、crawler-all-sources 离线场景、远程显式 opt-in 和现有键盘语义保持不变。
