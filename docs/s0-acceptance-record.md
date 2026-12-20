# S0 验收记录

## 记录范围

- 项目：Siftivra
- 阶段：S0 独立初始化
- 记录时间：2026-12-20（macOS 本地时区）
- 验证提交：`66607cb81beca15600ba8137bd927e565240549c`
- 分支：`main`，工作区在检查后保持干净，并与 `origin/main` 同步
- 环境：macOS 27.2.1，arm64
- 仓库工具链：`rust-toolchain.toml` 固定 Rust `1.85.0`

## 已执行检查

| 检查 | 命令或证据 | 结果 |
| --- | --- | --- |
| Rust 编译器版本 | `rustup run 1.85.0 rustc -Vv` | 通过。Rust `1.85.0`，host `aarch64-apple-darwin`，LLVM `19.1.7` |
| 格式 | `cargo fmt --all -- --check` | 通过 |
| Clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| 核心测试 | `cargo test --workspace --locked` | 通过。10 个单元测试和 0 个文档测试通过 |
| GitHub Core quality | [运行 50571204248](https://github.com/bruceblink/Siftivra/actions/runs/50571204248)，head SHA 为验证提交 | 通过。2026-12-20 02:36 UTC 完成 |

核心检查覆盖当前 `siftivra-core` 的刷新请求 fencing、latest-wins、取消、分页失败重试、重复去重、游标推进、空可见页和身份变化处理。

## 未执行或未完成

| 项目 | 状态和原因 |
| --- | --- |
| Rune macOS 探针 | 未验收。本地没有执行桌面探针，仓库也没有当前提交对应的 Rune workflow 运行记录 |
| `apps/desktop/Cargo.lock` | 未生成或提交。桌面工作区仍需要首次依赖解析和锁文件审查 |
| 原生可见窗口、无头截图和主机交互证据 | 未执行。没有将源码存在、编译结果或无头输出标记为原生窗口验收 |
| 真实 LatestNews 服务联调 | 未执行。S0 不需要真实服务请求 |
| 性能和三桌面平台矩阵 | 未执行。属于后续阶段 |

运行裸 `rustc --version` 时，rustup 对被仓库覆盖的 `1.85.0` 工具链尝试恢复组件安装并报错。显式使用 `rustup run 1.85.0` 可正常读取编译器，且本记录中的 Cargo 检查均已成功。该工具链恢复问题需要在 Rune 探针执行前重新检查。

## S0 当前结论

核心 Rust 检查和 GitHub `Core quality` 已通过。S0 仍未完成阶段验收，因为 Rune macOS 探针的锁文件、构建、截图和主机窗口证据尚未形成。下一项工作是完成桌面探针的固定依赖解析和独立验收记录，再根据结果决定是否进入 S1。
