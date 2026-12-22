# Siftivra 软件就绪审计

## 审计范围

本报告以提交 `8a055dd` 为代码和文档基线。审计只检查当前 S2 软件范围的真实证据。
平台硬件、未定义恢复协议和正式发行准备不作为本报告的通过条件。

## 已通过的本地软件证据

| 范围 | 结果 |
| --- | --- |
| Rust 工具链 | Rust `1.100.1`，host=`aarch64-apple-darwin` |
| 格式、测试、静态检查 | `cargo fmt --all -- --check`、`cargo test --workspace --locked`、workspace 严格 Clippy 均通过 |
| crate 测试计数 | API `69/69`、contract `61/61`、core `43/43`、storage `61/61` |
| Desktop | 测试 `101/101`、严格 Clippy、locked build 均通过 |
| 桌面刷新恢复 | 本地 HTTP fixture 首次返回 `503`，旧 Feed 保留且 `RemoteError` 可见；第二次显式刷新成功，Feed 替换为新结果，错误和 receiver 清除 |
| 本机数据与恢复 | plain SQLite 的写入中断、`SQLITE_FULL`、受控 `SIGKILL`、DiskFull 组合、迁移、导入导出和关闭重开均有确定性证据 |

## 真实 LatestNews 读取证据

所有请求均为低频、只读、无认证、无写入、无 event 请求。响应正文只在临时 harness 内存中处理。

| 维度 | 结果 |
| --- | --- |
| selector-only | `7` 个 column-only、`3` 个 type-only、`21` 个 column+type，共 `31/31`；均通过 HTTP、request-aware decoder 和 selector echo |
| 显式 source + selector + since | `latest=true/false`、`limit=20` 均通过；来源扩展、`partial/errors`、`sourceIds/columns/types/since/limit` echo 均通过 |
| 低负载 limit | 显式 source + selector + since、`latest=false`、`limit=1` 通过 |
| 多显式来源 | `4hou`、`anquanke` + `china/hottest` + since + `latest=false` + `limit=1` 通过 |
| source-only + since | `36kr-quick`、`latest=false`、`limit=20` 通过，空 selector 数组和 source scope 正确 |
| limit clamp | raw `limit=101` 被 builder 转为 wire/echo `limit=100`，请求通过 |
| since 归一化 | 秒级、日期-only、显式时区三种输入均转换为 UTC 毫秒并通过 echo 校验 |

## TS/Rust 差分证据

固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a` 的完整 Vitest 套件已运行：

- Node `v24.22.2`；上游要求 `>=24.24.0`，存在 engine warning，但未导致失败。
- pnpm `12.21.0`；`pnpm install --frozen-lockfile --offline` 成功。
- `pnpm exec vitest -c vitest.config.ts run`：`147` 个文件、`1288` 个测试通过、`0` 个失败。
- FTS5、source failure、HTTP `413/503` 等输出是测试场景 warning，没有被改写为成功。

## 非阻塞或不适用范围

| 项目 | 当前处理 |
| --- | --- |
| 真实硬件、窗口手工拖动、平台故障 | 不阻塞软件范围；按平台证据单独记录 |
| event endpoint | 公开样本没有 `eventId`（`event_ids=0`），不发送 event GET；本地事件分页 fixture 已通过 |
| 线上故障注入 | 线上不执行；本地 fixture 已覆盖错误、超时、取消、部分响应和恢复语义 |
| 跨版本/跨设备 recovery、key wrapping、正式账户协议 | 没有可追溯协议和样本，不实现猜测性迁移 |
| 许可证 | 原创代码为 `AGPL-3.0-only`；正式发行前仍需第三方 notices、版权/许可证文本和源码提供说明 |

## 尚未定义的决策边界

验收标准提到“时钟倒退”，但仓库没有统一 `Clock` 接口，也没有批准回拨后的 Fresh、Stale 或 Invalid 语义。现有测试覆盖 future skew、负时间戳、溢出和非法时间分类。直接增加回拨策略会改变产品行为，当前不实施。

## 结论

所有已定义且可复现的软件切片均有通过证据。S2 整体暂不标记完成，因为时钟回拨语义和部分未定义/不适用项仍需要范围决策。当前报告不把这些边界写成通过，也不把它们归因于已确认的代码缺陷。
