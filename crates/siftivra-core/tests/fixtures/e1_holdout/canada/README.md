# 加拿大劳动力调查留出样本

本组仅用于 E1 离线留出评估。原文来自加拿大统计局的《每日》英文版和《Le Quotidien》法文版。数据与标注在检索评估前固定。`source=1` 表示同一发布机构，英法语译文共享证据出处，不能算作独立佐证。每行保留一段短摘录或段内片段，标题是编者提供的说明。`version=1` 是各归档页面的本地摘录版本。修订公告有独立网址，未伪造原网址的新版本。

## 许可和出处

核查日期为 2027-01-01。加拿大统计局的 [开放许可](https://www.statcan.gc.ca/en/terms-conditions/open-licence)明确涵盖其拥有或获许可的报告和文本，允许准确复制、发布和分发，要求注明来源，不暗示机构认可。所选内容为该机构发布的调查文字，未选用第三方引文、图片、标志或个人信息。许可不自动覆盖第三方权利。仅使用下列归档页面的短文字摘录。

Source: Statistics Canada, Labour Force Survey, August 2020. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey, September 2020. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey: Revisions, 2001 to 2020, January 25, 2021. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

Source: Statistics Canada, Labour Force Survey, January 2021. Reproduced and distributed on an "as is" basis with the permission of Statistics Canada.

标注和说明由编者编写。Adapted from Statistics Canada, Labour Force Survey, August and September 2020 and January 2021, and Labour Force Survey: Revisions, 2001 to 2020, January 25, 2021. This does not constitute an endorsement by Statistics Canada of this product.

## 原文定位

区间按 `reports.tsv` 的 `body` UTF-8 字节计算，左闭右开。正文只将网页中的不换行空格转为普通空格，保留原有数字、标点和直撇号。片段在句中截取时保留原文大小写，不补标点。日期是官方发布日期，作为模拟首次可见日。统计月份不等于精确发生日，因此 `event_day=-`。摘录不包含完整报道，因此 `complete=false`。

| ID | 归档页面和位置 | 字节区间 |
| --- | --- | --- |
| ca-aug-en | [2020-09-04 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/200904/dq200904a-eng.htm)，Employment continues to rebound in August 下首句 | [0,84) |
| ca-aug-fr | [2020-09-04 法文](https://www150.statcan.gc.ca/n1/daily-quotidien/200904/dq200904a-fra.htm)，La reprise de l'emploi se poursuit en août 下首句 | [0,105) |
| ca-rev-en | [2021-01-25 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/210125/dq210125a-eng.htm)，Revision has virtually no effect 下含 August 的句子后半 | [0,123) |
| ca-rev-fr | [2021-01-25 法文](https://www150.statcan.gc.ca/n1/daily-quotidien/210125/dq210125a-fra.htm)，La révision à une incidence à peu près nulle 下含 août 的句子末段 | [0,97) |
| ca-sep-en | [2020-10-09 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/201009/dq201009a-eng.htm)，Highlights 首个标题开头 | [0,47) |
| ca-sep-fr | [2020-10-09 法文](https://www150.statcan.gc.ca/n1/daily-quotidien/201009/dq201009a-fra.htm)，Faits saillants 首个标题的第一句 | [0,55) |
| ca-unknown-en | [2021-02-05 英文](https://www150.statcan.gc.ca/n1/daily-quotidien/210205/dq210205a-eng.htm)，含 health care and social assistance 的句子片段 | [0,92) |

## 标注理由

- `ca-aug-*` 报告加拿大 2020 年 8 月总就业月度变化，原值为增加 246,000 人，增幅 1.4%。两种语言标记同一初始进展。
- `ca-rev-*` 明确对比同一统计期、同一指标的原值和修订值，修订为增加 214,000 人，增幅 1.2%。因此保留原事件，标记更正和单独的修订进展。修订在 2021-01-25 才可见。
- `ca-sep-*` 报告 2020 年 9 月总就业月度变化，增加 378,000 人，增幅 2.1%。与 8 月主体相同，统计期不同，单列事件和进展。
- `ca-unknown-en` 只说明医疗保健和社会援助行业的就业变化。该片段不能确定全国总就业月度变化，故不归入总就业事件，也不标记进展或更正。它不表示整篇报道缺少相关证据。

本组有 7 条摘录，7 个语言页面，2 个主要统计期和 1 次历史修订，另有 1 条行业片段。只有一个发布机构，英法语不是独立报道。样本经过人工挑选，覆盖范围小，不能据此推断跨媒体准确率、独立来源识别能力或真实流量表现。
