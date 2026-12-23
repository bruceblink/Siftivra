# U0.1 UI 离线基线证据

日期：2026-12-23

状态：U0.1 离线采集通过。证据目录位于 `/tmp/siftivra-u01-evidence-v3`，未复制到仓库，也未作为发布 artifact 提交。

## 固定环境

- 应用提交：`abeecc7`
- Rust：`1.100.1`，目标为 `aarch64-apple-darwin`
- Cargo：`1.100.1`
- 根锁文件 SHA-256：`4cc461cb2ecf0cef12806282c48d51a344e2c838a7466b34aca9877fb31ea2c0`
- Desktop 锁文件 SHA-256：`2836c0685821059af6c515ac4cf7c22ed6668a6103cb568d5dc9ccf512a8e754`
- `sandbox-exec` 可用
- 采集使用隔离临时 HOME、临时目录和无网络策略

采集目录保存了 `network-positive` 与 `network-denied` 控制记录。实际场景在网络拒绝策略下运行。没有读取真实配置，也没有访问真实服务。

## 采集命令

```sh
cargo build --manifest-path apps/desktop/Cargo.toml --locked --target-dir apps/desktop/target
cargo metadata --manifest-path apps/desktop/Cargo.toml --locked --format-version 1 > /tmp/siftivra-u01-metadata-v3.json
python3 apps/desktop/tests/visual/capture.py \
  --binary apps/desktop/target/debug/siftivra-desktop \
  --metadata /tmp/siftivra-u01-metadata-v3.json \
  --out /tmp/siftivra-u01-evidence-v3
```

采集器生成了 `refreshed`、`selected` 和 `history-fixture` 场景，覆盖 `1920x1080`、`1280x820`、`960x640` 和 `720x480`。`1280x820` Feed 场景重复运行 5 次。

## 结果

- manifest 状态：`PASS`
- 场景数：16
- 所有 PNG 和 tree 检查通过
- 所有 tree `warnings` 为空
- `1280x820` Feed 重复采集的 `changed_pixels` 均为 `0`
- `1280x820` Feed 重复采集的 `geometry_equal` 均为 `true`
- manifest SHA-256：`b8dfcd3ce9d0540e1ddb2e301b48bbe5d8dc56bdecf22f97404c898a0974449`

采集目录包含每个场景的 PNG、tree、metadata、输入记录、stdout、stderr 和命令记录。该目录位于 `/tmp`，系统清理或重启后可能消失。manifest SHA 只用于本次结果核对。

## 验收矩阵状态

| 用例 | 状态 | 证据 |
| --- | --- | --- |
| UI-001 锁文件与版本 | PASS | 应用 SHA、Rust/Cargo 版本、两份锁文件 SHA 和采集 manifest |
| UI-002 根与桌面工作区质量检查 | PASS | 当前应用提交上的 fmt、check、strict Clippy 和 workspace/desktop tests 记录 |
| UI-003 截图可重复性 | PASS | 16 个 PNG/tree，`warnings=[]`，1280×820 重复差异为 0 |
| UI-004 视觉检查负样本 | PASS | `python3 -m unittest discover -s apps/desktop/tests/visual -v`，17 个测试通过 |

UI-001 至 UI-004 的状态只适用于提交 `abeecc7` 和本记录中的工具链、锁文件、主机及临时证据目录。它们不代表 U0 阶段整体完成。

## U0.2 未完成项

以下项目仍为 `NOT_RUN`，不能从本次 headless 采集推断通过：

- 当前 Rune rev 与候选 rev 的同场景 A/B 实验
- 系统字体、CJK、日文、emoji 和组合字符回退
- IME、真实原生焦点和 Retina 1x/2x 窗口检查
- 独立组件的圆角、焦点、主题切换和嵌套滚动 probe
- 3000/10000 条目、动态高度、插入、删除和滚动锚点实验
- Rune Kit 组件逐项复用、包装、缺失和许可记录

本记录中的 headless 输出只证明离线场景的结构和重复采集结果。原生窗口、字体和输入法仍需在 U0.2 的独立实验中取得证据。
