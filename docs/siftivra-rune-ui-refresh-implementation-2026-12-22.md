# Siftivra Rune UI 第一批重构记录

状态：已完成第一批视觉层级重构，保持现有数据状态和 opt-in 业务行为。

## 变更范围

- 来源栏和工作区导航使用细边框选中态，减少整块蓝色背景。
- Feed hero、命令条和详情检查器使用较小间距和低圆角表面。
- 默认 Feed 的远端地址、Discover 和 Connect 控件移动到侧栏的 `Remote opt-in` 上下文。
- 未选择文章时，详情检查器显示紧凑的 `Select an article` 空状态。
- Feed 行使用细边框选中态；阅读操作继续保留稳定 key、label 和显式事件。
- 详情检查器保留来源、时间、文章 ID、阅读状态、History 事件和安全外链动作。

## 保留的行为

- 默认场景继续使用离线 fixture，不启动真实网络任务。
- 远端连接和来源发现仍然需要显式 opt-in。
- 键盘上下选择、Enter 外链、Escape 清除选择、来源和标题筛选继续使用原有 State 边界。
- `960x640` 最小窗口、`1920x1080` 默认窗口和紧凑响应式分支保持不变。

## 验收

环境：macOS arm64，Rust stable `1.100.1`，`aarch64-apple-darwin`。

```sh
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-refresh-1920.png --size 1920x1080 --chrome --tree /tmp/siftivra-ui-refresh-1920.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-refresh-1280.png --size 1280x820 --chrome --tree /tmp/siftivra-ui-refresh-1280.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-refresh-960.png --size 960x640 --chrome --tree /tmp/siftivra-ui-refresh-960.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- --scene refreshed --snap /tmp/siftivra-ui-refresh-720.png --size 720x480 --chrome --tree /tmp/siftivra-ui-refresh-720.json
```

桌面串行测试为 `118/118`，strict Clippy 通过。四档 headless viewport 正确，tree `warnings=[]`，交通灯重叠为 `0`。该检查属于软件渲染证据；原生拖动尺寸、真实来源请求、权限批准和 source UI opt-in 仍未执行。
