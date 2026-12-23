# U2 语义 token 规则软件证据

状态：**软件 PASS（app SHA `b9652bc`）；Rune 渲染和原生发布验收未执行**。

## 规则

桌面 UI 的直接颜色定义集中在 `apps/desktop/src/design_system.rs`。该文件是
语义 token 注册表，允许使用 Rune `Color`、`oklcha` 和 `tok::theme`。其他
`apps/desktop/src/**/*.rs` 文件只能读取 `ThemeTokens` 字段，不得直接构造颜色。

`apps/desktop/tests/visual/audit_ui_tokens.py` 是无依赖源码检查。它扫描非注册表
Rust 文件中的 `oklcha`、`Color`、`tok::theme`、RGB 函数和十六进制颜色字面量。
发现直接颜色时以非零状态退出。注册表以外的直接颜色由负样本回归锁定。

## 验证

```bash
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/audit_ui_tokens.py
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/test_ui_token_audit.py
```

结果：当前仓库扫描通过；干净样本通过；注册表外 `oklcha` 负样本被拒绝。
本机未安装 `pytest`，因此未执行 pytest runner；直接 Python 回归脚本已覆盖相同的
干净样本和负样本断言。

## 边界

该检查证明源码规则和负样本行为。软件证据绑定 app SHA `b9652bc`，并已在机器矩阵
记录为软件 `PASS`。它不证明最终 Rune 渲染颜色、抗锯齿、透明叠加、原生窗口、人工
golden 或系统主题监听；本机没有安装 `pytest`，pytest runner 未执行。U2 整体仍未完成。
