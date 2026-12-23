# U0.3 软件 CI 与结构门禁记录

日期：2026-12-23（Asia/Hong_Kong）  
状态：**配置切片完成；远端 CI 运行未轮询**。

本记录覆盖 U0.3 的软件配置和本地可执行检查。它不把工作流文件的本地解析写成 GitHub Actions 已通过，也不改变原生字体、IME、焦点、Retina 和真实窗口证据的 `NOT_RUN/DEFERRED` 状态。

## 1. 变更范围

- `.github/workflows/rune-probe.yml` 增加 `main` 软件路径触发。
- Rune probe 强制根与桌面 `Cargo.lock` 已跟踪且非空，并执行根、桌面 `cargo metadata --locked`。
- Rune probe 生成 PNG 和 tree，并 fail-closed 检查 `warnings=[]`、正 viewport 以及 `feed-items`、`detail-inspector` key。
- Rune probe artifact 同时保存两份锁文件、两份 metadata、PNG 和 tree；缺失文件直接失败。
- `.github/workflows/ui-baseline.yml` 增加 `main` 软件路径触发，并将缺失 evidence artifact 从 warning 改为 error。
- 两个工作流继续只使用 `macos-15`，没有新增 macOS x86_64 目标或放宽失败条件。

## 2. 本地检查

| 检查 | 结果 | 证据 |
| --- | --- | --- |
| YAML 解析 | PASS | Ruby `YAML.load_file` 解析两个工作流，退出码 `0` |
| 验收矩阵 JSON | PASS | Python `json.load`，退出码 `0` |
| 锁文件存在和跟踪 | PASS | `git ls-files --error-unmatch Cargo.lock apps/desktop/Cargo.lock`；两个文件非空 |
| locked metadata | PASS | 根与桌面 `cargo metadata --locked --format-version 1`，退出码 `0` |
| 视觉证据检查器 | PASS | `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -v`，`17/17` |
| refreshed tree 断言 | PASS | 本地 refreshed probe 退出码 `0`；`warnings=[]`、正 viewport、两个关键 key 均存在 |
| 差分检查 | PASS | `git diff --check` |

## 3. 适用范围与限制

本切片证明工作流配置可解析，且本地检查与断言可执行。GitHub Actions 的真实 runner、artifact 上传、macOS 原生窗口、字体回退、IME、焦点、Retina、VoiceOver 和性能矩阵尚未在本记录中执行。根据当前软件优先范围，原生项不阻塞软件 CI；它们仍不计入平台或原生发布通过。

下一阶段为 U1.1 独立高保真原型。U1.1 必须先得到用户视觉批准，才能进入 U2 Design System / UI Kit 或大规模 Rune UI 改动。
