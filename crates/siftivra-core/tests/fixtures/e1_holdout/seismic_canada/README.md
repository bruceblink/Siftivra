# 加拿大地震事件公告留出样本

本组固定两个事件的英法语结构化公告记录，供 E1 离线留出评估。每条记录覆盖对应归档页面的事件日期、当地时间、震级及类型、纬度、经度、深度、世界时和全部事实性评论。`complete=true` 仅表示这些字段组成的事件公告记录完整。正文由编者按事实重新组织和表述，不能当作官方逐字全文。页面导航、问卷入口、地图及图片、页脚和网站模板信息不属于记录。

## 来源和使用范围

2027-01-01 查阅 Natural Resources Canada（加拿大自然资源部）Earthquakes Canada 的以下归档页面。标题保留页面主标题。正文只使用页面公开的事件事实，没有复制评论原句。两种语言分别核对对应页面，编者用自己的语句表达评论。未使用地图、图像、标志、官方徽记、第三方素材或个人信息。来源链接如下。

| UTC 事件 | 英文 | 法文 |
| --- | --- | --- |
| 2025-02-21 21:26:31 | [Earthquake Details (2025-02-21)](https://earthquakescanada.nrcan.gc.ca/recent/2025/20250221.2126/index-en.php) | [Compte rendu du séisme (2025-02-21)](https://earthquakescanada.nrcan.gc.ca/recent/2025/20250221.2126/index-fr.php) |
| 2025-02-22 03:37:17 | [Earthquake Details (2025-02-21)](https://earthquakescanada.nrcan.gc.ca/recent/2025/20250222.0337/index-en.php) | [Compte rendu du séisme (2025-02-21)](https://earthquakescanada.nrcan.gc.ca/recent/2025/20250222.0337/index-fr.php) |

页面页脚链接的 [Canada.ca 使用条款](https://www.canada.ca/en/transparency/terms.html)允许符合条件的非商业复制，要求核对准确性、注明标题和可得作者及原始网址。商业再分发政府网站材料通常需要事先取得书面许可。第三方版权和官方标志另有限制。本组没有将网页文字整体复制到仓库，也不声称条款授予改写或商业再分发网页原文的权利。记录采用独立表述的事件事实和字段值。若后续要复制原文或使用图片，须另行核实具体用途和授权。

机构的[引用说明](https://earthquakescanada.nrcan.gc.ca/cite-en.php)要求注明 Natural Resources Canada，并提供事件数据集引用。推荐引用为 Natural Resources Canada (1985). Canadian National Earthquake Database [Dataset]. Canadian Hazards Information Service. [DOI](https://doi.org/10.17616/R3TD24)。本组直接读取上表网页，没有调用数据服务。[开放政府目录](https://open.canada.ca/data/en/dataset/4cedd37e-0023-41fe-8eff-bea45385e469)将其所列历史数据标为 [Open Government Licence – Canada](https://open.canada.ca/en/open-government-licence-canada)，但目录说明的年代止于 2019 年。该许可不能据此扩展到这两篇 2025 年网页。网页条款也不能代替数据服务的[使用要求](https://earthquakescanada.nrcan.gc.ca/stndon/NWFA-ANFO/usage-en.php)。本组由编者整理和标注，未获加拿大政府认可。

## 记录范围和时间

页面主标题及日期位于页面顶部，事件数值位于详情表，感受范围、损害情况和适用的预警情况位于 Comments 或 Commentaires。四个页面都标为归档版本。第二起事件的页面标题与当地日期为 2 月 21 日，世界时已是 2 月 22 日。`event_day` 使用详情表中的世界时日期。页面没有提供可核实的首次发布时刻。`seen=2027-01-01` 使用本次查阅的 UTC 日期，回放从该日零时起处理。这是日粒度代理值，无法证明页面在该日零时已经可见。不得将归档中的最终数值倒填为事件发生时已知的数值。页脚的模板修改日期不代表公告发布时间。`version=1` 表示本地首次记录，无法证明页面此前没有修订。

正文使用 ` | ` 分隔字段，每条只占一个物理 TSV 行。所有数值及单位来自对应语言页面，保留当地时区标识。日期改为便于读取的格式，评论使用独立的英法语表述。原文页的地点拼写和震级类型均按页面记录。`body` 的 UTF-8 字节区间相对于本地整理文本，左闭右开。

| ID | 正文字节区间 |
| --- | --- |
| bc-2126-en | [0,354) |
| bc-2126-fr | [0,396) |
| bc-0337-en | [0,377) |
| bc-0337-fr | [0,465) |

## 标注和出处关系

`source=3` 表示 Earthquakes Canada。英法语页面是同一机构的两种语言版本，不能增加独立出处数量。第一起事件的坐标为北纬 49.68、西经 123.62，深度 1 km，震级 4.7 Mw。第二起为北纬 48.5、西经 123.39，深度 25 km，震级 2.5 ML。两次发生时间、坐标及震级均不同，分别标记为独立事件。它们不是同一次地震的修订。每起事件的两种语言共用初始进展编号，`correction=false`。

事件编号与 USGS 对应记录共享。两个机构各自发布测定结果，数值差异不表示对另一机构的正式更正。第二起事件与第一起距离和时间接近，不能仅凭区域相似或当地日期相同就合并。跨机构对应依靠世界时和坐标等证据。本文未认定两次地震存在因果关系。

冻结时文件 SHA-256 如下，供核对正文和标注是否变动。

| 文件 | SHA-256 |
| --- | --- |
| reports.tsv | `4316438d834f123fe4926a3d1c92ff1ef131f04d97d28e438751843ab5e071e3` |
| gold.tsv | `721a4701e81b327dc6178fe4fcdcac15219433f93f5bda6e55e099b9753531b2` |

两起事件由人工挑选，样本规模很小。整理后的结构化正文不代表真实新闻页面的自然行文，不能用来估计完整报道的识别准确率。数据和标注在检索评估前固定，不用于调参。
