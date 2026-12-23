# U6 UI-036 软件性能探针

状态：**软件探针已实现并通过回归；UI-036 继续 `NOT_RUN`**。

本切片增加 `siftivra-core` 的 `virtual_feed_performance` example。探针只测量
`VirtualFeedWindow` 的状态和几何操作。它不启动 Rune 窗口，不绘制显示帧，不访问网络，
也不采集 GPU、显示器刷新率或进程资源。因此，探针输出不能替代 UI-036 要求的 release
`input → present` 证据。

## 固定输入和输出

- 行数：`3000`、`10000`。
- 固定操作：`visible_range`、`anchor_restore`、`snapshot_transitions`。
- 每项操作：预热 `20` 个 batch，采样 `128` 个 batch；每个 batch 执行 `256` 次操作。
- 输出字段：`scope=software_state_geometry_only`、profile、`unit=nanoseconds_per_operation`、
  `batch_size=256`、每个 batch 的原始 `batch_samples_ns`、每次操作的平均 `samples_ns`、
  `p50/p95/p99/max`、checksum 和固定输入描述。
- 无新增 Cargo 依赖，统计使用标准库 `Instant` 和排序后的 nearest-upper rank。

## 执行证据

环境：macOS Apple Silicon，`aarch64-apple-darwin`，Rust stable `1.100.1`；探针运行前的产品代码父提交为
`a2d60d6263a2d8c0833b92aca8266783eb48ee5c`。本切片新增 example，不改变桌面 UI；提交后应重新运行
probe，并将新候选 SHA 和新 raw artifact SHA 绑定到最终记录。

```text
cargo fmt --all -- --check
cargo test -p siftivra-core --example virtual_feed_performance --locked -- --test-threads=1
2 passed; 0 failed
cargo clippy -p siftivra-core --all-targets --locked -- -D warnings
passed
cargo test -p siftivra-core --locked -- --test-threads=1
45 passed; 0 failed
cargo run -p siftivra-core --example virtual_feed_performance --release --locked
```

本次 release probe 的完整 JSON 原始样本保存在隔离临时文件
`/tmp/siftivra-ui036-probe.json`，大小 `7195` bytes，SHA-256：
`6875518f5e3dc866de9452bfeb9bbede9ef8666c2fdcc5ddef40497db2a0ed09`。

本次运行摘要如下。数值单位为纳秒；这些数值只描述当前机器上的 core 几何操作。

| 行数 | 操作 | p50 | p95 | p99 | max |
| ---: | --- | ---: | ---: | ---: | ---: |
| 3000 | `visible_range` | 31 | 36 | 38 | 40 |
| 3000 | `anchor_restore` | 22 | 26 | 28 | 30 |
| 3000 | `snapshot_transitions` | 22 | 26 | 28 | 30 |
| 10000 | `visible_range` | 27 | 32 | 34 | 34 |
| 10000 | `anchor_restore` | 19 | 22 | 24 | 28 |
| 10000 | `snapshot_transitions` | 8 | 10 | 11 | 11 |

## 验收边界

该探针没有证明以下内容：

- Rune renderer 的真实挂载、窗口输入到显示器呈现的延迟和掉帧率；
- 真实字体、GPU、backing scale、显示器刷新率或功耗；
- 30 来源、持续更新、首条可见、恢复和资源趋势；
- 与批准候选的冷启动/暖启动交替样本。

因此，UI-036 继续保持 `NOT_RUN`。后续 release 性能验收必须保存同机同 fixture 的原始样本、
硬件 manifest 和可比较的基线；不能把本探针或单次 CPU timing 直接升级为发布通过。
