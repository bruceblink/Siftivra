# 加拿大劳动力调查修订证据

本侧车只记录加拿大统计局全国总就业的季节调整月度变化，单位为人数。统计期用该月第一天表示。事实来自既有英文归档页面，网址通过 `id` 关联冻结的 `e1_holdout/canada/reports.tsv`。页面译文不构成独立证据。原有报道和标注保持不变。

- [2020 年 8 月劳动力调查](https://www150.statcan.gc.ca/n1/daily-quotidien/200904/dq200904a-eng.htm)记录初值。
- [2020 年 9 月劳动力调查](https://www150.statcan.gc.ca/n1/daily-quotidien/201009/dq201009a-eng.htm)的开头同时提及 8 月旧值和 9 月新值。前者为重复引用，后者属于另一统计期。
- [2021 年 1 月 25 日历史修订](https://www150.statcan.gc.ca/n1/daily-quotidien/210125/dq210125a-eng.htm)明确比较 8 月原值和修订值。

`section` 定位到页面标题或开头段落，`evidence` 保留该处短英文片段，仅将网页不换行空格转换为普通空格。数字字段将千位分隔符去除，正值表示增加。`evidence_seen` 使用官方发布日期作为模拟首次可见日，无法证明实际抓取时间。未为法文或行业片段推断独立证据。`gold_edges.tsv` 独立保存人工核对的直接修订关系，生产匹配输入不读取该文件。

资料适用[加拿大统计局开放许可](https://www.statcan.gc.ca/en/terms-conditions/open-licence)。许可允许复制和发布该机构拥有权利的报告文字，要求注明来源，不表示机构认可。所选内容不含第三方文字、图像或标志。

Source: Statistics Canada, Labour Force Survey, August 2020. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey, September 2020. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey: Revisions, 2001 to 2020, January 25, 2021. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Adapted from Statistics Canada, Labour Force Survey, August and September 2020, and Labour Force Survey: Revisions, 2001 to 2020, January 25, 2021. This does not constitute an endorsement by Statistics Canada of this product.
