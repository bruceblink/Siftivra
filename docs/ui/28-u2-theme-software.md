# U2 主题切换软件证据

状态：**软件 PASS（app SHA `6c5f95c`）；真实系统主题监听和原生发布验收未执行**。

## 范围

本切片验证显式 `Appearance::{Dark, Light}` 切换不会改变桌面工作状态：

- Feed 快照和选中文章保持不变；
- 来源选择和远程 endpoint 文本保持不变；
- 当前文章的 `ReadingStatus::Saved` 保持不变；
- 在途远程 loading、pending receiver 和取消/fencing 状态保持不变；
- 现有 headless 矩阵继续验证 `theme-toggle`、`feed-items`、`detail-inspector` 的 key、role 和 focusable 属性。

测试只使用本地合成 Feed 和受控线程，不连接真实服务、不写入用户 profile。

## 回归测试

新增 `theme_tests::appearance_toggle_preserves_feed_reading_and_pending_remote_state`，在远程 worker 已开始且仍处于 `RemoteLoading` 时依次切换 Light/Dark，断言 Feed、选中项、来源、Saved 状态、endpoint、状态和 pending receiver 均保持不变。取消后使用完成信号回收测试 worker。

验证命令：

```bash
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked theme_tests -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
git diff --check
```

结果：定向测试 `1/1` 通过，桌面严格 Clippy 通过。
整合后的桌面全量测试为 `161/161`，软件证据绑定 app SHA `6c5f95c`。

## 边界

该证据只覆盖软件状态和显式主题切换。macOS System appearance 监听、真实窗口焦点、字体回退、IME、VoiceOver、Retina 和发布 golden 仍未执行。UI-010 已在机器矩阵记录为软件 `PASS`；该状态不代表 U2 整体完成。
