# Eurostat 季度 GDP 调试材料

本组为独立调试材料，含两次初步快估的英文和法文主体正文。两次发布对应相邻季度，各自有独立的产品编号。两种语言来自同一发布，不代表独立证据。冻结留出材料位于 `e1_holdout/eurostat`，本组与其统计期和产品编号均不同。调试材料不计入冻结留出指标。

## 来源和许可

来源为 European Commission, Eurostat，核查日期为 2027-01-01。Eurostat 的[版权和免费复用说明](https://ec.europa.eu/eurostat/help/copyright-notice)将欧盟拥有的网站编辑内容按 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 许可。复用须注明来源和改动。说明允许复用欧盟成员国数据，但对第三方拥有的内容、部分出版物及非许可国家数据设有例外。已逐篇核查所保留正文，仅含 Eurostat 编辑文字、欧元区、欧盟及其成员国数据。未保留图片、标志、图表、表格、非欧盟国家数据或第三方材料。Eurostat 不对本地整理和标签负责。

| 发布日 | 英文 | 法文 | 统计期 |
| --- | --- | --- | --- |
| 2024-10-30 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30102024-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-30102024-ap) | 2024 年第三季度 |
| 2025-01-30 | [公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30012025-ap) | [公告](https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-30012025-ap) | 2024 年第四季度 |

## 正文范围和完整性

`title` 保留官方主标题。`body` 保留页面正文副标题、概览、用户说明、发布安排、方法和地理范围的全部文字，至地理范围末尾结束。`complete=true` 表示上述完整编辑正文。页面图表及其替代文字、表格、图表控制项、更多信息链接列表、联系方式、导航和页面控件不属于该文字正文，均未保存。正文中的成员国比较属于欧盟范围，未删减。未将标题摘录当作完整正文。

仅将 HTML 内联标记移除，将段落和标题之间的空白合并为单个空格，并将正文存为 TSV 的单行字段。未翻译、改写或修正原文。`seen` 使用公告发布日期模拟首次可见日，未记录实际采集时刻。`event_day` 留空，因为季度统计期不是事件发生日。`version=1` 表示本地整理版本。

以下 SHA-256 对 UTF-8 编码的 `title + LF + body + LF` 计算，用于核对本地正文。网页后续更新不会自动改变本地版本。

| ID | SHA-256 |
| --- | --- |
| eu-debug-q3-en | `11b936c50b1ca28f7506f8b9861c57630ee3bfe1d61b31715cd6a42b367a360a` |
| eu-debug-q3-fr | `77d7ffb59701612144d23c1e49dbb49b913431dc3bb359e98df523db4b07b845` |
| eu-debug-q4-en | `83b737108d84c8ad77c8d7b0881dd417f6e8c78e9fc75fd95c4bf57284a818b4` |
| eu-debug-q4-fr | `5a6b604cbbd0e621ee0d2cde728af69300929a0861823680c690116352a313bb` |

## 标签和冻结样本审查

两次公告分别报告第三季度和第四季度的季调 GDP。各公告的两种语言共用同一发布标签。首次估计不标记为修订。本组提供相邻季度的不同发布对照，未包含同一季度的后续修订。

冻结样本中的 16 个同事件对需要区分发布身份。`eu01/eu02`、`eu03/eu04`、`eu05/eu06`、`eu07/eu08` 共 4 对是同一产品的英法版本。第一季度另有 12 对跨发布组合，分别是 `eu01/02` 与 `eu03/04`、`eu01/02` 与 `eu05/06`、`eu03/04` 与 `eu05/06` 之间各 4 对。它们属于同一统计期的不同发布阶段，不能折叠为同一发布。

官方[4 月 30 日初步快估](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30042025-ap)、[5 月 15 日快估](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-15052025-ap)和[6 月 6 日常规估计](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-06062025-ap)具有不同产品编号。后两次公告的修订表分别将欧元区第一季度 GDP 环比从 0.4% 改为 0.3%，再从 0.3% 改为 0.6%。[7 月 30 日公告](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30072025-ap)报告第二季度初估。此审查不修改冻结数据，也不用于按冻结样本调整规则。
