# 远端显式 opt-in 只读验收记录

## 范围

本记录只验证 Siftivra 的显式远端连接路径。默认离线 fixture 路径不改变。
本次请求只使用 LatestNews 只读接口。未发送 `refresh`、`maintenance`、`force`、`clearCache` 或其他写请求。
响应正文只在临时进程内解码，没有保存到仓库、日志或测试产物。

## 环境与版本

- 仓库提交：`1baa16695d97db137391a2784fada9ac3d764493`
- 平台：macOS `27.2.1`、`arm64`
- Rust：`1.100.1`、`aarch64-apple-darwin`
- 显式环境变量：`SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top`
- 认证：未设置认证头、Cookie、token 或真实账户信息

## 桌面显式 opt-in 路径

使用当前桌面程序执行：

```sh
SIFTIVRA_REMOTE_BASE_URL=https://news.likanug.top \
  cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene remote --realtime --until-idle 2 --max-duration 30 \
  --chrome --tree /tmp/siftivra-remote-optin-tree.json
```

结果：

- 进程退出码：`0`
- 运行：`122` 帧，约 `2.03` 秒
- viewport：`[1920.0, 1080.0]`
- Rune tree `warnings=[]`
- 交通灯重叠：`0`
- tree 包含 `remote-base-url`，值为 `https://news.likanug.top`
- tree 包含 `remote-refresh` 和 `remote-discover`
- 两个按钮的标签均明确写为 `explicit opt-in`

随后又使用相同环境变量启动真实桌面进程约 4 秒，再发送 `SIGINT` 结束。进程退出码为 `-2`，未发现 Siftivra 或 Cargo 残留进程。该步骤只证明真实进程可以启动，不证明完成了可见窗口内的点击交互；本机辅助访问能力未用于本次操作。

## 真实服务只读请求

临时 Rust harness 复用 `UreqTransport`、当前 request builder 和 response decoder。harness 在 `/tmp` 创建，响应正文只保存在内存中，执行后已删除。

| 请求 | 结果 |
| --- | --- |
| `GET /api/v1/node` | HTTP `200`；node=`latestnews`；version=`0.9.3`；endpoints=`13`；errors=`0`；decoder PASS |
| `GET /api/v1/sources` | HTTP `200`；sources=`56`；enabled=`56`；disabled=`0`；errors=`0`；decoder PASS |
| `POST /api/v1/sources/batch`，选中首个 enabled source `36kr-quick`，`limit=20`、`latest=false` | HTTP `200`；requested/resolved=`1/1`；items=`20`；unfiltered=`20`；partial=`false`；omitted=`0`；errors=`0`；source status=`StaleCache`；request-aware decoder PASS |
| `GET /api/v1/articles/search?q=rust&limit=20` | HTTP `200`；mode=`Like`；items=`16`；itemCount=`16`；errors=`0`；`event_ids=0`；decoder PASS |

公开测试样本没有 `eventId`，因此没有发送 event GET。该限制属于测试数据，不作为当前 S2 必需验收项；本地 contract/fixture 已覆盖事件分页。

## 验收结论

- **通过**：显式环境变量才连接远端；默认路径仍为离线 fixture。
- **通过**：node、sources、selected source batch 和 History search 的低频只读请求通过当前 Rust contract decoder。
- **通过**：未发送写入、维护、刷新或缓存清理请求，未保存远端正文或凭据。
- **未执行**：真实可见窗口中的鼠标点击和事件 endpoint。前者受本机辅助访问限制，后者受公开样本没有 `eventId` 限制。
- **边界**：本记录不代表完整来源覆盖、完整服务兼容性或 S2 完成。
