# 候选信息源目录与授权审核

基准：2026-12-20，[Sip 固定证据](sip-source-research.md)。本文件是目录入口索引及准入判断，不是已经获准的生产 Source Registry。没有逐源访问、探测或下载正文。不得从本文件推导自动启用。法律判断须结合实际用途及司法辖区；正式分发前另行审核。

## 1. 四层权利必须分别记录

1. 目录数据（名称、订阅地址、描述、精选集合）的许可与出处。
2. 访问通道（官方 RSS、API、第三方桥或页面）的服务条款、认证、自动访问及配额。
3. 内容（标题、摘要、正文、图片、评论、作者信息）的权利、可缓存/显示/导出/再分发等用途。
4. 用户数据及限制（私有订阅、个人信息、删除、凭据、向外部模型传输、商业用途）。

代码层另行记录依赖许可。Sip 自有代码和 Siftivra 原创代码均为 AGPL-3.0-only；同一许可不构成直接复制的项目授权。本研究遵守用户要求：不复制代码、资源、测试、词典、AI 提示、目录编排或受许可描述，不链接 Sip 作为依赖。研究行为和采用通用算法不等于逐行移植。参考 [Sip LICENSE](https://github.com/joeseesun/sip/blob/58e3c5ddbb465ea25e4dacf50b1265520d438d2e/LICENSE)、[NOTICE](https://github.com/joeseesun/sip/blob/58e3c5ddbb465ea25e4dacf50b1265520d438d2e/NOTICE.md)、[Siftivra 许可证](licensing.md)。若未来引入 AGPL 派生实现应另行审批并满足分发、源码及网络交互相关义务；本方案禁止该路径。

状态：candidate（尚未核查）；reviewed（已记录证据但未授权）；approved（逐用途获得适当许可/依据）；blocked（明确限制或缺必要许可）；revoked（授权撤销/过期）。未知默认不采集，不公开分发。下列“优先”仅指审核顺序。

## 2. 来源目录和优先级

### P0：已存在的远端节点与开放目录

- LatestNews：现有 [公开服务](https://news.likanug.top) 的 /api/v1/node 和 /sources 是当前产品指定来源；既定显式只读客户端契约继续生效。该授权仅适用于现有联调范围，不能扩展为生产全文爬取、转售或服务器改造。未新增真实流量。
- Tim Qian 等人维护的 [中文独立博客原始目录](https://github.com/timqian/chinese-independent-blogs/tree/4fbded82114fc10f16770d53f287e3af951678cd)：已直接读取固定提交 LICENSE 证实为 MIT，树内有 blogs-original.csv 和 feed.opml。允许按 MIT 条件独立整理目录，保留原始版权和许可；目录里的第三方站点、原文、图片不随 MIT 授权。生产清单导入前逐个核对官方主页、订阅声明、用途和条款；不复用 Sip 改写数据。目录本身 reviewed，逐站访问 candidate。
- 用户主动输入自己的 RSS/Atom/OPML：只有本人可访问、有权提交的来源才可用。普通 feed 预览也应先通过网络与权限门禁；订阅前确认，私有 feed 不纳入公共包。不能把使用者的上传自动视为公开再分发授权。

### P1：一手公开技术信息

以下为独立选取的审核起点，不是从 Sip 整批抽出的记录。均尚未核查逐站许可或在线可用性，候选主页用于自主发现 feed：

- 系统与 Rust： https://blog.rust-lang.org/ 、https://tokio.rs/ 、https://go.dev/blog/ 、https://www.postgresql.org/ 、https://sqlite.org/ 、https://jvns.ca/ 。
- 工程与架构： https://martinfowler.com/ 、https://mitchellh.com/ 、https://antirez.com/ 、https://www.ruanyifeng.com/blog/ 。
- AI、Agent 与研究： https://arxiv.org/ 、https://huggingface.co/blog 、https://simonwillison.net/ 、https://lilianweng.github.io/ 。
- 开发工具与独立产品： https://github.blog/ 、https://weekly.tw93.fun/ 、https://reorx.com/ 、https://sspai.com/ 。
- GitHub 项目发布、提交以及项目主页：使用发行方 Atom 或 GitHub 正式 API，[服务条款 H 节](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service) 与 [可接受使用政策](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies) 已核对：限制过度请求、个人数据滥用等，禁止跨 token 绕配额。API 可访问不自动许可转载 README、提交内容或发布全文。默认只处理批准范围内项目公开标题、链接、时间等。
- Hacker News [官方 API 说明](https://github.com/HackerNews/API)：公开数据接口及 ID、deleted/dead 字段有明确文档。候选用途为故事链接/标题/时间及经允许的元数据；不能把接口公开视为评论或外链内容的许可证。Algolia 搜索服务另审。
- V2EX https://www.v2ex.com/ 、Substack 各作者官方站：独立审核公开 feed 与作者政策；付费内容不尝试补取。Bluesky https://docs.bsky.app/ 、Mastodon https://docs.joinmastodon.org/ ：官方 API 文档入口，实例/服务/作者权限、限流和删除政策待复核。RSSHub https://docs.rsshub.app/ ：仅候选发现技术，不等于上游服务授权，托管实例另审。

### P2：聚合目录、付费 API 或受限平台

- 乔木目录： https://rss.qiaomu.ai/ 、https://hn.qiaomu.ai/ 。Sip 源码证明其存在访问路径，但没有证据证明第三方客户端获准批量接入。blocked，联系权利方确认接口使用、配额和内容范围。
- BestBlogs： https://www.bestblogs.dev/ ，微信 feed 主机 wechat2rss.bestblogs.dev；[服务条款](https://www.bestblogs.dev/en/terms) 生效 2026-03-24，内容与知识产权条款将原始内容归于作者/平台；[FAQ](https://www.bestblogs.dev/docs/faq) 与首页说明免费阅读/订阅及 API 配额，不是可重新分发目录或文章的许可。375 个地址只有源码候选证据；不得直接导入或自动探测，先取得第三方接入、缓存和目录再用依据。blocked。
- X：[开发者政策](https://docs.x.com/developer-terms/policy) 已核对其适用于 API 使用和内容、自动化、隐私等；仅正式 OAuth/批准 API，费用、配额、展示和删除规则逐项核验。Reddit：[Data API Terms](https://redditinc.com/policies/data-api-terms) 2026-07-20 修订，API 权利受协议限制并可撤销。两者均 blocked，等待审核与账户授权。
- 微博 https://open.weibo.com/ 、知乎 https://www.zhihu.com/ 、即刻 https://web.okjike.com/ 、小红书 https://open.xiaohongshu.com/ 、微信公众号 https://mp.weixin.qq.com/ 、Threads https://developers.facebook.com/docs/threads/ ：只保留发现入口。未验证面向此产品的正式读取能力或条款；blocked。不能通过 Sip 的 Cookie、私有接口、第三方桥、模拟客户端或代理来规避。
- YouTube：[开发者政策](https://developers.google.com/youtube/terms/developer-policies/) 已核对音视频下载/离线与 API 数据聚合限制。Bilibili https://open.bilibili.com/ ：相关接口、内容授权待审。仅作为未来手动原文链接候选，默认不开发媒体采集、转写、下载、视频创作。

## 3. 目录维护

审核员从原站发现单个 feed，记录入口、证据 URL、获取日期、条款版本、许可引用、允许用途与期限，必要时记录权利方书面许可引用（私密附件不入 Git）。公开目录仅存允许发布的元数据及链接；实际文章与凭据不入 Git。标记 redirect、inactive、被撤销、迁址、认证状态；归档状态不代表删除许可历史。定期复核（初始 90 天，授权到期或条款变化立即重新审核）。旧审核记录不可覆盖，变更有版本。用户可提交补充候选但不得自行绕过准入门禁。

网络治理参考 [RFC 9309](https://www.rfc-editor.org/rfc/rfc9309)：robots.txt 是自动访问指令，不是版权授予或身份认证。自动访问必须同时满足来源政策、访问权限和内容使用范围。任何 401/403、登录墙、付费墙、验证码、明确禁止或授权不明均停止，不切换镜像重试。不把免费、浏览器可见、RSS 存在或许可证兼容视为全文再发布许可。

## 4. 审核尚未完成的事项

未逐条核实 894（上游宣称）/375/201 对应的站点授权和健康；未从第三方取得书面许可；没有批准新增连接器。已验证的是独立博客原始目录 MIT、Sip NOTICE、部分平台公开政策及实际源码路径。后续若条款变动，以执行时重新审核为准。所有信息源候选的准入状态在创建真实 Registry 时必须重新验证。
