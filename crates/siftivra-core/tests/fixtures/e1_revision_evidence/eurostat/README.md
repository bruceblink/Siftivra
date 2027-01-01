# Eurostat 统计修订证据

本目录为冻结的 `e1_holdout/eurostat` 标题摘录补充统计证据。原摘录没有正文或修订表。`measurements.tsv` 从官方公告单独核对并整理少量单元格，不能视为原公告全文。它只绑定英文锚点，法文标题与英文来自同一公告。原有报告、标签和规则保持不变。

## 来源与许可

来源为 European Commission, Eurostat，© European Union，2025。核查日期为 2027-01-01。Eurostat 的[版权与免费复用说明](https://ec.europa.eu/eurostat/help/copyright-notice)将欧盟拥有的网站编辑内容按 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 许可，并允许注明来源后复用统计数据。说明要求标明改动，并附不承担责任声明。第三方内容、标志及商标不在一般许可内，商业复用另有国家数据等限制。本目录仅使用欧元区汇总数据和 Eurostat 自己编写的定位信息，不保留其他国家数据、图片、标志或第三方内容。Eurostat 不对本地整理、标签或解释负责。

下表链接为官方英文页面。`version=1` 是原冻结摘录的本地版本。网页可能更新，发布日期和本次核查日期不能证明页面从未变动。每条证据的位置均指向该版本页面当前可见的栏目。

| 锚点 | 发布日及官方页面 | 证据位置与核对结果 |
| --- | --- | --- |
| eu01 | [2025-04-30](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30042025-ap) | Overview 首段说明季调环比。Table 的 GDP volume 表中，Euro area 行、previous quarter 下 2025Q1 列为 0.4%。 |
| eu03 | [2025-05-15](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-15052025-ap) | GDP growth in the euro area and EU 首段为 0.3%。Notes for users → Revisions 的最后季度修订表中，GDP euro area 行、Q/Q-1 的 Previous 和 Current 列分别为 0.4、0.3。该节指明前次公告为 4 月 30 日。 |
| eu05 | [2025-06-06](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-06062025-ap) | GDP growth in the euro area and the EU 首段为 0.6%。Notes for users → Revisions 的最后季度修订表中，GDP 行、Q/Q-1 下 Euro area 的 Previous 和 Current 列分别为 0.3、0.6。该节指明前次公告为 5 月 15 日。 |
| eu07 | [2025-07-30](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30072025-ap) | Overview 首段报告第二季度 0.1%，同时提到第一季度 0.6%。Table 的 Euro area 行、previous quarter 下 2025Q2 和 2025Q1 列分别为 0.1%、0.6%。Notes for users → Revisions 明确说明本次初步估计未修订此前季度。 |

## 记录与判断

证据字段将表头、行名和数值合并为便于核对的短文本，补上百分号并统一数字格式。它们是整理后的单元格记录，原网页的表格结构见上述链接。`series` 表示欧元区季调实际 GDP 较上一季度的变化率，按链式量计算。`period` 为季度起始日。`value` 和 `previous` 以 0.1 个百分点为单位，`+4` 表示增长 0.4%。`-` 表示该行没有明确的修订前值。`evidence_seen` 用公告发布日期模拟首次可见日，未记录实际采集时间。

第一季度按发布时间依次为 eu01、eu03、eu05。两份修订表分别明确给出 0.4% 改为 0.3% 和 0.3% 改为 0.6%。`gold_edges.tsv` 独立记录两条直接修订关系，方向从新修订指向旧值，分别为 eu03 → eu01 和 eu05 → eu03。人工答案仅供验收核对，不提供给匹配器。eu05 → eu01 只存在间接关系。

eu07 的第二季度是首次估计。它还重述第一季度的 0.6%，因此同一锚点有两条不同统计期的测量记录。重述没有改动第一季度，不建立修订关系。英法版本的 4 对标题分别来自同一公告。第一季度三个发布阶段之间各有 4 对跨语言组合，共 12 对，均为不同发布。每个第一季度阶段与第二季度公告之间各有 4 对，共 12 对，统计期不同。上述 28 对覆盖 8 条标题的全部无序组合。

独立调试组的 [2024Q3 初步估计](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30102024-ap)和 [2024Q4 初步估计](https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-30012025-ap)的 Table 中，Euro area 行、previous quarter 下 2024Q3 均为 0.4%。后一公告的 2024Q4 为 0.0%，其 Revisions 说明此前季度未修订。此核对仅说明相邻季度与重述的区别，不计入冻结留出指标。

本目录为回放前冻结的证据和人工答案。回放结果不得用于调整规则或改写证据。公告中其他地区、同比指标、就业指标和图表均不纳入本组。
