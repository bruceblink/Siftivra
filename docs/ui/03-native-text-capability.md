# U0.2 原生窗口、文字与缩放能力记录

日期：2026-12-23（Asia/Hong_Kong）  
状态：**原生证据未取得；受控启动检查完成；相关用例保持 `NOT_RUN`**。

本记录不把 headless 截图、源码声明或进程启动写成原生窗口验收通过。它只记录本机可执行的边界，以及未能取得的字体、输入法、焦点和缩放证据。

## 1. 固定环境

| 项目 | 记录 |
| --- | --- |
| Siftivra 提交 | `300fd2086cbc3a94ef459b2e05c06b6d1ac3fe37` |
| Rune rev | `32ca207562f0f043d00773373f914f389ac7dc34` |
| Rust | `1.100.1`，`aarch64-apple-darwin` |
| 桌面二进制 | `apps/desktop/target/debug/siftivra-desktop` |
| 二进制 SHA-256 | `8815bb05023c9303b61b429e5d8901f40e2ffd77a9f849f290ff2043cc275732` |
| macOS | Darwin 27.2.0，Apple M5 Pro |
| 显示器 | 内置 Liquid Retina XDR，`3456x2234` |

## 2. 受控启动检查

使用隔离的临时 `HOME` 启动桌面二进制，未设置 `SIFTIVRA_STORAGE_PATH`，未访问真实服务。进程启动后约三秒仍存活；标准错误只记录 Rune 首帧耗时提示：

```text
rune: first frame took 370 ms (setup 46 ms, init 2 ms, first view 52 ms, window and GPU 269 ms)
```

随后通过 `screencapture -x` 取得系统屏幕 PNG，命令退出码为 `0`，尺寸为 `3456x2234`，SHA-256 为 `3911700677b48401ed95cf6114864dc430098deac9e15f456d2cf8a640083541`。该文件保存在 `/tmp/siftivra-native-screen.png`，没有提交到仓库。截图只能证明系统截图命令成功，不能证明 Siftivra 窗口内容、布局或文字字形。

## 3. 原生工具限制

本轮尝试使用 Computer Use 读取原生窗口：

- `cua.getState()` 返回 `Native apps: App discovery timed out`。
- `cua.listApps()` 没有返回 Siftivra 进程。当前二进制是未打包的 Mach-O 可执行文件，不是可被 Computer Use 绑定的应用 bundle。
- `cua.getApp("Siftivra · prototype")` 和 `cua.getApp(<debug binary path>)` 均返回 `Invalid app`。

因此，本轮没有可靠的 AX 树、真实窗口坐标、原生焦点状态或键盘/输入法交互记录。为避免把系统屏幕截图误当作 UI 证据，下面项目全部保持 `NOT_RUN`。

## 4. 能力状态

| 能力 | 状态 | 证据与边界 |
| --- | --- | --- |
| CJK、日文、emoji、组合字符显示 | `NOT_RUN` | 没有可绑定的原生窗口，也没有完成包含这些字符的 Rune 组件 probe |
| 系统字体与 Rune 字体回退 | `NOT_RUN` | 系统报告有 369 个字体文件，但字体枚举不等于实际字形选择 |
| IME 候选、确认和取消 | `NOT_RUN` | 没有可靠的可编辑原生控件焦点 |
| native focus、键盘焦点环、辅助技术树 | `NOT_RUN` | Computer Use 未能绑定窗口；未执行 VoiceOver |
| Retina 1x/2x 原生窗口 | `NOT_RUN` | `system_profiler` 只证明显示器为 Retina；未取得同一应用窗口的 backing scale 和截图对照 |
| 关闭/重开与真实窗口生命周期 | `NOT_RUN` | 仅完成一次受控启动后结束进程，未取得原生生命周期事件证据 |

## 5. 已有 headless 替代证据

`docs/ui/00-baseline.md` 和 `docs/ui/01-rune-capability.md` 已记录离线 headless 场景的结构、重复截图和 `warnings=[]` 结果。这些结果只覆盖软件结构和渲染输出，不能替代本记录中的原生能力验收。

## 6. 后续边界

U0.2 不因本记录通过而完成。需要可绑定的 macOS 应用 bundle 或专用原生 runner，才能继续执行字体、IME、native focus、Retina 和真实窗口生命周期检查。当前没有修改生产 UI、Rune 版本或 Cargo 锁文件。
