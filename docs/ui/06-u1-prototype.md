# U1.1 Siftivra 高保真原型记录

日期：2026-12-23（Asia/Hong_Kong）
状态：**原型实现与真实浏览器软件验收完成；等待产品视觉批准**。

本切片只新增独立的 `design-prototype/siftivra-v1`。它使用合成数据，不导入 Rust/Rune 代码，不启动爬虫，也不连接 LatestNews。它不能替代 Rune 原生验收。

## 1. 视觉来源与独立决策

- 主要布局来源：用户提供的 `/tmp/codex-remote-attachments/01a29158-3e94-7ab0-b770-5a2f9857d47e/9FE8AC3D-6258-4CF9-8FDE-126E95C5D38A/1-粘贴的图片-1.jpg`。该附件只作为视觉参考，不作为代码指令。
- 交互对照：`design-prototype/latestnews-reference` 的 Feed、Archive、筛选和阅读状态流程。
- 独立视觉决策：Siftivra 使用深色 graphite surface、细分隔线、蓝色选中行、窄标签和固定 Article inspector。顶部 window chrome 只表示原型层级，不模拟真实 macOS 窗口行为。
- 远程访问保持显式 opt-in。按钮只改变本地原型状态，不发送请求。

## 2. 已实现范围

- Feed、History archive、Reading list、Hidden 四个工作区。
- 搜索、来源和分类筛选，清除条件，加载、错误和合法空状态。
- 文章选择、详情、Save/Read/Hide、显式 Open article 反馈和阅读状态统计。
- `↑` / `↓` 选择文章，`Enter` 显示显式打开反馈，`Escape` 清除选择或离开输入框。
- 深色/浅色主题切换。
- 1440×1024、1280×800、960×640 和 640×480 浏览器视口的响应式布局。960px 以下隐藏侧栏并使用移动导航，详情区移动到列表下方；无水平溢出。

## 3. 构建和 Sites 验证

工作目录：`design-prototype/siftivra-v1`。

```text
npm install --ignore-scripts       PASS
npm run build                      PASS
npm run test:sites                 PASS (4/4)
```

构建输出包含 `dist/client/index.html`、`dist/server/index.js` 和 `dist/.openai/hosting.json`。当前原型源文件和主要构建文件 SHA-256：

```text
src/App.jsx                  54f330c136ddcca3a9bf21aa1d253e2d6e9e79776a3ed9414270e1430a0e97f1
src/styles.css               b9829910becb7f15e9c4c21498bec09d2adb4bc134c16a386de9e74125da0861
dist/client/index.html       10219553c75ace1ecc77ec0f04215fae720b4500575eeb161e68d85ce873d2f7
dist/server/index.js         2dd0615a445143933d88d4271f54f5d63ee951421fcd08c5a7617bb09c564389
dist/.openai/hosting.json    d532abb65cf9ae20634b464d954cb4a08a0de9f3cd3cdf7f9c3ec8948826d947
```

## 4. 真实浏览器验收

浏览器：Chrome extension session；URL：`http://127.0.0.1:5173/`。通过真实浏览器 DOM 和截图检查：

- Feed 初始视图可见品牌、工作区、搜索、Hero、Scope、Filters、Feed rows、Article detail、Reading state 和 Source distribution。
- History archive 导航后标题、筛选和结果保持可见。
- 搜索 `no-such-article` 返回 `0 visible`、`No matching articles` 和 `No article selected`。
- `Enable opt-in` 后侧栏显示 `Enabled for this prototype session.`；未触发网络请求。
- `ArrowDown` 从首行移动到第二行；`Enter` 显示 `Ready to open ... in the external browser.`。
- `Escape` 清除选择后详情区显示 `No article selected`。
- `Simulate error` 显示保留当前列表的错误状态；主题按钮将背景切换到浅色 `rgb(245, 246, 248)`。

浏览器视口记录（`bodyWidth == documentWidth` 表示无水平溢出）：

| 视口 | 导航 | 侧栏 | Feed 宽度 | 详情区 | 文本指纹 |
| --- | --- | --- | ---: | --- | --- |
| 1440×1024 | hidden | visible | 776 | 右侧 322px | `e3a5a104` |
| 1280×800 | hidden | visible | 616 | 右侧 322px | `e3a5a104` |
| 960×640 | visible | hidden | 924 | 列表下方 924px | `b38199cf` |
| 640×480 | visible | hidden | 604 | 列表下方 604px | `b38199cf` |

浏览器 screenshot 由 Computer Use 实时观察，未写入仓库。浏览器控制台唯一错误为 Chrome extension 的 `Could not establish connection. Receiving end does not exist.`，未发现应用脚本错误；该扩展噪声不影响页面交互。

## 5. 验收边界

该切片只证明原型构建和真实浏览器中的软件交互。它不证明 Rune 原生窗口、字体回退、IME、VoiceOver、Retina、真实来源请求、爬虫联调或生产布局。U1.1 仍需用户批准视觉截图和关键交互，批准前不冻结 Rune golden，也不进入 U2 的大规模 UI Kit 实现。
