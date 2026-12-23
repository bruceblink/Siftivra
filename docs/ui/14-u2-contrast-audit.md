# U2 语义 token 对比度审计

日期：2026-12-23（Asia/Hong_Kong）
状态：**候选 token 对比度检查通过；Rune 输出和原生 golden 仍未完成**。

本审计使用 [U1.1 Design Tokens V1.0](07-u1-design-tokens.md) 的十六进制候选值，计算 WCAG 相对亮度对比度。它不替代 Rune 抗锯齿、透明叠层、实际字体或原生 golden 检查。

## 1. 可重复命令

```sh
python3 docs/ui/contrast_audit.py > /tmp/siftivra-u2-contrast.json
echo $?
```

本次退出码为 `0`。脚本只使用 Python 标准库，不访问网络，不读取用户配置。

## 2. 结果

| 主题 | 前景/背景 | 比值 | 阈值 | 结果 |
| --- | --- | ---: | ---: | --- |
| Dark | `content.primary/surface.default` | 15.080 | 4.5 | PASS |
| Dark | `content.secondary/surface.default` | 6.745 | 4.5 | PASS |
| Dark | `content.quiet/surface.default` | 4.675 | 4.5 | PASS |
| Dark | `accent.on/accent.primary` | 5.080 | 4.5 | PASS |
| Dark | `accent.text/surface.default` | 13.599 | 4.5 | PASS |
| Dark | `status.danger/status.dangerSurface` | 7.711 | 4.5 | PASS |
| Dark | `status.success/surface.default` | 9.043 | 4.5 | PASS |
| Light | `content.primary/surface.default` | 16.892 | 4.5 | PASS |
| Light | `content.secondary/surface.default` | 5.796 | 4.5 | PASS |
| Light | `content.quiet/surface.default` | 4.855 | 4.5 | PASS |
| Light | `accent.on/accent.primary` | 5.080 | 4.5 | PASS |
| Light | `accent.text/surface.default` | 8.754 | 4.5 | PASS |
| Light | `status.danger/status.dangerSurface` | 5.762 | 4.5 | PASS |
| Light | `status.success/surface.default` | 6.187 | 4.5 | PASS |

## 3. 修正内容

- `content.quiet` 调整为 `#82878F`（Dark）和 `#6C727A`（Light），保持低层级文字但达到普通文字阈值。
- `accent.primary` 调整为 `#2E6FBE`，保留蓝色方向并使白色控件文字达到阈值。
- Light `status.success` 调整为 `#1B6F40`。
- 浏览器原型同步 `--quiet`、`--blue` 和 success 指示点；Rune adapter 同步使用对应深蓝 accent 和白色 `accent_text`。

修正后重新运行软件输出：

- `ui-gallery/1280x800` PNG SHA-256：`beb239e9dc18b9a7d732f373d11d9168f19c459d18c502c705ec8b7eb7b95cb1`。
- `ui-gallery/1280x800` tree SHA-256：`31b3a565ac5b955816296d4e57e95933956f94b9ead5ac10f73ce5e2b180ed97`。
- `light/960x640` PNG SHA-256：`2959725105579a01e3b145ec48a42ec8d4eea4e4e392dd4749eabfd2d7e6cf`。
- `light/960x640` tree SHA-256：`6f68c5bf6a07eaa1e76d834f6da54ebb5931d07df12024f8501d3c1cc9fe99da`。
- 两份 tree 均为 `warnings=[]`；`--chrome` 交通灯与品牌块提示仍属于装饰层边界。

## 4. 剩余边界

- `focus`、透明叠层、图标边界和真实 Rune 字形仍为 `NOT_RUN`。
- 本审计只证明候选 token 的静态对比度。浏览器截图、Rune 渲染和原生平台 golden 必须单独复核。
- UI-009 的候选 token 子项通过；U2 仍未完成，因为组件交互、Rune Kit 运行决策和原生证据尚未全部完成。
