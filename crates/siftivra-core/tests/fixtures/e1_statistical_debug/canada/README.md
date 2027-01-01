# 加拿大劳动力调查调试样本

本目录供 E1 离线调试使用。两期调查的英文和法文来自统计局各自发布的页面。两种语言属于同一发布机构和同一次发布，不能算作独立佐证。两期统计时间不同。样本与冻结留出集的发布网址和统计月份均不同。

## 来源和文件

| 记录 | 官方标题 | 发布日期 | 原文 |
| --- | --- | --- | --- |
| `ca-debug-dec-en` | Labour Force Survey, December 2025 | 2026-01-09 | [英文](https://www150.statcan.gc.ca/n1/daily-quotidien/260109/dq260109a-eng.htm) |
| `ca-debug-dec-fr` | Enquête sur la population active, décembre 2025 | 2026-01-09 | [法文](https://www150.statcan.gc.ca/n1/daily-quotidien/260109/dq260109a-fra.htm) |
| `ca-debug-jan-en` | Labour Force Survey, January 2026 | 2026-02-06 | [英文](https://www150.statcan.gc.ca/n1/daily-quotidien/260206/dq260206a-eng.htm) |
| `ca-debug-jan-fr` | Enquête sur la population active, janvier 2026 | 2026-02-06 | [法文](https://www150.statcan.gc.ca/n1/daily-quotidien/260206/dq260206a-fra.htm) |

`title` 是页面标题。 `body` 依次保留从 Highlights／Faits saillants 到 Products／Produits 之前的报道正文标题和段落，包括正文中的专题段落。该范围内没有按字数截断。图、地图、表格及其说明，联合国可持续发展目标通用说明，读者说明、产品和联系方式属于单独的页面元素，未收入文本。记录不代表完整网页，也不包含这些附属内容。

提取时按页面顺序读取正文的标题和段落，保留行内文字，将 HTML 实体解码并将连续空白转为一个普通空格。用一个空格连接标题和段落，保存为 `reports.tsv` 的单行字段。 `seen` 使用发布日期模拟首次可见日，未记录实际采集时刻。 `event_day=-` 表示统计月份无法确定为事件发生日。 `version=1` 表示本地整理版本。 `complete=true` 仅适用于上述正文范围。以下校验值按 UTF-8 编码的 `title + LF + body + LF` 计算。

| 记录 | SHA-256 |
| --- | --- |
| `ca-debug-dec-en` | `6e4d0af486727dab8b7f66615e672de67e1a79cfebb750e0befc1d9cb86cee34` |
| `ca-debug-dec-fr` | `d0313723f54353d532f34bece9c71403635a3db95d60a4d9e78a64383e0c98af` |
| `ca-debug-jan-en` | `27f9045bcc2c7a4debca595013bd386b63a1522aa803d0ac21718dd2c2931979` |
| `ca-debug-jan-fr` | `71872d8856feba01257280b1e3aa8f61c3a472ad70440d87dfc09bb08992c93d` |

## 许可与署名

2027-01-01 核查 [Statistics Canada Open Licence](https://www.statcan.gc.ca/en/terms-conditions/open-licence)。许可覆盖统计局拥有或获许可的报告和文字，要求准确复制、注明出处且不得暗示统计局认可。第三方权利仍由其持有人保留。本目录仅使用统计局撰写的报道文字，未复制图表、标志、图片或第三方单独署名材料。两期正文提及美国关税或贸易需求时，保留统计局的原有叙述。引用的统计研究和调查也由统计局发布。

Source: Statistics Canada, Labour Force Survey, December 2025 (released 2026-01-09). Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey, January 2026 (released 2026-02-06). Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Adapted from Statistics Canada, Labour Force Survey, December 2025 and January 2026. This does not constitute an endorsement by Statistics Canada of this product.

## 冻结样本只读核查

核查 [冻结样本](../../e1_holdout/canada/README.md) 的七条原始摘录和对应官方页面。以下为出处关系，未修改冻结数据或标注。网址中的同一日期和项目字母对应同一次发布，语言后缀区分译文。 `gold.tsv` 为两次调试发布分别标记统计期和初始发布，未加入修订配对。

| 冻结记录 | 原始发布与判断 |
| --- | --- |
| `ca-aug-en`、`ca-aug-fr` | [2020-09-04 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/200904/dq200904a-eng.htm)、[法文](https://www150.statcan.gc.ca/n1/daily-quotidien/200904/dq200904a-fra.htm)。同次发布，均报告 2020 年 8 月全国就业月增 246,000，增幅 1.4%。 |
| `ca-sep-en`、`ca-sep-fr` | [2020-10-09 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/201009/dq201009a-eng.htm)、[法文](https://www150.statcan.gc.ca/n1/daily-quotidien/201009/dq201009a-fra.htm)。同次发布，均报告 9 月全国就业月增 378,000，增幅 2.1%。页面也提及 8 月，但主体统计期与 8 月发布不同。 |
| `ca-rev-en`、`ca-rev-fr` | [2021-01-25 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/210125/dq210125a-eng.htm)、[法文](https://www150.statcan.gc.ca/n1/daily-quotidien/210125/dq210125a-fra.htm)。两种语言是同次修订发布。正文明确比较 2020 年 8 月原估计 246,000（1.4%）和修订值 214,000（1.2%），因此与 8 月原发布存在修订关系。 |
| `ca-unknown-en` | [2021-02-05 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/210205/dq210205a-eng.htm)。摘录仅报告医疗保健和社会援助行业增加 19,000（0.7%）。完整页面属于 2021 年 1 月调查，但该摘录不能证明全国就业月度变化或对 2020 年 8 月数据的修订，相关关系保留未决。 |
