# UI-005 Rune A/B 当前应用软件证据

状态：**软件 PASS**。本记录只覆盖当前应用候选的离线 headless A/B 软件结果。

## 固定版本与候选版本

| 项目 | 值 |
| --- | --- |
| 应用候选 SHA | `bce2526` |
| 固定 Rune revision | `32ca207` |
| 候选 Rune 父提交 | `974f808` |
| 场景 | `refreshed` |
| viewport | `[960, 640]` |

## A/B 输出

固定 Rune 与候选父提交均生成同一 `refreshed / 960x640` 输出：

- PNG SHA-256：`094379a8bba05311d4a4f9a4c149024b02591f7372cd035ab91936b40e240ef7`
- tree SHA-256：`10752689fccdf62dadcf0d055e6f4720a11d4c3c356f75bbd79df931b1fe737c`
- 固定版本与候选版本的 PNG/tree bytes equal。
- 结构树 `warnings=[]`。
- viewport 为 `[960,640]`。

上述结果证明当前应用候选在该场景下的固定 Rune 与候选父提交输出一致，因此 UI-005 的软件 A/B 子项为 PASS。

## 验收边界

本记录不证明以下能力，均保持未验证：

- native window
- native focus
- font fallback and glyph coverage
- IME
- Retina
- performance
- golden approval

因此，本记录只更新 UI-005 的软件 PASS 证据，不表示 U0.2 或 U0 整体完成。
