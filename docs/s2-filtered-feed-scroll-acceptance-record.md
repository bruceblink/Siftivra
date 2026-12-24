# S2 筛选 Feed 滚动锚点验收记录

## 候选与范围

- 代码提交 `c240164826313c41790cfa05b7e1c2a0fd0b8a67`，环境为 macOS ARM64、仓库 Rust `1.100.1`。
- 刷新时使用与界面一致的筛选结果查找原文章。原文章消失时，使用原行号并限制在新列表范围内。Rune 执行一次滚动位置修正，保留刷新按钮的键盘焦点。
- 真实 Rune 运行时测试覆盖固定来源或栏目筛选下的插入、删除、连续刷新和行内偏移。常规交互保留原有动画。

## 软件验证

精确暂存索引导出的独立候选位于 `/tmp/siftivra-scroll-index.2lAl2N`。暂存文件与已测试候选逐项一致。该候选不包含工作区另行保留的两项文章身份回归。候选的全量测试未跳过测试项。

| 检查 | 结果 |
| --- | --- |
| Desktop 格式、严格 Clippy、锁定构建 | PASS |
| Desktop 串行全量测试 | PASS，433/433 |
| 视觉测试与 UI token 检查 | PASS，53/53，token 检查通过 |
| `git diff --cached --check` | PASS |

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --cached --check
```

主会话测试日志位于 `/tmp/siftivra-scroll-index-tests.log`。测试使用独立候选的桌面清单和目标目录。

## 原生窗口验证

使用 macOS ARM64 Rune 窗口和 `127.0.0.1:61885` 本地模拟服务。窗口二进制的 SHA-256 为 `df760739eb1b4b8845bf43f48b1e149d7b67767e014040a8048b4c1af0b13111`。选择 Hacker News 后滚动至 `hackernews article 09`。插入文章并刷新后，09 保持原位置。模拟服务删除 09 后再次刷新，10 出现在原位置。请求日志位于 `/tmp/siftivra-scroll-anchor-mock/requests.log`，服务已停止。

## 未完成范围

深度滚动后切换筛选，再删除原锚点或接近列表末尾的组合仍待验证。原工作区另有两项文章身份回归未通过，分别涉及同 URL 不同 ID 和同 ID 不同 URL。两项测试保留在工作区，等待文章身份与旧阅读记录处理方案的决定。完整 S2 尚未验收。
