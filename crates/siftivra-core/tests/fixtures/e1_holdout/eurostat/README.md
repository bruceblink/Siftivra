# Eurostat 欧元区季度 GDP：真实留出故事线

本组含 4 次公告的 8 条英文和法文标题摘录。材料来自 Eurostat 官方 Euro indicators 页面。所有记录均为本地摘录版本 1，`body` 保留页面主标题原文，`title` 为测试用中性标记。没有使用图片、图表或第三方材料。摘录不代表完整公告。`seen` 用公告所列发布日期模拟首次可见日，未记录实际采集时刻。`event_day` 未填，因为发布日期不等于经济活动发生日。

## 来源与使用范围

来源为 European Commission, Eurostat，2025 年。官方[版权和免费复用说明](https://ec.europa.eu/eurostat/help/copyright-notice) 将欧盟拥有的网站编辑内容许可为 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)。复用须注明来源和改动。许可不覆盖明确归第三方所有的内容，标志和商标另有限制。商业使用还须检查说明中的国家数据等例外。本组仅摘录下列官方公告的欧元区及欧盟统计标题，不包含第三方内容、其他国家数据、图片或标志。英文和法文均取自 Eurostat 自己提供的语言页面。核查日期为 2027-01-01。

摘录仅保留标题文字，省略正文，另加测试标记和人工标签。原文未翻译或改写。来源链接和语言见下表，也见 `reports.tsv`。Eurostat 不对本项目的摘录、标签或解释负责。来源页面可能更新，版本 1 表示本地摘录版本，不能证明网页从未变动。

| 公告日期 | 英文 | 法文 | 范围 |
| --- | --- | --- | --- |
| 2025-04-30 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30042025-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-30042025-ap) | 2025 年第一季度初步估计 |
| 2025-05-15 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-15052025-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-15052025-ap) | 第一季度快速估计 |
| 2025-06-06 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-06062025-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-06062025-ap) | 第一季度常规估计 |
| 2025-07-30 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30072025-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-30072025-ap) | 第二季度初步估计 |

## 原文定位与区间

每条均定位到对应语言页面的主标题。区间按 `body` 的 UTF-8 字节计数，含起点，不含终点。区间相对于本地摘录，不是网页偏移。

| ID | 区间 |
| --- | --- |
| eu01 | [0,53) |
| eu02 | [0,63) |
| eu03 | [0,51) |
| eu04 | [0,54) |
| eu05 | [0,57) |
| eu06 | [0,74) |
| eu07 | [0,53) |
| eu08 | [0,63) |

## 标签依据

跨组统一选择每个统计期的首次主要指标估计及其后明确的数值修订作为重要进展。首次估计标为进展，`correction` 为 `false`。两种语言共用同一进展编号。

- eu01/eu02 是同一份初步公告的两种语言，欧元区第一季度季调 GDP 环比为 +0.4%。两条仅算一份来源材料。
- eu03/eu04 是同一公告的两种语言。5 月 15 日公告的“Revisions / Révisions”表列出欧元区第一季度环比从 +0.4% 改为 +0.3%，因此相对 eu01/eu02 标为数值修订。
- eu05/eu06 是同一公告的两种语言。6 月 6 日公告的“Revisions / Révisions”表列出同一指标从 +0.3% 改为 +0.6%，因此相对 eu03/eu04 标为数值修订。这里的更正标签指统计估计修订，不表示发布者出错。
- eu07/eu08 是同一公告的两种语言。它们报告第二季度环比 +0.1%，属于不同统计期，不能替换第一季度。该公告重述第一季度数据，标题摘录只覆盖第二季度。

指标统一为当时的欧元区季调实际 GDP 环比。标题还涉及欧盟或就业，标签只针对欧元区 GDP。没有独立机构的报道，语言版本不能算独立证据。短标题缺少统计期，测试用中性标记提供统计期，不能据此推断系统能从任意正文识别时间或修订。本组固定为留出材料，禁止用其结果调参。样本不足以估计真实总体准确率。
