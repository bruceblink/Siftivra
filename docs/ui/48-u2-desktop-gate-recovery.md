# U2 桌面质量门禁恢复候选

状态：**本地 Python 软件回归 PASS；Rust/macOS CI 验收待执行，不声明 U2 或 S2 通过。**

## 1. 基线与阻塞

- 同步基线：`efebfc344ae18397d2c218ee18735858fd86b619`。
- 运行时代码基线：`98f819a2fe7581f9bac96001d49122fed622f94a`。
- [Rune macOS capability probe 运行记录](https://github.com/bruceblink/Siftivra/actions/runs/51304127461)：`cargo fmt -- --check` 失败，锁文件和 metadata 检查通过；check、test 和 headless probe 被跳过。
- 历史 `165/165` 是先前记录，不能用于替代当前提交的 CI 结果。

## 2. 修复范围

- 根据失败 job 的实际 rustfmt 输出，逐一匹配原文件上下文并应用 38 个格式差异，覆盖 15 个 Rust 文件。
- 将仅供布局测试使用的几何类型和辅助函数从生产布局的 import 移到测试模块，避免非测试构建产生 unused imports。
- 按已批准的 [三栏参考布局](44-u2-reference-layout-spec.md)，结构树门禁要求 Feed、selected 和 History 都具有唯一的侧栏搜索及远程 opt-in 控件。History 仍要求 history-query 和事件详情；Feed 不允许 History 控件。不得通过移除或复制控件满足门禁。
- 侧栏控件必须位于侧栏横向边界内；紧凑高度允许滚动内容超出初始可视高度。Feed 与详情栏的排列取决于宽度，不因高度短而被错误地要求纵向布局。
- 采集器增加拆分后的几何模块、共享组件、详情组件、验证器和采集器自身的 SHA-256 输入记录，不更新视觉 golden。

未改变产品布局、稳定 key、数据源许可或网络授权。未修改依赖、锁文件、LatestNews 或 Rune 上游。新的侧栏拆分工作等待门禁恢复后另立 PR。

## 3. 本轮实际证据

环境：Linux x86_64，Python 3.12.16。当前执行器未安装 Cargo、rustc 或 rustfmt，未使用替代版本冒充锁定的 Rust 1.100.1。Rune 继续固定为 `32ca207562f0f043d00773373f914f389ac7dc34`。

- `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s apps/desktop/tests/visual -v`：31/31 PASS（原 28 个，新增 3 个回归测试，覆盖共享控件的缺失/重复、横向越界和允许滚动、宽高独立断点的正反样本）。
- `PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_ui_token_audit.py`：clean / negative samples PASS。
- `git diff --check`：PASS。
- 复用 CI rustfmt 差异的精确匹配是修复证据，不等于本地重新执行 rustfmt。锁定 Rust 的 fmt、Clippy、workspace/desktop tests、macOS headless probe 和采集矩阵等待本 PR 对应的 GitHub Actions。
- 真实窗口、字体回退、IME、VoiceOver、Retina、GPU、发行、真实来源网络请求和生产配额：NOT_RUN。

## 4. 退出与回退

候选 PR 必须通过现有 CI；如果任何检查失败，保留具体输出并继续修复，不合并、不提升阶段状态。格式及验收工具改动可通过独立 PR 回退，不涉及数据迁移或新依赖。
