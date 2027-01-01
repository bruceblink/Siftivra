# USGS 地震目录留出样本

本组保存两条美国地质调查局（USGS）ComCat 事件摘要。每条记录包含官方 CSV 查询返回的全部 22 个字段。`complete=true` 仅表示所声明的单条结构化摘要完整。事件网页的叙述、地图、公众反馈、震源机制和其他附属产品均不在此范围内。样本不代表完整事件产品包。

## 许可和出处

核查和读取日期为 2027-01-01 UTC。USGS 的[版权与署名说明](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits)说明，美国政府机构自行制作的数据和信息在美国属于公共领域，第三方材料可能另有权利限制。[数据许可说明](https://www.usgs.gov/data-management/data-licensing)进一步区分政府工作与第三方数据。此处仅使用 USGS 来源的目录摘要事实，所选两条记录的 `locationSource` 和 `magSource` 均为 `us`。未复制第三方图像、引文、公众反馈或其他产品。

来源署名为 U.S. Geological Survey, ComCat Earthquake Catalog。字段整理和标注由编者完成，USGS 未认可本样本。

| 记录 | 官方事件页 | 精确 CSV 查询 |
| --- | --- | --- |
| `usgs-squamish` | [us7000pfbs](https://earthquake.usgs.gov/earthquakes/eventpage/us7000pfbs) | [限定时间和地区的摘要](https://earthquake.usgs.gov/fdsnws/event/1/query?starttime=2025-02-21T21:26:25&endtime=2025-02-21T21:26:40&minlatitude=48&maxlatitude=51&minlongitude=-126&maxlongitude=-122&format=csv) |
| `usgs-esquimalt` | [us7000pfe3](https://earthquake.usgs.gov/earthquakes/eventpage/us7000pfe3) | [限定时间和地区的摘要](https://earthquake.usgs.gov/fdsnws/event/1/query?starttime=2025-02-22T03:37:10&endtime=2025-02-22T03:37:25&minlatitude=48&maxlatitude=51&minlongitude=-126&maxlongitude=-122&format=csv) |

每次限定查询各返回一条 CSV 数据行。接口格式和时间规则见 [USGS FDSN 事件服务文档](https://earthquake.usgs.gov/fdsnws/event/1/)。[主震来源详情](https://earthquake.usgs.gov/fdsnws/event/1/query?eventid=us7000pfbs&format=geojson)和[邻近事件来源详情](https://earthquake.usgs.gov/fdsnws/event/1/query?eventid=us7000pfe3&format=geojson)中的首选 `origin` 产品来源为 `us`，震级来源也为 `us`。详情还包含其他来源和产品，本组未复制这些材料。目录数据可能更新，重新查询未必得到同一快照。

## 字段和时间

`body` 按 CSV 原字段顺序写成 `字段名: 值`，用 `; ` 分隔字段。所有字段名和解析后的 CSV 值均保留，CSV 引号只用于转义，不属于字段值。`title` 是编者根据机构和 `place` 生成的说明。`source=4` 表示 USGS，`version=1` 表示本地首次保存的快照。`event_day` 为 `time` 的 UTC 日期。两条记录的 `seen` 为实际读取快照的 UTC 日期，避免把当前目录值放入早期回放。

`updated` 是目录报告的更新时间，主震为 2026-12-19，邻近事件为 2025-05-06。该字段不能证明每个摘要字段在该时刻首次发布。样本只有一个可见日，没有观察到同一网址的历史版本，因此不标记更正，也不计算本组修订延迟。历史修订的时间回放由已有留出样本单独覆盖。

## 同一事件的标注

- `usgs-squamish` 与加拿大样本的 `bc-2025-02-21-2126` 对应。USGS 记录时间为 2025-02-21 21:26:32.781 UTC，位置为北纬 49.6928 度、西经 123.5454 度。加拿大记录为 21:26:31 UTC，北纬 49.68 度、西经 123.62 度。两者在时间和位置上接近。USGS 估计为 4.8 mww、深度 10 km，加拿大估计为 4.7 Mw、深度 1 km。
- `usgs-esquimalt` 与加拿大样本的 `bc-2025-02-22-0337` 对应。USGS 记录时间为 2025-02-22 03:37:16.659 UTC，位置为北纬 48.452 度、西经 123.406 度。加拿大记录为 03:37:17 UTC，北纬 48.5 度、西经 123.39 度。USGS 估计为 2.3 ml、深度 20.634 km，加拿大估计为 2.5 ML、深度 25 km。两次地震相隔数小时，位置也不同，分别标注。
- 两组跨机构记录分别使用对应事件的 `-initial` 标识，表示该事件在本次快照中的首次材料。两家机构的估计有差异，现有证据不足以将差异认定为对对方记录的更正。各机构的震源分析分别署名，底层观测台站可能重叠，无法据此认定传感器数据在统计上独立。
