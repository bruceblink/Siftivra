# S2 Feed 来源类型筛选验收记录

## 候选与范围

- 代码候选 `a90f76a873b927f0367360f3bd085fa8225a5a60`，环境为 macOS ARM64、Rust `1.100.1`。
- 类型筛选使用当前 Feed 显示快照中的代表来源。Normal、Hottest 和 Realtime 对应来源目录中的类型。启用来源的别名类型冲突或来源信息缺失时归入 Unknown。
- 筛选与栏目、来源和搜索条件共同作用于已加载文章。切换类型不发送 HTTP 请求，也不向服务传递类型参数。宽窗口中栏目与类型并排，窄窗口中纵向排列。

## 软件验证

| 检查 | 结果 |
| --- | --- |
| 独立候选快照的 Desktop 格式、严格 Clippy、锁定构建和串行测试 | PASS，431/431 |
| 独立候选快照的视觉测试和 UI token 检查 | PASS，53/53，token 检查通过 |
| 原工作区包含额外文章身份回归的 Desktop 串行测试 | FAIL，431 通过，2 失败。两项身份回归仍保留在本地 |
| `git diff --check` | PASS |

独立候选快照位于 `/tmp/siftivra-type-candidate.5Vpk5v`。该快照包含已暂存的类型筛选代码及其已有测试。原工作区额外包含两项尚未提交的文章身份回归。两次测试均未跳过各自候选中的测试。

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml --all -- --check
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked --offline -- -D warnings
cargo build --manifest-path apps/desktop/Cargo.toml --locked --offline
cargo test --manifest-path apps/desktop/Cargo.toml --locked --offline -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py
git diff --cached --check
```

候选快照的测试日志位于 `/tmp/siftivra-type-candidate-tests.log`。原工作区使用 `cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1`，日志位于 `/tmp/siftivra-validation-20261225/type-final-full-with-identity.log`。失败项分别验证同 URL 不同 ID 的状态一致，以及同 ID 不同 URL 不继承状态。

## 原生窗口验证

真实 macOS ARM64 Rune 窗口使用 `127.0.0.1` 本地模拟服务。窗口中 All 显示 4 篇，Normal 显示 1 篇，Hottest 显示 2 篇，其中包括跨来源的代表文章，Realtime 显示 1 篇。切换类型未增加 HTTP 请求。宽窗口的两个控件并排显示。请求日志位于 `/tmp/siftivra-source-type-acceptance-20261225/requests.log`，测试服务已关闭。

上述模拟数据窗口验证使用较早的同功能布局候选。最终工作区 Debug 二进制 SHA-256 为 `159bd8baf8e8f30a26b1853d5272850f093f6129ee10621c6976b6b839cdc73b`。该版本的窗口验证确认 Escape 先关闭筛选菜单并保留文章选择，再按一次清除选择。该次窗口未重新执行模拟服务联调。

## 未完成范围

文章阅读身份仍待用户决定旧收藏的处理方式。真实服务、其他平台、桌面并行测试和完整 S2 尚未验收。上述通过结果只适用于类型筛选候选及列明的窗口操作。
