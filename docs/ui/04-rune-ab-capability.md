# U0.2 Rune 固定版本与候选版本 A/B 记录

日期：2026-12-23（Asia/Hong_Kong）  
状态：**A/B headless 对比通过；U0.2 整体仍未完成**。

本记录只比较 Siftivra 当前固定 Rune revision 与其直接父提交。候选构建在 `/tmp` 的独立副本中执行，未修改 Siftivra 的 `Cargo.toml`、`Cargo.lock`、源码或生产版本。该记录不替代原生窗口、字体、IME、Retina、可访问性和虚拟列表压力实验。

## 1. 固定环境

| 项目 | 固定版本或结果 |
| --- | --- |
| Siftivra 工作树提交 | `300fd2086cbc3a94ef459b2e05c06b6d1ac3fe37` |
| 固定 Rune revision | `32ca207562f0f043d00773373f914f389ac7dc34` |
| 候选 Rune revision | `974f808cfceb4dee911c2a258c42007a3c206d69`（固定提交的直接父提交） |
| Rust | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| Cargo | `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| 主机目标 | `aarch64-apple-darwin` |
| 固定版本 desktop lock SHA-256 | `2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754` |
| 候选版本临时 lock SHA-256 | `975c640ff2fc9ef6df2ea2bee95840ed89c3dab3113064fb9ed5442c7a966760` |
| 临时目录 | `/tmp/siftivra-u02-ab.08j0UO` |

候选提交来自同一个 Rune git checkout，位于固定提交的父节点。选择父提交是为了避免引入未审查的远端分支，同时保持 A/B 只改变 Rune revision。

## 2. 隔离操作

将当前仓库复制到 `/tmp/siftivra-u02-ab.08j0UO`，排除 `.git` 和 `target`。仅在临时副本中将 `apps/desktop/Cargo.toml` 的 Rune revision 改为候选提交，并执行：

```sh
cargo update --manifest-path /tmp/siftivra-u02-ab.08j0UO/apps/desktop/Cargo.toml \
  -p rune --precise 974f808cfceb4dee911c2a258c42007a3c206d69 --offline
```

该命令退出码为 `0`。临时副本的所有 Rune 相关 lock source 均指向候选 revision。固定版本仍使用工作树的原始 lock；工作树 `git status --short` 没有被该实验改变。

## 3. 同场景执行

两个版本使用同一场景和参数：

```sh
cargo build --manifest-path <checkout>/apps/desktop/Cargo.toml --locked \
  --target-dir <isolated-target>

<binary> --scene refreshed --size 960x640 --chrome --at 0.5 \
  --snap <evidence>/refreshed.png --tree <evidence>/refreshed.json
```

固定版本和候选版本的 build 退出码均为 `0`。两个 probe 退出码均为 `0`。两份 tree 的 viewport 均为 `[960.0, 640.0]`，scale 均为 `2.0`，`warnings` 均为 `[]`。

### 证据哈希

| 证据 | 固定版本 | 候选版本 |
| --- | --- | --- |
| 二进制 SHA-256 | `202564447ec401fc1afb958b8c934c6c0f1f535f14cd1f2f074c459587dff478` | `c99d0202400491d65cb73c4f3b9f1ca6145a383fb23300ffd284dc3cea3dda33` |
| `refreshed.png` SHA-256 | `dc9d2e892a733cda4d255f052f602a76bfd3819fff3e64ac46369e250bb86fe5` | `dc9d2e892a733cda4d255f052f602a76bfd3819fff3e64ac46369e250bb86fe5` |
| `refreshed.json` SHA-256 | `fd181c77efdc407dc54ad9fe5056630e661aaff6363ab4465a70cb016e87d858` | `fd181c77efdc407dc54ad9fe5056630e661aaff6363ab4465a70cb016e87d858` |
| probe stderr SHA-256 | `9b842c89a999d91fa15338ebe5e56f97982656b81ff90d941bcf7869545f333b` | `b2fb155effacc682a58e26a68cc5e8d29b6fe31400de2d8bc81269ad43214b63` |

`cmp` 对两份 `refreshed.png` 和两份 `refreshed.json` 均返回 `0`；JSON 结构比较结果为 `True`。因此，在该离线场景中，候选 revision 没有产生可见像素或布局树差异。stderr 只包含预期的 chrome 交通灯覆盖提示和帧统计；该提示不影响 tree `warnings`。

## 4. 结论

- **PASS（范围限定）**：固定 revision 与候选父提交都可以在独立临时目录构建，并在 `refreshed / 960x640 / chrome / at=0.5` 场景生成相同 PNG 和 tree。
- **未作版本升级决策**：本次只证明候选提交在该场景可构建且输出相同。生产依赖仍固定在 `32ca207`，没有改变任何 lock 或版本。
- **未执行**：候选版本的原生窗口、字体回退、CJK/日文/emoji、组合字符、IME、native focus、Retina、主题、嵌套滚动、可访问性树和 3000/10000 虚拟列表压力。
- **U0.2 状态**：A/B 子项取得有限 headless 证据，但 U0.2 整体仍为未完成，不能进入 U0.3 或 U1 阶段验收。

