# S2-P2 阅读 Worker 软件与原生验收记录

## 范围与候选

本记录覆盖 Rune 阅读状态 Worker、配对 Outbox、界面状态和退出处理。默认仍为 SessionOnly。只有显式设置 `SIFTIVRA_STORAGE_PATH` 才启用本地持久化。软件测试使用隔离的合成 SQLite 数据，不访问 LatestNews 或真实账户。

| 项目 | 值 |
| --- | --- |
| 主线基线 | `a02eeaa2b7906ef4f423e634e37c73ad263c7bea` |
| P2 产品代码提交 | `680a6784d875506b7a0458db6567eedcebbe101c` |
| P3 测试提交 | `5dbe407b7b8a2e37f6e6c191d9462c6e5fbaab89`，只增加测试及测试模块引用 |
| 源码摘要 | [41 个 Rust 文件](s2-p2-source-sha256.txt)，SHA-256 `5d6686fc6f51e2eb7db8f3cfcafe497632309fa0c2800c5097360b163f6518ac` |
| 环境 | macOS `27.2.1`，ARM64，Rust `1.100.1`，Rune `32ca207562f0f043d00773373f914f389ac7dc34` |
| 原生候选二进制 SHA-256 | `bdc2ce2d92a8d1439c9379ad99c1a6a75e6af50d1ed4dc52ad6dd45cfe725ec0` |

源码摘要只列出 P2 提交相对其父提交变更的 Rust 文件。摘要按该提交的 Git 对象内容计算。P3 的测试模块引用改变了工作树中的 `main.rs`，核对时须读取 P2 提交中的文件。

```bash
set -euo pipefail
P2=680a6784d875506b7a0458db6567eedcebbe101c
while read -r expected file; do
  actual=$(git show "$P2:$file" | shasum -a 256 | cut -d ' ' -f 1)
  test "$actual" = "$expected" || { echo "摘要不匹配 $file"; exit 1; }
done < docs/s2-p2-source-sha256.txt
shasum -a 256 docs/s2-p2-source-sha256.txt
```

## 软件验收

根工作区与 Desktop 使用各自的锁文件。以下格式、检查、严格 Clippy、构建和串行测试均通过。P2 Desktop 测试跳过 P3 子进程测试，得到 320/320。包含 P3 的全量 Desktop 测试为 325/325。根工作区测试输出合计 457 次通过，其中 1 次为子进程探针，Storage 为 129/129。视觉测试为 53/53，UI token 审计通过，扫描 92 个非注册表 Rust 文件。

```text
rustup run stable rustc -Vv
cargo fmt --all -- --check
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --workspace --all-targets --locked
cargo check --manifest-path apps/desktop/Cargo.toml --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --manifest-path apps/desktop/Cargo.toml --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo build --manifest-path apps/desktop/Cargo.toml --locked
cargo test --workspace --locked -- --test-threads=1
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1 --skip s2p3_subprocess_tests
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -q
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/audit_ui_tokens.py
```

复跑日志位于本机临时目录 `/tmp/siftivra-p2p3-final.0IzdE0`。以下 SHA-256 绑定对应日志。临时目录可能随系统清理消失。

| 日志 | SHA-256 |
| --- | --- |
| `root-test.log` | `cf53c91825c6c14fb27ca055c22301ffa16e56e23b6fe73c8a0fe8b3dfdde32a` |
| `p2-desktop-test.log` | `96705450d4142911013b1e3ae7e9dfae16b8c2db956ad00fdf34690b419d213e` |
| `desktop-test.log` | `b2af47aee7741e0b0b88b7c4d1e50989c416aa28ba9063b1ee7d1b2114357130` |
| `visual-tests.log` | `3ca9df05fbf1caaeb73390bb27c205c0c32a78e68d25e7f6f84f9db41a3af2c7` |
| `ui-token-audit.log` | `d3ef1925eac183aa492a1e5813a801126090e738df963866442257a0663732fc` |

## 行为检查

| 范围 | 结果 |
| --- | --- |
| History 队列 | 命令和结果队列均有界。结果接收端断开后停止未读取请求，继续处理已接受的缓存写入。后台线程实际结束后才报告回收。背压与断开回归使用合成 SQLite 数据。 |
| Crawler 退出 | 收到任务终态后仍检查线程是否结束。等待共用退出期限。超时后有界进程监督器保留句柄，由非 UI 协调器继续 join。线程 panic 与正常结束分别记录。 |
| 主库重连 | 主库和 Outbox 配对核验成功后，先恢复旧 pending，再完整读取同 profile 的主库与 pending，随后报告 Ready。主库不可用或配对未核验时不把 Outbox-only 状态写成主库已应用状态。 |
| 明确拒绝 | Outbox 在持久接纳前明确拒绝时，按匹配的 mutation ID 恢复该文章先前的阅读状态。较新的写入、已持久接纳或结果不明确的操作不因旧拒绝而回滚。 |
| 旧代未确认写入 | 旧 Worker 停止时，已发送但未确认接纳的操作标为结果不明确。新代不为它创建新 operation ID 重发。界面保留未确认提示，需核查 Outbox 和主库 receipt，无法核实时由用户明确处理。 |
| 退出边界 | 交互退出等待持久接纳，期限为 2 秒。重复退出不延长期限。超时后用户可取消或明确选择带未确认写入退出。系统会话结束不等待。实际 join、任务失败和超时分别记录。 |

## macOS 原生窗口

使用隔离 profile 启动 `crawler-all-sources`，原生窗口显示五个来源的六篇文章。收藏 `rust-main-1` 后使用 Cmd+Q 退出。进程 PID 已停止，日志记录 crawler 和 persistence 的 join。SQLite 主库与 Outbox 的 `quick_check` 均为 `ok`，pending 为 0。重开原生窗口后仍显示 Saved 1。

该结果覆盖本次真实窗口与交互退出场景。Rune 离屏测试另覆盖窗口关闭后显式应用退出、会话结束、状态按钮及线程资源释放。未执行真实系统注销或 Force Quit。

## 历史结果与边界

审查修复前的历史候选曾取得根测试 457 次、Storage 129/129 和 Desktop 316/316。旧日志 SHA-256 为 `9ce0c55fd26bc8a891463aba4a4855d7a704951ecaa151cdfdf5a390f4f75ab1`。旧源码摘要 `4c159ee90f806412764af9648bb12ee2f866c86b8e643c91668895c6592a4b0e` 不代表当前代码。

历史首轮全量测试中的 `selected_article_exposes_saving_durable_queue_and_failure_states` 在清空两个 pending 集合后仍断言 `Durably queued`。生产标签仅在对应文章存在已接纳记录时显示该状态。修正后的断言为 `Reading state needs attention`，有 pending 时的两项断言保持不变。

非 Unix 平台尚未实测。本机缺少 MinGW，未完成 Windows 交叉检查。Windows、Linux 原生测试和发布验收仍待执行。S2-P3 跨进程恢复的详细证据见 [S2-P3 验收记录](s2-p3-subprocess-acceptance-record.md)。S2 整体尚未通过，S6 保持现有阶段限制。

回退代码时保留主库和 Outbox，不删除 pending。旧版本读取已配对数据库可能拒绝直接写入，需按 ADR 处理。
