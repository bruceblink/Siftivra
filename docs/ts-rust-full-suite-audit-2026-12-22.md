# LatestNews 完整 TS/Rust 差分套件审计

## 范围与边界

本次审计固定 LatestNews revision `de296df70c427be159539793e03f533a9208a96a`，在临时目录中获取并校验该 revision。审计只读取上游代码、锁文件和测试结果，不修改 LatestNews，不复制上游实现或测试，不发送真实服务写请求。

本次运行固定 revision 的完整 Vitest 套件，用于补齐此前仅运行选定对照文件的差分证据。Siftivra 源码、Cargo.lock、API 契约和桌面实现均未修改。

## 环境与命令

- 平台：macOS arm64
- 上游 revision：`de296df70c427be159539793e03f533a9208a96a`
- Node：`v24.22.2`
- 上游 `engines`：要求 `>=24.24.0`；安装时出现 engine warning。该环境条件没有导致测试失败。
- packageManager：`pnpm@12.21.0`
- 实际 pnpm：`12.21.0`
- Vitest：`3.2.7`
- 临时 archive：使用 `git clone` 获取后执行 `git checkout de296df70c427be159539793e03f533a9208a96a`，再用 `git rev-parse HEAD` 校验 SHA；审计结束后已删除。

依赖安装命令：

```sh
pnpm install --frozen-lockfile --offline
```

安装结果：`873 reused`、`0 downloaded`、`1163 packages added`，lockfile 保持不变。

完整测试命令：

```sh
pnpm exec vitest -c vitest.config.ts run
```

结果：Vitest `3.2.7`，`147` 个 test files 通过，`1288` 个测试通过，`0` 个失败，退出码 `0`，耗时约 `4.92s`。

测试输出包含预期的 fixture warning，例如 FTS5 不可用、source collection failure 以及 HTTP `413`/`503` 注入响应。这些 warning 属于测试场景诊断，没有导致测试失败，也没有被改写为成功。

## 验收结论

- 固定 revision 的完整上游 TS 测试套件已执行并通过：`147/147` files、`1288/1288` tests。
- 本次完整套件结果与已有 Siftivra Rust contract/API/core/desktop 回归共同关闭了“完整上游测试尚未执行”的差分证据缺口。
- event endpoint、真实账户、写入接口、真实硬件操作和平台故障不属于本审计；公开样本的 `event_ids=0` 范围保持不变。
- 未保存响应正文、Cookie、token、账户数据或测试生成的真实内容；临时 archive 和依赖目录已清理。

完整上游套件通过不代表 S2 整体完成。跨版本/跨设备恢复、平台故障和其他计划中未执行的软件维度仍按 [历史计划](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/01-development-and-design-plan.md) 与 `docs/s2-acceptance-record.md` 记录。

检查：`git diff --check`、UTF-8 和 LF 行尾检查通过。
