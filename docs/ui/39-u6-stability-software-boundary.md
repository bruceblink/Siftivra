# U6 UI-037 稳定性与退出回收软件边界

状态：**软件回归证据已整理；UI-037 继续 `NOT_RUN`**。本记录只汇总当前桌面软件测试，不替代发布版本长时间运行、真实窗口或目标平台验收。

## 1. 已覆盖的软件行为

当前 desktop 测试已经覆盖以下边界：

- 远程 Feed 的显式取消、请求替换和旧结果 fencing；取消后旧结果不能覆盖当前 Feed。
- History 查询的 workspace 取消、旧结果 fencing、事件详情分页和合法空页处理。
- History persistence worker 的启动、重开、代际切换、停止排空写入，以及停止后拒绝新命令。
- Reading persistence worker 的 hydration、代际切换、quiesce、打开失败、重试、停止排空写入和关闭重开。
- 默认状态不启动远程或持久化 worker；显式路径和显式远程动作才创建对应后台任务。

这些测试使用本地 TCP fixture、临时数据库和合成数据。它们检查状态转移、旧结果隔离、任务停止和数据重开，不访问 LatestNews 生产服务。

## 2. 当前执行证据

环境：macOS Apple Silicon，Rust stable `1.100.1`，应用候选 SHA `9d4b1fc8334660340724a589a9d7c3fb1291820f`。

```text
cargo test --manifest-path apps/desktop/Cargo.toml --locked remote_feed_tests -- --test-threads=1
8 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked remote_transport_tests -- --test-threads=1
6 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked history_persistence_worker_tests -- --test-threads=1
13 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked reading_persistence_worker_tests -- --test-threads=1
9 passed; 0 failed

cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
161 passed; 0 failed
```

完整 desktop 回归第一次运行得到 `153 passed; 8 failed`。首个失败是
`remote_feed_tests::explicit_remote_retry_after_http_error_replaces_old_feed` 的本地 fixture
连接错误，随后同一模块的 fixture mutex 产生 PoisonError。没有修改代码或放宽断言；立即以同一命令重跑后得到 `161/161`，并单独重跑
`remote_feed_tests` 得到 `8/8`。本记录保留该失败信息，避免把一次重跑结果写成唯一证据。

## 3. UI-037 仍未完成的项目

以下项目需要目标 release 包或真实平台环境，当前没有通过证据：

- 30 分钟持续运行和发布前 2 小时长测；
- 持续滚动、更新、退出重开期间的 CPU、内存、任务数量和资源趋势；
- 进程残留、后台线程回收和真实窗口关闭后的系统进程检查；
- 睡眠/唤醒恢复、真实网络切换和原生窗口生命周期；
- 安装包启动、升级、卸载、回滚以及目标平台签名环境。

因此，软件单元和 worker 回归不能把 UI-037 从 `NOT_RUN` 改为 `PASS`，也不能作为 U6 发布批准。硬件和原生证据继续单列，不阻塞当前软件开发切片。

## 4. 后续最小输入

重新打开 UI-037 时，需要先固定 release 构建、目标平台、fixture 数据量和运行时采样方式，再执行长测并保存退出日志、资源样本和残留进程检查结果。长测失败时保留原始样本和失败时间，不删除慢样本或异常退出记录。
