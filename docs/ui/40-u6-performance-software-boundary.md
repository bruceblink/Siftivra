# U6 UI-036 性能软件边界

状态：**已有软件边界证据；UI-036 继续 `NOT_RUN`**。本记录只说明有界虚拟列表和布局状态的回归结果，不把 Rust 单元测试或 headless CPU 操作时间写成发布性能通过。

## 1. 已覆盖的软件行为

当前软件测试覆盖以下可重复边界：

- `siftivra_core::virtual_feed::VirtualFeedWindow` 在 `3,000` 和 `10,000` 行上保持可见范围有界。
- 固定高度列表的滚动位置、anchor 往返、插入、过滤和删除不会产生越界偏移。
- 桌面 `10,000` 行过滤回归保持有界渲染范围，不把完整 Feed 快照提交给渲染器。
- 当前代表性窗口尺寸、四个 workspace 和 Dark/Light 状态保持正的 Feed 列宽；最小窗口尺寸仍使用紧凑布局。

这些测试使用合成数据和固定几何参数。它们证明状态和几何边界，不证明真实 Rune 原生挂载、GPU 绘制或显示器帧时间。

## 2. 当前执行证据

环境：macOS Apple Silicon，Rust stable `1.100.1`，当前应用候选代码基线 `53bb738`。

```text
cargo test -p siftivra-core --test virtual_feed_u02 --locked -- --test-threads=1
2 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked \
  ten_thousand_filtered_rows_keep_virtual_render_range_bounded -- --test-threads=1
1 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked \
  ui_layout::tests::representative_sizes_keep_a_nonzero_feed_column_for_each_workspace_and_theme \
  -- --test-threads=1
1 passed; 0 failed
```

## 3. UI-036 尚未完成的项目

UI-036 要求目标 release 构建在同一设备和同一 fixture 上进行端到端测量。当前没有以下证据：

- `input → present` 的真实 p50/p95/p99/max 和 60 Hz 掉帧率；
- 真实 Rune renderer、GPU、显示器刷新率和 backing scale 记录；
- 30 来源、3,000/10,000 行压力下的首条可见、交互反馈和恢复时间；
- CPU、GPU、内存、任务数量、功耗和持续更新期间的原始 samples；
- 与批准基线交替运行的至少 10 对冷暖样本，以及每个交互至少 7 对样本。

因此，当前软件回归不能把 UI-036 从 `NOT_RUN` 改为 `PASS`。Headless 几何测试和单次 CPU timing 不能代替发布性能证据。

## 4. 后续最小输入

重新打开 UI-036 前，需要先固定：

1. 目标 release 构建、Rust/Rune revision、renderer、设备和刷新率；
2. 3,000/10,000 行及 30 来源的固定 fixture、随机种子和更新频率；
3. 输入、首条可见、呈现、恢复、资源和功耗采样格式；
4. 基线与候选的交替运行顺序、冷启动/暖启动数量和原始样本保存位置。

完成这些前置条件后，才能运行 release 端到端压力并由人工审查原始样本。性能失败或环境不可比时，保留 `NOT_RUN` 或记录实际失败，不删除慢样本。
