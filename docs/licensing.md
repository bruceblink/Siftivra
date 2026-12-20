# 许可证说明

## 当前结论

Siftivra 的原创代码使用 GNU Affero General Public License Version 3，仅限该版本，SPDX 标识为 `AGPL-3.0-only`。完整许可证文本位于仓库根目录的 [LICENSE](../LICENSE)。根 workspace、三个核心 crate 和 `apps/desktop` package 的 Cargo manifest 均声明该标识。

该许可适用于 Siftivra 自行编写并纳入本仓库的代码。AGPL-3.0-only 不会改变第三方代码、服务、文章或图片的原有许可和版权归属。

## 上游和第三方内容

- `LatestNews` 是独立上游项目。其 `LICENSE.md` 记录客户端和 shared 部分使用 `GPL-3.0-only`，服务端使用 `AGPL-3.0-only`。Siftivra 只依据公开 API 和可观察行为进行独立实现，不把 LatestNews 源码、测试文件、名称、图标资产或新闻内容作为本项目的许可内容。
- `Rune` 上游使用 MIT 许可证。Siftivra 使用其依赖时保留 Rune 的原有许可证和版权声明。
- 第三方文章、图片和其他上游数据不随 Siftivra 授权。分发或展示这些内容时，必须按照内容提供者的许可和适用法律处理。

## 历史背景和维护要求

仓库初始阶段只包含独立工程骨架，曾记录 LatestNews 与 Rune 的上游许可边界，并明确不复制上游实现。当前许可证决定已经确认：Siftivra 原创代码按 `AGPL-3.0-only` 发布。

后续若引入派生代码、素材或其他受许可内容，应保留原始版权声明和许可证文本，更新来源记录，并检查它们与本项目分发方式的兼容性。新增依赖的许可证也应记录在发布前的第三方 notices 中。
