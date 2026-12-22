# 软件层 S2 验收门槛审计

## 审计范围

本审计只检查软件层。平台和硬件检查按用户决定不阻塞软件开发。

- **软件层**：contract、API、core、desktop worker、local fixture、低频只读服务、plain SQLite 和确定性错误恢复。
- **平台层**：kernel panic、断电、完整主机恢复、真实硬件窗口拖动、真实设备操作和跨设备实机恢复。这些项目保留风险记录，但不作为当前软件层 S2 门槛。
- **未定义的软件产品协议**：外部旧版迁移、跨设备 key wrapping、身份绑定、冲突处理和恢复协议没有可追溯输入。不得猜测性实现；需要独立 ADR 和协议输入。

环境为 macOS arm64，Rust `1.100.1`，当前提交 `1064f76`。

## 逐项结果

| 软件层项目 | 状态 | 证据与边界 |
| --- | --- | --- |
| 格式、工作区测试和严格 Clippy | **通过** | `cargo fmt --all -- --check`、`cargo test --workspace --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。当前 API `61/61`、contract `55/55`、storage `61/61`、desktop `96/96`。 |
| contract/API/core 确定性边界 | **通过（已覆盖范围）** | request builder、request echo、UTF-16 bounds、时间归一化、source scope、selector expansion、partial/error、cursor、identity、合法空结果和旧结果 fencing 均有本地回归。 |
| desktop 状态和后台 worker | **通过（已覆盖范围）** | desktop tests `96/96`；remote/history worker 在后台执行 IO，generation fencing、worker stop、retry、scope/query 隔离和错误可见均有回归。 |
| plain SQLite 软件故障 | **通过（已覆盖范围）** | storage tests `61/61`；确定性 interruption/`SQLITE_FULL`/SIGKILL 通过；隔离 APFS `DiskFull→SIGKILL` 组合报告为 PASS。 |
| local History/event fixture | **通过（本地范围）** | History 搜索、eventId 映射、首屏/下一页、身份变化、错误、旧结果 fencing 和清理均有合成回归。真实 event GET 因公开样本没有 eventId 未请求。 |
| 公开服务 node/sources/full source batch | **通过（低频只读范围）** | node/sources 解码通过；完整 56 source 的 `limit=1` 和 `limit=20` 单次 batch 均通过 request-aware decoder，partial/omitted/errors 已可见。 |
| selector/latest/partial/error 服务语义 | **部分完成** | selector-only 和 source+selector 已有真实只读证据，partial/errors/omitted 可解码。仍未覆盖全部 selector 组合、`latest=true` 全目录矩阵、服务端故障注入和全部 request echo 向量。 |
| TS/Rust 差分 | **部分完成** | 固定 revision 既有 64 tests 与新增 45 tests 均通过；Siftivra contract/API 通过；未发现安全单一差异。尚未证明完整测试套件 100% 匹配。 |
| 平台/硬件项目 | **非阻塞、未执行** | kernel panic、断电、完整主机恢复、真实硬件窗口拖动、真实设备点击和跨设备实机恢复不进入当前软件层 gate。 |
| 外部跨版本/跨设备协议 | **未定义、非当前软件实现项** | 缺少旧格式、样本、key wrapping、身份绑定、冲突处理和恢复协议。需要独立 ADR，不能凭猜测补迁移代码。 |

## 当前软件层结论

软件基础和已覆盖的服务读取路径可以复核。当前 S2 不能标记完成，原因仍是软件层剩余语义向量：完整 selector/latest 组合、全部 partial/error/request echo 组合和更广的差分范围尚未证明。平台层未执行项目不阻塞软件开发。

下一项最小软件切片是补齐本地 fixture 与低频只读服务的剩余 selector/latest/error 组合，并保持当前只读、低频、无认证和不保存响应正文的边界。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。本报告未修改运行时代码，未执行平台故障模拟。
