# U2 UI-015 候选 golden 软件记录

状态：**软件视觉基线已批准（app SHA `b37b056`；批准时间 UTC `2026-12-23 06:26:30`）**。用户已批准本记录中的 14 个产品 headless captures 作为 UI-015 软件视觉基线。

## 固定环境

- app SHA：`b37b05649610769d43bd4295f95e891fe528c857`
- Rune revision：`32ca207562f0f043d00773373f914f389ac7dc34`
- Rust：`1.100.1`，`aarch64-apple-darwin`
- 捕获工具：`apps/desktop/target/debug/siftivra-desktop`
- 输出目录：`/tmp/siftivra-u2-golden-candidate.q9Ova9`
- 产品场景 manifest：`/tmp/siftivra-u2-golden-candidate.q9Ova9/manifest-product.json`
- manifest SHA-256：`f481d4ffbe2dac8234de8dccf3626e48c98b5842449a6f6fcd52efd94118e36e`

## 捕获范围

产品场景共 `14` 个 PNG/tree 对：`refreshed`、`light`、`history-fixture` 使用
`1920×1080` 和 `960×640`；另有 `refreshed` 通过 `Down` 脚本生成的 selected 场景，覆盖两个尺寸。
每个捕获使用 `--scale 1 --settle --at 0.5 --chrome`。所有纳入 manifest 的结构树均为
`warnings=[]`，PNG 非空，viewport 与命令尺寸一致。

代表性 SHA-256：

| 场景 | PNG | tree |
| --- | --- | --- |
| refreshed / 1920×1080 | `526cd413d979b22695b33de6c3e2471be075180299ced7dcdb1c1de2ca407dea` | `fc48f496b8ac50d036077c305591935a4a1e4c815a6ead8bd0153f1f029a5bc0` |
| refreshed / 960×640 | `094379a8bba05311d4a4f9a4c149024b02591f7372cd035ab91936b40e240ef7` | `10752689fccdf62dadcf0d055e6f4720a11d4c3c356f75bbd79df931b1fe737c` |
| selected / 1920×1080 | `359cfdf84959577baf17094ff744e87f1e0140ff1993e1df8d3bd917ec6f3395` | `7accb67f1859eea13b353075effe40652aae8a2903bebd7636c61248b4c051b0` |
| selected / 960×640 | `203c04b4e17a0ba407917e8f474600120fc3b6394e90ff2c4ea70fafd5b326a7` | `d4415db59bd98f1a7ed08262f10f1afee0b95721e5104407fb6e8ddecba25449b0` |

## 实际限制

- `--theme dark|light` 是系统外观参数。`refreshed` 和 `history-fixture` 的应用外观仍由
  `State::default` 控制，因此两种系统参数产生相同应用主题；`light` scene 才会调用应用的 Light 状态。
- `ui-gallery` 未纳入产品 manifest。候选截图生成时，`ui-gallery` 在 `960×640` 报告
  `overflow: ui-gallery/gallery-buttons/gallery-button-loading 36.0pt past its parent`；
  该问题已由 `5816c07` 修复，`docs/ui/32-u2-gallery-responsive.md` 记录了
  `1920×1080` 和 `960×640` 的 tree validator PASS。该修复不改变本次已批准的产品 manifest。

## 人工批准记录

- 批准人：用户
- 批准时间：`2026-12-23 06:26:30 UTC`
- 批准范围：14 个产品场景 PNG/tree、布局层级、颜色方向和当前软件视觉基线。
- 不包含：`ui-gallery` 独立组件场景的人工 golden 签核、真实窗口、字体回退、IME、VoiceOver、Retina、GPU 绘制和发布签核。

## 三栏参考布局批准

用户在 `2026-12-23 09:11:35 UTC` 批准了提交 `2ecd9bc` 的三栏参考布局作为新的 UI-015 软件视觉基线。
该候选使用 `refreshed` 本地合成 fixture，包含以下软件证据：

- `1920×1080` PNG SHA-256 `6ebd9cad310856b894399f070fb7ec3306bf525b46098f46637593a5751ea43`
- `960×640` PNG SHA-256 `02b90c41cddbe894655bf9c22ce0964a97955b15110f4f22bf5fc30e5d74d019`
- 两个结构树 `warnings=[]`，viewport 与命令尺寸一致，Rune `--chrome` 输出为 `0 overlapping elements`
- desktop `164/164`、workspace tests、workspace strict Clippy 和格式检查通过

该批准更新产品使用的参考布局方向。原 `b37b056` 的 14 个产品 captures 和 manifest SHA 保留为历史 golden 证据，未被覆盖。

## 验收边界

这些文件证明当前软件 headless 输出可重复生成，并已获得用户对软件视觉基线的批准。它们不证明真实窗口、
字体回退、IME、VoiceOver、Retina、GPU 绘制或发布平台验收。`ui-gallery` 不属于本次批准的产品 manifest；
其窄窗口溢出已由 `5816c07` 修复并在 [U2 gallery 响应式证据](32-u2-gallery-responsive.md) 中验证。
